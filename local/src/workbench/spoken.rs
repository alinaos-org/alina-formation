//! New goals from a private voice or glasses session. The owner decides ahead
//! of time, on a trusted screen, who answers, who reviews, how much one goal
//! may use and how many a day. A session adds only the goal, and starts it
//! only after its owner heard all of that and confirmed.
use super::{now, project_name, queue};
use crate::{Result, bench::*};
use rusqlite::{Connection, OptionalExtension, params};

const DAY: i64 = 86_400;

pub(super) fn of(db: &Connection, project: i64) -> Result<Option<Allowed>> {
    let row = db
        .query_row(
            "SELECT policy,advisor,reviewer,daily,
                (SELECT count(*) FROM spoken s WHERE s.project=a.project AND s.at>?2 AND s.at<=?3),
                questions,
                (SELECT count(*) FROM asked q WHERE q.project=a.project AND q.at>?2 AND q.at<=?3)
             FROM allowed a WHERE a.project=?1",
            // One from later than now was counted while the clock was wrong.
            params![project, now() - DAY, now()],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    (r.get(5)?, r.get(6)?),
                ))
            },
        )
        .optional()?;
    row.map(
        |(policy, advisor, reviewer, daily, used, (questions, asked))| {
            let mut allowed = Allowed {
                project,
                name: project_name(project)?,
                policy: serde_json::from_str(&policy)?,
                advisor: serde_json::from_str(&advisor)?,
                reviewer: serde_json::from_str(&reviewer)?,
                daily,
                used,
                questions,
                asked,
                seen: String::new(),
            };
            allowed.seen = name(&allowed)?;
            Ok(allowed)
        },
    )
    .transpose()
}

pub(super) fn list(db: &Connection) -> Result<Vec<Allowed>> {
    let projects = db
        .prepare("SELECT project FROM allowed ORDER BY project")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<i64>>>()?;
    Ok(projects
        .into_iter()
        .map(|p| of(db, p))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect())
}

/// What the owner heard. How much of it was used today is not part of it.
fn name(allowed: &Allowed) -> Result<String> {
    Ok(crate::snapshot::hash(&serde_json::to_vec(&(
        allowed.project,
        &allowed.policy,
        &allowed.advisor,
        &allowed.reviewer,
        allowed.daily,
        allowed.questions,
    ))?))
}

pub(super) fn allow(
    db: &mut Connection,
    project: i64,
    policy: &Policy,
    advisor: &Advisor,
    reviewer: &Advisor,
    daily: u32,
) -> Result<View> {
    if !(1..=MAX_DAILY).contains(&daily) {
        return Err(format!("Allow 1 to {MAX_DAILY} goals a day.").into());
    }
    if policy.shift.is_some() {
        return Err("A spoken goal says what to do, so it cannot look for work itself.".into());
    }
    queue::fit(db, project, "A goal.", policy, advisor, Some(reviewer))?;
    db.execute(
        "INSERT INTO allowed(project,policy,advisor,reviewer,daily,created)
         VALUES(?1,?2,?3,?4,?5,?6)
         ON CONFLICT(project) DO UPDATE SET policy=excluded.policy,
            advisor=excluded.advisor,reviewer=excluded.reviewer,daily=excluded.daily",
        params![
            project,
            serde_json::to_string(policy)?,
            serde_json::to_string(advisor)?,
            serde_json::to_string(reviewer)?,
            daily,
            now(),
        ],
    )?;
    queue::list(db)
}

/// Goals already started stay counted, so turning this off and on again does
/// not give the day a new start.
pub(super) fn end(db: &Connection, project: i64) -> Result<View> {
    if db.execute("DELETE FROM allowed WHERE project=?", [project])? != 1 {
        return Err("Sessions cannot start new goals in this project.".into());
    }
    queue::list(db)
}

/// What the owner asked for, and when it starts if not now.
pub(super) struct Goal<'a> {
    pub text: &'a str,
    pub revises: Option<&'a str>,
    pub start: Option<Start>,
}

/// Queue one goal, already started by its owner.
pub(super) fn start(
    db: &mut Connection,
    project: i64,
    goal: Goal,
    attached: Vec<Attached>,
    seen: &str,
    confirmed: bool,
) -> Result<()> {
    if !confirmed {
        return Err("Confirm this goal, what it asks and what it may use first.".into());
    }
    let Goal {
        text: goal,
        revises,
        start,
    } = goal;
    let due = queue::due(start)?;
    let a = of(db, project)?.ok_or("Sessions cannot start new goals in this project.")?;
    if a.seen != seen {
        return Err(
            "What sessions may start here changed since it was read. Hear it again.".into(),
        );
    }
    let mut policy = match revises {
        Some(_) => a.policy.single(),
        None => a.policy,
    };
    if !attached.is_empty() {
        policy.attached = attached;
    }
    queue::fit(db, project, goal, &policy, &a.advisor, Some(&a.reviewer))?;
    queue::changes(db, project, revises, &policy)?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let now = now();
    tx.execute("DELETE FROM spoken WHERE at<=? OR at>?", [now - DAY, now])?;
    let used: u32 = tx.query_row(
        "SELECT count(*) FROM spoken WHERE project=?",
        [project],
        |r| r.get(0),
    )?;
    if used >= a.daily {
        return Err("The goals allowed for one day are used.".into());
    }
    if queue::full(&tx)? {
        return Err("The queue is full.".into());
    }
    tx.execute("INSERT INTO spoken VALUES(?1,?2)", params![project, now])?;
    tx.execute(
        "INSERT INTO queue(project,goal,policy,advisor,reviewer,created,changed,cleared,revises,due)
         VALUES(?1,?2,?3,?4,?5,?6,?6,1,?7,?8)",
        params![
            project,
            goal,
            serde_json::to_string(&policy)?,
            serde_json::to_string(&a.advisor)?,
            serde_json::to_string(&a.reviewer)?,
            now,
            revises,
            due,
        ],
    )?;
    queue::lift(&tx)?;
    tx.commit()?;
    Ok(())
}
