//! Development runs waiting their turn, across projects.
//!
//! The owner queues each goal with the exact advisor and reviewer it may ask.
//! One worker takes them in order, one run for each project at a time, and
//! starts another only while the computer has room for its checks. Every run
//! keeps its own limits, so nothing here widens what a run may do. A lost
//! worker is recovered on the next start, and a request whose outcome is not
//! known is left for the owner instead of being sent again.
use super::{
    attach, awake, background, clean, consult, cycle, health, news, notice, now, parts,
    project_name, race, remote, repeat, runner, space, spoken, watch,
};
use crate::{Result, Store, bench::*, native};
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    os::unix::{ffi::OsStrExt, fs::OpenOptionsExt},
    path::{Path, PathBuf},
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
/// Disk space left for everything else on the computer.
const SPARE_DISK: u64 = 1024;
/// With less than this, not even a reply could be kept safely.
const LEAST_DISK: u64 = 256;
/// The timer comes this often, and a little late. An entry that is set for
/// sooner is waited for.
const SOON: i64 = 16 * 60;
/// How long after a request that could not leave it is tried again. Each time
/// in a row doubles it, up to the longest.
const AGAIN: i64 = 15 * 60;
const LONGEST: i64 = 6 * 3600;
/// A run that loses its worker this often in a row, at one step, is left.
const LOSSES: usize = 5;
pub(super) const UPGRADED: &str = "Formation was upgraded. The new version goes on with this.";
const YIELDED: &str = "You continued this run yourself.";
pub(super) const GONE: &str = "Its saved entry can no longer be read. Remove it and add it again.";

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
    /// Space left where Formation keeps its copies.
    disk_mib: Option<u64>,
    /// Whether this computer has a way to any other.
    online: Option<bool>,
}

/// Whether the kernel's own lists name a way out of this computer. This asks
/// nobody, so a connection that leads nowhere still counts as one.
fn online(old: Option<String>, new: Option<String>) -> Option<bool> {
    let hex = |text: &str| u32::from_str_radix(text, 16).unwrap_or(0);
    let known = old.is_some() || new.is_some();
    let four = old.unwrap_or_default().lines().skip(1).any(|line| {
        let f: Vec<_> = line.split_whitespace().collect();
        f.len() > 2 && f[0] != "lo" && f[1] == "00000000"
    });
    let six = new.unwrap_or_default().lines().any(|line| {
        let f: Vec<_> = line.split_whitespace().collect();
        // A route that only refuses is listed too.
        f.len() > 9 && f[9] != "lo" && f[1] == "00" && hex(f[8]) & 0x200 == 0
    });
    known.then_some(four || six)
}

fn free_disk(path: &Path) -> Option<u64> {
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: the call reads one path and fills one value it is given.
    unsafe {
        let mut found: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(path.as_ptr(), &mut found) == 0)
            .then(|| (found.f_bavail as u64).saturating_mul(found.f_frsize as u64) >> 20)
    }
}

fn number(text: &str) -> Option<f64> {
    text.parse().ok().filter(|n: &f64| n.is_finite())
}

impl Room {
    /// A check may name a folder that stands in for this computer's own
    /// reports. That can only change when a queued run starts.
    fn read() -> Self {
        let synthetic = std::env::var_os("FORMATION_SYNTHETIC_ROOM").map(PathBuf::from);
        let root = synthetic.clone().unwrap_or_else(|| PathBuf::from("/"));
        let text = |path: &str| fs::read_to_string(root.join(path)).unwrap_or_default();
        let routes = |path: &str| fs::read_to_string(root.join(path)).ok();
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
            disk_mib: match synthetic {
                Some(root) => fs::read_to_string(root.join("disk"))
                    .ok()
                    .and_then(|t| t.trim().parse().ok()),
                None => Store::private_root().ok().and_then(|p| free_disk(&p)),
            },
            online: online(routes("proc/net/route"), routes("proc/net/ipv6_route")),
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

    /// Why not even one more request can be made now.
    fn hinders(&self) -> Option<String> {
        if self.online == Some(false) {
            return Some("Waiting for a network. This computer has none now.".into());
        }
        let free = self.disk_mib.filter(|free| *free < LEAST_DISK)?;
        Some(format!("Waiting for disk space. Only {free} MiB is free."))
    }

    /// Why a run whose checks may need this much cannot start now.
    fn refuses(&self, need: Need, running: &[Need]) -> Option<String> {
        if let Some(why) = self.hinders() {
            return Some(why);
        }
        let written: u64 = running.iter().map(|n| n.disk).sum();
        if let Some(free) = self.disk_mib
            && free < need.disk + written + SPARE_DISK
        {
            return Some(format!(
                "Waiting for disk space. Its checks may use {} MiB and {free} MiB is free.",
                need.disk
            ));
        }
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
    disk: u64,
}

/// Why nothing can go on now for want of a network or disk space.
pub(super) fn hindered() -> Option<String> {
    Room::read().hinders()
}

/// Whether this computer runs on mains power, as far as it says.
pub(super) fn plugged() -> bool {
    Room::read().charging
}

/// How much disk space is left, in MiB, and whether that is too little.
pub(super) fn disk() -> (Option<u64>, bool) {
    let free = Room::read().disk_mib;
    (free, free.is_some_and(|f| f < 2 * SPARE_DISK))
}

fn need(db: &Connection, project: i64) -> Result<Need> {
    let limits = runner::limits(db, project)?;
    if limits.is_empty() {
        return Err("Save a runner for this project before queueing a run.".into());
    }
    Ok(limits.iter().fold(Need::default(), |n, c| Need {
        mib: n.mib.max(c.memory_mib.into()),
        cpus: n.cpus.max(c.cpus),
        disk: n.disk.max(c.disk_mib.into()),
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
    /// The finished run it changes.
    revises: Option<String>,
    /// What on GitHub it came from.
    origin: Option<Origin>,
}

fn job(db: &Connection, id: i64) -> Result<Job> {
    let (project, goal, policy, advisor, reviewer, run, machine, revises, origin) = db.query_row(
        "SELECT project,goal,policy,advisor,reviewer,run,machine,revises,origin
         FROM queue WHERE id=?",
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
                r.get(7)?,
                r.get::<_, Option<String>>(8)?,
            ))
        },
    )?;
    Ok(Job {
        origin: origin.map(|o| serde_json::from_str(&o)).transpose()?,
        machine,
        revises,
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
        "SELECT revision,paused,slots,stopping,tell,awake,news,clean FROM queue_policy",
        [],
        |r| {
            Ok((
                QueuePolicy {
                    revision: r.get(0)?,
                    paused: r.get(1)?,
                    slots: r.get(2)?,
                    tell: r.get(4)?,
                    awake: r.get(5)?,
                    news: r.get(6)?,
                    clean: r.get(7)?,
                },
                r.get(3)?,
            ))
        },
    )?)
}

/// One worker at a time. The lock ends with its process.
pub(super) fn lock() -> Result<Option<File>> {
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

/// The same lock for a worker. A reader holds it for an instant to see if
/// anyone works, so a short wait tells that apart from a real worker.
pub(super) fn worker_lock() -> Result<Option<File>> {
    let mut found = lock()?;
    for _ in 0..10 {
        if found.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
        found = lock()?;
    }
    Ok(found)
}

/// A project's name, or that it cannot be read. A list still shows the rest.
pub(super) fn named(project: i64) -> String {
    project_name(project).unwrap_or_else(|_| "A project that cannot be read".into())
}

/// An entry whose saved work cannot be read. It is listed so that its owner
/// can remove it.
fn faded(db: &Connection, id: i64) -> Result<QueueItem> {
    let project = db.query_row("SELECT project FROM queue WHERE id=?", [id], |r| r.get(0))?;
    Ok(QueueItem {
        id,
        project,
        name: named(project),
        place: String::new(),
        goal: "This entry cannot be read.".into(),
        policy: Policy::default(),
        advisor: Advisor {
            client: Client::Claude,
            model: String::new(),
        },
        reviewer: None,
        revises: None,
        origin: None,
        state: QueueState::Failed,
        run: None,
        outcome: None,
        note: GONE.into(),
        due: None,
    })
}

pub(super) fn list(db: &Connection) -> Result<View> {
    let (policy, _) = settings(db)?;
    let rows = db
        .prepare(
            "SELECT q.id,q.state,q.note,r.state,q.due FROM queue q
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
                r.get::<_, i64>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let items = rows
        .into_iter()
        .map(|(id, state, note, run_state, due)| {
            let Ok(job) = job(db, id) else {
                return faded(db, id);
            };
            Ok(QueueItem {
                id,
                project: job.project,
                name: named(job.project),
                place: match job.machine {
                    Some(machine) => remote::called(db, machine)?,
                    None => String::new(),
                },
                goal: job.goal,
                policy: job.policy,
                advisor: job.advisor,
                reviewer: job.reviewer,
                revises: job.revises,
                origin: job.origin,
                state: QueueState::parse(&state).ok_or("Unknown queue state.")?,
                run: job.run,
                outcome: run_state.as_deref().and_then(RunState::parse),
                due: (due > 0 && state == "queued").then(|| moment(due)),
                note,
            })
        })
        .collect::<Result<_>>()?;
    Ok(View::Queue {
        items,
        policy,
        working: lock()?.is_none(),
        repeats: repeat::list(db)?,
        allowed: spoken::list(db)?,
        watches: watch::list(db)?,
        background: background::state(),
    })
}

fn moment(at: i64) -> Due {
    Due {
        at,
        say: native::clock(at),
    }
}

/// The next entry that starts by itself.
pub(super) fn soonest(items: &[QueueItem]) -> Option<&Due> {
    let due = items.iter().filter_map(|i| i.due.as_ref());
    due.min_by_key(|d| d.at)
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
        own_repeats: if background::state().on {
            db.query_row(
                "SELECT count(*) FROM repeats WHERE project=?",
                [project],
                |r| r.get::<_, i64>(0),
            )? as usize
        } else {
            0
        },
        own_finished: super::cycle::finished(db, project)?.len(),
        wants: health::wants(db),
        own_next: db
            .query_row(
                "SELECT min(due) FROM queue WHERE project=? AND state='queued' AND due>0
                    AND NOT (SELECT paused FROM queue_policy)",
                [project],
                |r| r.get::<_, Option<i64>>(0),
            )?
            .map(native::clock),
        newer: news::newer(db)?,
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
    race::check(policy)?;
    policy.seen_by([advisor].into_iter().chain(reviewer))?;
    attach::check(policy)?;
    need(db, project)?;
    let (_, checks) = runner::grant(db, project)?.ok_or(cycle::NO_GRANT)?;
    cycle::granting(policy, &checks)
}

/// Whether the finished run this would change is there to be changed.
pub(super) fn changes(
    db: &Connection,
    project: i64,
    revises: Option<&str>,
    policy: &Policy,
) -> Result<()> {
    let Some(run) = revises else { return Ok(()) };
    if cycle::revisable(db, run, Some(policy))? != project {
        return Err("That finished result belongs to another project.".into());
    }
    Ok(())
}

/// Make the private run an entry stands for. Nobody is asked yet.
fn open(db: &mut Connection, job: &Job) -> Result<String> {
    let policy = job.policy.clone();
    match &job.revises {
        Some(earlier) => {
            let known: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM runs WHERE id=?)",
                [earlier],
                |r| r.get(0),
            )?;
            if !known {
                return Err("The finished result this changes was removed.".into());
            }
            cycle::reopen(db, earlier, &job.goal, Some(policy), None)
        }
        None => cycle::open(db, job.project, &job.goal, policy, None, job.origin.clone()),
    }
}

pub(super) fn full(db: &Connection) -> Result<bool> {
    let queued: i64 = db.query_row(
        "SELECT count(*) FROM queue WHERE state IN ('queued','running')",
        [],
        |r| r.get(0),
    )?;
    Ok(queued >= MAX_QUEUED)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn add(
    db: &mut Connection,
    project: i64,
    goal: spoken::Goal,
    policy: &Policy,
    advisor: &Advisor,
    reviewer: Option<&Advisor>,
    origin: Option<&Origin>,
) -> Result<View> {
    let spoken::Goal {
        text: goal,
        revises,
        start,
    } = goal;
    let due = due(start)?;
    if origin.is_some_and(|o| !o.valid()) {
        return Err("Formation cannot use what this goal says it came from.".into());
    }
    fit(db, project, goal, policy, advisor, reviewer)?;
    changes(db, project, revises, policy)?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if full(&tx)? {
        return Err(format!("The queue holds {MAX_QUEUED} runs. Remove one first.").into());
    }
    tx.execute(
        "INSERT INTO queue(project,goal,policy,advisor,reviewer,created,changed,revises,due,cleared,origin)
         VALUES(?1,?2,?3,?4,?5,?6,?6,?7,?8,?8>0,?9)",
        params![
            project,
            goal,
            serde_json::to_string(policy)?,
            serde_json::to_string(advisor)?,
            reviewer.map(serde_json::to_string).transpose()?,
            now(),
            revises,
            due,
            origin.map(serde_json::to_string).transpose()?,
        ],
    )?;
    tx.commit()?;
    list(db)
}

/// The moment a start stands for, or 0 without one.
pub(super) fn due(start: Option<Start>) -> Result<i64> {
    match start {
        None => Ok(0),
        Some(s) if s.valid() => Ok(repeat::after(now(), s.days, s.at)),
        Some(_) => {
            Err(format!("Name a time of day, at most {MAX_EVERY_DAYS} days from now.").into())
        }
    }
}

/// Let one entry start by itself at a time, or wait for its owner again. One
/// that already began has its own reasons to wait.
pub(super) fn start_at(db: &Connection, item: i64, start: Option<Start>) -> Result<View> {
    if db.execute(
        "UPDATE queue SET due=?1,cleared=?1>0,note='',changed=?2
         WHERE id=?3 AND state='queued' AND run IS NULL AND repeat IS NULL",
        params![due(start)?, now(), item],
    )? != 1
    {
        return Err("Only an entry that has not begun can get a time to start.".into());
    }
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
    let let_go = job(db, item).map_or_else(|_| vec![], |job| job.policy.attached);
    if db.execute("DELETE FROM queue WHERE id=? AND state<>'running'", [item])? != 1 {
        return Err("That entry is running or is no longer listed. Stop it first.".into());
    }
    let _ = attach::sweep(db, &let_go);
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

pub(super) fn stay_awake(db: &Connection, on: bool) -> Result<View> {
    if on {
        awake::sample()?;
    }
    db.execute(
        "UPDATE queue_policy SET revision=revision+1,awake=?1 WHERE awake<>?1",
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
    db.execute("UPDATE queue SET cleared=0,due=0 WHERE state='queued'", [])?;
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

/// How far one job got.
enum Went {
    /// It can do no more by itself.
    Done(Box<RunView>),
    /// Something outside it is in the way. It stays in the queue.
    Again(String),
}

/// Keep a run in the queue that waits for a subscription to have room again.
/// The requests its plan refused are given back to it.
fn limited(db: &mut Connection, run: &str, emit: &mut cycle::Emit) -> Result<Option<Went>> {
    if settings(db)?.1 {
        return Ok(None);
    }
    let Some(at) = cycle::until(db, run)? else {
        return Ok(None);
    };
    cycle::give_back(db, run, emit)?;
    Ok(Some(Went::Again(waits(at))))
}

fn waits(at: i64) -> String {
    format!(
        "Waits for its subscription to have room. It goes on by itself after {}.",
        native::clock(at)
    )
}

/// Keep a run going that its owner started directly and that met a limit of
/// its subscription. They agreed to every request it has left.
pub(super) fn keep(
    db: &mut Connection,
    run: &str,
    advisor: &Advisor,
    reviewer: Option<&Advisor>,
    emit: &mut cycle::Emit,
) -> Result<()> {
    let Some(at) = cycle::until(db, run)? else {
        return Ok(());
    };
    if remote::is_away(db, run)? {
        return Ok(());
    }
    cycle::give_back(db, run, emit)?;
    let view = cycle::view(db, run)?;
    if view.whole.is_some() {
        // The run it belongs to has the place in the queue.
        return Ok(());
    }
    let advisor = serde_json::to_string(advisor)?;
    let reviewer = reviewer.map(serde_json::to_string).transpose()?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    // A run has one place in the queue, also when it came through it before.
    let had = tx.execute(
        "UPDATE queue SET state='queued',cleared=1,advisor=?2,reviewer=?3,note=?4,changed=?5
         WHERE id=(SELECT max(id) FROM queue WHERE run=?1) AND state<>'running'",
        params![run, advisor, reviewer, waits(at), now()],
    )?;
    if had == 0 && !full(&tx)? {
        tx.execute(
            "INSERT INTO queue(project,goal,policy,advisor,reviewer,created,changed,run,cleared,note)
             SELECT ?1,?2,?3,?4,?5,?6,?6,?7,1,?8
             WHERE NOT EXISTS(SELECT 1 FROM queue WHERE run=?7)",
            params![
                view.project,
                view.goal,
                serde_json::to_string(&view.policy)?,
                advisor,
                reviewer,
                now(),
                run,
                waits(at)
            ],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// Its owner continues a queued run by hand, so the queue leaves it alone.
/// Returns what to undo if that is refused.
pub(super) fn yielded(db: &Connection, run: &str) -> Result<Vec<(i64, String)>> {
    let held = db
        .prepare("SELECT id,note FROM queue WHERE run=? AND state='queued'")?
        .query_map([run], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(i64, String)>>>()?;
    for (id, _) in &held {
        mark(db, *id, QueueState::Done, YIELDED)?;
    }
    Ok(held)
}

/// Its owner stopped a run that waited in the queue.
pub(super) fn dropped(db: &Connection, run: &str) -> Result<()> {
    db.execute(
        "UPDATE queue SET state='done',changed=?1,
            note='Stopped. Resume the run to continue it.'
         WHERE run=?2 AND state='queued'",
        params![now(), run],
    )?;
    Ok(())
}

pub(super) fn restore(db: &Connection, held: &[(i64, String)]) -> Result<()> {
    for (id, note) in held {
        db.execute(
            "UPDATE queue SET state='queued',note=?1 WHERE id=?2 AND state='done' AND note=?3",
            params![note, id, YIELDED],
        )?;
    }
    Ok(())
}

/// When a run goes on by itself, while it waits in the queue for room in a
/// subscription.
pub(super) fn resumes(db: &Connection, run: &str) -> Result<Option<i64>> {
    let machine: Option<Option<i64>> = db
        .query_row(
            "SELECT machine FROM queue WHERE run=? AND state='queued'
                AND (cleared OR (SELECT open FROM queue_policy))
                AND NOT (SELECT paused FROM queue_policy)",
            [run],
            |r| r.get(0),
        )
        .optional()?;
    let Some(machine) = machine else {
        return Ok(None);
    };
    Ok(cycle::until(db, run)?.filter(|at| native::closed(*at, machine.is_some())))
}

/// Whether anything that may go on by itself waits for a subscription.
fn holding(db: &Connection) -> Result<bool> {
    let runs = db
        .prepare("SELECT run FROM queue WHERE state='queued' AND run IS NOT NULL")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    // One that cannot be read says so once it starts.
    Ok(runs
        .iter()
        .any(|run| matches!(resumes(db, run), Ok(Some(_)))))
}

/// How long until the next entry that starts by itself, if there is one.
fn until_next(db: &Connection) -> Result<Option<i64>> {
    let due: Option<i64> = db.query_row(
        "SELECT min(due) FROM queue WHERE state='queued' AND cleared AND due>0",
        [],
        |r| r.get(0),
    )?;
    Ok(due.map(|due| due - now()))
}

/// How far a run got that belongs on another computer. While nobody is there
/// to look, one that cannot be reached is looked after again later.
fn far(db: &mut Connection, view: RunView, patient: bool, emit: &mut cycle::Emit) -> Result<Went> {
    if view.away.is_none()
        && let Some(went) = limited(db, &view.id, emit)?
    {
        return Ok(went);
    }
    if patient {
        if let Some(away) = &view.away {
            return Ok(Went::Again(format!(
                "Its run is on {}. Formation looks for it there again.",
                away.name
            )));
        }
        if view.state == RunState::Working {
            return Ok(Went::Again(
                "The other computer did not take its run. Formation tries again.".into(),
            ));
        }
    }
    Ok(Went::Done(Box::new(view)))
}

/// Take one job from where it is to where it cannot go on alone.
fn advance(job: &Job, patient: bool, emit: &mut cycle::Emit) -> Result<Went> {
    let mut db = super::ledger()?;
    let done = |view: RunView| Ok(Went::Done(Box::new(view)));
    if let Some(machine) = job.machine {
        let run = match &job.run {
            Some(run) => run.clone(),
            None => {
                remote::known(&db, machine)?;
                let run = open(&mut db, job)?;
                // Written down at once, so a lost worker cannot open another.
                db.execute("UPDATE queue SET run=? WHERE id=?", params![run, job.id])?;
                run
            }
        };
        if remote::is_away(&db, &run)? {
            let view = remote::follow(&mut db, &run, emit)?;
            return far(&mut db, view, patient, emit);
        }
        let view = remote::send(
            &mut db,
            &run,
            machine,
            Some(&job.advisor),
            job.reviewer.as_ref(),
            true,
            emit,
        )?;
        return far(&mut db, view, patient, emit);
    }
    let _awake = awake::Guard::new();
    let view = match &job.run {
        None => {
            let run = open(&mut db, job)?;
            let view = cycle::start(&mut db, &run, emit)?;
            // Written before anything is asked, so an entry that names no run
            // has sent nothing.
            db.execute(
                "UPDATE queue SET run=?1 WHERE id=?2 AND run IS NULL",
                params![run, job.id],
            )?;
            view
        }
        Some(run) => {
            let mut view = cycle::view(&db, run)?;
            // A shift goes on without the improvement whose request is in
            // doubt. `recover` left every other such run to its owner.
            if let Some(part) = view.current.as_deref()
                && !view.active
                && !part.unconfirmed.is_empty()
            {
                let part = part.id.clone();
                parts::give_up(&mut db, &part, parts::LOST, emit)?;
                view = cycle::view(&db, run)?;
            }
            // A split run waits on its part, which may have lost its worker.
            let on_part = matches!(
                view.ask.as_deref(),
                Some(Ask::Part { .. } | Ask::Race { .. })
            );
            if view.state == RunState::Working || on_part {
                cycle::resume(&mut db, run, emit)?
            } else {
                view
            }
        }
    };
    if view.state != RunState::Waiting {
        return done(view);
    }
    // A stop that came while the run was opening had no run to name yet.
    if settings(&db)?.1 {
        return done(cycle::halt(&mut db, &view.id, emit)?);
    }
    let left = view.policy.consults.saturating_sub(view.consults);
    if left == 0 {
        return done(view);
    }
    let mut hindrance = None;
    let view = consult::run(
        &mut db,
        &view.id,
        view.step,
        &job.advisor,
        job.reviewer.as_ref(),
        left.min(MAX_SHIFT_CONSULTS),
        &mut || {
            hindrance = hindered();
            hindrance.is_none()
        },
        emit,
    )?;
    if view.state == RunState::Waiting {
        if let Some(why) = hindrance {
            return Ok(Went::Again(why));
        }
        if let Some(went) = limited(&mut db, &view.id, emit)? {
            return Ok(went);
        }
        if patient
            && !settings(&db)?.1
            && let Some((times, _)) = cycle::unsent(&db, &view.id)?
        {
            cycle::give_back(&mut db, &view.id, emit)?;
            return Ok(Went::Again(format!(
                "Its request could not be sent, and nothing was counted. Formation tries again in about {}.",
                span(pause(times))
            )));
        }
    }
    done(view)
}

/// How long to wait after this many requests in a row that could not leave.
fn pause(times: usize) -> i64 {
    (AGAIN << times.saturating_sub(1).min(10)).min(LONGEST)
}

fn span(seconds: i64) -> String {
    match seconds / 60 {
        m if m < 60 => format!("{m} minutes"),
        60 => "an hour".into(),
        m => format!("{} hours", m / 60),
    }
}

/// Whether a fault passes by itself. The work that met it then stays in the
/// queue instead of ending over it.
fn passing(error: &(dyn std::error::Error + 'static)) -> Option<String> {
    use rusqlite::ErrorCode::{DatabaseBusy, DatabaseLocked, DiskFull};
    let code = error
        .downcast_ref::<rusqlite::Error>()
        .and_then(rusqlite::Error::sqlite_error_code);
    let full = code == Some(DiskFull)
        || error
            .downcast_ref::<std::io::Error>()
            .is_some_and(|e| e.kind() == std::io::ErrorKind::StorageFull);
    if full {
        return Some("Waiting for disk space. The disk was full.".into());
    }
    if matches!(code, Some(DatabaseBusy | DatabaseLocked)) {
        return Some("Waiting for another program to finish with Formation's files.".into());
    }
    match error.to_string().as_str() {
        super::NEWER => Some(UPGRADED.into()),
        cycle::BUSY => Some("Waiting for someone else to finish with this run.".into()),
        // Git and the checks report a full disk in many ways.
        _ => hindered(),
    }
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
/// One entry that cannot be read does not keep the others from going on.
fn recover(db: &mut Connection) -> Result<()> {
    let left = db
        .prepare("SELECT id FROM queue WHERE state='running'")?
        .query_map([], |r| r.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in left {
        match settle(db, id) {
            Ok((state, note)) => mark(db, id, state, &note)?,
            Err(e) if passing(e.as_ref()).is_some() => return Err(e),
            Err(_) => mark(
                db,
                id,
                QueueState::Failed,
                "Its worker was lost and what it saved cannot be read. Queue it again.",
            )?,
        }
    }
    Ok(())
}

/// What a lost worker's entry is now, and why.
fn settle(db: &mut Connection, id: i64) -> Result<(QueueState, String)> {
    let entry = job(db, id)?;
    let Some(run) = entry
        .run
        .clone()
        .map_or_else(|| orphan(db, &entry), |r| Ok(Some(r)))?
    else {
        let started: Option<i64> =
            db.query_row("SELECT started FROM queue WHERE id=?", [id], |r| r.get(0))?;
        // Nothing was asked yet. What was left half made goes.
        if !health::damaged() {
            space::sweep(db, entry.project, started.unwrap_or_else(now))?;
        }
        return Ok((
            QueueState::Queued,
            "Starts again after its worker was lost.".into(),
        ));
    };
    let view = cycle::view(db, &run)?;
    if view.away.is_some() {
        return Ok((
            QueueState::Queued,
            "Looks after its run on the other computer again.".into(),
        ));
    }
    let doubt = !view.unconfirmed.is_empty();
    // A shift leaves out the improvement a lost request was for. Two in a row
    // say that something else is wrong.
    let shift = view.policy.shift.is_some()
        && view
            .current
            .as_ref()
            .is_some_and(|p| !p.unconfirmed.is_empty())
        && !parts::lost_last(db, &run)?;
    // A race goes on with the models whose requests are not in doubt.
    let race = race::can_go_on(db, &run)?;
    let losses = |v: &RunView| {
        v.journal
            .iter()
            .rev()
            .take_while(|l| l.summary == cycle::RESUMED)
            .count()
    };
    let mut stuck = losses(view.current.as_deref().unwrap_or(&view)) >= LOSSES;
    for racer in view.racers.iter().filter(|r| !r.run.is_empty()) {
        stuck |= losses(&cycle::view(db, &racer.run)?) >= LOSSES;
    }
    Ok(if view.active {
        // Someone else is advancing it by hand.
        (QueueState::Done, YIELDED.into())
    } else if doubt && !shift && !race {
        (
            QueueState::Done,
            format!(
                "Its worker was lost with a request to {} in flight. Whether that was counted is not known. Continue the run yourself.",
                view.unconfirmed
            ),
        )
    } else if !matches!(view.state, RunState::Working | RunState::Waiting) {
        (QueueState::Done, ended(&view))
    } else if stuck {
        (
            QueueState::Done,
            format!(
                "Its worker was lost {LOSSES} times at the same step. Resume the run to try once more."
            ),
        )
    } else {
        (
            QueueState::Queued,
            "Continues after its worker was lost.".into(),
        )
    })
}

/// The run an entry opened just before its worker was lost, which it had no
/// time to write down. It asked nobody yet.
fn orphan(db: &Connection, entry: &Job) -> Result<Option<String>> {
    let found: Option<String> = db
        .query_row(
            "SELECT r.id FROM runs r,queue q WHERE q.id=?1 AND r.project=q.project
                AND r.goal=q.goal AND r.policy=q.policy AND r.created>=q.started
                AND r.whole IS NULL AND r.script IS NULL
                AND NOT EXISTS(SELECT 1 FROM queue o WHERE o.run=r.id)
             ORDER BY r.created LIMIT 1",
            [entry.id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(run) = found else { return Ok(None) };
    let view = cycle::view(db, &run)?;
    if view.active || view.consults > 0 {
        return Ok(None);
    }
    db.execute(
        "UPDATE queue SET run=?1 WHERE id=?2",
        params![run, entry.id],
    )?;
    Ok(Some(run))
}

enum Heard {
    Event(i64, Event),
    Ended(i64, Ended),
}

enum Ended {
    Went(Went),
    Failed(String),
}

/// When an entry whose last requests could not leave, or met a limit of a
/// subscription, may ask again.
fn ready_at(db: &Connection, run: Option<&str>) -> Result<i64> {
    let Some(run) = run else { return Ok(0) };
    if cycle::until(db, run)?.is_some() {
        // Its owner may have ended the wait, or the day's limit, since.
        return Ok(resumes(db, run)?.unwrap_or(0));
    }
    Ok(cycle::unsent(db, run)?.map_or(0, |(times, at)| {
        // A clock that was set back would make this wait for years.
        if at > now() + 60 {
            0
        } else {
            // The timer comes a little early or late.
            at + pause(times) - 120
        }
    }))
}

/// Entries whose project is idle and that may start now, in order. Projects
/// take turns: the one whose last start is oldest goes first, and entries
/// keep their order within it.
fn next(db: &Connection, busy: &BTreeSet<i64>, fresh: &dyn Fn(i64) -> bool) -> Result<Vec<Job>> {
    let rows = db
        .prepare(
            "SELECT q.id,q.project,q.run FROM queue q WHERE q.state='queued'
                AND q.due<=?1 AND (q.cleared OR (SELECT open FROM queue_policy))
             ORDER BY coalesce((SELECT max(p.started) FROM queue p
                WHERE p.project=q.project),0),q.id",
        )?
        .query_map([now()], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut found = Vec::new();
    for (id, project, run) in rows {
        if busy.contains(&project) {
            continue;
        }
        // A run that cannot be read says so once it starts.
        if !fresh(id) && ready_at(db, run.as_deref()).unwrap_or(0) > now() {
            continue;
        }
        match job(db, id) {
            Ok(job) => found.push(job),
            Err(e) if passing(e.as_ref()).is_some() => return Err(e),
            Err(_) => mark(db, id, QueueState::Failed, GONE)?,
        }
    }
    Ok(found)
}

/// Work through the queue until it is empty or paused and nothing is left
/// running. This is the only thing that starts a queued run.
pub(super) fn work(db: &mut Connection, emit: &mut cycle::Emit) -> Result<View> {
    // The start is written down first, so a worker lost later is replaced.
    let fresh = db.execute("UPDATE queue_policy SET open=1 WHERE NOT open", [])? == 1;
    match worker_lock()? {
        Some(worker) => drive(db, &worker, false, emit),
        // Whoever is working takes the rest as well.
        None if fresh => list(db),
        None => Err("The queue is already being worked through.".into()),
    }
}

/// Go on with what its owner started or approved ahead of time, and queue
/// what repeats and is due. Anything merely waiting in the queue still waits
/// for its owner. `woken` by the service manager, it ends when nothing can
/// start now, because it is woken again soon.
pub(super) fn attend(db: &mut Connection, woken: bool, emit: &mut cycle::Emit) -> Result<View> {
    news::daily(db)?;
    if settings(db)?.0.paused {
        return list(db);
    }
    clean::daily(db)?;
    repeat::due(db)?;
    if woken {
        watch::due(db)?;
    }
    let some: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM queue WHERE state IN ('queued','running')
            AND (cleared OR (SELECT open FROM queue_policy)))",
        [],
        |r| r.get(0),
    )?;
    match worker_lock()? {
        Some(worker) if some => drive(db, &worker, woken, emit),
        _ => list(db),
    }
}

/// What one worker has under way.
struct Desk {
    running: Vec<(i64, i64, Need)>,
    /// What came back and is not written down yet.
    ended: Vec<(i64, Ended)>,
    /// Entries this worker already took once.
    tried: BTreeSet<i64>,
    /// When something outside sent an entry back. It rests for a minute.
    back: BTreeMap<i64, Instant>,
    tally: notice::Tally,
    woken: bool,
    repeated: Instant,
    /// The look on GitHub that goes on beside the runs.
    watching: Option<std::thread::JoinHandle<()>>,
    tx: mpsc::Sender<Heard>,
}

fn drive(db: &mut Connection, _worker: &File, woken: bool, emit: &mut cycle::Emit) -> Result<View> {
    recover(db)?;
    let (tx, rx) = mpsc::channel::<Heard>();
    let mut desk = Desk {
        running: vec![],
        ended: vec![],
        tried: BTreeSet::new(),
        back: BTreeMap::new(),
        tally: notice::Tally::default(),
        woken,
        repeated: Instant::now(),
        watching: None,
        tx,
    };
    let mut looked = None::<Instant>;
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Heard::Event(id, event)) => {
                if let Event::Stage { run, .. } = &event {
                    // The run writes this itself before it asks anybody.
                    let _ = db.execute(
                        "UPDATE queue SET run=? WHERE id=? AND run IS NULL",
                        params![run, id],
                    );
                }
                emit(event);
                continue;
            }
            Ok(Heard::Ended(id, how)) => {
                desk.ended.push((id, how));
                looked = None;
            }
            Err(_) => {}
        }
        if looked.is_some_and(|at| at.elapsed() < LOOK) {
            continue;
        }
        looked = Some(Instant::now());
        match desk.look(db) {
            Ok(false) => {}
            Ok(true) => {
                desk.tell(db);
                return list(db);
            }
            // Ending now would cut off the runs that still work. Once none
            // does, the next worker writes down what this one could not.
            Err(_) if desk.running.len() > desk.ended.len() => {}
            Err(e) => return Err(e),
        }
    }
}

impl Desk {
    fn tell(&self, db: &Connection) {
        // Whoever stopped it knows.
        if settings(db).is_ok_and(|(p, _)| p.tell && !p.paused) {
            self.tally.tell();
        }
    }

    /// Write down what ended and start what can start. True when nothing is
    /// left to do now.
    fn look(&mut self, db: &mut Connection) -> Result<bool> {
        while let Some((id, how)) = self.ended.last() {
            let id = *id;
            match how {
                Ended::Went(Went::Done(view)) => {
                    db.execute(
                        "UPDATE queue SET run=? WHERE id=? AND run IS NULL",
                        params![view.id, id],
                    )?;
                    mark(db, id, QueueState::Done, &ended(view))?;
                    self.tally.add(Some(view.state));
                }
                Ended::Went(Went::Again(why)) => {
                    mark(db, id, QueueState::Queued, why)?;
                    self.back.insert(id, Instant::now());
                }
                Ended::Failed(why) => {
                    mark(db, id, QueueState::Failed, why)?;
                    self.tally.add(None);
                }
            }
            self.ended.pop();
            self.running.retain(|(job, ..)| *job != id);
        }
        // Another program may have changed what this one can read. It ends
        // what it does and leaves the rest to the new one.
        let version: usize =
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
        if version > super::MIGRATIONS.len() {
            return Ok(self.running.is_empty());
        }
        // The timer starts nothing while this works, however long that is.
        if self.repeated.elapsed() > Duration::from_secs(60) {
            self.repeated = Instant::now();
            if !settings(db)?.0.paused && (self.woken || background::state().on) {
                repeat::due(db)?;
                clean::daily(db)?;
                // GitHub may take its time, and the runs must not wait for it.
                let free = self.watching.as_ref().is_none_or(|w| w.is_finished());
                if free {
                    self.watching = Some(std::thread::spawn(watch::aside));
                }
            }
        }
        loop {
            let (policy, _) = settings(db)?;
            let busy: BTreeSet<i64> = self
                .running
                .iter()
                .map(|(_, project, _)| *project)
                .collect();
            // What its owner starts by hand is tried at once.
            let fresh = |id| !self.woken && !self.tried.contains(&id);
            let mut jobs = if policy.paused {
                vec![]
            } else {
                next(db, &busy, &fresh)?
            };
            if jobs.is_empty() {
                if self.running.is_empty() {
                    // Nothing is left of the owner's start.
                    db.execute(
                        "UPDATE queue_policy SET open=0 WHERE paused
                            OR NOT EXISTS(SELECT 1 FROM queue WHERE state='queued' AND due<=?)",
                        [now()],
                    )?;
                }
                // Nothing else wakes up for what waits for a subscription.
                let stays = !self.woken && !policy.paused && !background::state().on;
                let next = until_next(db)?.filter(|_| !policy.paused);
                let waits = stays && (next.is_some() || holding(db)?)
                    || next.is_some_and(|seconds| seconds < SOON);
                return Ok(self.running.is_empty() && !waits);
            }
            let rests = |id: &i64| {
                let back = self.back.get(id);
                back.is_some_and(|at| at.elapsed() < Duration::from_secs(60))
            };
            jobs.retain(|job| !rests(&job.id));
            if jobs.is_empty() {
                return Ok(self.woken && self.running.is_empty());
            }
            if self.running.len() >= policy.slots as usize {
                return Ok(false);
            }
            let held: Vec<Need> = self.running.iter().map(|(.., n)| *n).collect();
            let room = Room::read();
            let mut chosen = None;
            for job in jobs {
                let far =
                    job.machine.is_some() || matches!(remote::place(db, job.project), Ok(Some(_)));
                let wants = match need(db, job.project) {
                    // Its checks take nothing from this computer.
                    Ok(_) if far => Need::default(),
                    Ok(wants) => wants,
                    Err(e) if passing(e.as_ref()).is_some() => return Err(e),
                    Err(e) => {
                        mark(db, job.id, QueueState::Failed, &e.to_string())?;
                        continue;
                    }
                };
                match room.refuses(wants, &held) {
                    None => {
                        chosen = Some((job, wants));
                        break;
                    }
                    Some(why) => mark(db, job.id, QueueState::Queued, &why)?,
                }
                // With others at work, room comes free and the order holds.
                // Otherwise one that never fits must not hold up the rest.
                if !held.is_empty() {
                    return Ok(false);
                }
            }
            let Some((job, wants)) = chosen else {
                // The service manager wakes Formation again soon.
                return Ok(self.woken && self.running.is_empty());
            };
            self.start(db, job, wants)?;
        }
    }

    fn start(&mut self, db: &Connection, job: Job, wants: Need) -> Result<()> {
        db.execute(
            "UPDATE queue SET state='running',note='',due=0,started=?1,changed=?1 WHERE id=?2",
            params![now(), job.id],
        )?;
        self.running.push((job.id, job.project, wants));
        self.tried.insert(job.id);
        let patient = self.woken || background::state().on;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let events = tx.clone();
            let id = job.id;
            let went = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                advance(&job, patient, &mut |event| {
                    let _ = events.send(Heard::Event(id, event));
                })
                .map_err(|e| {
                    let said = e.to_string();
                    match passing(e.as_ref()) {
                        Some(why) => (true, why),
                        None if cycle::plain(&said, 300) => (false, said),
                        None => (false, "The run could not be started.".into()),
                    }
                })
            }));
            let how = match went {
                Ok(Ok(went)) => Ended::Went(went),
                Ok(Err((true, why))) => Ended::Went(Went::Again(why)),
                Ok(Err((false, why))) => Ended::Failed(why),
                // Without this the worker would wait for it for good.
                Err(_) => Ended::Failed("Formation itself failed in this run.".into()),
            };
            let _ = tx.send(Heard::Ended(id, how));
        });
        Ok(())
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
        let need = Need {
            mib: 4096,
            cpus: 4,
            disk: 2048,
        };
        let calm = Room {
            free_mib: Some(16_000),
            load: Some(1.),
            cpus: 8,
            pressure: Some(0.),
            battery: None,
            charging: false,
            disk_mib: Some(16_000),
            online: Some(true),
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
        // Two that each fit alone may not fit together.
        says(&room(|r| r.disk_mib = Some(3_000)), &[], "disk space");
        says(&room(|r| r.disk_mib = Some(4_000)), &[need], "disk space");
        says(&room(|r| r.online = Some(false)), &[], "network");
        assert_eq!(
            room(|r| r.disk_mib = Some(600)).hinders(),
            None,
            "a reply still fits"
        );
        assert!(room(|r| r.disk_mib = Some(200)).hinders().is_some());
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

    #[test]
    fn a_time_to_start_is_read_strictly_and_said_plainly() {
        for (text, days, at, say) in [
            ("22:30", 0, 1350, "at 22:30"),
            ("tomorrow 06:00", 1, 360, "tomorrow at 06:00"),
            (" 3d  6:05 ", 3, 365, "in 3 days at 06:05"),
        ] {
            let start = Start::parse(text).unwrap();
            assert_eq!((start.days, start.at), (days, at), "{text}");
            assert_eq!(start.say(), say);
        }
        for text in [
            "",
            "22",
            "24:00",
            "22:60",
            "-1:30",
            "+1:30",
            "022:30",
            "31d 06:00",
            "today 06:00",
            "3 06:00",
            "22:30 tomorrow",
            "tomorrow",
        ] {
            assert_eq!(Start::parse(text), None, "{text}");
        }
        assert!(due(Some(Start { days: 31, at: 0 })).is_err());
        assert_eq!(due(None).unwrap(), 0);
        let at = due(Some(Start { days: 0, at: 0 })).unwrap() - now();
        assert!((1..=25 * 3600).contains(&at), "{at}");
    }

    #[test]
    fn a_way_out_is_read_from_the_kernels_own_lists() {
        let four = |to: &str| Some(format!("Iface\tDestination\tGateway\n{to}"));
        let six = |to: &str, flags: &str, by: &str| {
            Some(format!(
                "{to} 00 {to} 00 fe80 00000400 00000001 00000000 {flags} {by}\n"
            ))
        };
        assert_eq!(online(None, None), None);
        assert_eq!(online(four(""), None), Some(false));
        assert_eq!(online(four("eth0\t0000A8C0\t0\n"), None), Some(false));
        assert_eq!(online(four("eth0\t00000000\t0100A8C0\n"), None), Some(true));
        let zero = "00000000000000000000000000000000";
        assert_eq!(online(four(""), six(zero, "00000003", "eth0")), Some(true));
        // The kernel refuses these two.
        assert_eq!(online(four(""), six(zero, "00200200", "lo")), Some(false));
        assert_eq!(online(None, six(zero, "00000200", "eth0")), Some(false));
    }

    #[test]
    fn a_request_that_cannot_leave_waits_longer_each_time() {
        let waits: Vec<i64> = [1, 2, 3, 4, 5, 6, 90].map(|n| pause(n) / 60).into();
        assert_eq!(waits, [15, 30, 60, 120, 240, 360, 360]);
        assert_eq!(span(pause(1)), "15 minutes");
        assert_eq!(span(pause(3)), "an hour");
        assert_eq!(span(pause(90)), "6 hours");
        let full = std::io::Error::from_raw_os_error(libc::ENOSPC);
        assert!(passing(&full).unwrap().contains("disk space"));
    }
}
