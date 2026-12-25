//! Read-only preview and explicit, bounded deletion. No automatic retention
//! jobs. Never remove provider ledgers, replay tombstones, exports or backups.
use crate::{Result, Store, protocol::*};
use rusqlite::{Connection, TransactionBehavior, params, types::ValueRef};
use sha2::{Digest, Sha256};

const EXPIRED: &str = "History changed or the preview expired. Review the scope again.";
const WINDOW: i64 = CLEANUP_SECONDS as i64;

fn now(db: &Connection) -> Result<i64> {
    Ok(db.query_row("SELECT unixepoch()", [], |r| r.get(0))?)
}

// Hash the exact local rows, with type and length boundaries. No private values
// leave the worker except for the title examples displayed to the owner.
fn include(db: &Connection, hash: &mut Sha256, sql: &str) -> Result<()> {
    hash.update((sql.len() as u64).to_be_bytes());
    hash.update(sql);
    let mut q = db.prepare(sql)?;
    let columns = q.column_count();
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        hash.update([1]);
        for i in 0..columns {
            let v = row.get_ref(i)?;
            match v {
                ValueRef::Null => hash.update([0]),
                ValueRef::Integer(n) => {
                    hash.update([1]);
                    hash.update(n.to_be_bytes());
                }
                ValueRef::Real(n) => {
                    hash.update([2]);
                    hash.update(n.to_be_bytes());
                }
                ValueRef::Text(b) | ValueRef::Blob(b) => {
                    hash.update([if matches!(v, ValueRef::Text(_)) { 3 } else { 4 }]);
                    hash.update((b.len() as u64).to_be_bytes());
                    hash.update(b);
                }
            }
        }
    }
    hash.update([0]);
    Ok(())
}

fn preview(db: &Connection, project: i64, scope: CleanupScope, issued: i64) -> Result<CleanupPlan> {
    let name: String = db
        .query_row(
            "SELECT name FROM projects JOIN selection ON projects.id=selection.project
        WHERE selection.singleton=1 AND projects.id=?",
            [project],
            |r| r.get(0),
        )
        .map_err(|_| "Open the intended project before clearing history.")?;
    db.execute_batch("CREATE TEMP TABLE cleanup_targets(id INTEGER PRIMARY KEY);")?;
    let mut source_hash = None;
    match scope {
        CleanupScope::Source { reference } => {
            let digest: String = db
                .query_row(
                    "SELECT s.sha256 FROM source_spans s
                JOIN threads h ON h.id=s.thread WHERE s.id=? AND h.project=?",
                    params![reference, project],
                    |r| r.get(0),
                )
                .map_err(|_| EXPIRED)?;
            db.execute(
                "INSERT INTO cleanup_targets SELECT DISTINCT h.id FROM threads h
                JOIN source_spans s ON s.thread=h.id WHERE h.project=? AND s.sha256=?",
                params![project, digest],
            )?;
            source_hash = Some(digest);
        }
        CleanupScope::Ratings => {
            db.execute("INSERT INTO cleanup_targets SELECT DISTINCT h.id FROM threads h JOIN turns t ON t.thread=h.id
                        JOIN turn_metrics m ON m.turn=t.id WHERE h.project=? AND m.preference IS NOT NULL",[project])?;
        }
        CleanupScope::AllHistory => {
            db.execute(
                "INSERT INTO cleanup_targets SELECT id FROM threads WHERE project=?",
                [project],
            )?;
        }
        period => {
            let days = match period {
                CleanupScope::Older30 => 30,
                CleanupScope::Older90 => 90,
                CleanupScope::Older365 => 365,
                _ => unreachable!(),
            };
            // Keep reviews, rated chats, unresolved runs and linked conversation
            // families together. Never cascade from an old root to newer chats.
            db.execute("INSERT INTO cleanup_targets
              SELECT h.id FROM threads h WHERE h.project=?1 AND h.created<?2
                AND h.parent IS NULL AND h.imported IS NULL
                AND NOT EXISTS (SELECT 1 FROM turns t LEFT JOIN turn_metrics m ON m.turn=t.id
                    WHERE t.thread=h.id AND (t.created>=?2 OR t.state IN ('streaming','interrupted') OR m.preference IS NOT NULL))
                AND NOT EXISTS(SELECT 1 FROM decisions WHERE thread=h.id)
                AND NOT EXISTS(SELECT 1 FROM syntheses WHERE thread=h.id)
                AND NOT EXISTS(SELECT 1 FROM deliberations WHERE thread=h.id)
                AND NOT EXISTS(SELECT 1 FROM source_spans WHERE thread=h.id)
                AND h.id NOT IN (SELECT parent FROM threads WHERE parent IS NOT NULL)
                AND h.id NOT IN (SELECT source_chat FROM comparison_sources UNION SELECT thread FROM comparison_sources)
                AND h.id NOT IN (SELECT source_thread FROM live_routes WHERE source_thread IS NOT NULL
                   UNION SELECT thread FROM live_routes WHERE source_thread IS NOT NULL OR attempt>1)",
                params![project,issued-days*86400])?;
        }
    }
    let count = |sql: &str| db.query_row(sql, [], |r| r.get(0));
    let mut plan = CleanupPlan {
        source_hash,
        ticket: CleanupTicket {
            scope,
            project,
            issued,
            proof: String::new(),
        },
        chats: count("SELECT count(*) FROM cleanup_targets")?,
        turns: count("SELECT count(*) FROM turns WHERE thread IN cleanup_targets")?,
        ratings: count(
            "SELECT count(*) FROM turns t JOIN turn_metrics m ON t.id=m.turn WHERE t.thread IN cleanup_targets AND m.preference IS NOT NULL",
        )?,
        decisions: count("SELECT count(*) FROM decisions WHERE thread IN cleanup_targets")?,
        reviews: count("SELECT count(*) FROM syntheses WHERE thread IN cleanup_targets")?,
        examples: db
            .prepare(
                "SELECT title FROM threads WHERE id IN cleanup_targets ORDER BY id DESC LIMIT 6",
            )?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?,
    };
    let mut hash = Sha256::new();
    hash.update(serde_json::to_vec(&("formation-cleanup/v1", name, &plan))?);
    include(
        db,
        &mut hash,
        "SELECT * FROM threads WHERE id IN cleanup_targets ORDER BY id",
    )?;
    include(
        db,
        &mut hash,
        "SELECT * FROM source_spans WHERE thread IN cleanup_targets ORDER BY id",
    )?;
    include(
        db,
        &mut hash,
        "SELECT t.*,m.*,o.*,l.*,f.*,s.* FROM turns t
        LEFT JOIN turn_metrics m ON m.turn=t.id LEFT JOIN local_outbox o ON o.turn=t.id
        LEFT JOIN live_routes l ON l.turn=t.id LEFT JOIN followups f ON f.turn=t.id
        LEFT JOIN comparison_sources s ON s.turn=t.id WHERE t.thread IN cleanup_targets ORDER BY t.id",
    )?;
    include(
        db,
        &mut hash,
        "SELECT d.*,e.* FROM decisions d LEFT JOIN evidence e ON e.thread=d.thread
        WHERE d.thread IN cleanup_targets ORDER BY d.thread,e.position",
    )?;
    include(
        db,
        &mut hash,
        "SELECT * FROM syntheses WHERE thread IN cleanup_targets ORDER BY thread",
    )?;
    include(
        db,
        &mut hash,
        "SELECT * FROM deliberations WHERE thread IN cleanup_targets ORDER BY thread",
    )?;
    plan.ticket.proof = format!("{:x}", hash.finalize());
    Ok(plan)
}

impl Store {
    pub fn preview_cleanup(&mut self, project: i64, scope: CleanupScope) -> Result<CleanupPlan> {
        let tx = self.db.transaction()?;
        let plan = preview(&tx, project, scope, now(&tx)?)?;
        // Also discards the temporary set.
        tx.rollback()?;
        Ok(plan)
    }
    pub fn apply_cleanup(&mut self, ticket: CleanupTicket, confirmation: &str) -> Result<Event> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let age = now(&tx)?.checked_sub(ticket.issued).ok_or(EXPIRED)?;
        if !(0..=WINDOW).contains(&age) {
            return Err(EXPIRED.into());
        }
        let scope = ticket.scope;
        let plan = preview(&tx, ticket.project, scope, ticket.issued)?;
        if plan.ticket.proof != ticket.proof || plan.count() == 0 || confirmation != plan.phrase() {
            return Err(EXPIRED.into());
        }
        let changed = if scope == CleanupScope::Ratings {
            tx.execute("UPDATE turn_metrics SET preference=NULL,revision=revision+1 WHERE preference IS NOT NULL
                    AND turn IN (SELECT id FROM turns WHERE thread IN cleanup_targets)",[])?
        } else {
            tx.execute(
                "DELETE FROM threads WHERE project=? AND id IN cleanup_targets",
                [ticket.project],
            )?
        };
        if i64::try_from(changed)? != plan.count() {
            return Err(EXPIRED.into());
        }
        tx.execute_batch("DROP TABLE temp.cleanup_targets;")?;
        tx.commit()?;
        // A reader can pin the WAL. A committed removal still succeeded if
        // compaction is delayed. This never guarantees physical disk erasure.
        let checkpointed = self
            .db
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
                r.get::<_, i64>(0)
            })
            .is_ok_and(|busy| busy == 0);
        Ok(Event::Cleaned {
            scope,
            count: plan.count(),
            checkpointed,
        })
    }
}
