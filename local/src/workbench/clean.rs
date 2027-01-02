//! Cleaning up by a rule. Finished runs hold a private copy of their project
//! each, so many of them fill a disk. The owner names an age and reads what
//! would go, once or as a rule for every day. A verified change goes only
//! when its commits are on branches of the linked repositories now, whatever
//! Formation recorded earlier.
use super::{
    cycle,
    gitbox::{Call, SOURCE},
    now, queue, remote, repos,
};
use crate::{Result, bench::*};
use rusqlite::{Connection, params};
use std::{collections::BTreeSet, path::Path};

const DAY: i64 = 86_400;
/// The newest runs of each project that always stay.
const KEEP: usize = 3;
/// The most one look removes, so that it never holds up the work.
const AT_ONCE: usize = 50;

fn fits(days: u32) -> Result<()> {
    if (1..=MAX_CLEAN_DAYS).contains(&days) {
        Ok(())
    } else {
        Err(format!("Name an age of 1 to {MAX_CLEAN_DAYS} days.").into())
    }
}

/// Whether this commit is on a local branch of that repository now.
fn branched(root: &Path, commit: &str) -> bool {
    let contains = format!("--contains={commit}");
    hex(commit, &[40, 64])
        && Call::new(&["for-each-ref", "--count=1", &contains, "refs/heads"])
            .source(root)
            .env(SOURCE)
            .run()
            .is_ok_and(|found| !found.is_empty())
}

/// Whether every repository that got this change has it on a local branch
/// now. One that the project let go of cannot be asked, so the run stays.
fn held(db: &Connection, project: i64, there: &Delivered) -> bool {
    let Ok(all) = repos::linked(db, project) else {
        return false;
    };
    if there.places.is_empty() {
        return branched(&all[0].root, &there.commit);
    }
    (there.places.iter())
        .all(|p| (all.iter()).any(|l| l.at == p.at && branched(&l.root, &p.commit)))
}

/// Why nothing would be lost with this finished run, or `None` when something
/// might be.
pub(super) fn spare(db: &Connection, run: &str) -> Result<Option<String>> {
    let run = cycle::load(db, run)?;
    Ok(match (run.state, &run.memo.delivered) {
        // One part of it may have passed and be worth keeping.
        (RunState::Unverified, _) => (!db
            .prepare("SELECT 1 FROM runs WHERE whole=? AND state='verified'")?
            .exists([&run.id])?)
        .then(|| "It has no verified change.".into()),
        (RunState::Verified, Some(d)) => {
            held(db, run.project, d).then(|| "Its change is on a branch.".into())
        }
        _ => None,
    })
}

/// Finished runs from which unfinished work starts.
fn needed(db: &Connection) -> Result<BTreeSet<String>> {
    Ok(db
        .prepare(
            "SELECT j.value FROM runs, json_each(runs.memo,'$.revises.runs') j
                WHERE state NOT IN ('verified','unverified')
             UNION SELECT revises FROM queue
                WHERE state IN ('queued','running') AND revises IS NOT NULL
             UNION SELECT run FROM queue
                WHERE state IN ('queued','running') AND run IS NOT NULL
             UNION SELECT run FROM away",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// What can go, oldest first.
fn old(db: &Connection, days: u32) -> Result<Vec<Hit>> {
    let needed = needed(db)?;
    let projects = db
        .prepare("SELECT project FROM links ORDER BY project")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<i64>>>()?;
    let mut found = vec![];
    for project in projects {
        let runs = db
            .prepare(
                "SELECT id,updated FROM runs WHERE project=? AND whole IS NULL
                 ORDER BY updated DESC,rowid DESC",
            )?
            .query_map([project], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<(String, i64)>>>()?;
        for (id, updated) in runs.into_iter().skip(KEEP) {
            if updated > now() - i64::from(days) * DAY || needed.contains(&id) {
                continue;
            }
            // One that cannot be read stays, and the others still go.
            if let Ok(Some(why)) = spare(db, &id) {
                found.push(Hit {
                    why,
                    ..cycle::hit(db, &id)?
                });
            }
        }
    }
    found.sort_by_key(|h| h.run.updated);
    Ok(found)
}

/// List what would go, or remove exactly what was listed and still fits.
pub(super) fn clean(
    db: &mut Connection,
    days: u32,
    runs: &[String],
    confirmed: bool,
) -> Result<View> {
    fits(days)?;
    let mut hits = old(db, days)?;
    let view = |hits, more, removed| View::Found {
        project: None,
        text: String::new(),
        hits,
        more,
        days: Some(days),
        removed,
    };
    if !confirmed {
        if !runs.is_empty() {
            return Err("Confirm removal of these runs, their private copies and results.".into());
        }
        let more = hits.len().saturating_sub(AT_ONCE);
        hits.truncate(AT_ONCE);
        return Ok(view(hits, more, false));
    }
    hits.retain(|h| runs.contains(&h.run.id));
    let gone = remove(db, hits);
    Ok(view(gone, 0, true))
}

/// One that is in use now is left for the next time.
fn remove(db: &mut Connection, mut hits: Vec<Hit>) -> Vec<Hit> {
    hits.retain(|h| cycle::discard(db, &h.run.id, true).is_ok());
    if !hits.is_empty() {
        let _ = db.execute(
            "DELETE FROM queue WHERE state='done' AND run IS NULL AND repeat IS NOT NULL",
            [],
        );
        remote::sweep(db);
    }
    hits
}

pub(super) fn set(db: &mut Connection, days: u32, confirmed: bool) -> Result<View> {
    if days > 0 {
        fits(days)?;
        if !confirmed {
            return Err(
                "Confirm that finished runs older than this are removed every day, with their private copies and results."
                    .into(),
            );
        }
    }
    db.execute(
        "UPDATE queue_policy SET revision=revision+1,clean=?1,cleaned=0 WHERE clean<>?1",
        [days],
    )?;
    queue::list(db)
}

/// Follow the rule once a day.
pub(super) fn daily(db: &mut Connection) -> Result<()> {
    let (days, at): (u32, i64) =
        db.query_row("SELECT clean,cleaned FROM queue_policy", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    if days == 0 || (0..DAY - 3600).contains(&(now() - at)) {
        return Ok(());
    }
    let mut hits = old(db, days)?;
    hits.truncate(AT_ONCE);
    let gone = remove(db, hits).len();
    db.execute(
        "UPDATE queue_policy SET cleaned=?1,gone=?2",
        params![now(), gone as i64],
    )?;
    Ok(())
}

/// The rule in one sentence, for the health report.
pub(super) fn say(db: &Connection) -> Result<Option<String>> {
    let (days, at, gone): (u32, i64, usize) =
        db.query_row("SELECT clean,cleaned,gone FROM queue_policy", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? as usize))
        })?;
    if days == 0 {
        return Ok(None);
    }
    let last = if at == 0 {
        "It has not looked yet.".into()
    } else {
        format!(
            "The last look removed {}.",
            cycle::count(gone, "run", "runs")
        )
    };
    Ok(Some(format!(
        "Finished runs older than {} go by themselves. {last}",
        cycle::count(days as usize, "day", "days")
    )))
}
