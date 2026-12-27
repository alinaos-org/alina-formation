//! Work that repeats. The owner describes it once, with whom it asks and how
//! much it may use, and every so many days it joins the queue by itself. It
//! waits while the project is as it was the last time, so work nobody took up
//! yet is not done twice.
use super::{
    cycle,
    gitbox::{Call, SOURCE},
    now, project_name, queue,
};
use crate::{Result, bench::*};
use rusqlite::{Connection, params};

const MAX_REPEATS: i64 = 32;
/// A project's private copies above which its repeats clear old results.
const CROWDED: i64 = MAX_KEPT_SPACES as i64 / 2;
/// Results of each repeat that always stay.
const KEEP: usize = 3;

/// The next moment after `from` with this time of day, `days` later at least.
/// The clock may change in between. This follows the time the owner reads.
fn after(from: i64, days: u32, at: u32) -> i64 {
    // SAFETY: both calls only read and write the values they are given.
    unsafe {
        let mut day: libc::tm = std::mem::zeroed();
        let from_time: libc::time_t = from;
        if libc::localtime_r(&from_time, &mut day).is_null() {
            return from + i64::from(days.max(1)) * 86_400;
        }
        let start = day.tm_mday;
        for add in days as i32..=days as i32 + 2 {
            let mut then = day;
            then.tm_mday = start + add;
            then.tm_hour = (at / 60) as i32;
            then.tm_min = (at % 60) as i32;
            then.tm_sec = 0;
            then.tm_isdst = -1;
            let time = libc::mktime(&mut then);
            if time > from {
                return time;
            }
        }
        from + i64::from(days.max(1)) * 86_400
    }
}

/// The first time after now that keeps the rhythm of the last one, so a
/// computer that was off does not move a weekly time to another day.
fn next(due: i64, now: i64, every: Every) -> i64 {
    let mut time = after(due, every.days, every.at);
    while time <= now {
        time = after(time, every.days, every.at);
    }
    time
}

pub(super) fn list(db: &Connection) -> Result<Vec<Repeated>> {
    let ids = db
        .prepare("SELECT id FROM repeats ORDER BY id")?
        .query_map([], |r| r.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let text = |id: i64, column: &str| -> Result<Option<String>> {
        Ok(db.query_row(
            &format!("SELECT {column} FROM repeats WHERE id=?"),
            [id],
            |r| r.get(0),
        )?)
    };
    ids.into_iter()
        .map(|id| {
            let (project, days, at, due) = db.query_row(
                "SELECT project,days,at,due FROM repeats WHERE id=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?;
            let own = |column| Result::Ok(text(id, column)?.unwrap_or_default());
            Ok(Repeated {
                id,
                project,
                name: project_name(project)?,
                goal: own("goal")?,
                policy: serde_json::from_str(&own("policy")?)?,
                advisor: serde_json::from_str(&own("advisor")?)?,
                reviewer: text(id, "reviewer")?
                    .map(|r| serde_json::from_str(&r))
                    .transpose()?,
                every: Every { days, at },
                due,
                note: own("note")?,
            })
        })
        .collect()
}

pub(super) fn add(
    db: &mut Connection,
    project: i64,
    goal: &str,
    policy: &Policy,
    advisor: &Advisor,
    reviewer: Option<&Advisor>,
    every: Every,
) -> Result<View> {
    if !every.valid() {
        return Err(
            format!("Repeat it every 1 to {MAX_EVERY_DAYS} days, at a time of day.").into(),
        );
    }
    queue::fit(db, project, goal, policy, advisor, reviewer)?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let kept: i64 = tx.query_row("SELECT count(*) FROM repeats", [], |r| r.get(0))?;
    if kept >= MAX_REPEATS {
        return Err(format!("Formation keeps {MAX_REPEATS} repeats. End one first.").into());
    }
    let now = now();
    tx.execute(
        "INSERT INTO repeats(project,goal,policy,advisor,reviewer,days,at,due,created)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![
            project,
            goal,
            serde_json::to_string(policy)?,
            serde_json::to_string(advisor)?,
            reviewer.map(serde_json::to_string).transpose()?,
            every.days,
            every.at,
            // The first time is the next one the clock reaches.
            after(now, 0, every.at),
            now,
        ],
    )?;
    tx.commit()?;
    queue::list(db)
}

/// End it. An entry it already queued and has not started goes with it.
pub(super) fn end(db: &Connection, repeat: i64) -> Result<View> {
    db.execute(
        "DELETE FROM queue WHERE repeat=? AND state='queued' AND run IS NULL",
        [repeat],
    )?;
    if db.execute("DELETE FROM repeats WHERE id=?", [repeat])? != 1 {
        return Err("That repeat is no longer listed.".into());
    }
    queue::list(db)
}

fn head(db: &Connection, project: i64) -> Result<String> {
    let root: String = db.query_row("SELECT root FROM links WHERE project=?", [project], |r| {
        r.get(0)
    })?;
    Call::new(&["rev-parse", "--verify", "HEAD^{commit}"])
        .source(std::path::Path::new(&root))
        .env(SOURCE)
        .line()
        .map_err(|_| "Its repository could not be read.".into())
}

/// Whether its last entry is still waiting or running.
pub(super) fn open(db: &Connection, repeat: i64) -> Result<bool> {
    Ok(db
        .prepare("SELECT 1 FROM queue WHERE repeat=? AND state IN ('queued','running')")?
        .exists([repeat])?)
}

/// Put it in the queue, already started by its owner.
fn join(db: &Connection, repeat: i64) -> Result<()> {
    db.execute(
        "INSERT INTO queue(project,goal,policy,advisor,reviewer,created,changed,repeat,cleared)
         SELECT project,goal,policy,advisor,reviewer,?1,?1,id,1 FROM repeats WHERE id=?2",
        params![now(), repeat],
    )?;
    Ok(())
}

/// Queue it once now, because its owner asked. Its rhythm stays.
pub(super) fn once(db: &mut Connection, repeat: i64, confirmed: bool) -> Result<()> {
    if !confirmed {
        return Err("Confirm what this work asks and may use before it starts.".into());
    }
    let r = list(db)?
        .into_iter()
        .find(|r| r.id == repeat)
        .ok_or("That repeat is no longer listed.")?;
    queue::fit(
        db,
        r.project,
        &r.goal,
        &r.policy,
        &r.advisor,
        r.reviewer.as_ref(),
    )?;
    let at = head(db, r.project)?;
    tidy(db, r.id, r.project)?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if open(&tx, r.id)? {
        return Err("The last one is not finished yet.".into());
    }
    if tx.query_row("SELECT paused FROM queue_policy", [], |p| p.get(0))? {
        return Err("The queue is paused. Start it again first.".into());
    }
    if queue::full(&tx)? {
        return Err("The queue is full.".into());
    }
    tx.execute(
        "UPDATE repeats SET base=?1,note='' WHERE id=?2",
        params![at, r.id],
    )?;
    join(&tx, r.id)?;
    tx.commit()?;
    Ok(())
}

/// Make room by removing this repeat's oldest finished results. A verified
/// change that is on no branch yet always stays, and so do the last few.
fn tidy(db: &mut Connection, repeat: i64, project: i64) -> Result<()> {
    let runs = db
        .prepare(
            "SELECT r.id FROM queue q JOIN runs r ON r.id=q.run
             WHERE q.repeat=? AND q.state='done' ORDER BY q.id DESC",
        )?
        .query_map([repeat], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for run in runs.into_iter().skip(KEEP).rev() {
        let copies: i64 = db.query_row(
            "SELECT count(*) FROM spaces WHERE project=?",
            [project],
            |r| r.get(0),
        )?;
        if copies <= CROWDED {
            break;
        }
        let view = cycle::view(db, &run)?;
        let done = match view.state {
            RunState::Verified => view.delivered.is_some(),
            state => state == RunState::Unverified,
        };
        // One that cannot be removed now is tried again the next time.
        if done && cycle::discard(db, &run, true).is_ok() {
            db.execute(
                "DELETE FROM queue WHERE repeat=? AND run IS NULL AND state='done'",
                [repeat],
            )?;
        }
    }
    Ok(())
}

/// Queue what is due. Something that cannot start says why and stays due, so
/// it starts soon after its owner has dealt with it.
pub(super) fn due(db: &mut Connection) -> Result<()> {
    let now = now();
    for r in list(db)?.into_iter().filter(|r| r.due <= now) {
        let ready = || -> Result<std::result::Result<String, String>> {
            if open(db, r.id)? {
                return Ok(Err("The last one is not finished yet.".into()));
            }
            queue::fit(
                db,
                r.project,
                &r.goal,
                &r.policy,
                &r.advisor,
                r.reviewer.as_ref(),
            )?;
            let at = head(db, r.project)?;
            let base: Option<String> =
                db.query_row("SELECT base FROM repeats WHERE id=?", [r.id], |b| b.get(0))?;
            if base.as_deref() == Some(&at) {
                return Ok(Err(
                    "It waits for a new commit. The project is as it was the last time.".into(),
                ));
            }
            if queue::full(db)? {
                return Ok(Err("The queue is full.".into()));
            }
            Ok(Ok(at))
        };
        match ready().unwrap_or_else(|e| Err(e.to_string())) {
            Err(why) => {
                db.execute(
                    "UPDATE repeats SET note=?1 WHERE id=?2 AND note<>?1",
                    params![why, r.id],
                )?;
            }
            Ok(at) => {
                tidy(db, r.id, r.project)?;
                let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                // Another worker may have taken it since it was read.
                if tx.execute(
                    "UPDATE repeats SET due=?1,base=?2,note='' WHERE id=?3 AND due=?4",
                    params![next(r.due, now, r.every), at, r.id, r.due],
                )? == 1
                {
                    join(&tx, r.id)?;
                }
                tx.commit()?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeat_is_next_due_at_its_time_of_day() {
        let now = 1_780_000_000;
        for at in [0, 120, 1439] {
            let first = after(now, 0, at);
            assert!(first > now && first <= now + 25 * 3600, "{at}");
            let day = after(first, 1, at);
            assert!((23 * 3600..=25 * 3600).contains(&(day - first)), "{at}");
            // Taken late, and once after a month without power.
            let weekly = Every { days: 7, at };
            for (late, weeks) in [(600, 1), (30 * 86_400, 5)] {
                let week = next(first, first + late, weekly);
                assert!((week - first - weeks * 7 * 86_400).abs() <= 3600, "{at}");
            }
        }
        assert_eq!(Every { days: 1, at: 125 }.say(), "every day at 02:05");
        assert_eq!(Every { days: 7, at: 0 }.say(), "every week at 00:00");
        assert!(!Every { days: 0, at: 0 }.valid() && !Every { days: 1, at: 1440 }.valid());
    }
}
