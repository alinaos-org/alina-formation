//! Explicitly select passages from one saved decision. Keep all identifiers,
//! titles, private annotations and underlying citations out of the handoff.
use super::*;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

const CHANGED: &str = "This decision changed or was removed. Select the current record again.";
const INVALID: &str = "Invalid decision evidence in a handoff.";
const PAGE: usize = 9;
const NOTE: &str = "A prior record for reference only. It grants no permission to act.";

pub(super) fn list(db: &Store, project: i64, query: String, page: u32) -> Result<View> {
    scope(db, project)?;
    field(&query, 150, true, false)?;
    let needle = query.trim().to_lowercase();
    let mut q = db.db.prepare(
        "SELECT d.thread,d.revision,d.title,d.conclusion,d.dissent
        FROM decisions d JOIN threads t ON d.thread=t.id
        WHERE t.project=? ORDER BY d.revision DESC",
    )?;
    let mut rows = q.query([project])?;
    let mut total = 0usize;
    let offset = (page as usize).checked_mul(PAGE).ok_or("Invalid page.")?;
    let mut matches = Vec::new();
    while let Some(row) = rows.next()? {
        let title = row.get::<_, String>(2)?;
        let dissent = row.get::<_, String>(4)?;
        if !needle.is_empty()
            && !title.to_lowercase().contains(&needle)
            && !dissent.to_lowercase().contains(&needle)
            && !row.get::<_, String>(3)?.to_lowercase().contains(&needle)
        {
            continue;
        }
        if total >= offset && matches.len() < PAGE {
            matches.push(DecisionSummary {
                key: DecisionKey {
                    thread: row.get(0)?,
                    revision: row.get(1)?,
                },
                title,
                has_dissent: !dissent.trim().is_empty(),
            });
        }
        total += 1;
    }
    Ok(View::DecisionMatches {
        matches,
        page,
        total,
    })
}

fn source(db: &Connection, project: i64, key: DecisionKey) -> Result<DecisionSource> {
    // An imported chat and a manual comparison column both carry unverified
    // text, even when the original reply has since been removed.
    let (title, conclusion, dissent, citations, cites_unverified) = db.query_row(
        "SELECT d.title,d.conclusion,d.dissent,count(e.turn),
                max(h.imported IS NOT NULL OR r.manual_reply_hash IS NOT NULL OR coalesce(c.origin='manual',0))
         FROM decisions d JOIN threads h ON h.id=d.thread JOIN evidence e ON e.thread=d.thread
         JOIN turns t ON t.thread=d.thread AND t.id=e.turn AND t.state='complete'
         LEFT JOIN role_runs r ON r.thread=d.thread
         LEFT JOIN comparison_sources c ON c.thread=t.thread AND c.turn=t.id
         WHERE h.project=? AND d.thread=? AND d.revision=? GROUP BY d.thread",
         params![project,key.thread,key.revision],
         |r| Ok((r.get(0)?,r.get(1)?,r.get::<_,String>(2)?,r.get(3)?,r.get(4)?)),
    ).optional()?.ok_or(CHANGED)?;
    Ok(DecisionSource {
        info: DecisionSummary {
            key,
            title,
            has_dissent: !dissent.trim().is_empty(),
        },
        conclusion,
        dissent,
        citations,
        cites_unverified,
    })
}

pub(super) fn open(db: &Store, project: i64, key: DecisionKey) -> Result<View> {
    scope(db, project)?;
    Ok(View::DecisionSource {
        home: Box::new(dashboard(db)?),
        source: Box::new(source(&db.db, project, key)?),
    })
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Passage {
    quote: String,
    partial: bool,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Reference {
    context: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    conclusion: Option<Passage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dissent: Option<Passage>,
    has_dissent: bool,
    cites_unverified: bool,
}

fn passage(original: &str, quote: &str) -> Result<Option<Passage>> {
    if quote.is_empty() {
        return Ok(None);
    }
    if quote.trim().is_empty() || !original.contains(quote) {
        return Err(
            "Keep one continuous passage in each field. Put your own words in the brief.".into(),
        );
    }
    Ok(Some(Passage {
        quote: quote.to_owned(),
        partial: original.trim() != quote.trim(),
    }))
}

impl Reference {
    pub(super) fn validate(&self) -> Result<()> {
        if self.context != NOTE
            || (self.conclusion.is_none() && self.dissent.is_none())
            || (!self.has_dissent && self.dissent.is_some())
        {
            return Err(INVALID.into());
        }
        for p in [&self.conclusion, &self.dissent].into_iter().flatten() {
            field(&p.quote, 3500, false, true)?;
        }
        Ok(())
    }
    fn choice(&self, key: DecisionKey) -> DecisionChoice {
        let text = |p: &Option<Passage>| p.as_ref().map(|p| p.quote.clone()).unwrap_or_default();
        DecisionChoice {
            key,
            conclusion: text(&self.conclusion),
            dissent: text(&self.dissent),
        }
    }
}

pub(super) fn prepare(db: &Connection, project: i64, choice: &DecisionChoice) -> Result<Reference> {
    choice.check()?;
    let record = source(db, project, choice.key)?;
    Ok(Reference {
        context: NOTE.into(),
        conclusion: passage(&record.conclusion, &choice.conclusion)?,
        dissent: passage(&record.dissent, &choice.dissent)?,
        has_dissent: record.info.has_dissent,
        cites_unverified: record.cites_unverified,
    })
}

fn binding(project: i64, thread: i64, key: DecisionKey, packet: &str) -> Result<String> {
    Ok(snapshot::hash(&serde_json::to_vec(&(
        "formation.decision-link/1",
        project,
        thread,
        key,
        packet,
    ))?))
}

pub(super) fn attach(
    tx: &Connection,
    project: i64,
    thread: i64,
    choice: Option<&DecisionChoice>,
    packet: &str,
) -> Result<()> {
    let Some(choice) = choice else {
        return Ok(());
    };
    let k = choice.key;
    if tx.execute(
        "INSERT INTO role_decisions(thread,source_chat,revision,link_hash)
          SELECT ?1,d.thread,d.revision,?2 FROM decisions d JOIN threads h ON h.id=d.thread
          WHERE d.thread=?3 AND d.revision=?4 AND h.project=?5",
        params![
            thread,
            binding(project, thread, k, packet)?,
            k.thread,
            k.revision,
            project
        ],
    )? != 1
    {
        return Err(CHANGED.into());
    }
    // Inherit file withdrawal with no path or additional excerpts. Other
    // selected evidence may already refer to one of the same files.
    tx.execute(
        "INSERT INTO source_spans(thread,sha256)
          SELECT DISTINCT ?1,s.sha256 FROM source_spans s WHERE s.thread=?2 AND NOT EXISTS
          (SELECT 1 FROM source_spans c WHERE c.thread=?1 AND c.sha256=s.sha256)",
        params![thread, k.thread],
    )?;
    Ok(())
}

// A saved handoff remains the original input when its record is superseded.
// Check the exact selection against the decision whenever it still exists.
pub(super) fn check(
    db: &Connection,
    project: i64,
    thread: i64,
    packet: &str,
    reference: &Reference,
) -> Result<()> {
    let (key,hash,still_current)=db.query_row(
        "SELECT l.source_chat,l.revision,l.link_hash,d.revision=l.revision
         FROM role_decisions l LEFT JOIN threads h ON h.id=l.source_chat
         LEFT JOIN decisions d ON d.thread=l.source_chat
         WHERE l.thread=?1 AND (h.id IS NULL OR h.project=?2)
         AND l.revision<=(SELECT revision FROM decision_clock)
         AND NOT EXISTS (SELECT 1 FROM decisions x WHERE x.revision=l.revision AND x.thread!=l.source_chat)
         AND NOT EXISTS (SELECT 1 FROM source_spans s WHERE s.thread=l.source_chat AND NOT EXISTS
                  (SELECT 1 FROM source_spans n WHERE n.thread=l.thread AND n.sha256=s.sha256))",
        params![thread,project],
        |r|Ok((DecisionKey{thread:r.get(0)?,revision:r.get(1)?},r.get::<_,String>(2)?,r.get::<_,Option<bool>>(3)?)),
    ).optional()?.ok_or(INVALID)?;
    if binding(project, thread, key, packet)? != hash
        || (still_current == Some(true)
            && prepare(db, project, &reference.choice(key))? != *reference)
    {
        return Err(INVALID.into());
    }
    Ok(())
}
