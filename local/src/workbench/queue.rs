//! Development runs waiting their turn, across projects.
//!
//! The owner queues each goal with the exact advisor and reviewer it may ask.
//! One worker takes them in order, one run for each project at a time, and
//! starts another only while the computer has room for its checks. Every run
//! keeps its own limits, so nothing here widens what a run may do. A lost
//! worker is recovered on the next start, and a request whose outcome is not
//! known is left for the owner instead of being sent again.
use super::{consult, cycle, notice, now, project_name, remote, runner};
use crate::{Result, Store, bench::*};
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

const MAX_QUEUED: i64 = 64;
const MAX_SLOTS: u32 = 4;
/// Memory left for everything else on the computer.
const SPARE_MIB: u64 = 2048;
/// A laptop below this and not charging starts nothing new.
const LOW_BATTERY: u8 = 30;
const LOOK: Duration = Duration::from_secs(2);

/// What the computer has to give now. Unknown values stop nothing.
#[derive(Clone, Debug, Default)]
struct Room {
    free_mib: Option<u64>,
    /// Runnable work in the last minute.
    load: Option<f64>,
    cpus: u32,
    /// Share of recent time that some work waited for memory.
    pressure: Option<f64>,
    battery: Option<u8>,
    charging: bool,
}

fn number(text: &str) -> Option<f64> {
    text.parse().ok().filter(|n: &f64| n.is_finite())
}

impl Room {
    /// A check may name a folder that stands in for this computer's own
    /// reports. That can only change when a queued run starts.
    fn read() -> Self {
        let root = std::env::var_os("FORMATION_SYNTHETIC_ROOM")
            .map_or_else(|| PathBuf::from("/"), PathBuf::from);
        let text = |path: &str| fs::read_to_string(root.join(path)).unwrap_or_default();
        let mut room = Self {
            free_mib: text("proc/meminfo")
                .lines()
                .find_map(|l| l.strip_prefix("MemAvailable:"))
                .and_then(|l| l.split_whitespace().next()?.parse::<u64>().ok())
                .map(|kib| kib / 1024),
            load: text("proc/loadavg")
                .split_whitespace()
                .next()
                .and_then(number),
            cpus: std::thread::available_parallelism().map_or(1, |n| n.get() as u32),
            pressure: text("proc/pressure/memory")
                .lines()
                .find_map(|l| l.strip_prefix("some avg10="))
                .and_then(|l| number(l.split_whitespace().next()?)),
            battery: None,
            charging: true,
        };
        for supply in fs::read_dir(root.join("sys/class/power_supply"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let get = |name: &str| {
                fs::read_to_string(supply.path().join(name))
                    .unwrap_or_default()
                    .trim()
                    .to_owned()
            };
            // A mouse or a headset has a battery too. Only the computer's counts.
            if get("type") == "Battery" && get("scope") != "Device" {
                room.charging &= get("status") != "Discharging";
                if let Ok(percent) = get("capacity").parse::<u8>() {
                    room.battery = Some(room.battery.unwrap_or(0).max(percent));
                }
            }
        }
        room
    }

    /// Why a run whose checks may need this much cannot start now.
    fn refuses(&self, need: Need, running: &[Need]) -> Option<String> {
        if let Some(battery) = self.battery
            && !self.charging
            && battery < LOW_BATTERY
        {
            return Some(format!(
                "Waiting for power. The battery is at {battery} percent."
            ));
        }
        if self.pressure.is_some_and(|p| p > 10.) {
            return Some("Waiting for memory. Other work is short of it now.".into());
        }
        // A run may not have reached its checks yet, so its ceiling is kept.
        let promised: u64 = running.iter().map(|n| n.mib).sum();
        if let Some(free) = self.free_mib
            && free < need.mib + promised + SPARE_MIB
        {
            return Some(format!(
                "Waiting for memory. Its checks may use {} MiB and {free} MiB is free.",
                need.mib
            ));
        }
        let busy = self.load.unwrap_or(0.);
        // With nothing running here, one run may always share a busy computer
        // up to twice its processors.
        let limit = f64::from(self.cpus) * if running.is_empty() { 2. } else { 1. };
        if busy + f64::from(need.cpus.min(self.cpus)) > limit {
            return Some("Waiting for the processor. Other work is using it now.".into());
        }
        None
    }
}

/// The most one of a project's granted checks may use.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Need {
    mib: u64,
    cpus: u32,
}

fn need(db: &Connection, project: i64) -> Result<Need> {
    let limits = runner::limits(db, project)?;
    if limits.is_empty() {
        return Err("Save a runner for this project before queueing a run.".into());
    }
    Ok(limits.iter().fold(Need::default(), |n, c| Need {
        mib: n.mib.max(c.memory_mib.into()),
        cpus: n.cpus.max(c.cpus),
    }))
}

struct Job {
    id: i64,
    project: i64,
    goal: String,
    policy: Policy,
    advisor: Advisor,
    reviewer: Option<Advisor>,
    run: Option<String>,
    /// The other computer that does it.
    machine: Option<i64>,
}

fn job(db: &Connection, id: i64) -> Result<Job> {
    let (project, goal, policy, advisor, reviewer, run, machine) = db.query_row(
        "SELECT project,goal,policy,advisor,reviewer,run,machine FROM queue WHERE id=?",
        [id],
        |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        },
    )?;
    Ok(Job {
        machine,
        id,
        project,
        goal,
        policy: serde_json::from_str(&policy)?,
        advisor: serde_json::from_str(&advisor)?,
        reviewer: reviewer.map(|r| serde_json::from_str(&r)).transpose()?,
        run,
    })
}

fn mark(db: &Connection, id: i64, state: QueueState, note: &str) -> Result<()> {
    db.execute(
        "UPDATE queue SET state=?1,note=?2,changed=?3
         WHERE id=?4 AND (state<>?1 OR note<>?2)",
        params![state.code(), note, now(), id],
    )?;
    Ok(())
}

fn settings(db: &Connection) -> Result<(QueuePolicy, bool)> {
    Ok(db.query_row(
        "SELECT revision,paused,slots,stopping,tell FROM queue_policy",
        [],
        |r| {
            Ok((
                QueuePolicy {
                    revision: r.get(0)?,
                    paused: r.get(1)?,
                    slots: r.get(2)?,
                    tell: r.get(4)?,
                },
                r.get(3)?,
            ))
        },
    )?)
}

/// One worker at a time. The lock ends with its process.
fn lock() -> Result<Option<File>> {
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(Store::private_root()?.join("workbench-queue.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(e.into()),
    }
}

pub(super) fn list(db: &Connection) -> Result<View> {
    let (policy, _) = settings(db)?;
    let rows = db
        .prepare(
            "SELECT q.id,q.state,q.note,r.state FROM queue q
             LEFT JOIN runs r ON r.id=q.run
             ORDER BY q.state IN ('done','failed'),
                CASE WHEN q.state IN ('done','failed') THEN -q.changed ELSE q.id END,q.id
             LIMIT 200",
        )?
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let items = rows
        .into_iter()
        .map(|(id, state, note, run_state)| {
            let job = job(db, id)?;
            Ok(QueueItem {
                id,
                project: job.project,
                name: project_name(job.project)?,
                place: match job.machine {
                    Some(machine) => remote::called(db, machine)?,
                    None => String::new(),
                },
                goal: job.goal,
                policy: job.policy,
                advisor: job.advisor,
                reviewer: job.reviewer,
                state: QueueState::parse(&state).ok_or("Unknown queue state.")?,
                run: job.run,
                outcome: run_state.as_deref().and_then(RunState::parse),
                note,
            })
        })
        .collect::<Result<_>>()?;
    Ok(View::Queue {
        items,
        policy,
        working: lock()?.is_none(),
        repeats: super::repeat::list(db)?,
        allowed: super::spoken::list(db)?,
        background: super::background::state(),
    })
}

pub(super) fn glance(db: &Connection, project: i64) -> Result<super::QueueGlance> {
    let count = |state: &str, own: bool| -> Result<usize> {
        Ok(db.query_row(
            "SELECT count(*) FROM queue WHERE state=?1 AND (NOT ?2 OR project=?3)",
            params![state, own, project],
            |r| r.get::<_, i64>(0),
        )? as usize)
    };
    let working = lock()?.is_none();
    Ok(super::QueueGlance {
        queued: count("queued", false)?,
        running: count("running", false)?,
        own_queued: count("queued", true)?,
        own_running: count("running", true)?,
        working,
        stopping: working && settings(db)?.1,
        own_repeats: if super::background::state().on {
            db.query_row(
                "SELECT count(*) FROM repeats WHERE project=?",
                [project],
                |r| r.get::<_, i64>(0),
            )? as usize
        } else {
            0
        },
        own_finished: super::cycle::finished(db, project)?.len(),
    })
}

/// Whether this work could be queued at all.
pub(super) fn fit(
    db: &Connection,
    project: i64,
    goal: &str,
    policy: &Policy,
    advisor: &Advisor,
    reviewer: Option<&Advisor>,
) -> Result<()> {
    if !valid_goal(goal) {
        return Err("Describe the goal in up to 4000 plain characters.".into());
    }
    validate_policy(policy)?;
    if policy.consults == 0 {
        return Err("A queued run asks a model, so it must allow at least one request.".into());
    }
    consult::check(advisor)?;
    if let Some(reviewer) = reviewer {
        consult::check(reviewer)?;
        if !reviewer.independent(&advisor.label()) {
            return Err(
                "The proposer cannot review its own change. Choose another client or model.".into(),
            );
        }
    }
    for fixed in &policy.choosing.fixed {
        consult::check(&fixed.advisor)?;
    }
    need(db, project)?;
    let (_, checks) = runner::grant(db, project)?.ok_or(cycle::NO_GRANT)?;
    cycle::granting(policy, &checks)
}

pub(super) fn full(db: &Connection) -> Result<bool> {
    let queued: i64 = db.query_row(
        "SELECT count(*) FROM queue WHERE state IN ('queued','running')",
        [],
        |r| r.get(0),
    )?;
    Ok(queued >= MAX_QUEUED)
}

pub(super) fn add(
    db: &mut Connection,
    project: i64,
    goal: &str,
    policy: &Policy,
    advisor: &Advisor,
    reviewer: Option<&Advisor>,
) -> Result<View> {
    fit(db, project, goal, policy, advisor, reviewer)?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if full(&tx)? {
        return Err(format!("The queue holds {MAX_QUEUED} runs. Remove one first.").into());
    }
    tx.execute(
        "INSERT INTO queue(project,goal,policy,advisor,reviewer,created,changed)
         VALUES(?1,?2,?3,?4,?5,?6,?6)",
        params![
            project,
            goal,
            serde_json::to_string(policy)?,
            serde_json::to_string(advisor)?,
            reviewer.map(serde_json::to_string).transpose()?,
            now()
        ],
    )?;
    tx.commit()?;
    list(db)
}

/// Who answers for a queued entry.
pub(super) fn advisors(
    db: &Connection,
    item: i64,
) -> Result<(i64, Policy, Advisor, Option<Advisor>)> {
    let job = job(db, item).map_err(|_| "That entry is no longer in the queue.")?;
    Ok((job.project, job.policy, job.advisor, job.reviewer))
}

/// Choose which computer does a queued entry.
pub(super) fn place(
    db: &Connection,
    item: i64,
    machine: Option<i64>,
    confirmed: bool,
) -> Result<View> {
    if let Some(machine) = machine {
        if !confirmed {
            return Err("Confirm sending this work and its project files to that computer.".into());
        }
        remote::known(db, machine)?;
        remote::queueable(db, item)?;
    }
    if db.execute(
        "UPDATE queue SET machine=?1,changed=?2 WHERE id=?3 AND state='queued'",
        params![machine, now(), item],
    )? != 1
    {
        return Err("Only an entry that is still queued can be moved.".into());
    }
    list(db)
}

/// Take an entry off the list. Its run, if it has one, stays.
pub(super) fn remove(db: &Connection, item: i64) -> Result<View> {
    if db.execute("DELETE FROM queue WHERE id=? AND state<>'running'", [item])? != 1 {
        return Err("That entry is running or is no longer listed. Stop it first.".into());
    }
    list(db)
}

pub(super) fn set(db: &Connection, previous: i64, paused: bool, slots: u32) -> Result<View> {
    if !(1..=MAX_SLOTS).contains(&slots) {
        return Err(format!("Allow 1 to {MAX_SLOTS} runs at a time.").into());
    }
    if db.execute(
        "UPDATE queue_policy SET revision=revision+1,paused=?1,slots=?2,
            stopping=CASE WHEN ?1 THEN stopping ELSE 0 END WHERE revision=?3",
        params![paused, slots, previous],
    )? != 1
    {
        return Err("The queue settings changed since they were read. Read them again.".into());
    }
    list(db)
}

pub(super) fn tell(db: &Connection, on: bool) -> Result<View> {
    if on {
        notice::sample()?;
    }
    db.execute(
        "UPDATE queue_policy SET revision=revision+1,tell=?1 WHERE tell<>?1",
        [on],
    )?;
    list(db)
}

pub(super) fn paused(db: &Connection) -> Result<bool> {
    Ok(settings(db)?.0.paused)
}

/// Its owner started one piece of work, which ends a pause. What a stop left
/// in the queue still waits for them.
pub(super) fn lift(db: &Connection) -> Result<()> {
    db.execute(
        "UPDATE queue_policy SET revision=revision+1,paused=0,stopping=0 WHERE paused",
        [],
    )?;
    Ok(())
}

/// Start nothing more and ask every run the queue started to stop. A stop
/// that was asked for is not yet a stop, so the entries say when it is.
pub(super) fn stop(db: &mut Connection, emit: &mut cycle::Emit) -> Result<View> {
    db.execute(
        "UPDATE queue_policy SET revision=revision+1,paused=1,stopping=1,open=0",
        [],
    )?;
    // Nothing approved ahead of time starts after this on its own.
    db.execute("UPDATE queue SET cleared=0 WHERE state='queued'", [])?;
    let runs = db
        .prepare("SELECT run FROM queue WHERE state='running' AND run IS NOT NULL")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for run in runs {
        cycle::halt(db, &run, emit)?;
    }
    list(db)
}

/// What a finished job left, in one sentence.
fn ended(view: &RunView) -> String {
    if let Some(away) = &view.away {
        return format!(
            "It is still on {}, which does not answer now. Follow the run to bring it back.",
            away.name
        );
    }
    match view.state {
        RunState::Verified => "Verified. The patch is preserved for you to review.".into(),
        RunState::Unverified => "Ended without a verified change.".into(),
        RunState::Stopped => "Stopped. Resume the run to continue it.".into(),
        RunState::Waiting | RunState::Working => view
            .journal
            .last()
            .map(|l| l.summary.clone())
            .filter(|s| cycle::plain(s, 300))
            .map_or_else(
                || "It needs you before it can continue.".into(),
                |s| format!("It needs you before it can continue. {s}"),
            ),
    }
}

/// Take one job from where it is to where it cannot go on alone.
fn advance(job: &Job, emit: &mut cycle::Emit) -> Result<RunView> {
    let mut db = super::ledger()?;
    if let Some(machine) = job.machine {
        let run = match &job.run {
            Some(run) => run.clone(),
            None => {
                remote::known(&db, machine)?;
                let run = cycle::open(&mut db, job.project, &job.goal, job.policy.clone(), None)?;
                // Written down at once, so a lost worker cannot open another.
                db.execute("UPDATE queue SET run=? WHERE id=?", params![run, job.id])?;
                run
            }
        };
        if remote::is_away(&db, &run)? {
            return remote::follow(&mut db, &run, emit);
        }
        return remote::send(
            &mut db,
            &run,
            machine,
            Some(&job.advisor),
            job.reviewer.as_ref(),
            true,
            emit,
        );
    }
    let view = match &job.run {
        None => cycle::begin(
            &mut db,
            job.project,
            &job.goal,
            job.policy.clone(),
            None,
            emit,
        )?,
        Some(run) => {
            let view = cycle::view(&db, run)?;
            // A split run waits on its part, which may have lost its worker.
            let on_part = matches!(view.ask.as_deref(), Some(Ask::Part { .. }));
            if view.state == RunState::Working || on_part {
                cycle::resume(&mut db, run, emit)?
            } else {
                view
            }
        }
    };
    if view.state != RunState::Waiting {
        return Ok(view);
    }
    // A stop that came while the run was opening had no run to name yet.
    if settings(&db)?.1 {
        return cycle::halt(&mut db, &view.id, emit);
    }
    let left = view.policy.consults.saturating_sub(view.consults);
    if left == 0 {
        return Ok(view);
    }
    consult::run(
        &mut db,
        &view.id,
        view.step,
        &job.advisor,
        job.reviewer.as_ref(),
        left.min(MAX_SHIFT_CONSULTS),
        emit,
    )
}

/// Put a run back in the queue it came through, once its owner approved the
/// parts it waited for.
pub(super) fn carry_on(db: &Connection, run: &str) -> Result<()> {
    db.execute(
        "UPDATE queue SET state='queued',note='Continues with the approved parts.',changed=?1
         WHERE run=?2 AND state='done'
            AND (SELECT state FROM runs WHERE id=?2) IN ('working','waiting')",
        params![now(), run],
    )?;
    Ok(())
}

/// Sort out entries a lost worker left as running. Returns nothing it sent.
fn recover(db: &Connection) -> Result<()> {
    let left = db
        .prepare("SELECT id FROM queue WHERE state='running'")?
        .query_map([], |r| r.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in left {
        let Some(run) = job(db, id)?.run else {
            mark(
                db,
                id,
                QueueState::Failed,
                "Its worker was lost while the run was opening. Queue it again.",
            )?;
            continue;
        };
        let view = cycle::view(db, &run)?;
        if view.away.is_some() {
            mark(
                db,
                id,
                QueueState::Queued,
                "Looks after its run on the other computer again.",
            )?;
        } else if view.active {
            // Someone else is advancing it by hand.
            mark(db, id, QueueState::Done, "You continued this run yourself.")?;
        } else if !view.unconfirmed.is_empty() {
            let note = format!(
                "Its worker was lost with a request to {} in flight. Whether that was counted is not known. Continue the run yourself.",
                view.unconfirmed
            );
            mark(db, id, QueueState::Done, &note)?;
        } else if matches!(view.state, RunState::Working | RunState::Waiting) {
            mark(
                db,
                id,
                QueueState::Queued,
                "Continues after its worker was lost.",
            )?;
        } else {
            mark(db, id, QueueState::Done, &ended(&view))?;
        }
    }
    Ok(())
}

enum Heard {
    Event(i64, Event),
    Ended(i64, std::result::Result<Box<RunView>, String>),
}

/// The next entry whose project is idle. Projects take turns: the one whose
/// last start is oldest goes first, and entries keep their order within it.
fn next(db: &Connection, busy: &BTreeSet<i64>) -> Result<Option<Job>> {
    let ids = db
        .prepare(
            "SELECT q.id,q.project FROM queue q WHERE q.state='queued'
                AND (q.cleared OR (SELECT open FROM queue_policy))
             ORDER BY coalesce((SELECT max(p.started) FROM queue p
                WHERE p.project=q.project),0),q.id",
        )?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    ids.into_iter()
        .find(|(_, project)| !busy.contains(project))
        .map(|(id, _)| job(db, id))
        .transpose()
}

/// Work through the queue until it is empty or paused and nothing is left
/// running. This is the only thing that starts a queued run.
pub(super) fn work(db: &mut Connection, emit: &mut cycle::Emit) -> Result<View> {
    // The start is written down first, so a worker lost later is replaced.
    let fresh = db.execute("UPDATE queue_policy SET open=1 WHERE NOT open", [])? == 1;
    match lock()? {
        Some(worker) => drive(db, &worker, emit),
        // Whoever is working takes the rest as well.
        None if fresh => list(db),
        None => Err("The queue is already being worked through.".into()),
    }
}

/// Woken by the service manager. Queue what repeats and is due, then go on
/// with what its owner started or approved ahead of time. Anything merely
/// waiting in the queue still waits for its owner.
pub(super) fn attend(db: &mut Connection, emit: &mut cycle::Emit) -> Result<View> {
    if settings(db)?.0.paused {
        return list(db);
    }
    super::repeat::due(db)?;
    let some: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM queue WHERE state IN ('queued','running')
            AND (cleared OR (SELECT open FROM queue_policy)))",
        [],
        |r| r.get(0),
    )?;
    match lock()? {
        Some(worker) if some => drive(db, &worker, emit),
        _ => list(db),
    }
}

fn drive(db: &mut Connection, _worker: &File, emit: &mut cycle::Emit) -> Result<View> {
    recover(db)?;
    let (tx, rx) = mpsc::channel::<Heard>();
    let mut running = Vec::<(i64, i64, Need)>::new();
    let mut looked = None::<Instant>;
    let mut tally = notice::Tally::default();
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Heard::Event(id, event)) => {
                if let Event::Stage { run, .. } = &event {
                    db.execute(
                        "UPDATE queue SET run=? WHERE id=? AND run IS NULL",
                        params![run, id],
                    )?;
                }
                emit(event);
                continue;
            }
            Ok(Heard::Ended(id, result)) => {
                running.retain(|(job, ..)| *job != id);
                tally.add(result.as_ref().ok().map(|view| view.state));
                match result {
                    Ok(view) => {
                        db.execute(
                            "UPDATE queue SET run=? WHERE id=? AND run IS NULL",
                            params![view.id, id],
                        )?;
                        mark(db, id, QueueState::Done, &ended(&view))?;
                    }
                    Err(why) => mark(db, id, QueueState::Failed, &why)?,
                }
                looked = None;
            }
            Err(_) => {}
        }
        if looked.is_some_and(|at| at.elapsed() < LOOK) {
            continue;
        }
        looked = Some(Instant::now());
        let (policy, _) = settings(db)?;
        let busy: BTreeSet<i64> = running.iter().map(|(_, project, _)| *project).collect();
        let job = if policy.paused {
            None
        } else {
            next(db, &busy)?
        };
        let Some(job) = job else {
            if running.is_empty() {
                // Nothing is left of the owner's start, unless more came now.
                db.execute(
                    "UPDATE queue_policy SET open=0 WHERE paused
                        OR NOT EXISTS(SELECT 1 FROM queue WHERE state='queued')",
                    [],
                )?;
                if policy.paused || next(db, &busy)?.is_none() {
                    // Whoever stopped it knows.
                    if policy.tell && !policy.paused {
                        tally.tell();
                    }
                    return list(db);
                }
            }
            continue;
        };
        if running.len() >= policy.slots as usize {
            continue;
        }
        let far = job.machine.is_some() || matches!(remote::place(db, job.project), Ok(Some(_)));
        let wants = match need(db, job.project) {
            // Its checks take nothing from this computer.
            Ok(_) if far => Need::default(),
            Ok(wants) => wants,
            Err(e) => {
                mark(db, job.id, QueueState::Failed, &e.to_string())?;
                looked = None;
                continue;
            }
        };
        let held: Vec<Need> = running.iter().map(|(.., n)| *n).collect();
        if let Some(why) = Room::read().refuses(wants, &held) {
            mark(db, job.id, QueueState::Queued, &why)?;
            continue;
        }
        db.execute(
            "UPDATE queue SET state='running',note='',started=?1,changed=?1 WHERE id=?2",
            params![now(), job.id],
        )?;
        running.push((job.id, job.project, wants));
        looked = None;
        let tx = tx.clone();
        std::thread::spawn(move || {
            let events = tx.clone();
            let id = job.id;
            let done = advance(&job, &mut |event| {
                let _ = events.send(Heard::Event(id, event));
            });
            let done = done.map(Box::new).map_err(|e| {
                let e = e.to_string();
                if cycle::plain(&e, 300) {
                    e
                } else {
                    "The run could not be started.".into()
                }
            });
            let _ = tx.send(Heard::Ended(id, done));
        });
    }
}

/// Whether anything is queued or running for a project, before unlinking it.
pub(super) fn holds(db: &Connection, project: i64) -> Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM queue WHERE project=? AND state IN ('queued','running')",
            [project],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_starts_only_while_the_computer_has_room() {
        let need = Need { mib: 4096, cpus: 4 };
        let calm = Room {
            free_mib: Some(16_000),
            load: Some(1.),
            cpus: 8,
            pressure: Some(0.),
            battery: None,
            charging: false,
        };
        assert_eq!(calm.refuses(need, &[]), None);
        assert_eq!(calm.refuses(need, &[need]), None);
        let says = |room: &Room, running: &[Need], needle: &str| {
            let why = room.refuses(need, running).unwrap();
            assert!(why.contains(needle) && cycle::plain(&why, 200), "{why}");
        };
        // Checks that have not started yet still count.
        says(&calm, &[need, need, need], "memory");
        let room = |change: fn(&mut Room)| {
            let mut room = calm.clone();
            change(&mut room);
            room
        };
        says(&room(|r| r.pressure = Some(40.)), &[], "short of it");
        says(&room(|r| r.load = Some(6.)), &[need], "processor");
        assert_eq!(room(|r| r.load = Some(6.)).refuses(need, &[]), None);
        says(&room(|r| r.load = Some(20.)), &[], "processor");
        says(&room(|r| r.battery = Some(12)), &[], "12 percent");
        let charging = room(|r| {
            r.battery = Some(12);
            r.charging = true;
        });
        assert_eq!(charging.refuses(need, &[]), None);
        // A computer that reports nothing is not held up.
        assert_eq!(
            Room {
                cpus: 8,
                ..Room::default()
            }
            .refuses(need, &[]),
            None
        );
    }
}
