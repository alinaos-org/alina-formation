//! An ordered, explicitly selected set of reply passages for one new handoff.
//! Names, original instructions and all record IDs stay on the device.
use super::*;
use serde::{Deserialize, Serialize};

const INVALID: &str = "Invalid links for a set of reply passages.";
const CHANGED: &str = "These replies or their inputs changed. Select the replies again.";
const LABELS: [char; 4] = ['A', 'B', 'C', 'D'];

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Excerpts {
    different_inputs: bool,
    repeated_tool: bool,
    passages: Vec<Excerpt>,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Excerpt {
    label: char,
    unverified_manual: bool,
    partial: bool,
    quote: String,
}

impl Excerpts {
    pub(super) fn validate(&self) -> Result<()> {
        if !(2..=4).contains(&self.passages.len()) {
            return Err(INVALID.into());
        }
        for (i, p) in self.passages.iter().enumerate() {
            if p.label != LABELS[i] {
                return Err(INVALID.into());
            }
            field(&p.quote, 3500, false, true)?;
        }
        Ok(())
    }
}

fn excerpt(item: &ReviewItem, index: usize, quote: &str) -> Result<Excerpt> {
    field(quote, 3500, false, true)?;
    if !item.answer.contains(quote) {
        return Err("Keep one exact, continuous passage from each saved reply.".into());
    }
    Ok(Excerpt {
        label: *LABELS.get(index).ok_or(INVALID)?,
        unverified_manual: item.source.origin == Origin::Manual,
        partial: quote != item.answer,
        quote: quote.to_owned(),
    })
}

fn originals(db: &Connection, project: i64, choice: &PassageChoice) -> Result<Vec<ReviewItem>> {
    if !(2..=4).contains(&choice.quotes.len()) {
        return Err(CHANGED.into());
    }
    let turns = choice.quotes.iter().map(|p| p.turn).collect::<Vec<_>>();
    let items = if let Some(chat) = choice.comparison {
        let selected = current(db, project, chat)?;
        if !selected.iter().map(|e| e.source.turn).eq(turns) {
            return Err(CHANGED.into());
        }
        selected
    } else {
        review::originals(db, project, &turns)?
    };
    if review::digest(project, &items)? != choice.review_hash
        || review::different(&items) != choice.accept_different
    {
        return Err(CHANGED.into());
    }
    Ok(items)
}

pub(super) fn prepare(db: &Connection, project: i64, choice: &PassageChoice) -> Result<Excerpts> {
    let items = originals(db, project, choice)?;
    let passages = items
        .iter()
        .zip(&choice.quotes)
        .enumerate()
        .map(|(i, (item, q))| excerpt(item, i, &q.quote))
        .collect::<Result<_>>()?;
    Ok(Excerpts {
        different_inputs: choice.accept_different,
        repeated_tool: review::repeated(&items),
        passages,
    })
}

fn link(
    project: i64,
    thread: i64,
    packet: &str,
    position: usize,
    chat: i64,
    turn: i64,
    hash: &str,
) -> Result<String> {
    Ok(snapshot::hash(&serde_json::to_vec(&(
        "formation.passages/1",
        project,
        thread,
        packet,
        position,
        chat,
        turn,
        hash,
    ))?))
}

pub(super) fn attach(
    tx: &Connection,
    thread: i64,
    project: i64,
    choice: Option<&PassageChoice>,
    packet: &str,
) -> Result<()> {
    let Some(choice) = choice else {
        return Ok(());
    };
    for (position, item) in originals(tx, project, choice)?.iter().enumerate() {
        let (chat, turn) = (item.source.chat, item.source.turn);
        let hash = review::digest(project, std::slice::from_ref(item))?;
        let binding = link(project, thread, packet, position, chat, turn, &hash)?;
        tx.execute("INSERT INTO role_passages(thread,position,source_chat,source_turn,source_hash,link_hash)
             VALUES(?,?,?,?,?,?)",params![thread,position as i64,chat,turn,hash,binding])?;
        // A selected pair may share an input file. Withdraw all derivatives
        // together, while keeping a single reference per file in this run.
        tx.execute(
            "INSERT INTO source_spans(thread,sha256)
             SELECT DISTINCT ?1,s.sha256 FROM source_spans s WHERE s.thread=?2
             AND NOT EXISTS(SELECT 1 FROM source_spans x WHERE x.thread=?1 AND x.sha256=s.sha256)",
            params![thread, chat],
        )?;
    }
    Ok(())
}

/// Each source may be removed independently. A surviving source must still
/// belong to this project, be complete and match the reviewed input and answer.
pub(super) fn check(
    db: &Connection,
    project: i64,
    thread: i64,
    packet: &str,
    group: Option<&Excerpts>,
) -> Result<()> {
    let mut stmt = db.prepare_cached(
        "SELECT l.position,l.source_chat,l.source_turn,l.source_hash,l.link_hash,
          EXISTS(SELECT 1 FROM threads WHERE id=l.source_chat),
          (SELECT thread FROM turns WHERE id=l.source_turn),
          EXISTS(SELECT 1 FROM source_spans s WHERE s.thread=l.source_chat AND NOT EXISTS
             (SELECT 1 FROM source_spans p WHERE p.thread=l.thread AND p.sha256=s.sha256))
         FROM role_passages l WHERE l.thread=? ORDER BY position",
    )?;
    let mut rows = stmt.query([thread])?;
    let mut retained = Vec::new();
    let mut n = 0;
    while let Some(row) = rows.next()? {
        let passage = group.and_then(|g| g.passages.get(n)).ok_or(INVALID)?;
        let chat = row.get::<_, i64>(1)?;
        let turn = row.get::<_, i64>(2)?;
        let hash = row.get::<_, String>(3)?;
        let parent = row.get::<_, Option<i64>>(6)?;
        if row.get::<_, i64>(0)? != n as i64
            || link(project, thread, packet, n, chat, turn, &hash)? != row.get::<_, String>(4)?
            || row.get::<_, bool>(5)? != parent.is_some()
            || row.get::<_, bool>(7)?
        {
            return Err(INVALID.into());
        }
        if let Some(parent) = parent {
            let item = if db
                .prepare_cached("SELECT 1 FROM role_runs WHERE thread=?")?
                .exists([chat])?
            {
                review::original(db, project, turn)?
            } else {
                // A native subscription comparison must be reused as a complete,
                // ordered set. Never substitute a follow-up or another attempt.
                let mut set = subscriptions(db, project, chat)?;
                if !group.is_some_and(|g| g.passages.len() == set.len())
                    || set.get(n).is_none_or(|s| s.source.turn != turn)
                {
                    return Err(INVALID.into());
                }
                set.swap_remove(n)
            };
            if parent != chat
                || review::digest(project, std::slice::from_ref(&item))? != hash
                || excerpt(&item, n, &passage.quote)? != *passage
            {
                return Err(INVALID.into());
            }
            retained.push(item);
        }
        n += 1;
    }
    if let Some(g) = group {
        let all = retained.len() == n;
        if n != g.passages.len()
            || ((all || !g.different_inputs) && review::different(&retained) != g.different_inputs)
            || ((all || !g.repeated_tool) && review::repeated(&retained) != g.repeated_tool)
        {
            return Err(INVALID.into());
        }
    }
    Ok(())
}

const UNAVAILABLE: &str =
    "Use a complete original subscription comparison or a set of existing development replies.";

/// Load the visible comparison by its stored order. The caller supplies no text.
/// A saved role comparison refers back to the original replies. Never silently
/// use an orphaned or edited copy after the original disappears.
pub(super) fn current(db: &Connection, project: i64, thread: i64) -> Result<Vec<ReviewItem>> {
    let (original, copy) = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM role_runs WHERE thread=h.id),
                EXISTS(SELECT 1 FROM role_reviews WHERE thread=h.id)
           FROM threads h WHERE id=? AND project=?",
            params![thread, project],
            |r| Ok((r.get::<_, bool>(0)?, r.get::<_, bool>(1)?)),
        )
        .map_err(|_| UNAVAILABLE)?;
    if !original && !copy {
        return subscriptions(db, project, thread);
    }
    if original && copy {
        return Err(INVALID.into());
    }
    let sql = if original {
        "SELECT turn FROM live_routes WHERE thread=? ORDER BY position"
    } else {
        "SELECT source_turn FROM role_copies WHERE thread=? ORDER BY position"
    };
    let turns = db
        .prepare(sql)?
        .query_map([thread], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let items = review::originals(db, project, &turns)?;
    if copy {
        let (digest, width) = db.query_row(
            "SELECT review_hash,width FROM role_reviews WHERE thread=?",
            [thread],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, u8>(1)?)),
        )?;
        if digest != review::digest(project, &items)? || usize::from(width) != items.len() {
            return Err(CHANGED.into());
        }
    }
    Ok(items)
}

fn subscriptions(db: &Connection, project: i64, thread: i64) -> Result<Vec<ReviewItem>> {
    // Only direct subscription-only comparisons. The original question stays
    // local. Reject an entire set if any lane is incomplete, inherited or local.
    let mut stmt = db.prepare_cached(
        "SELECT l.position,l.turn,l.origin,l.model,l.digest,t.prompt,t.answer,t.state,l.dispatch,
                l.attempt,l.source_turn,l.source_thread,l.problem
           FROM live_routes l JOIN threads h ON h.id=l.thread
             JOIN turns t ON t.id=l.turn AND t.thread=h.id
          WHERE h.project=? AND h.id=? AND h.imported IS NULL AND h.parent IS NULL
            AND NOT EXISTS(SELECT 1 FROM role_runs WHERE thread=h.id)
            AND NOT EXISTS(SELECT 1 FROM role_reviews WHERE thread=h.id)
            AND NOT EXISTS(SELECT 1 FROM source_spans WHERE thread=h.id)
          ORDER BY l.position",
    )?;
    let mut rows = stmt.query(params![project, thread])?;
    let mut items = Vec::new();
    while let Some(row) = rows.next()? {
        let origin = row.get::<_, Origin>(2)?;
        let prompt = row.get::<_, String>(5)?;
        let answer = row.get::<_, String>(6)?;
        if !matches!(origin, Origin::ClaudeCode | Origin::Gemini | Origin::Codex)
            || row.get::<_, i64>(0)? != items.len() as i64
            || row.get::<_, String>(7)? != "complete"
            || row.get::<_, Option<String>>(8)?.as_deref() != Some("started")
            || row.get::<_, i64>(9)? != 1
            || row.get::<_, Option<i64>>(10)?.is_some()
            || row.get::<_, Option<i64>>(11)?.is_some()
            || row.get::<_, Option<String>>(12)?.is_some()
            || answer.trim().is_empty()
        {
            return Err(UNAVAILABLE.into());
        }
        items.push(ReviewItem {
            source: protocol::Source {
                chat: thread,
                turn: row.get(1)?,
                origin,
                model: protocol::Model {
                    name: row.get(3)?,
                    digest: row.get(4)?,
                },
            },
            objective: store::auto_title(&prompt),
            role: "Subscription comparison".into(),
            packet_hash: snapshot::hash(prompt.as_bytes()),
            reply_hash: snapshot::hash(answer.as_bytes()),
            prompt,
            excerpt: answer.chars().take(240).collect(),
            answer,
        });
    }
    if !(2..=3).contains(&items.len()) || review::different(&items) {
        return Err(UNAVAILABLE.into());
    }
    Ok(items)
}
