//! Bring independent replies together without requesting a new answer. All
//! content, attribution and lineage come from the current project database.
use super::*;
use crate::protocol::{Model, Source};
use rusqlite::OptionalExtension;

const MISSING: &str = "Choose completed original role replies from the active project.";
const INVALID: &str = "Invalid saved role comparison.";

fn item(source: Source, prompt: String, hash: String, text: &str) -> Result<ReviewItem> {
    let packet = packet::load(&prompt, &hash)?;
    if text.trim().is_empty() {
        return Err(MISSING.into());
    }
    let reply_hash = if source.origin == Origin::Manual {
        if !packet.member.provider.manual()
            || source.model.name != manual::label(packet.member.provider)
            || !source.model.digest.is_empty()
        {
            return Err(INVALID.into());
        }
        manual::reply_hash(text)?
    } else {
        let all = recipients(packet.member.provider, &packet.also)?;
        if !all
            .into_iter()
            .any(|p| route(p).ok() == Some(source.origin))
        {
            return Err(INVALID.into());
        }
        snapshot::hash(text.as_bytes())
    };
    Ok(ReviewItem {
        answer: text.into(),
        source,
        prompt,
        packet_hash: hash,
        reply_hash,
        role: packet.member.role,
        objective: packet.brief.objective,
        excerpt: text.chars().take(240).collect(),
    })
}

pub(super) fn original(db: &Connection, project: i64, turn: i64) -> Result<ReviewItem> {
    let (source,prompt,packet_hash,answer,expected) = db.query_row(
        "SELECT t.thread,coalesce(l.origin,'manual'),coalesce(l.model,h.model),coalesce(l.digest,h.digest),
                t.prompt,r.packet_hash,t.answer,r.manual_reply_hash
           FROM turns t JOIN threads h ON h.id=t.thread JOIN role_runs r ON r.thread=h.id
           LEFT JOIN live_routes l ON l.thread=t.thread AND l.turn=t.id
          WHERE t.id=? AND h.project=? AND t.state='complete'
            AND ((r.manual_reply_hash IS NOT NULL) = (l.turn IS NULL))
            AND l.source_turn IS NULL
            AND NOT EXISTS (SELECT 1 FROM followups WHERE turn=t.id)",
        params![turn,project], |r|Ok((Source {
            turn,chat:r.get(0)?,origin:r.get(1)?,model:Model{name:r.get(2)?,digest:r.get(3)?}
        },r.get(4)?,r.get(5)?,r.get::<_,String>(6)?,r.get::<_,Option<String>>(7)?)))
        .optional()?.ok_or(MISSING)?;
    let value = item(source, prompt, packet_hash, &answer)?;
    if expected.is_some_and(|h| h != value.reply_hash) {
        return Err(INVALID.into());
    }
    Ok(value)
}

pub(super) fn different(items: &[ReviewItem]) -> bool {
    items.windows(2).any(|p| p[0].prompt != p[1].prompt)
}

pub(super) fn digest(project: i64, items: &[ReviewItem]) -> Result<String> {
    let entries = items
        .iter()
        .map(|i| (&i.source, &i.packet_hash, &i.reply_hash))
        .collect::<Vec<_>>();
    Ok(snapshot::hash(&serde_json::to_vec(&(
        "formation.review/1",
        project,
        entries,
    ))?))
}

pub(super) fn originals(db: &Connection, project: i64, turns: &[i64]) -> Result<Vec<ReviewItem>> {
    if !(2..=4).contains(&turns.len())
        || turns
            .iter()
            .enumerate()
            .any(|(idx, t)| turns[..idx].contains(t))
    {
        return Err("Choose two to four different saved replies.".into());
    }
    let items = turns
        .iter()
        .map(|&turn| original(db, project, turn))
        .collect::<Result<Vec<_>>>()?;
    Ok(items)
}
pub(super) fn repeated(items: &[ReviewItem]) -> bool {
    items
        .iter()
        .enumerate()
        .any(|(idx, i)| items[..idx].iter().any(|a| a.source.same_model(&i.source)))
}

pub(super) fn prepare(
    db: &Store,
    project: i64,
    turns: &[i64],
    old: Option<&Ticket>,
) -> Result<ReviewPreview> {
    scope(db, project)?;
    let items = originals(&db.db, project, turns)?;
    summarize(db, project, items, old)
}

pub(super) fn summarize(
    db: &Store,
    project: i64,
    items: Vec<ReviewItem>,
    old: Option<&Ticket>,
) -> Result<ReviewPreview> {
    let (request_id, issued_at) = packet::ticket_parts(old, false)?;
    let repeated = repeated(&items);
    let review_hash = digest(project, &items)?;
    let binding = snapshot::hash(&serde_json::to_vec(&(
        &review_hash,
        snapshot::revision(&db.db)?,
        &request_id,
        issued_at,
    ))?);
    Ok(ReviewPreview {
        comparison: None,
        review_hash,
        ticket: Ticket {
            request_id,
            issued_at,
            binding,
        },
        different: different(&items),
        repeated,
        items,
    })
}

pub fn compare_roles(
    db: &mut Store,
    project: i64,
    turns: &[i64],
    ticket: Ticket,
    accept_different: bool,
) -> Result<i64> {
    let data = prepare(db, project, turns, Some(&ticket))?;
    if data.ticket.binding != ticket.binding || data.different != accept_different {
        return Err("Review each original input and confirm any differences before saving.".into());
    }
    let hash = digest(project, &data.items)?;
    let first = &data.items[0];
    let title = format!("Review · {}", store::auto_title(&first.objective));
    let tx = db.db.transaction()?;
    if tx
        .prepare("SELECT 1 FROM receipts WHERE request_id=?")?
        .exists([&ticket.request_id])?
    {
        return Err("This review was already recorded. Reopen it from chat history.".into());
    }
    tx.execute(
        "INSERT INTO threads(project,title,model,digest) VALUES (?,?,?,?)",
        params![
            project,
            title,
            first.source.model.name,
            first.source.model.digest
        ],
    )?;
    let thread = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO role_reviews(thread,width,different,review_hash) VALUES(?,?,?,?)",
        params![thread, turns.len() as u8, data.different, hash],
    )?;
    for (position, entry) in data.items.iter().enumerate() {
        let s = &entry.source;
        // Preserve the original timestamp. A copy cannot acquire performance
        // samples, dispatch state, token usage or a vote of its own.
        let turn: i64 = tx.query_row(
            "INSERT INTO turns(thread,prompt,answer,state,created)
                SELECT ?,prompt,answer,state,created FROM turns
                WHERE id=? AND thread=? AND state='complete' RETURNING id",
            params![thread, s.turn, s.chat],
            |r| r.get(0),
        )?;
        tx.execute("INSERT INTO role_copies(thread,position,turn,source_chat,source_turn,origin,model,digest,packet_hash,reply_hash)
            VALUES(?,?,?,?,?,?,?,?,?,?)",params![thread,position as u8,turn,s.chat,s.turn,s.origin.code(),s.model.name,s.model.digest,entry.packet_hash,entry.reply_hash])?;
    }
    tx.execute(
        "INSERT INTO receipts(request_id,body_hash,thread) VALUES(?,?,?)",
        params![ticket.request_id, hash, thread],
    )?;
    tx.commit()?;
    Ok(thread)
}

// Verify independent snapshots even after the source chat was deleted. When
// an original remains, also verify its identity and inherited file references.
pub(super) fn check(db: &Connection) -> Result<()> {
    if db.prepare("SELECT 1 FROM role_reviews r JOIN threads h ON h.id=r.thread
        WHERE h.parent IS NOT NULL OR h.imported IS NOT NULL OR h.second_model IS NOT NULL
        OR (SELECT count(*) FROM receipts WHERE thread=h.id)!=1
        OR NOT EXISTS (SELECT 1 FROM receipts WHERE thread=h.id AND body_hash=r.review_hash)
        OR EXISTS(SELECT 1 FROM role_runs WHERE thread=h.id)
        OR EXISTS(SELECT 1 FROM comparison_triples WHERE thread=h.id)
        OR EXISTS(SELECT 1 FROM live_routes WHERE thread=h.id)
        OR (SELECT count(*) FROM turns WHERE thread=h.id)!=r.width
        OR EXISTS (SELECT 1 FROM turns t WHERE t.thread=h.id AND (t.state!='complete'
            OR t.lane!=0 OR t.input_tokens IS NOT NULL OR t.output_tokens IS NOT NULL OR t.duration_ns IS NOT NULL
            OR EXISTS(SELECT 1 FROM turn_metrics WHERE turn=t.id)
            OR EXISTS(SELECT 1 FROM local_outbox WHERE turn=t.id)
            OR EXISTS(SELECT 1 FROM followups WHERE turn=t.id)))
        OR EXISTS (SELECT 1 FROM role_copies c JOIN source_spans s ON s.thread=c.source_chat WHERE c.thread=h.id
            AND NOT EXISTS(SELECT 1 FROM source_spans n WHERE n.thread=h.id AND n.sha256=s.sha256))
        LIMIT 1")?.exists([])? {
        return Err(INVALID.into());
    }
    let mut reviews = db.prepare(
        "SELECT r.thread,h.project,r.width,r.different,r.review_hash,h.model,h.digest
        FROM role_reviews r JOIN threads h ON h.id=r.thread",
    )?;
    let mut copies = db.prepare("SELECT c.position,c.source_chat,c.source_turn,c.origin,c.model,c.digest,
        t.prompt,c.packet_hash,t.answer,c.reply_hash,
        EXISTS(SELECT 1 FROM threads WHERE id=c.source_chat),EXISTS(SELECT 1 FROM turns WHERE id=c.source_turn)
        FROM role_copies c JOIN turns t ON c.turn=t.id AND c.thread=t.thread WHERE c.thread=? ORDER BY c.position")?;
    let mut rows = reviews.query([])?;
    while let Some(row) = rows.next()? {
        let thread: i64 = row.get(0)?;
        let project: i64 = row.get(1)?;
        let mut items = Vec::new();
        let mut children = copies.query([thread])?;
        while let Some(c) = children.next()? {
            let src = Source {
                chat: c.get(1)?,
                turn: c.get(2)?,
                origin: c.get(3)?,
                model: Model {
                    name: c.get(4)?,
                    digest: c.get(5)?,
                },
            };
            let entry = item(src, c.get(6)?, c.get(7)?, &c.get::<_, String>(8)?)?;
            if c.get::<_, u8>(0)? as usize != items.len()
                || c.get::<_, String>(9)? != entry.reply_hash
            {
                return Err(INVALID.into());
            }
            if c.get::<_, bool>(10)? || c.get::<_, bool>(11)? {
                let original = original(db, project, entry.source.turn)?;
                if original.source.chat != entry.source.chat
                    || original.source.model != entry.source.model
                    || original.source.origin != entry.source.origin
                    || original.packet_hash != entry.packet_hash
                    || original.reply_hash != entry.reply_hash
                {
                    return Err(INVALID.into());
                }
            }
            items.push(entry);
        }
        if !(2..=4).contains(&items.len())
            || items.len() != row.get::<_, u8>(2)? as usize
            || different(&items) != row.get::<_, bool>(3)?
            || digest(project, &items)? != row.get::<_, String>(4)?
            || items[0].source.model.name != row.get::<_, String>(5)?
            || items[0].source.model.digest != row.get::<_, String>(6)?
        {
            return Err(INVALID.into());
        }
    }
    Ok(())
}
