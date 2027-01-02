//! Another computer the owner names, reached over SSH.
//!
//! The owner names one address, one user, one key and the full path of
//! Formation there, compares the key that computer presents, and chooses which
//! project or run it gets. Formation there does the work under its own limits
//! and sandbox. It holds a check or a run in a service of its own, so a lost
//! connection ends nothing, and asking again finds the same work.
//!
//! Three rules keep an answer honest. Work is named and written down here
//! before it is sent, so sending it twice cannot do it twice. A stop is
//! confirmed only by the computer that did the work. What comes back is that
//! computer's word, is checked for shape, and carries its name.
pub(super) mod host;
mod link;
mod moved;
mod wire;

use super::{
    consult,
    cycle::{self, Emit, Run},
    now, parts, project_name, queue, race,
    runner::{self, Finish},
    space,
};
use crate::{Result, bench::*, protocol::nonce};
use link::{Fault, Feed, Tried, nothing};
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    process::{Command, Stdio},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
pub(super) use wire::Job;
use wire::{Answer, Ask};

const MAX_MACHINES: i64 = 16;
/// How long to try a computer that never answered at all.
const FIRST: Duration = Duration::from_secs(30);
/// How long a run is followed without hearing from it.
const PATIENCE: Duration = Duration::from_secs(600);
const BRIEF: Duration = Duration::from_secs(60);
const UNKNOWN: &str = "Formation does not know that computer.";

/// A computer whose key the owner confirmed.
pub(super) struct Place {
    pub id: i64,
    pub name: String,
    reach: Reach,
    host_key: String,
    sender: String,
}

impl Job {
    pub(super) fn new(unit: &str, space: &Space, runner: &Runner, check: &Check) -> Self {
        Self {
            id: unit.to_owned(),
            space: space.id.clone(),
            head: space.head.clone(),
            runner: Runner {
                checks: vec![check.clone()],
                ..runner.clone()
            },
            fresh: false,
        }
    }
}

// --------------------------------------------------------------- computers

struct Found {
    place: Place,
    trusted: bool,
    seen: Option<i64>,
    facts: Option<String>,
}

fn find(db: &Connection, machine: i64) -> Result<Found> {
    let row = db
        .query_row(
            "SELECT name,reach,host_key,sender,trusted,seen,facts FROM machines WHERE id=?",
            [machine],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .optional()?;
    let (name, reach, host_key, sender, trusted, seen, facts) = row.ok_or(UNKNOWN)?;
    Ok(Found {
        place: Place {
            id: machine,
            name,
            reach: serde_json::from_str(&reach)?,
            host_key,
            sender,
        },
        trusted,
        seen,
        facts,
    })
}

/// A computer something may be sent to.
pub(super) fn known(db: &Connection, machine: i64) -> Result<Place> {
    let found = find(db, machine)?;
    if !found.trusted {
        return Err(format!(
            "Compare and confirm the key of {} first. Nothing is sent to it before that.",
            found.place.name
        )
        .into());
    }
    Ok(found.place)
}

pub(super) fn called(db: &Connection, machine: i64) -> Result<String> {
    Ok(find(db, machine)?.place.name)
}

/// Where a project's checks run. `None` is this computer.
pub(super) fn place(db: &Connection, project: i64) -> Result<Option<Place>> {
    db.query_row(
        "SELECT machine FROM places WHERE project=?",
        [project],
        |r| r.get(0),
    )
    .optional()?
    .map(|machine| known(db, machine))
    .transpose()
}

fn column<T: rusqlite::types::FromSql>(db: &Connection, sql: &str, id: i64) -> Result<Vec<T>> {
    Ok(db
        .prepare(sql)?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn list(db: &Connection, about: Option<i64>, note: &str) -> Result<View> {
    let ids: Vec<i64> = db
        .prepare("SELECT id FROM machines ORDER BY id")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut machines = vec![];
    for id in ids {
        let found = find(db, id)?;
        machines.push(Machine {
            id,
            fingerprint: link::fingerprint(&found.place.host_key),
            reach: found.place.reach,
            trusted: found.trusted,
            projects: column(
                db,
                "SELECT project FROM places WHERE machine=? ORDER BY project",
                id,
            )?,
            runs: column(
                db,
                "SELECT run FROM away WHERE machine=? ORDER BY since",
                id,
            )?,
            seen: found.seen,
            facts: found.facts.and_then(|f| serde_json::from_str(&f).ok()),
        });
    }
    Ok(View::Machines {
        machines,
        about,
        note: note.to_owned(),
    })
}

/// Name a computer, or give a known one a new address. Its key stays
/// confirmed only while it is the same key.
pub(super) fn add(db: &Connection, reach: &Reach) -> Result<View> {
    validate_reach(reach)?;
    let old: Option<i64> = db
        .query_row("SELECT id FROM machines WHERE name=?", [&reach.name], |r| {
            r.get(0)
        })
        .optional()?;
    let count: i64 = db.query_row("SELECT count(*) FROM machines", [], |r| r.get(0))?;
    if old.is_none() && count >= MAX_MACHINES {
        return Err("Formation keeps 16 other computers. Remove one first.".into());
    }
    let key = link::host_key(reach)?;
    db.execute(
        "INSERT INTO machines(name,reach,host_key,sender,created) VALUES(?1,?2,?3,?4,?5)
         ON CONFLICT(name) DO UPDATE SET reach=?2,trusted=(trusted AND host_key=?3),host_key=?3",
        params![
            reach.name,
            serde_json::to_string(reach)?,
            key,
            nonce()?,
            now()
        ],
    )?;
    let id = db.query_row("SELECT id FROM machines WHERE name=?", [&reach.name], |r| {
        r.get(0)
    })?;
    let found = find(db, id)?;
    let name = &found.place.name;
    let note = if found.trusted {
        format!("{name} has the key you confirmed before.")
    } else {
        format!(
            "{name} presented the key {}. On that computer, ssh-keygen -lf shows the same text for its host key in /etc/ssh. Confirm it only if the two match.",
            link::fingerprint(&key)
        )
    };
    list(db, Some(id), &note)
}

pub(super) fn trust(
    db: &Connection,
    machine: i64,
    fingerprint: &str,
    confirmed: bool,
) -> Result<View> {
    let found = find(db, machine)?.place;
    if !confirmed || fingerprint != link::fingerprint(&found.host_key) {
        return Err(
            "Confirm the exact fingerprint after you compared it on the other computer.".into(),
        );
    }
    db.execute(
        "UPDATE machines SET trusted=1 WHERE id=? AND host_key=?",
        params![machine, found.host_key],
    )?;
    let note = format!(
        "{} is confirmed. Nothing runs there until you choose it for a project or a run.",
        found.name
    );
    list(db, Some(machine), &note)
}

fn said(fault: Fault) -> Box<dyn std::error::Error> {
    fault.text().to_owned().into()
}

fn odd(place: &Place) -> Fault {
    Fault::Lost(format!("{} gave an answer that does not fit.", place.name))
}

fn heard(db: &Connection, place: &Place) -> Result<()> {
    db.execute(
        "UPDATE machines SET seen=? WHERE id=?",
        params![now(), place.id],
    )?;
    Ok(())
}

/// What a computer says about itself, and which store paths it lacks.
fn hello(db: &Connection, place: &Place, roots: Vec<String>) -> Result<(Facts, Vec<String>)> {
    let asked = roots.clone();
    let (answer, _) = link::ask(place, &Ask::Hello { roots }, BRIEF).map_err(said)?;
    let Answer::Hello {
        mut facts,
        mut missing,
        schema,
    } = answer
    else {
        return Err(said(odd(place)));
    };
    missing.retain(|m| asked.contains(m));
    facts.missing = missing.len();
    facts.version = link::sentence(&facts.version);
    facts.needs.truncate(8);
    for need in &mut facts.needs {
        *need = link::sentence(need);
    }
    if schema != super::MIGRATIONS.len() as i64 {
        facts
            .needs
            .push("Whole runs need the same version of Formation there. Checks do not.".to_owned());
    }
    db.execute(
        "UPDATE machines SET facts=?,seen=? WHERE id=?",
        params![serde_json::to_string(&facts)?, now(), place.id],
    )?;
    Ok((facts, missing))
}

/// A store path holds the same files on every computer. The system's own
/// software and a home folder do not, so a result measured with those there
/// would not answer the same question.
fn portable(runner: &Runner) -> Result<()> {
    if runner.roots.iter().all(|r| store_path(r)) {
        Ok(())
    } else {
        Err("This project's checks use this computer's own software. Only tools from Nix are the same on another computer.".into())
    }
}

/// The store paths of a project whose checks another computer can run.
fn roots(db: &Connection, project: i64) -> Result<Vec<String>> {
    let runner = runner::saved(db, project)?
        .ok_or("Save a runner for this project first.")?
        .runner;
    portable(&runner)?;
    Ok(runner.roots)
}

fn describe(name: &str, facts: &Facts) -> String {
    let mut note = if facts.needs.is_empty() {
        format!(
            "{name} can hold a check. It has {} processors and {} GiB of memory.",
            facts.cpus,
            facts.memory_mib.div_ceil(1024)
        )
    } else {
        format!("{name} answered. {}", facts.needs.join(" "))
    };
    if facts.missing > 0 {
        note.push_str(&format!(
            " It lacks {} this project's checks use. Prepare it first.",
            cycle::count(facts.missing, "store path", "store paths")
        ));
    }
    if !facts.stays {
        note.push_str(
            " Work there ends when its user signs out. Running loginctl enable-linger there once changes that.",
        );
    }
    note
}

pub(super) fn probe(db: &Connection, machine: i64, project: Option<i64>) -> Result<View> {
    let place = known(db, machine)?;
    let roots = project.map_or(Ok(vec![]), |p| roots(db, p))?;
    let (facts, _) = hello(db, &place, roots)?;
    clear(db, &place, false);
    list(db, Some(machine), &describe(&place.name, &facts))
}

/// Bring a project's tools to a computer: first from the caches it already
/// trusts, then from this one's store.
pub(super) fn prepare(
    db: &Connection,
    machine: i64,
    project: i64,
    confirmed: bool,
) -> Result<View> {
    if !confirmed {
        return Err("Confirm adding this project's tools to that computer's Nix store.".into());
    }
    let place = known(db, machine)?;
    let roots = roots(db, project)?;
    let long = Duration::from_secs(3 * 3600);
    let fetch = || -> Result<Vec<String>> {
        let ask = Ask::Fetch {
            roots: roots.clone(),
        };
        match link::ask(&place, &ask, long).map_err(said)?.0 {
            Answer::Missing { roots: left } => {
                Ok(left.into_iter().filter(|l| roots.contains(l)).collect())
            }
            _ => Err(said(odd(&place))),
        }
    };
    let left = fetch()?;
    if !left.is_empty() {
        let nix = runner::nix_store()?;
        let out = Command::new(nix)
            .arg("-qR")
            .args(&left)
            .stderr(Stdio::null())
            .output()?;
        let closure: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| store_path(l))
            .map(str::to_owned)
            .collect();
        if !out.status.success() || closure.is_empty() {
            return Err("This computer no longer has those tools. Choose them again.".into());
        }
        let (_, lacking) = hello(db, &place, closure)?;
        let mut export = Command::new(nix)
            .arg("--export")
            .args(&lacking)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stream = export.stdout.take().ok_or("The store could not be read.")?;
        let sent = link::open(&place, &Ask::Import, Feed::Stream(stream))
            .and_then(|mut link| link.answer(long));
        let _ = export.kill();
        let _ = export.wait();
        sent.map_err(said)?;
        if !fetch()?.is_empty() {
            return Err("Some of the tools did not arrive. Try again.".into());
        }
    }
    let (facts, _) = hello(db, &place, roots)?;
    list(db, Some(machine), &describe(&place.name, &facts))
}

pub(super) fn set_place(
    db: &Connection,
    project: i64,
    machine: Option<i64>,
    confirmed: bool,
) -> Result<View> {
    let Some(machine) = machine else {
        db.execute("DELETE FROM places WHERE project=?", [project])?;
        return list(db, None, "This project's checks run on this computer.");
    };
    if !confirmed {
        return Err(
            "Confirm sending this project's files and check settings to that computer.".into(),
        );
    }
    let place = known(db, machine)?;
    // A computer that is off now can still be chosen.
    let state = match hello(db, &place, roots(db, project)?) {
        Ok((facts, _)) => describe(&place.name, &facts),
        Err(e) => e.to_string(),
    };
    db.execute(
        "INSERT INTO places VALUES(?1,?2) ON CONFLICT(project) DO UPDATE SET machine=?2",
        [project, machine],
    )?;
    let note = format!(
        "Checks of {} run on {} from now on. {state}",
        project_name(project)?,
        place.name
    );
    list(db, Some(machine), &note)
}

pub(super) fn remove(db: &Connection, machine: i64, confirmed: bool) -> Result<View> {
    let found = find(db, machine)?;
    let name = found.place.name.clone();
    let used: i64 = db.query_row(
        "SELECT (SELECT count(*) FROM places WHERE machine=?1)
           +(SELECT count(*) FROM away WHERE machine=?1)
           +(SELECT count(*) FROM queue WHERE machine=?1 AND state IN ('queued','running'))",
        [machine],
        |r| r.get(0),
    )?;
    if used > 0 {
        return Err(format!(
            "{name} still has a project, a run or a queued entry. Move those first."
        )
        .into());
    }
    if !confirmed {
        return Err("Confirm forgetting this computer.".into());
    }
    db.execute("UPDATE copies SET gone=1 WHERE machine=?", [machine])?;
    let released = !found.trusted || clear(db, &found.place, true);
    let left: i64 = db.query_row(
        "SELECT count(*) FROM copies WHERE machine=?",
        [machine],
        |r| r.get(0),
    )?;
    db.execute("UPDATE queue SET machine=NULL WHERE machine=?", [machine])?;
    db.execute("UPDATE checks SET settled=1 WHERE place=?", [machine])?;
    db.execute("DELETE FROM machines WHERE id=?", [machine])?;
    link::forget_key(machine);
    let note = if left == 0 && released {
        format!("{name} is forgotten.")
    } else if left == 0 {
        format!(
            "{name} is forgotten. It did not answer, so tools that were copied there stay in its Nix store until you remove formation/remote/{} from its data folder.",
            found.place.sender
        )
    } else {
        format!(
            "{name} is forgotten. It did not confirm removing {} it still holds under formation/remote/{} in its data folder.",
            cycle::count(left as usize, "private copy", "private copies"),
            found.place.sender
        )
    };
    list(db, None, &note)
}

// ---------------------------------------------------------------- leftovers

/// Note that this computer is about to hold something. Says whether it may
/// have held it already.
fn holds(db: &Connection, place: &Place, kind: &str, id: &str) -> Result<bool> {
    let before = db
        .prepare("SELECT 1 FROM copies WHERE machine=? AND kind=? AND id=?")?
        .exists(params![place.id, kind, id])?;
    // A run sent again is wanted there again. A space stays marked until
    // `check` has had it made afresh.
    db.execute(
        "INSERT INTO copies(machine,kind,id) VALUES(?,?,?)
         ON CONFLICT(machine,kind,id) DO UPDATE SET gone=0 WHERE kind='run'",
        params![place.id, kind, id],
    )?;
    Ok(before)
}

/// What other computers keep for this copy is of no more use.
pub(super) fn outdated(db: &Connection, space: &str) -> Result<()> {
    db.execute(
        "UPDATE copies SET gone=1 WHERE kind='space' AND id=?",
        [space],
    )?;
    Ok(())
}

/// Ask each computer to remove what is no longer needed. One that does not
/// answer is asked again the next time something is sent to it.
pub(super) fn sweep(db: &Connection) {
    let ids = db
        .prepare(
            "SELECT DISTINCT m.id FROM machines m JOIN copies c ON c.machine=m.id
             WHERE c.gone=1 AND m.trusted=1",
        )
        .and_then(|mut q| {
            q.query_map([], |r| r.get::<_, i64>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .unwrap_or_default();
    for id in ids {
        if let Ok(place) = known(db, id) {
            clear(db, &place, false);
        }
    }
}

/// Whether that computer answered. `tools` lets go of the tools as well.
fn clear(db: &Connection, place: &Place, tools: bool) -> bool {
    let gone = |kind: &str| -> Result<Vec<String>> {
        Ok(db
            .prepare("SELECT id FROM copies WHERE machine=? AND kind=? AND gone=1 LIMIT 200")?
            .query_map(params![place.id, kind], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    };
    let (Ok(spaces), Ok(runs)) = (gone("space"), gone("run")) else {
        return false;
    };
    if spaces.is_empty() && runs.is_empty() && !tools {
        return true;
    }
    let ask = Ask::Forget {
        spaces,
        runs,
        tools,
    };
    let Ok((Answer::Forgotten { spaces, runs }, _)) = link::ask(place, &ask, 3 * BRIEF) else {
        return false;
    };
    for (kind, ids) in [("space", spaces), ("run", runs)] {
        for id in ids {
            let _ = db.execute(
                "DELETE FROM copies WHERE machine=? AND kind=? AND id=? AND gone=1",
                params![place.id, kind, id],
            );
        }
    }
    true
}

// ------------------------------------------------------------------ checks

fn open_end(outcome: Outcome, ended: bool, reason: String) -> Finish {
    let mut finish = runner::refused(&reason);
    finish.outcome = outcome;
    finish.detail.ended = ended;
    finish
}

/// A result from another computer, made safe to keep.
fn received(place: &Place, mut finish: Finish) -> Finish {
    let reason = link::sentence(&finish.detail.reason);
    let whole = match finish.outcome {
        Outcome::Running => false,
        // A check of pages ends with its last picture, not with a program.
        Outcome::Passed => finish.detail.exit == Some(0) || !finish.looks.is_empty(),
        _ => true,
    };
    if !whole {
        finish = open_end(
            Outcome::Interrupted,
            finish.detail.ended,
            "It gave no usable result.".into(),
        );
    }
    let from = finish.output.len().saturating_sub(OUTPUT_TAIL);
    let from = (from..=finish.output.len())
        .find(|i| finish.output.is_char_boundary(*i))
        .unwrap_or(0);
    finish.output = runner::readable(&finish.output.as_bytes()[from..]);
    let reason = if whole {
        reason
    } else {
        finish.detail.reason.clone()
    };
    finish.detail.reason = format!("{reason} This ran on {}.", place.name);
    finish.cgroup = None;
    finish
}

enum End {
    Done(Finish),
    Absent,
}

/// Follow one check to its end through any number of connections. With
/// `start`, it is sent if that computer does not have it yet.
fn attend(
    db: &Connection,
    place: &Place,
    dir: &Path,
    job: &Job,
    start: bool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<End> {
    let limit = job.runner.checks.first().map_or(0, |c| c.limits.seconds) as u64;
    let begun = Instant::now();
    let mut known: Vec<String> = vec![job.head.clone()];
    for mark in space::history(db, &job.space)? {
        known.extend([mark.checkpoint, mark.parent]);
    }
    known.push(space::load(db, &job.space)?.origin);
    known.dedup();
    let mut pack = nothing();
    // Whether Formation there may have started this check.
    let mut maybe = !start;
    let mut told = Instant::now();
    let mut last = (0, 0);
    let mut wait = Duration::from_secs(1);
    let mut heard_at: Option<Instant> = None;
    'connect: loop {
        if dir.join("stop").exists() {
            return Ok(End::Done(halt_check(place, job, maybe)));
        }
        let ask = if start {
            Ask::Check {
                job: Box::new(job.clone()),
                known: known.clone(),
            }
        } else {
            Ask::Follow {
                space: job.space.clone(),
                job: job.id.clone(),
            }
        };
        let feed = std::mem::replace(&mut pack, nothing());
        let again = match &feed {
            Feed::Blob(blob) => Feed::Blob(blob.clone()),
            Feed::Stream(_) => nothing(),
        };
        let fault = match link::open(place, &ask, feed) {
            Err(fault) => fault,
            Ok(mut link) => loop {
                if dir.join("stop").exists() {
                    drop(link);
                    return Ok(End::Done(halt_check(place, job, true)));
                }
                if told.elapsed() >= Duration::from_secs(2) {
                    told = Instant::now();
                    progress(last.0, last.1);
                }
                match link.next(Duration::from_millis(200)) {
                    Ok(None) => {}
                    Ok(Some((answer, _))) => {
                        heard_at = Some(Instant::now());
                        wait = Duration::from_secs(1);
                        match answer {
                            Answer::Need { have } => {
                                let blob = space::bundle(
                                    dir,
                                    std::slice::from_ref(&job.head),
                                    &space::holds(dir, &have),
                                )?;
                                pack = Feed::Blob(Arc::new(blob));
                                continue 'connect;
                            }
                            Answer::Progress {
                                seconds,
                                output_bytes,
                            } => {
                                maybe = true;
                                last = (seconds, output_bytes);
                            }
                            Answer::Done { finish } => {
                                heard(db, place)?;
                                return Ok(End::Done(received(place, finish)));
                            }
                            Answer::Absent => return Ok(End::Absent),
                            _ => break odd(place),
                        }
                    }
                    Err(fault) => break fault,
                }
            },
        };
        maybe |= matches!(fault, Fault::Lost(_));
        // Formation there refuses a check only before it starts it.
        if let Fault::Said(why) = &fault
            && !maybe
        {
            let reason = format!("{why} {} did not run it.", place.name);
            return Ok(End::Done(open_end(Outcome::Refused, true, reason)));
        }
        pack = again;
        let given_up = match heard_at {
            Some(_) => begun.elapsed() > Duration::from_secs(limit + 120),
            None => begun.elapsed() > FIRST,
        };
        if !fault.passing() || given_up {
            return Ok(End::Done(if maybe {
                let reason = format!(
                    "{} The check may still be running on {}, within its time limit. The next check there asks for its result.",
                    fault.text(),
                    place.name
                );
                open_end(Outcome::Interrupted, false, reason)
            } else {
                let reason = format!("{} Nothing ran.", fault.text());
                open_end(Outcome::Refused, true, reason)
            }));
        }
        let until = Instant::now() + wait;
        while Instant::now() < until && !dir.join("stop").exists() {
            if told.elapsed() >= Duration::from_secs(2) {
                told = Instant::now();
                progress(last.0, last.1);
            }
            thread::sleep(Duration::from_millis(100));
        }
        wait = (wait * 2).min(Duration::from_secs(15));
    }
}

/// Stop a check there and wait until that computer confirms its end.
fn halt_check(place: &Place, job: &Job, maybe: bool) -> Finish {
    if !maybe {
        return open_end(Outcome::Stopped, true, "Stopped before it was sent.".into());
    }
    match end_check(place, &job.space, &job.id, FIRST) {
        Ok(finish) => received(place, finish),
        Err(fault) => open_end(
            Outcome::Interrupted,
            false,
            format!(
                "{} The stop is not confirmed. The check may still be running on {}, within its time limit.",
                fault.text(),
                place.name
            ),
        ),
    }
}

fn end_check(place: &Place, space: &str, job: &str, within: Duration) -> Tried<Finish> {
    let deadline = Instant::now() + within;
    let ask = Ask::Stop {
        space: space.to_owned(),
        job: job.to_owned(),
    };
    loop {
        match link::ask(place, &ask, BRIEF) {
            Ok((Answer::Done { finish }, _)) => return Ok(finish),
            Ok(_) => return Err(odd(place)),
            Err(fault) if fault.passing() && Instant::now() < deadline => {
                thread::sleep(Duration::from_secs(1));
            }
            Err(fault) => return Err(fault),
        }
    }
}

/// Run a check on another computer. The caller holds the copy's lock and has
/// written the check down.
pub(super) fn check(
    db: &Connection,
    place: &Place,
    dir: &Path,
    job: &Job,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Finish> {
    if let Err(e) = portable(&job.runner) {
        return Ok(runner::refused(&format!("{e} Nothing ran.")));
    }
    let stale = db
        .prepare("SELECT 1 FROM copies WHERE machine=? AND kind='space' AND id=? AND gone=1")?
        .exists(params![place.id, job.space])?;
    holds(db, place, "space", &job.space)?;
    let job = Job {
        fresh: stale,
        ..job.clone()
    };
    let end = attend(db, place, dir, &job, true, progress)?;
    let End::Done(finish) = end else {
        let reason = format!("{} did not take the check. Nothing ran.", place.name);
        return Ok(open_end(Outcome::Refused, true, reason));
    };
    if stale && finish.outcome != Outcome::Refused && finish.detail.ended {
        db.execute(
            "UPDATE copies SET gone=0 WHERE machine=? AND kind='space' AND id=?",
            params![place.id, job.space],
        )?;
    }
    Ok(finish)
}

/// Settle checks of this copy that another computer may still hold. Returns
/// the result to use instead of a new start, if there is one: the same check,
/// finished there meanwhile, or the reason why its end is still unknown.
pub(super) fn reclaim(
    db: &Connection,
    place: &Place,
    dir: &Path,
    space: &str,
    command: &str,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Option<i64>> {
    let open: Vec<(i64, String, String, i64, String)> = db
        .prepare(
            "SELECT id,unit,command,place,name FROM checks
             WHERE space=? AND settled=0 AND place IS NOT NULL ORDER BY id DESC",
        )?
        .query_map([space], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (row, unit, asked, machine, name) in open {
        let Ok(at) = known(db, machine) else {
            continue;
        };
        if asked == command && machine == place.id {
            let copy = space::load(db, space)?;
            let grant = runner::saved(db, copy.project)?;
            let check = grant
                .as_ref()
                .and_then(|g| g.runner.checks.iter().find(|c| c.name == name));
            if let (Some(grant), Some(check)) = (&grant, check) {
                let _ = fs::remove_file(dir.join("stop"));
                let job = Job::new(&unit, &copy, &grant.runner, check);
                if let End::Done(finish) = attend(db, &at, dir, &job, false, progress)? {
                    let use_it = !finish.detail.ended
                        || !matches!(finish.outcome, Outcome::Interrupted | Outcome::Refused);
                    runner::conclude(db, row, &unit, finish)?;
                    let _ = fs::remove_file(dir.join("stop"));
                    if use_it {
                        return Ok(Some(row));
                    }
                    continue;
                }
            }
        }
        match end_check(&at, space, &unit, Duration::ZERO) {
            Ok(finish) => {
                let mut finish = received(&at, finish);
                // Nobody asked for this end. It only makes room.
                if finish.outcome == Outcome::Stopped {
                    finish.outcome = Outcome::Interrupted;
                }
                runner::conclude(db, row, &unit, finish)?;
            }
            // One that waits elsewhere does not hold up this computer.
            Err(_) if machine != place.id => {}
            Err(fault) => {
                let reason = format!(
                    "{} It may still be running an earlier check of this copy.",
                    fault.text()
                );
                let finish = open_end(Outcome::Interrupted, false, reason);
                runner::conclude(db, row, &unit, finish)?;
                return Ok(Some(row));
            }
        }
    }
    Ok(None)
}

// -------------------------------------------------------------- whole runs

struct Trip {
    place: Place,
    trip: String,
    advisor: Option<Advisor>,
    reviewer: Option<Advisor>,
    since: i64,
    /// 0 until something was sent.
    seen: i64,
    view: Option<String>,
    stop: bool,
    note: String,
}

fn trip(db: &Connection, run: &str) -> Result<Option<Trip>> {
    let row = db
        .query_row(
            "SELECT machine,trip,advisor,reviewer,since,seen,view,stop,note FROM away WHERE run=?",
            [run],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            },
        )
        .optional()?;
    let Some((machine, trip, advisor, reviewer, since, seen, view, stop, note)) = row else {
        return Ok(None);
    };
    let who = |text: Option<String>| text.map(|t| serde_json::from_str(&t)).transpose();
    Ok(Some(Trip {
        place: find(db, machine)?.place,
        trip,
        advisor: who(advisor)?,
        reviewer: who(reviewer)?,
        since,
        seen,
        view,
        stop,
        note,
    }))
}

pub(super) fn is_away(db: &Connection, run: &str) -> Result<bool> {
    Ok(db
        .prepare("SELECT 1 FROM away WHERE run=?")?
        .exists([run])?)
}

/// Where a run is, and how it last stood there. A part has only the first.
pub(super) fn seen(db: &Connection, run: &Run) -> Result<Option<(Away, Option<RunView>)>> {
    let whole = run.whole.as_deref().unwrap_or(&run.id);
    let Some(trip) = trip(db, whole)? else {
        return Ok(None);
    };
    let away = Away {
        machine: trip.place.id,
        name: trip.place.name,
        since: trip.since,
        seen: trip.seen,
        note: trip.note,
    };
    let view = trip
        .view
        .filter(|_| run.whole.is_none())
        .and_then(|v| serde_json::from_str::<RunView>(&v).ok())
        .map(|view| RunView {
            away: Some(away.clone()),
            halting: view.halting || trip.stop,
            ..view
        });
    Ok(Some((away, view)))
}

/// A file beside a copy that is away. The ledger decides. The file only says
/// that it is worth asking.
const MARKER: &str = "away";

/// Whether another computer has the run of this copy now.
pub(super) fn elsewhere(space: &str) -> Result<bool> {
    let marker = space::dir(space)?.join(MARKER);
    if marker.symlink_metadata().is_err() {
        return Ok(false);
    }
    let away = super::ledger()?
        .prepare(
            "SELECT 1 FROM runs r JOIN away a ON a.run=coalesce(r.whole,r.id) WHERE r.space=?",
        )?
        .exists([space])?;
    if !away {
        let _ = fs::remove_file(marker);
    }
    Ok(away)
}

fn spaces(db: &Connection, run: &str) -> Result<Vec<String>> {
    parts::ids(db, run)?
        .into_iter()
        .chain([run.to_owned()])
        .map(|id| Ok(cycle::load(db, &id)?.space))
        .collect()
}

fn mark(spaces: &[String]) -> Result<()> {
    for id in spaces {
        File::options()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(space::dir(id)?.join(MARKER))?;
    }
    Ok(())
}

fn unmark(spaces: &[String]) {
    for dir in spaces.iter().filter_map(|id| space::dir(id).ok()) {
        let _ = fs::remove_file(dir.join(MARKER));
    }
}

/// One line in a run's journal.
fn jot(db: &Connection, run: &str, line: &str) -> Result<()> {
    db.execute(
        "INSERT INTO steps(run,seq,stage,summary,at)
         SELECT ?1,coalesce((SELECT max(seq) FROM steps WHERE run=?1),0)+1,
            (SELECT stage FROM runs WHERE id=?1),?2,?3",
        params![run, line, now()],
    )?;
    Ok(())
}

/// The one process that follows a run. `None` while another does.
fn follower(db: &Connection, run: &str) -> Result<Option<File>> {
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(space::dir(&cycle::load(db, run)?.space)?.join("follow.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(e.into()),
    }
}

/// An advisor another computer may use for a run. An API account there has
/// limits this computer cannot see, so only signed-in clients are used. An
/// automatic choice counts as everyone its policy lets it ask.
pub(super) fn fits(policy: &Policy, advisor: &Advisor) -> Result<()> {
    consult::check(advisor)?;
    race::check(policy)?;
    if policy
        .reach(advisor)
        .iter()
        .any(|a| a.client == Client::Agent)
    {
        return Err("An agent you added answers only on this computer.".into());
    }
    if policy
        .reach(advisor)
        .iter()
        .any(|a| a.client.metered().is_some())
    {
        return Err("A run on another computer uses a subscription signed in there or a model there. API accounts answer only on this computer.".into());
    }
    Ok(())
}

pub(super) fn send(
    db: &mut Connection,
    run: &str,
    machine: i64,
    advisor: Option<&Advisor>,
    reviewer: Option<&Advisor>,
    confirmed: bool,
    emit: &mut Emit,
) -> Result<RunView> {
    if !confirmed {
        return Err(
            "Confirm moving this run, with its project files, goal and records, to that computer."
                .into(),
        );
    }
    let place = known(db, machine)?;
    let found = cycle::load(db, run)?;
    for who in advisor.into_iter().chain(reviewer) {
        fits(&found.policy, who)?;
    }
    if found.whole.is_some() {
        return Err("This is one part of a larger goal. Send the whole instead.".into());
    }
    if matches!(found.state, RunState::Verified | RunState::Unverified) {
        return Err("This run has finished. There is nothing left to do elsewhere.".into());
    }
    if found.moving() {
        return Err(
            "This result is still being brought up to date here. Send it once its own checks run."
                .into(),
        );
    }
    roots(db, found.project)?;
    let copies = spaces(db, run)?;
    {
        let mut held = vec![];
        for copy in &copies {
            held.push(cycle::take(copy)?.ok_or(cycle::BUSY)?);
            if !runner::settle(db, copy)? {
                return Err(runner::UNCONFIRMED.into());
            }
        }
        mark(&copies)?;
        let json = |who: Option<&Advisor>| who.map(serde_json::to_string).transpose();
        let tx = db.transaction()?;
        tx.execute(
            "INSERT INTO away(run,machine,trip,advisor,reviewer,since,seen)
             VALUES(?,?,?,?,?,?,0)",
            params![
                run,
                machine,
                nonce()?,
                json(advisor)?,
                json(reviewer)?,
                now()
            ],
        )?;
        jot(&tx, run, &format!("Sent to {}.", place.name))?;
        tx.commit()?;
        // Someone who looked before the ledger knew may have cleared these.
        mark(&copies)?;
    }
    attend_run(db, run, PATIENCE, emit)
}

pub(super) fn follow(db: &mut Connection, run: &str, emit: &mut Emit) -> Result<RunView> {
    if !is_away(db, run)? {
        return cycle::view(db, run);
    }
    attend_run(db, run, PATIENCE, emit)
}

/// Keep the run here after all. Nothing of it started on the other computer.
fn stay(db: &mut Connection, run: &str, line: &str) -> Result<RunView> {
    let copies = spaces(db, run)?;
    let tx = db.transaction()?;
    tx.execute("DELETE FROM away WHERE run=?", [run])?;
    jot(&tx, run, line)?;
    tx.commit()?;
    unmark(&copies);
    cycle::view(db, run)
}

/// Keep what the other computer shows of a run, once it is about that run.
fn keep_view(
    db: &Connection,
    run: &str,
    view: RunView,
    from: &mut i64,
    emit: &mut Emit,
) -> Result<bool> {
    let own = cycle::load(db, run)?;
    let mut value = serde_json::to_value(&view)?;
    scrub(&mut value);
    let mut view: RunView = serde_json::from_value(value)?;
    if view.id != own.id {
        return Ok(false);
    }
    view.project = own.project;
    view.space = own.space;
    view.goal = own.goal;
    view.policy = own.policy;
    view.whole = None;
    view.delivered = None;
    view.pull = None;
    db.execute(
        "UPDATE away SET view=?,seen=?,note='' WHERE run=?",
        params![serde_json::to_string(&view)?, now(), run],
    )?;
    for step in view.journal.iter().filter(|s| s.seq > *from) {
        emit(Event::Stage {
            v: VERSION,
            run: run.to_owned(),
            stage: step.stage,
            say: cycle::aloud(&step.summary),
        });
    }
    *from = view.journal.last().map_or(*from, |s| s.seq.max(*from));
    Ok(true)
}

/// Text that cannot steer a terminal or reorder a line.
fn scrub(value: &mut serde_json::Value) {
    use serde_json::Value;
    match value {
        Value::String(text) if text.chars().any(hidden) => {
            *text = runner::readable(text.as_bytes());
        }
        Value::Array(items) => items.iter_mut().for_each(scrub),
        Value::Object(fields) => fields.values_mut().for_each(scrub),
        _ => {}
    }
}

/// Whether a send is known not to have left. These faults did not reach
/// Formation there with the run, unless that computer has already shown it.
fn never_left(db: &Connection, run: &str, put: bool, seen: i64, fault: &Fault) -> Result<bool> {
    let refused = matches!(fault, Fault::Shut(_) | Fault::Unreached(_) | Fault::Said(_));
    if !put || seen != 0 || !refused {
        return Ok(false);
    }
    Ok(db
        .prepare("SELECT 1 FROM away WHERE run=? AND view IS NULL")?
        .exists([run])?)
}

fn attend_run(
    db: &mut Connection,
    run: &str,
    patience: Duration,
    emit: &mut Emit,
) -> Result<RunView> {
    let Some(_one) = follower(db, run)? else {
        // Whoever follows it already will bring it back.
        return cycle::view(db, run);
    };
    let last = "SELECT coalesce(max(seq),0) FROM steps WHERE run=?";
    let mut from: i64 = db.query_row(last, [run], |r| r.get(0))?;
    let mut heard_at = Instant::now();
    let mut wait = Duration::from_secs(1);
    let mut absent = false;
    let mut told = false;
    // Whether that computer may have held this run before it is sent now.
    let mut before = None;
    'connect: loop {
        let Some(trip) = trip(db, run)? else {
            return cycle::view(db, run);
        };
        let name = trip.place.name.clone();
        if trip.stop && trip.seen == 0 {
            stay(db, run, &format!("Stopped before it was sent to {name}."))?;
            return cycle::halt(db, run, emit);
        }
        let stopped = |told: bool| trip.stop && !told;
        let place = match known(db, trip.place.id) {
            Ok(place) => place,
            Err(e) => return waiting(db, run, &e.to_string()),
        };
        let put = trip.seen == 0 || absent;
        let opened = if stopped(told) && !put {
            let ask = Ask::RunStop {
                run: run.to_owned(),
                trip: trip.trip.clone(),
            };
            match link::ask(&place, &ask, BRIEF) {
                Ok(_) => {
                    told = true;
                    heard_at = Instant::now();
                    continue 'connect;
                }
                Err(fault) => Err(fault),
            }
        } else if put {
            let (parcel, packs) = moved::pack(db, run, &trip.trip, &BTreeMap::new(), true)?;
            let held = holds(db, &place, "run", run)?;
            before.get_or_insert(held);
            // From here on that computer may have it.
            db.execute("UPDATE away SET seen=? WHERE run=?", params![now(), run])?;
            let ask = Ask::RunPut {
                parcel: Box::new(parcel),
                advisor: trip.advisor.clone(),
                reviewer: trip.reviewer.clone(),
            };
            link::open(&place, &ask, Feed::Blob(Arc::new(packs)))
        } else {
            let ask = Ask::RunFollow {
                run: run.to_owned(),
                trip: trip.trip.clone(),
            };
            link::open(&place, &ask, nothing())
        };
        let fault = match opened {
            Err(fault) => fault,
            Ok(mut link) => loop {
                match link.next(Duration::from_millis(500)) {
                    Ok(None) => {}
                    Ok(Some((Answer::Run { view, held, note }, _))) => {
                        heard_at = Instant::now();
                        wait = Duration::from_secs(1);
                        absent = false;
                        heard(db, &place)?;
                        if !keep_view(db, run, *view, &mut from, emit)? {
                            break odd(&place);
                        }
                        if !held {
                            drop(link);
                            match bring_back(db, run, &trip.trip, &place, &note) {
                                Ok(()) => return cycle::view(db, run),
                                Err(fault) => break fault,
                            }
                        }
                    }
                    Ok(Some((Answer::Absent, _))) => {
                        // It never arrived, or that computer lost it.
                        absent = true;
                        continue 'connect;
                    }
                    Ok(Some(_)) => break odd(&place),
                    Err(fault) => break fault,
                }
                let stop: bool = db
                    .query_row("SELECT stop FROM away WHERE run=?", [run], |r| r.get(0))
                    .optional()?
                    .unwrap_or(false);
                if stop && !told {
                    continue 'connect;
                }
            },
        };
        // A run that computer refuses before showing it leaves nothing behind,
        // but an earlier trip may have.
        if never_left(db, run, put, trip.seen, &fault)? {
            db.execute("UPDATE away SET seen=0 WHERE run=?", [run])?;
            if !fault.passing() || heard_at.elapsed() > FIRST.min(patience) {
                let mark = if before == Some(false) {
                    "DELETE FROM copies WHERE machine=? AND kind='run' AND id=?"
                } else {
                    "UPDATE copies SET gone=1 WHERE machine=? AND kind='run' AND id=?"
                };
                db.execute(mark, params![place.id, run])?;
                let line = format!("{} The run stayed on this computer.", fault.text());
                return stay(db, run, &line);
            }
        } else if !fault.passing() || heard_at.elapsed() > patience {
            return waiting(db, run, fault.text());
        } else {
            db.execute(
                "UPDATE away SET note=? WHERE run=?",
                params![fault.text(), run],
            )?;
        }
        thread::sleep(wait);
        wait = (wait * 2).min(Duration::from_secs(15));
    }
}

fn waiting(db: &Connection, run: &str, why: &str) -> Result<RunView> {
    db.execute("UPDATE away SET note=? WHERE run=?", params![why, run])?;
    cycle::view(db, run)
}

/// Take a run back once nothing there works on it.
fn bring_back(db: &mut Connection, run: &str, trip: &str, place: &Place, note: &str) -> Tried<()> {
    let bad = |e: Box<dyn std::error::Error>| {
        Fault::Said(format!(
            "The run on {} has ended and could not be brought back. {e}",
            place.name
        ))
    };
    let known = moved::known(db, run).map_err(bad)?;
    let ask = Ask::RunTake {
        run: run.to_owned(),
        trip: trip.to_owned(),
        known,
    };
    let (answer, packs) = link::ask(place, &ask, 10 * BRIEF)?;
    let Answer::Parcel { parcel } = answer else {
        return Err(odd(place));
    };
    if parcel.run != run || parcel.trip != trip {
        return Err(odd(place));
    }
    let note = if note.is_empty() {
        String::new()
    } else {
        link::sentence(note)
    };
    let copies = spaces(db, run).map_err(bad)?;
    moved::come_home(db, *parcel, &packs, place.id, &place.name, &note).map_err(bad)?;
    unmark(&copies);
    // Its copies there go with it. Until that is confirmed they are listed.
    let _ = db.execute(
        "UPDATE copies SET gone=1 WHERE machine=? AND kind='run' AND id=?",
        params![place.id, run],
    );
    for copy in &copies {
        let _ = outdated(db, copy);
    }
    clear(db, place, false);
    Ok(())
}

/// Ask a run on another computer to stop, and wait for its answer.
pub(super) fn halt(db: &mut Connection, run: &str, emit: &mut Emit) -> Result<RunView> {
    db.execute("UPDATE away SET stop=1 WHERE run=?", [run])?;
    // Whoever follows the run sees the request within a second.
    for _ in 0..100 {
        if follower(db, run)?.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(500));
    }
    if is_away(db, run)? {
        attend_run(db, run, FIRST, emit)?;
    }
    if is_away(db, run)?
        && let Some(trip) = trip(db, run)?
        && !trip.note.is_empty()
        && !trip.note.contains("stop")
    {
        let why = format!(
            "{} The stop is not confirmed. Follow the run to ask again.",
            trip.note
        );
        return waiting(db, run, &why);
    }
    cycle::view(db, run)
}

/// Go on here with a run as it was when it left.
pub(super) fn take_back(
    db: &mut Connection,
    run: &str,
    confirmed: bool,
    _emit: &mut Emit,
) -> Result<RunView> {
    let trip = trip(db, run)?.ok_or("This run is on this computer.")?;
    let name = trip.place.name.clone();
    if !confirmed {
        return Err(format!(
            "Confirm going on without what {name} did. Follow the run instead to bring that back."
        )
        .into());
    }
    let Some(_one) = follower(db, run)? else {
        return Err("Formation is following this run now. Stop it first.".into());
    };
    db.execute("UPDATE copies SET gone=1 WHERE kind='run' AND id=?", [run])?;
    if known(db, trip.place.id).is_ok() {
        clear(db, &trip.place, false);
    }
    let left = db
        .prepare("SELECT 1 FROM copies WHERE kind='run' AND id=?")?
        .exists([run])?;
    let line = if left {
        format!(
            "Taken back from {name} as it was when it left. {name} did not confirm that its copy ended, so it may still be working and using the subscription signed in there. It is asked again whenever Formation reaches it."
        )
    } else {
        format!("Taken back from {name} as it was when it left. {name} ended and removed its copy.")
    };
    stay(db, run, &line)
}

/// Whether queued work can go to another computer with these advisors.
pub(super) fn queueable(db: &Connection, item: i64) -> Result<()> {
    let (project, policy, advisor, reviewer) = queue::advisors(db, item)?;
    roots(db, project)?;
    fits(&policy, &advisor)?;
    reviewer.map_or(Ok(()), |who| fits(&policy, &who))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tools_that_are_the_same_everywhere_are_used_there() {
        let with = |root: &str| Runner {
            schema: RUNNER_SCHEMA.into(),
            roots: vec![format!("/nix/store/{}-tools", "a".repeat(32)), root.into()],
            path: vec![],
            env: Default::default(),
            files: Default::default(),
            modules: String::new(),
            checks: vec![],
        };
        assert!(portable(&with(&format!("/nix/store/{}-more", "b".repeat(32)))).is_ok());
        for root in [
            "/usr",
            "/home/someone/.rustup/toolchains/stable",
            "/home/someone/.local/share/formation/workbench/packages/formation-1-x",
        ] {
            assert!(valid_root(root) && portable(&with(root)).is_err(), "{root}");
        }
    }

    #[test]
    fn no_choice_can_reach_an_api_account_on_another_computer() {
        let who = |client, model: &str| Advisor {
            client,
            model: model.into(),
        };
        let auto = who(Client::Auto, "");
        let free = Policy::default();
        assert!(fits(&free, &auto).is_ok());
        assert!(fits(&free, &who(Client::Claude, "claude-haiku-5-5")).is_ok());
        assert!(fits(&free, &who(Client::AnthropicApi, "claude-haiku-5-5")).is_err());
        let mut named = Policy::default();
        named.choosing.among = vec![Client::Claude, Client::AnthropicApi];
        assert!(fits(&named, &auto).is_err());
        assert!(fits(&named, &who(Client::Claude, "claude-haiku-5-5")).is_ok());
        let mut fixed = Policy::default();
        fixed.choosing.fixed = vec![Fixed {
            request: "review".into(),
            advisor: who(Client::OpenaiApi, "gpt-6-luna"),
        }];
        assert!(fits(&fixed, &auto).is_err());
    }
}
