//! Semantic checks for read-only diagnostics and staged archive copies.
//! Keep these off the dispatch path and exclude stored values from errors.
use crate::{
    Result,
    protocol::{DecisionDetails, Origin, RouteNote},
};
use rusqlite::Connection;

pub fn records(db: &Connection) -> Result<()> {
    validate(db).map_err(|_| {
        "Invalid database structure, performance records or decision evidence. Preserve the source database for inspection.".into()
    })
}

/// Compare definitions with the same immutable migrations that create a
/// profile. Never execute SQL taken from the catalog. Ignore SQLite's own
/// sequence, statistics and automatically generated index records.
pub(crate) fn catalog(db: &Connection) -> Result<()> {
    catalog_matches(db).map_err(|_| "Unexpected database structure. Preserve the original and use a backup from a supported Formation version.".into())
}

fn catalog_matches(db: &Connection) -> Result<()> {
    let version = db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?;
    if !(1..=crate::store::SCHEMA_VERSION).contains(&version) {
        return Err("Unknown database version".into());
    }
    let mut example = Connection::open_in_memory()?;
    example.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON;")?;
    let tx = example.transaction()?;
    for sql in &crate::store::MIGRATIONS[..version as usize] {
        tx.execute_batch(sql)?;
    }
    let query = "SELECT type,name,tbl_name,sql FROM main.sqlite_schema WHERE name NOT GLOB 'sqlite_*' ORDER BY type,name";
    let mut observed = db.prepare(query)?;
    let mut expected = tx.prepare(query)?;
    let mut left = observed.query([])?;
    let mut right = expected.query([])?;
    loop {
        match (left.next()?, right.next()?) {
            (None, None) => return Ok(()),
            (Some(a), Some(b)) if (0..4).all(|i| a.get_ref(i).ok() == b.get_ref(i).ok()) => {}
            _ => return Err("Unexpected catalog.".into()),
        }
    }
}

fn validate(db: &Connection) -> Result<()> {
    catalog(db)?;
    crate::develop::validate_storage(db)?;
    let generation: i64 = db.query_row(
        "SELECT generation FROM control_scope WHERE singleton=1",
        [],
        |r| r.get(0),
    )?;
    if generation < 0
        || db
            .prepare(
                "SELECT 1 FROM control_changes c LEFT JOIN project_goals g ON g.project=c.project
         WHERE c.revision>coalesce(g.revision,0)
         UNION ALL SELECT 1 FROM control_changes GROUP BY project HAVING count(*)>32 LIMIT 1",
            )?
            .exists([])?
    {
        return Err("Invalid control history".into());
    }
    // A syntactically intact database can have a missing view or trigger.
    db.prepare("SELECT revision,preference,elapsed_ms,retry,task,started,serial,wait_ms FROM project_scores")?;
    db.prepare("SELECT turn,latest FROM rating_position")?;
    if db.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE type='trigger' AND tbl_name='turn_metrics'
         AND name IN ('initial_rating','changed_rating')",
        [],
        |r| r.get::<_, i64>(0),
    )? != 2
    {
        return Err("Missing rating chronology".into());
    }
    if db
        .prepare(
            "SELECT 1 FROM turn_metrics m JOIN turns t ON m.turn=t.id
       WHERE (m.preference IS NULL)!=(m.rated_after_chat IS NULL)
       OR (m.preference IS NOT NULL AND (t.state!='complete' OR m.rated_after_chat<t.thread
         OR m.rated_after_chat>(SELECT seq FROM sqlite_sequence WHERE name='threads')))
       LIMIT 1",
        )?
        .exists([])?
    {
        return Err("Invalid rating history".into());
    }
    let mut q = db.prepare("SELECT DISTINCT task FROM turn_metrics WHERE task IS NOT NULL")?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        crate::scores::task_by_key(row.get_ref(0)?.as_str()?)?;
    }

    // Streaming turns have no final score yet. Use the original destination,
    // never today's classifier, model list, quota or recommendation.
    let mut q = db.prepare(
        "SELECT n.note,m.task,
            CASE WHEN o.turn IS NOT NULL AND l.turn IS NULL AND h.second_model IS NULL THEN 'ollama'
                 WHEN o.turn IS NULL AND l.source_turn IS NULL AND l.attempt=1 AND l.thread=t.thread
                      AND ((r.thread IS NULL AND l.origin IN ('codex','gemini')) OR
                           (r.destinations=1 AND r.manual_reply_hash IS NULL AND l.origin IN ('codex','gemini','ollama')))
                      THEN l.origin END,
            m.retry
         FROM route_notes n JOIN turn_metrics m ON n.turn=m.turn JOIN turns t ON t.id=n.turn
         JOIN threads h ON h.id=t.thread LEFT JOIN live_routes l ON l.turn=t.id
         LEFT JOIN role_runs r ON r.thread=h.id LEFT JOIN local_outbox o ON o.turn=t.id",
    )?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        let note: RouteNote = serde_json::from_str(row.get_ref(0)?.as_str()?)?;
        let task = crate::scores::task_by_key(row.get_ref(1)?.as_str()?)?;
        let destination: Origin = row.get(2)?;
        if row.get::<_, bool>(3)? || !note.consistent(task, destination) {
            return Err("Invalid stored route".into());
        }
    }

    // Check UTF-8 byte boundaries without copying any answer into the report.
    if db
        .prepare(
            "SELECT 1 FROM decisions d LEFT JOIN evidence e ON d.thread=e.thread
       GROUP BY d.thread HAVING count(e.turn) NOT BETWEEN 1 AND 8
          OR min(e.position)!=0 OR max(e.position)!=count(e.turn)-1 LIMIT 1",
        )?
        .exists([])?
        || db
            .prepare(
                "SELECT 1 FROM evidence e JOIN turns t ON t.id=e.turn
          WHERE t.thread!=e.thread OR t.state!='complete'
             OR length(CAST(t.answer AS BLOB))<e.end_byte
             OR hex(substr(CAST(t.answer AS BLOB),e.start_byte+1,1)) BETWEEN '80' AND 'BF'
             OR hex(substr(CAST(t.answer AS BLOB),e.end_byte+1,1)) BETWEEN '80' AND 'BF'
          LIMIT 1",
            )?
            .exists([])?
    {
        return Err("Invalid saved citation".into());
    }
    let mut q =
        db.prepare("SELECT decision_details FROM decisions WHERE decision_details IS NOT NULL")?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        let raw = row.get_ref(0)?.as_str()?;
        // Four bounded fields, escaped as JSON by the worker.
        if raw.len() > 4 * 6 * DecisionDetails::LIMIT + 256 {
            return Err("Oversized decision details".into());
        }
        let d: DecisionDetails = serde_json::from_str(raw)?;
        if !crate::decisions::valid_details(&d) {
            return Err("Invalid decision details".into());
        }
    }
    Ok(())
}
