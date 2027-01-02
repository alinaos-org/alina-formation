//! Development runs: thirteen journaled stages from a goal to a verified
//! patch, inside one private copy.
//!
//! A run asks for proposals and decides nothing on their word. Evidence
//! choices, acceptance criteria, changes and reviews arrive as replies from a
//! person, a model or a recorded script. Formation validates each one against
//! the owner's policy, applies it to the copy and measures it with the owner's
//! granted checks. Only those checks can make a run verified. An opinion can
//! block a result and can never rescue a failed check.
//!
//! Criteria are frozen before any implementation is proposed. Their tests and
//! protected paths are closed to every later change, and the grant that
//! defines the checks is pinned, so an implementation cannot weaken what
//! measures it. Every transition is written to the ledger before the next
//! begins, so a lost worker resumes from the last one.
use super::{
    agents, attach, beside, looks, now, parts, questions, race, remote, repos,
    rules::{self, Rule},
    runner, searching, space, steady, tidy, used,
};
use crate::{Result, bench::*, protocol::nonce, snapshot};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const FINISHED: &str = "This run has finished.";
pub(super) const BUSY: &str = "This run is already working. Ask it to stop, or wait.";
const MISSING: &str = "That development run no longer exists.";
pub(super) const STOPPED: &str = "Stopped on request. Resume continues from here.";
pub(super) const NO_GRANT: &str = "This project's runner was removed. Save it again, then resume.";
const NONE_PASS: &str = "None of the granted checks passes on the untouched code, so no model was asked. Correct the checks, or leave out the tests that already fail, and start again. Or resume to go on anyway.";
pub(super) const NOT_WAITING: &str =
    "That request is no longer waiting for a reply. Read the run again.";
const OTHER_GRANT: &str = "The runner changed after the criteria were frozen. Restore it, then resume, or discard this run.";

/// Receives stage and progress events while a run works.
pub(super) type Emit<'a> = dyn FnMut(Event) + 'a;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Proposal {
    summary: String,
    edits: Vec<Edit>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Kept {
    pub head: String,
    pub files: Vec<Touched>,
    pub patch: String,
    pub sha256: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Rehearsed {
    pub check: String,
    pub outcome: Outcome,
    /// The full record, for its output.
    pub result: i64,
}

/// A run's working memory. Stored whole with every transition.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Memo {
    pub evidence: Vec<Excerpt>,
    pub criteria: Option<Criteria>,
    pub criteria_digest: String,
    pub criteria_tries: u32,
    pub runner_digest: String,
    /// What each granted check did on the untouched code, under one grant.
    pub rehearsed: Vec<Rehearsed>,
    pub rehearsed_digest: String,
    /// The owner was told that none of them passed there.
    pub warned: bool,
    /// The checkpoint holding the acceptance tests. Every attempt starts here.
    pub frozen: String,
    pub baseline: bool,
    pub protect: Vec<String>,
    pub ask: Option<Ask>,
    pub step: i64,
    pub pending: Option<Proposal>,
    pub author: String,
    pub summary: String,
    pub feedback: Vec<Feedback>,
    pub table: Vec<Row>,
    /// Granted checks outside the criteria, after the change being judged.
    pub beside: Vec<Aside>,
    /// How each page looked before and after the change being judged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sights: Vec<Sight>,
    /// Test files in the criteria that search the code instead of running it.
    pub searching: Vec<String>,
    /// Better tests were asked for once.
    pub urged: bool,
    /// Why the first tests were withdrawn, in the proposer's words. Once a run.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub withdrawn: String,
    /// The checkpoint whose files were already formatted.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tidied: String,
    /// Frozen paths that the last refused change named.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked: Vec<String>,
    pub opinions: Vec<Opinion>,
    pub authors: Vec<Author>,
    pub attempts: Vec<Attempt>,
    pub kept: Option<Kept>,
    pub delivered: Option<Delivered>,
    /// The pull request that holds this change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<Pull>,
    /// What on GitHub the goal came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    pub exchanges: Vec<Exchange>,
    /// Requests sent to a model. Counted before each one leaves.
    pub consults: u32,
    /// Who is being asked. Still set after a restart means the worker was
    /// lost with that request in flight.
    pub consulting: String,
    /// The step for which no route could be asked, and how often in a row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unasked: Option<(i64, usize)>,
    /// The step whose unsent requests were given back, and how many were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returned: Option<(i64, usize)>,
    /// The step that waits for a subscription to have room, and until when.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<(i64, i64)>,
    /// What a part should know about the goal it belongs to, or a whole
    /// about its finished parts. It follows the goal in every request.
    pub context: String,
    /// What the folders of its copy are, when it holds several repositories.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub places: String,
    /// The parts of a split goal, in order.
    pub portions: Vec<parts::Piece>,
    /// The owner agreed to the parts, now or in the policy.
    pub approved: bool,
    /// Every part is joined, and this run now checks the whole change.
    pub together: bool,
    /// Why this run was ended before it could finish, as a part of another.
    pub aside: String,
    /// When a shift began, less the time it was stopped or waited for its
    /// owner. 0 before then.
    pub began: i64,
    /// The first part of a shift's latest round.
    pub round: usize,
    /// A shift has nothing more to look for.
    pub dry: bool,
    /// The finished shift as it was before its owner left something out. It
    /// comes back if the rest does not pass.
    pub undo: Option<Box<Undo>>,
    /// The models that race for this goal, and which change is kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub racers: Vec<race::Entry>,
    /// The racer whose change the owner wants, before the race is over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wanted: Option<usize>,
    /// The model whose change this run makes in a race.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub entrant: String,
    /// Why this racer needs other tests, for whoever writes them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plea: Vec<Feedback>,
    /// The finished result this run was asked to change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revises: Option<Revision>,
    /// The finished result this run brings up to date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moving: Option<Moving>,
    /// The owner's rules files, as approved when this run began. Only a whole
    /// run holds them. Its parts and racers look here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
    /// Approved files that its commit no longer has.
    #[serde(default, skip_serializing_if = "none")]
    pub unruled: usize,
}

fn none(n: &usize) -> bool {
    *n == 0
}

/// A finished change on its way to a newer commit.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Moving {
    /// The change made again there, each checkpoint with its summary.
    pub steps: Vec<(String, String)>,
    /// The copy stands on them.
    pub placed: bool,
    /// The verified change without its line numbers.
    pub print: String,
    /// What reviewers said about it.
    pub opinions: Vec<Opinion>,
    pub authors: Vec<String>,
}

/// A finished result that a run starts from, as it was then. The run it came
/// from may be removed later.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Revision {
    /// That run, after every run it was itself asked to change.
    pub runs: Vec<String>,
    /// What was asked for up to then, oldest first.
    pub goals: Vec<String>,
    pub summary: String,
    /// What a branch would have held, at this copy's own checkpoints.
    pub commits: Vec<space::Commit>,
    /// Test files its criteria wrote.
    pub tests: Vec<String>,
    pub searching: Vec<String>,
    /// Test files in place at the start that this run then took lines from.
    pub rewrote: Vec<String>,
    #[serde(default)]
    pub how: From,
    /// The run's own goal is already among the goals.
    #[serde(default)]
    pub said: bool,
}

impl Revision {
    fn shown(&self) -> Revises {
        Revises {
            run: self.runs.last().cloned().unwrap_or_default(),
            goals: self.goals.clone(),
            summary: self.summary.clone(),
            how: self.how,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct Undo {
    pub memo: Memo,
    pub attempt: u32,
}

pub(super) struct Run {
    pub id: String,
    pub project: i64,
    pub space: String,
    pub goal: String,
    pub policy: Policy,
    pub script: Option<Script>,
    pub cursor: usize,
    pub state: RunState,
    pub stage: Stage,
    pub attempt: u32,
    pub memo: Memo,
    pub created: i64,
    pub updated: i64,
    /// Formation obtained the reply it is accepting from a client itself.
    /// Never stored.
    pub asked: bool,
    /// The run this one is a part of.
    pub whole: Option<String>,
}

impl Run {
    /// The goal as a request states it.
    pub(super) fn aim(&self) -> String {
        let mut aim = self.goal.clone();
        for more in [&self.memo.context, &self.memo.places] {
            if !more.is_empty() {
                aim.push_str("\n\n");
                aim.push_str(more);
            }
        }
        aim
    }

    /// Until when its open request waits for a subscription to have room.
    pub(super) fn until(&self) -> Option<i64> {
        let (step, at) = self.memo.until?;
        (step == self.memo.step).then_some(at)
    }

    /// The checkpoint where this run's own work begins.
    fn start<'a>(&'a self, copy: &'a Space) -> &'a str {
        let earlier = self.memo.revises.as_ref();
        earlier
            .and_then(|r| r.commits.last())
            .map_or(&copy.origin, |c| &c.head)
    }

    /// The change still has to be made again on the newer commit.
    pub(super) fn moving(&self) -> bool {
        self.memo.moving.as_ref().is_some_and(|m| !m.placed)
    }

    /// Whether this run starts from the files of a finished result.
    fn further(&self) -> bool {
        self.memo
            .revises
            .as_ref()
            .is_some_and(|r| r.how.is_change())
    }

    /// Where a check runs before this run changes anything.
    fn ground(&self) -> &'static str {
        if self.further() {
            "On the finished result"
        } else {
            "On the untouched code"
        }
    }
}

/// The rules a run follows. A part and a racer take those of the run they
/// belong to, which were settled when it began.
pub(super) fn rules(db: &Connection, id: &str) -> Result<Vec<Rule>> {
    let run = load(db, id)?;
    match &run.whole {
        Some(whole) => rules(db, whole),
        None => Ok(run.memo.rules),
    }
}

pub(super) fn load(db: &Connection, id: &str) -> Result<Run> {
    if !hex(id, &[32]) {
        return Err(MISSING.into());
    }
    type Text = (
        String,
        String,
        String,
        Option<String>,
        String,
        String,
        String,
    );
    let row: Option<(Text, [i64; 5], Option<String>)> = db
        .query_row(
            "SELECT space,goal,policy,script,state,stage,memo,project,cursor,attempt,created,updated,
                whole FROM runs WHERE id=?",
            [id],
            |r| {
                Ok((
                    (
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ),
                    [r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?],
                    r.get(12)?,
                ))
            },
        )
        .optional()?;
    let Some(((space, goal, policy, script, state, stage, memo), numbers, whole)) = row else {
        return Err(MISSING.into());
    };
    let [project, cursor, attempt, created, updated] = numbers;
    Ok(Run {
        id: id.to_owned(),
        project,
        space,
        goal,
        policy: serde_json::from_str(&policy)?,
        script: script.map(|s| serde_json::from_str(&s)).transpose()?,
        cursor: cursor as usize,
        asked: false,
        state: RunState::parse(&state).ok_or("Unknown run state.")?,
        stage: Stage::parse(&stage).ok_or("Unknown run stage.")?,
        attempt: attempt as u32,
        memo: serde_json::from_str(&memo)?,
        created,
        updated,
        whole,
    })
}

/// Write the run's whole state. With a note, also add one journal line for
/// the stage that did the work and tell whoever is listening.
pub(super) fn save(
    db: &mut Connection,
    run: &mut Run,
    note: Option<(Stage, &str)>,
    emit: &mut Emit,
) -> Result<()> {
    run.updated = now();
    if run.memo.began > 0 {
        run.memo.began += steady::settle(&run.id);
    }
    let tx = db.transaction()?;
    tx.execute(
        "UPDATE runs SET cursor=?,state=?,stage=?,attempt=?,memo=?,updated=? WHERE id=?",
        params![
            run.cursor as i64,
            run.state.code(),
            run.stage.code(),
            run.attempt,
            serde_json::to_string(&run.memo)?,
            run.updated,
            run.id
        ],
    )?;
    if let Some((stage, summary)) = note {
        tx.execute(
            "INSERT INTO steps(run,seq,stage,summary,at)
             SELECT ?1,coalesce(max(seq),0)+1,?2,?3,?4 FROM steps WHERE run=?1",
            params![run.id, stage.code(), summary, run.updated],
        )?;
    }
    tx.commit()?;
    if let Some((stage, summary)) = note {
        emit(Event::Stage {
            v: VERSION,
            run: run.id.clone(),
            stage,
            say: aloud(summary),
        });
    }
    Ok(())
}

/// A step as it is read aloud. A router puts the maker before a model's name,
/// as in `anthropic/claude-haiku-5.5`. The journal keeps the whole name.
pub(super) fn aloud(summary: &str) -> String {
    let own = |word| str::rsplit_once(word, '/').map_or(word, |(_, own)| own);
    summary.split(' ').map(own).collect::<Vec<_>>().join(" ")
}

fn journal(db: &Connection, id: &str) -> Result<Vec<Step>> {
    let mut q = db.prepare("SELECT seq,stage,summary,at FROM steps WHERE run=? ORDER BY seq")?;
    let rows = q
        .query_map([id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(seq, stage, summary, at)| {
            Ok(Step {
                seq,
                stage: Stage::parse(&stage).ok_or("Unknown run stage.")?,
                summary,
                at,
            })
        })
        .collect()
}

/// One driver per run. The lock ends with its process, so a lost worker
/// never blocks a resume.
pub(super) fn drive_lock(space: &str) -> Result<Option<File>> {
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(space::dir(space)?.join("drive.lock"))
        .map_err(|_| MISSING)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(e.into()),
    }
}

/// A stop request is a file beside the copy, so a driver can see it while
/// its ledger connection is busy with a check.
/// The same lock for a driver. A reader holds it for an instant to see if
/// anyone drives, so a short wait tells that apart from a real driver.
pub(super) fn take(space: &str) -> Result<Option<File>> {
    let mut found = drive_lock(space)?;
    for _ in 0..20 {
        if found.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
        found = drive_lock(space)?;
    }
    // Asked while the lock is held, so a run cannot leave in between.
    if found.is_some() && remote::elsewhere(space)? {
        return Err(
            "This run is on another computer. Follow it there, or take it back first.".into(),
        );
    }
    Ok(found)
}

pub(super) fn halt_file(space: &str) -> Result<PathBuf> {
    Ok(space::dir(space)?.join("halt"))
}

pub(super) fn halting(space: &str) -> bool {
    halt_file(space).is_ok_and(|p| p.symlink_metadata().is_ok())
}

pub(super) fn touch(path: &Path) -> std::io::Result<()> {
    File::options()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map(drop)
}

/// Whether a path is a test by the usual names. Tests kept inside another
/// file are known only when the criteria edited them.
fn holds_tests(path: &str) -> bool {
    let (folders, file) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = file.split('.').next().unwrap_or(file);
    folders.split('/').any(|f| {
        matches!(
            f,
            "test" | "tests" | "testing" | "spec" | "specs" | "__tests__"
        )
    }) || stem.starts_with("test_")
        || ["_test", "_tests", "_spec", "Test", "Tests"]
            .iter()
            .any(|end| stem.ends_with(end))
        || matches!(stem, "conftest" | "tests" | "test")
        || file.contains(".test.")
        || file.contains(".spec.")
}

/// The files of a patch that existed before it and lose lines in it.
fn losing(patch: &str) -> Vec<String> {
    let (mut found, mut path, mut within) = (vec![], None, false);
    // Git ends a path that has a space in it with a tab, and quotes one with
    // stranger characters. Inside a hunk no line starts with a letter.
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            (path, within) = (None, false);
        } else if line.starts_with("@@ ") {
            within = true;
        } else if within && line.starts_with('-') {
            found.extend(path.take());
        } else if !within && let Some(old) = line.strip_prefix("--- ") {
            let old = old.trim_end_matches('\t').trim_matches('"');
            path = old.strip_prefix("a/").map(str::to_owned);
        }
    }
    found
}

/// Test files from before this run that its kept change removes lines from.
pub(super) fn altered(db: &Connection, run: &Run) -> Result<Vec<String>> {
    let Some(kept) = &run.memo.kept else {
        return Ok(vec![]);
    };
    let mut losing = losing(&kept.patch);
    if let Some(earlier) = &run.memo.revises {
        for path in &earlier.rewrote {
            if !losing.contains(path) {
                losing.push(path.clone());
            }
        }
    }
    if losing.iter().all(|p| holds_tests(p)) {
        return Ok(losing);
    }
    let tests = written(db, run)?;
    losing.retain(|p| holds_tests(p) || tests.contains(p));
    Ok(losing)
}

/// Test files that the criteria behind a run's result wrote.
fn written(db: &Connection, run: &Run) -> Result<Vec<String>> {
    // The criteria's own edits are tests whatever their files are called.
    let edited = |memo: &Memo| -> Vec<String> {
        memo.criteria
            .iter()
            .flat_map(|c| &c.tests)
            .map(|e| e.path().to_owned())
            .collect()
    };
    let mut tests = edited(&run.memo);
    if let Some(earlier) = &run.memo.revises {
        tests.extend(earlier.tests.iter().cloned());
    }
    let parts: Vec<String> = db
        .prepare("SELECT id FROM runs WHERE whole=?")?
        .query_map([&run.id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for part in parts {
        tests.extend(edited(&load(db, &part)?.memo));
    }
    Ok(tests)
}

/// Test files behind the kept change that search the code instead of running
/// it, in this run and in the parts that are still in it.
fn searches(db: &Connection, run: &Run) -> Result<Vec<String>> {
    if run.memo.kept.is_none() {
        return Ok(vec![]);
    }
    let mut found = run.memo.searching.clone();
    if let Some(earlier) = &run.memo.revises {
        for path in &earlier.searching {
            if !found.contains(path) {
                found.push(path.clone());
            }
        }
    }
    for part in parts::joined(&run.memo) {
        for path in load(db, part)?.memo.searching {
            if !found.contains(&path) {
                found.push(path);
            }
        }
    }
    Ok(found)
}

fn view_of(db: &Connection, run: Run) -> Result<RunView> {
    let away = remote::seen(db, &run)?;
    if let Some((_, Some(there))) = away {
        return Ok(there);
    }
    let driven = (run.state == RunState::Working || !run.memo.consulting.is_empty())
        && drive_lock(&run.space)?.is_none();
    let current = parts::current(db, &run)?.map(Box::new);
    let (racers, racing) = race::views(db, &run)?;
    let active = (run.state == RunState::Working && driven)
        || current.as_ref().is_some_and(|c| c.active)
        || racing.iter().any(|r| r.active);
    let (asking, unconfirmed) = if driven {
        (run.memo.consulting.clone(), String::new())
    } else {
        (String::new(), run.memo.consulting.clone())
    };
    // A part's own request is the one that is open or uncertain.
    let (asking, unconfirmed) = match &current {
        Some(part) if asking.is_empty() && unconfirmed.is_empty() => {
            (part.asking.clone(), part.unconfirmed.clone())
        }
        _ => (asking, unconfirmed),
    };
    let (asking, unconfirmed) = if racing.is_empty() {
        (asking, unconfirmed)
    } else {
        let names = |of: fn(&RunView) -> &String| {
            let mut all: Vec<String> = racing.iter().map(of).cloned().collect();
            all.retain(|n| !n.is_empty());
            all.sort();
            all.dedup();
            together(&all)
        };
        // An uncertain request holds the race up only when nobody else can go
        // on and no change stands.
        let stuck =
            !racers.iter().any(Racer::stands) && racing.iter().all(|r| !r.unconfirmed.is_empty());
        let unconfirmed = if stuck {
            names(|r| &r.unconfirmed)
        } else {
            String::new()
        };
        (names(|r| &r.asking), unconfirmed)
    };
    let unfinished = repos::unfinished(db, &run.space, run.memo.delivered.as_ref())?;
    Ok(RunView {
        resumes: match run.state {
            RunState::Waiting if run.whole.is_none() => super::queue::resumes(db, &run.id)?,
            _ => None,
        },
        altered: altered(db, &run)?,
        searching: searches(db, &run)?,
        journal: journal(db, &run.id)?,
        halting: halting(&run.space)
            || current.as_ref().is_some_and(|c| c.halting)
            || !racing.is_empty() && racing.iter().all(|r| r.halting),
        consults: run.memo.consults + parts::spent(db, &run.id)?,
        parts: parts::views(db, &run)?,
        racers,
        current,
        asking,
        unconfirmed,
        branch: if let Some(cut) = &unfinished {
            cut.branch.clone()
        } else if run.state == RunState::Verified && run.whole.is_none() {
            branch_for(&run.goal, &run.id)
        } else {
            String::new()
        },
        lands: match &run.memo.kept {
            Some(kept) => repos::lands(&repos::members(db, &run.space)?, &kept.files),
            None => vec![],
        },
        unfinished,
        delivered: run.memo.delivered,
        pull: run.memo.pull,
        origin: run.memo.origin,
        whole: run.whole,
        id: run.id,
        project: run.project,
        space: run.space,
        goal: run.goal,
        state: run.state,
        stage: run.stage,
        attempt: run.attempt,
        policy: run.policy,
        simulated: run.script.is_some(),
        active,
        ask: (run.state == RunState::Waiting)
            .then_some(run.memo.ask)
            .flatten()
            .map(Box::new),
        step: run.memo.step,
        criteria: run.memo.criteria.map(Box::new),
        criteria_digest: run.memo.criteria_digest,
        table: run.memo.table,
        beside: run.memo.beside,
        sights: run.memo.sights,
        created: run.created,
        updated: run.updated,
        away: away.map(|(away, _)| away),
        revises: run.memo.revises.as_ref().map(Revision::shown),
        rules: run.memo.rules.iter().map(Rule::shown).collect(),
    })
}

pub(super) fn view(db: &Connection, id: &str) -> Result<RunView> {
    view_of(db, load(db, id)?)
}

pub(super) fn list(db: &Connection, project: i64) -> Result<Vec<RunBrief>> {
    let mut q = db.prepare(
        "SELECT id,goal,state,stage,script IS NOT NULL,updated FROM runs
         WHERE project=? AND whole IS NULL ORDER BY updated DESC,rowid DESC LIMIT 100",
    )?;
    let rows = q
        .query_map([project], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, bool>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(id, goal, state, stage, simulated, updated)| {
            Ok(RunBrief {
                id,
                goal,
                state: RunState::parse(&state).ok_or("Unknown run state.")?,
                stage: Stage::parse(&stage).ok_or("Unknown run stage.")?,
                simulated,
                updated,
            })
        })
        .collect()
}

/// One run for a list that spans projects.
pub(super) fn hit(db: &Connection, id: &str) -> Result<Hit> {
    let run = load(db, id)?;
    Ok(Hit {
        project: run.project,
        name: super::queue::named(run.project),
        branch: run.memo.delivered.map_or_else(String::new, |d| d.branch),
        why: String::new(),
        run: RunBrief {
            id: run.id,
            goal: run.goal,
            state: run.state,
            stage: run.stage,
            simulated: run.script.is_some(),
            updated: run.updated,
        },
    })
}

/// What was asked and how it ended, for runs that asked a real model.
#[derive(Clone)]
pub(super) struct History {
    pub exchanges: Vec<Exchange>,
    pub authors: Vec<Author>,
    pub attempts: Vec<Attempt>,
}

pub(super) fn histories(db: &Connection, project: i64, days: i64) -> Result<Vec<History>> {
    let ids = db
        .prepare(
            "SELECT id FROM runs WHERE project=? AND script IS NULL
                AND updated>=unixepoch()-?*86400
             ORDER BY updated DESC,rowid DESC LIMIT 1000",
        )?
        .query_map([project, days], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    ids.iter()
        .map(|id| {
            let mut memo = load(db, id)?.memo;
            // Nobody wrote anything for a change that was only moved.
            if memo.moving.is_some() {
                memo.attempts.clear();
            }
            // The parts taken together answer no request for a change.
            if memo.together && !memo.attempts.is_empty() {
                memo.attempts.remove(0);
            }
            Ok(History {
                exchanges: memo.exchanges,
                authors: memo.authors,
                attempts: memo.attempts,
            })
        })
        .collect()
}

/// True while a development run owns this copy.
pub(super) fn owns(db: &Connection, space: &str) -> Result<bool> {
    Ok(db
        .prepare("SELECT 1 FROM runs WHERE space=?")?
        .exists([space])?)
}

pub(super) fn begin(
    db: &mut Connection,
    project: i64,
    goal: &str,
    policy: Policy,
    script: Option<Script>,
    origin: Option<Origin>,
    emit: &mut Emit,
) -> Result<RunView> {
    let id = open(db, project, goal, policy, script, origin)?;
    start(db, &id, emit)
}

/// Take a new run as far as it goes without anyone's reply.
pub(super) fn start(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<RunView> {
    drive(db, id, emit)?;
    view(db, id)
}

/// Write down a new run in its private copy. Nothing works on it yet.
pub(super) fn open(
    db: &mut Connection,
    project: i64,
    goal: &str,
    mut policy: Policy,
    script: Option<Script>,
    origin: Option<Origin>,
) -> Result<String> {
    if !valid_goal(goal) {
        return Err("Describe the goal in up to 4000 plain characters.".into());
    }
    if origin.as_ref().is_some_and(|o| !o.valid()) {
        return Err("Formation cannot use what this goal says it came from.".into());
    }
    // A racer is known by the exact name that will be on its replies.
    for racer in &mut policy.race {
        *racer = agents::full(db, racer)?;
    }
    startable(db, project, &policy, script.as_ref())?;
    race::room(db, project, &policy)?;
    // Checks that failed are mended where they failed.
    let base = match &origin {
        Some(Origin::Checks { commit, .. }) => Some(commit.clone()),
        _ => None,
    };
    let memo = match origin {
        None => "{}".to_owned(),
        origin => serde_json::to_string(&Memo {
            origin,
            ..Memo::default()
        })?,
    };
    let copy = space::open(db, project, base)?;
    let id = nonce()?;
    enter(
        db, &id, project, &copy.id, goal, &policy, script, &memo, None,
    )?;
    Ok(id)
}

/// Whether a run may start with this policy and script.
fn startable(
    db: &Connection,
    project: i64,
    policy: &Policy,
    script: Option<&Script>,
) -> Result<()> {
    validate_policy(policy)?;
    let policy = &rules::bounded(db, project, policy)?;
    validate_policy(policy)?;
    policy.seen_by([])?;
    attach::check(policy)?;
    if script.is_some() && !policy.race.is_empty() {
        return Err("A race asks models, so it cannot take recorded replies.".into());
    }
    if let Some(script) = script
        && (script.schema != SCRIPT_SCHEMA
            || script.replies.len() > 64
            || script.parts.len() > MAX_SPLIT
            || script.parts.iter().any(|p| p.len() > 64)
            || !script
                .parts
                .iter()
                .flatten()
                .chain(&script.replies)
                .all(|r| valid_label(&r.by)))
    {
        return Err("Unknown script format.".into());
    }
    let Some((_, checks)) = runner::grant(db, project)? else {
        return Err("Save a runner for this project before starting a run.".into());
    };
    granting(policy, &checks)
}

/// Ask for changes to a verified change. A new run follows the finished one
/// in a copy of its own, so its patch and its branch hold both and the
/// finished one stays as it is. That is also why nobody has to choose between
/// them before the new one has passed.
pub(super) fn revise(
    db: &mut Connection,
    id: &str,
    note: &str,
    policy: Option<Policy>,
    script: Option<Script>,
    emit: &mut Emit,
) -> Result<RunView> {
    let new = reopen(db, id, note, policy, script)?;
    start(db, &new, emit)
}

/// The project of a finished run that this policy may change further.
pub(super) fn revisable(db: &Connection, id: &str, policy: Option<&Policy>) -> Result<i64> {
    let run = load(db, id)?;
    if run.whole.is_some() {
        return Err("This is one part of a larger goal. Ask for changes to the whole.".into());
    }
    if remote::is_away(db, id)? {
        return Err("Another computer has this run. Take it back first.".into());
    }
    if run.state != RunState::Verified || run.memo.kept.is_none() {
        return Err("Only a verified change can be changed further. Start a new run.".into());
    }
    if policy.is_some_and(|p| p.parts > 0 || p.shift.is_some()) {
        return Err("Changes to a finished result are made in one piece.".into());
    }
    repos::current(db, &space::load(db, &run.space)?)?;
    Ok(run.project)
}

/// Make the run that changes a finished one, without advancing it.
pub(super) fn reopen(
    db: &mut Connection,
    id: &str,
    note: &str,
    policy: Option<Policy>,
    script: Option<Script>,
) -> Result<String> {
    if !valid_goal(note) {
        return Err("Say what to change in up to 4000 plain characters.".into());
    }
    revisable(db, id, policy.as_ref())?;
    let new = {
        let Some(_driver) = take(&load(db, id)?.space)? else {
            return Err(BUSY.into());
        };
        revisable(db, id, policy.as_ref())?;
        let run = load(db, id)?;
        let kept = run.memo.kept.as_ref().ok_or("No change was kept.")?;
        let policy = policy.unwrap_or_else(|| run.policy.single());
        startable(db, run.project, &policy, script.as_ref())?;
        let earlier = run.memo.revises.as_ref();
        let mut commits = commits(&run)?;
        let steps: Vec<(String, String)> = commits
            .iter()
            .map(|c| {
                let title = c.message.lines().next().unwrap_or_default();
                (c.head.clone(), title.to_owned())
            })
            .collect();
        let mut goals = earlier.map(|r| r.goals.clone()).unwrap_or_default();
        if run.policy.shift.is_some() {
            // What a shift was told to look for is not what it has to keep.
            goals.extend(parts::goals(&run.memo));
        } else if !earlier.is_some_and(|r| r.said) {
            goals.push(run.goal.clone());
        }
        let files: Vec<&str> = kept.files.iter().map(|f| f.path.as_str()).collect();
        let context = format!(
            "This asks for changes to a finished result. The files already hold that result. Do what is asked now, and keep what was asked before unless the two disagree.\nAsked before:{}\nWhat was done: {}\nFiles it changed: {}{}",
            parts::numbered(goals.iter().map(String::as_str).enumerate()),
            run.memo.summary,
            files[..files.len().min(MAX_EVIDENCE_FILES)].join(", "),
            match files.len().saturating_sub(MAX_EVIDENCE_FILES) {
                0 => String::new(),
                more => format!(" and {more} more"),
            },
        );
        let mut runs = earlier.map(|r| r.runs.clone()).unwrap_or_default();
        runs.push(run.id.clone());
        let revision = Revision {
            runs,
            goals,
            summary: run.memo.summary.clone(),
            commits: vec![],
            tests: written(db, &run)?,
            searching: searches(db, &run)?,
            rewrote: vec![],
            how: From::Change,
            said: false,
        };
        let (new, copy) = (nonce()?, nonce()?);
        for (commit, head) in commits
            .iter_mut()
            .zip(space::follow(db, &run.space, &copy, &steps)?)
        {
            commit.head = head;
        }
        let memo = Memo {
            context,
            revises: Some(Revision {
                commits,
                ..revision
            }),
            origin: run.memo.origin.clone(),
            ..Memo::default()
        };
        let memo = serde_json::to_string(&memo)?;
        enter(
            db,
            &new,
            run.project,
            &copy,
            note,
            &policy,
            script,
            &memo,
            None,
        )?;
        new
    };
    Ok(new)
}

/// What a run that puts a finished one on a newer commit keeps of it.
fn carried(db: &Connection, run: &Run, how: From) -> Result<Revision> {
    let earlier = run.memo.revises.as_ref();
    let mut runs = earlier.map(|r| r.runs.clone()).unwrap_or_default();
    runs.push(run.id.clone());
    let mut goals = earlier.map(|r| r.goals.clone()).unwrap_or_default();
    let shift = run.policy.shift.is_some();
    if shift {
        goals.extend(parts::goals(&run.memo));
    }
    Ok(Revision {
        runs,
        goals,
        summary: run.memo.summary.clone(),
        commits: vec![],
        tests: written(db, run)?,
        searching: searches(db, run)?,
        rewrote: earlier.map(|r| r.rewrote.clone()).unwrap_or_default(),
        how,
        said: shift || earlier.is_some_and(|r| r.said),
    })
}

/// A patch without what only says where its lines are.
fn print(patch: &str) -> String {
    let lines = patch.lines().filter(|l| !l.starts_with("index "));
    let bare: Vec<&str> = lines
        .map(|l| if l.starts_with("@@ ") { "@@" } else { l })
        .collect();
    snapshot::hash(bare.join("\n").as_bytes())
}

/// Make the run that brings a finished one to the commit the checkout is at
/// now, without advancing it. The change is made again there by Git alone.
pub(super) fn refresh(db: &mut Connection, id: &str) -> Result<String> {
    revisable(db, id, None)?;
    let Some(_driver) = take(&load(db, id)?.space)? else {
        return Err(BUSY.into());
    };
    revisable(db, id, None)?;
    let run = load(db, id)?;
    let kept = run.memo.kept.as_ref().ok_or("No change was kept.")?;
    let policy = run.policy.single();
    startable(db, run.project, &policy, None)?;
    if let Some((_, checks)) = runner::grant(db, run.project)?
        && let Some(gone) = run
            .memo
            .table
            .iter()
            .find(|r| !checks.iter().any(|c| c.name == r.check))
    {
        return Err(format!(
            "The project's runner no longer has the check {}, which this result has to pass.",
            gone.check
        )
        .into());
    }
    let revision = carried(db, &run, From::Move)?;
    let before = commits(&run)?;
    let title = |c: &space::Commit| c.message.lines().next().unwrap_or_default().to_owned();
    let steps: Vec<_> = before.iter().map(|c| (c.head.clone(), title(c))).collect();
    let (copy, heads) = match space::onto(db, &run.space, &steps)? {
        space::Moved::Ready(copy, heads) => (copy, heads),
        space::Moved::Still => {
            return Err(STANDS.into());
        }
        space::Moved::Clash(file) => {
            let why = format!(
                "The project's newer code changes the same place{} as this result. {CLASHES}",
                if file.is_empty() {
                    String::new()
                } else {
                    format!(" in {file}")
                }
            );
            // A session that asked reads this in the run's status.
            let mut run = run;
            save(db, &mut run, Some((Stage::Prepare, &why)), &mut |_| {})?;
            return Err(why.into());
        }
    };
    let there: Vec<space::Commit> = before
        .into_iter()
        .zip(heads)
        .filter_map(|(c, head)| head.map(|head| space::Commit { head, ..c }))
        .collect();
    if there.is_empty() {
        space::close(db, &copy.id, true)?;
        return Err(HOLDS.into());
    }
    let opinions = run.memo.opinions.iter();
    let mut authors: Vec<String> = parts::wrote(&run).map(str::to_owned).collect();
    authors.sort();
    authors.dedup();
    let moving = Moving {
        steps: there.iter().map(|c| (c.head.clone(), title(c))).collect(),
        placed: false,
        print: print(&kept.patch),
        opinions: opinions
            .filter(|o| o.attempt == run.attempt)
            .map(|o| Opinion {
                attempt: 1,
                ..o.clone()
            })
            .collect(),
        authors,
    };
    let memo = Memo {
        origin: run.memo.origin.clone(),
        evidence: run.memo.evidence.clone(),
        criteria: run.memo.criteria.clone(),
        criteria_digest: run.memo.criteria_digest.clone(),
        protect: run.memo.protect.clone(),
        searching: run.memo.searching.clone(),
        context: run.memo.context.clone(),
        author: run.memo.author.clone(),
        summary: run.memo.summary.clone(),
        baseline: true,
        table: run
            .memo
            .table
            .iter()
            .map(|r| Row {
                check: r.check.clone(),
                expected_before: Before::Any,
                before: None,
                after: None,
                before_millis: None,
                after_millis: None,
                before_result: None,
                after_result: None,
            })
            .collect(),
        revises: Some(Revision {
            commits: there,
            ..revision
        }),
        moving: Some(moving),
        ..Memo::default()
    };
    let new = nonce()?;
    enter(
        db,
        &new,
        run.project,
        &copy.id,
        &run.goal,
        &policy,
        run.script.as_ref().map(|s| Script {
            schema: s.schema.clone(),
            replies: vec![],
            parts: vec![],
        }),
        &serde_json::to_string(&memo)?,
        None,
    )?;
    Ok(new)
}

/// Stand on the change, now that every check ran on the newer commit alone.
fn place(db: &mut Connection, run: &mut Run) -> Result<()> {
    let Some(moving) = &mut run.memo.moving else {
        return Ok(());
    };
    space::stand(db, &run.space, &moving.steps)?;
    moving.placed = true;
    run.memo.frozen = space::load(db, &run.space)?.head;
    for row in &mut run.memo.table {
        if let Some(seen) = run.memo.rehearsed.iter().find(|r| r.check == row.check) {
            row.before = Some(seen.outcome);
            row.before_millis = Some(runner::record(db, seen.result)?.detail.millis);
            row.before_result = Some(seen.result);
        }
    }
    run.attempt = 1;
    run.stage = Stage::Test;
    Ok(())
}

/// The most of an earlier patch that a request shows.
const MAX_SEEN: usize = 64 * 1024;

/// Make a run that does a finished one's goal again on the commit the
/// checkout is at now. Its requests show what was done before.
pub(super) fn redo(
    db: &mut Connection,
    id: &str,
    policy: Option<Policy>,
    script: Option<Script>,
) -> Result<String> {
    revisable(db, id, policy.as_ref())?;
    let run = load(db, id)?;
    let kept = run.memo.kept.as_ref().ok_or("No change was kept.")?;
    let policy = policy.unwrap_or_else(|| run.policy.single());
    startable(db, run.project, &policy, script.as_ref())?;
    let revision = carried(db, &run, From::Redo)?;
    let mut context = String::from(
        "This was done before, on an older commit of this project. The project has changed since, and the earlier change no longer fits. Do it again on the files as they are now, and keep what the project has gained.",
    );
    if !revision.goals.is_empty() {
        context.push_str("\nAsked for along with it:");
        context.push_str(&parts::numbered(
            revision.goals.iter().map(String::as_str).enumerate(),
        ));
    }
    context.push_str(&format!("\nWhat was done then: {}", run.memo.summary));
    if kept.patch.len() <= MAX_SEEN {
        context.push_str(&format!("\nThe earlier change:\n{}", kept.patch));
    } else {
        let files: Vec<&str> = kept.files.iter().map(|f| f.path.as_str()).collect();
        context.push_str(&format!(
            "\nFiles it changed: {}",
            files[..files.len().min(MAX_EVIDENCE_FILES)].join(", ")
        ));
    }
    let memo = serde_json::to_string(&Memo {
        context,
        revises: Some(revision),
        origin: run.memo.origin.clone(),
        ..Memo::default()
    })?;
    let copy = space::open(db, run.project, None)?;
    let new = nonce()?;
    enter(
        db,
        &new,
        run.project,
        &copy.id,
        &run.goal,
        &policy,
        script,
        &memo,
        None,
    )?;
    Ok(new)
}

/// A check the owner requires has to be one the runner grants.
pub(super) fn granting(policy: &Policy, checks: &[Granted]) -> Result<()> {
    match policy
        .must
        .iter()
        .find(|m| !checks.iter().any(|c| c.name == **m))
    {
        Some(unknown) => Err(format!("The project's runner has no check named {unknown}.").into()),
        None => Ok(()),
    }
}

/// Write down a new run in a copy opened for it. The copy goes if that fails.
#[allow(clippy::too_many_arguments)]
pub(super) fn enter(
    db: &mut Connection,
    id: &str,
    project: i64,
    space: &str,
    goal: &str,
    policy: &Policy,
    script: Option<Script>,
    memo: &str,
    part: Option<(&str, u32)>,
) -> Result<()> {
    let first = Stage::Understand;
    enter_at(
        db, id, project, space, goal, policy, script, memo, part, first,
    )
}

/// The same, for a run whose first stages were done by another.
#[allow(clippy::too_many_arguments)]
pub(super) fn enter_at(
    db: &mut Connection,
    id: &str,
    project: i64,
    space: &str,
    goal: &str,
    policy: &Policy,
    script: Option<Script>,
    memo: &str,
    part: Option<(&str, u32)>,
    stage: Stage,
) -> Result<()> {
    let ready = (|| -> Result<(String, String)> {
        let copy = space::load(db, space)?;
        let mut memo: Memo = serde_json::from_str(memo)?;
        let mut policy = policy.clone();
        // What the whole run has, its parts were given.
        if part.is_none() {
            policy = rules::bounded(db, project, &policy)?;
            validate_policy(&policy)?;
            (memo.rules, memo.unruled) = rules::at(db, &copy)?;
        }
        let policy = serde_json::to_string(&repos::bound(&copy.members, &policy)?)?;
        memo.places = match part.filter(|_| copy.members.is_empty()) {
            // On another computer only the whole knows what its folders are.
            Some((whole, _)) => load(db, whole)?.memo.places,
            None => repos::told(&copy.members),
        };
        Ok((policy, serde_json::to_string(&memo)?))
    })();
    let (policy, memo) = match ready {
        Ok(ready) => ready,
        Err(e) => {
            let _ = space::close(db, space, true);
            return Err(e);
        }
    };
    let saved = db.execute(
        "INSERT INTO runs(id,project,space,goal,policy,script,state,stage,memo,created,updated,
            whole,part)
         VALUES(?1,?2,?3,?4,?5,?6,'working',?11,?7,?8,?8,?9,?10)",
        params![
            id,
            project,
            space,
            goal,
            policy,
            script.map(|s| serde_json::to_string(&s)).transpose()?,
            memo,
            now(),
            part.map(|p| p.0),
            part.map(|p| p.1),
            stage.code()
        ],
    );
    if let Err(e) = saved {
        let _ = space::close(db, space, true);
        return Err(e.into());
    }
    Ok(())
}

const PROTECTED: &str = "It touches a path the frozen criteria protect.";
const DECLINED: &str = "The proposer declined.";

/// Why a change is outside the owner's policy or the frozen criteria.
/// `None` when it is allowed.
fn objection(policy: &Policy, protect: &[String], edits: &[Edit]) -> Option<String> {
    if edits.is_empty() || edits.len() > policy.max_files as usize {
        return Some(format!(
            "It changes {} files. This run allows 1 to {}.",
            edits.len(),
            policy.max_files
        ));
    }
    let bytes: usize = edits.iter().flat_map(Edit::texts).map(str::len).sum();
    if bytes > policy.max_bytes as usize {
        return Some(format!(
            "It writes {bytes} bytes. This run allows {}.",
            policy.max_bytes
        ));
    }
    for edit in edits {
        let path = edit.path();
        if protect.iter().any(|rule| covers(rule, path)) {
            return Some(PROTECTED.into());
        }
        if let Some(reason) = barred(policy, path) {
            return Some(reason.into());
        }
    }
    None
}

/// Why the owner lets nobody write this path, in a change or in a test.
fn barred(policy: &Policy, path: &str) -> Option<&'static str> {
    if policy.deny.iter().any(|rule| covers(rule, path)) {
        return Some("It touches a path the owner's policy closes.");
    }
    if !policy.allow.is_empty() && !policy.allow.iter().any(|rule| covers(rule, path)) {
        return Some("It touches a path outside the owner's allowed folders.");
    }
    None
}

fn bounds(policy: &Policy) -> Bounds {
    Bounds {
        allow: policy.allow.clone(),
        deny: policy.deny.clone(),
    }
}

/// Close the current attempt without a result and queue the reason for the
/// next proposer.
fn refuse(run: &mut Run, reason: String) {
    run.memo.attempts.push(Attempt {
        attempt: run.attempt,
        by: run.memo.author.clone(),
        summary: run.memo.summary.clone(),
        checkpoint: None,
        standing: Standing::Refused,
        reason: reason.clone(),
        table: vec![],
    });
    run.memo.feedback = vec![Feedback {
        kind: "refused".into(),
        name: "change".into(),
        detail: reason,
        output: String::new(),
    }];
    run.memo.pending = None;
    run.stage = Stage::Correct;
}

/// A patch that cannot be shown refuses the attempt, and `None` says so. Any
/// other failure is returned and never charged to the attempt.
pub(super) fn patched<T>(run: &mut Run, got: Result<T>) -> Result<Option<T>> {
    match got {
        Ok(value) => Ok(Some(value)),
        Err(e) => {
            let unfit = e.downcast::<space::Unfit>()?;
            refuse(run, unfit.to_string());
            Ok(None)
        }
    }
}

/// The journal line for an attempt whose patch could not be kept.
fn unshown(run: &Run) -> String {
    format!(
        "Refused attempt {}. Its patch is not UTF-8 text.",
        run.attempt
    )
}

/// A model's own words, cut to something a record can hold.
fn shown(text: &str) -> String {
    text.chars().filter(|c| !hidden(*c)).take(500).collect()
}

pub(super) fn plain(text: &str, limit: usize) -> bool {
    text.len() <= limit && !text.chars().any(|c| hidden(c) && c != '\n')
}

/// The evidence for the named files, each read and counted once, in the
/// order first named, and the files that could not be shown. One sound file
/// or picture among them must not cost the reply. `read` gives nothing for
/// such a file.
pub(super) fn gather(
    paths: Vec<String>,
    mut read: impl FnMut(String) -> Result<Option<Excerpt>>,
) -> Result<(Vec<Excerpt>, Vec<String>)> {
    let (mut evidence, mut without, mut total) = (Vec::<Excerpt>::new(), vec![], 0);
    for path in paths {
        if evidence.iter().any(|e| e.path == path) || without.contains(&path) {
            continue;
        }
        match read(path.clone())? {
            Some(excerpt) if total + excerpt.text.len() <= MAX_EVIDENCE_BYTES => {
                total += excerpt.text.len();
                evidence.push(excerpt);
            }
            _ => without.push(path),
        }
    }
    if evidence.is_empty() && !without.is_empty() {
        return Err("None of those files can be shown. Each is missing, larger than 512 KiB or not UTF-8 text.".into());
    }
    Ok((evidence, without))
}

/// Accept one reply to the waiting request. An error leaves the stored run
/// as it was, still waiting.
fn accept(db: &mut Connection, run: &mut Run, reply: Reply, emit: &mut Emit) -> Result<()> {
    if run.state != RunState::Waiting || reply.step != run.memo.step {
        return Err(NOT_WAITING.into());
    }
    if !valid_label(&reply.by) {
        return Err("Say who is answering in up to 80 plain characters.".into());
    }
    let ask = run
        .memo
        .ask
        .clone()
        .ok_or("This run has no open request.")?;
    if let Some(why) = race::stranger(run, &ask, &reply.by) {
        return Err(why.into());
    }
    let did = run.stage;
    let author = Author {
        step: reply.step,
        request: ask.code().into(),
        by: reply.by.clone(),
        asked: run.asked,
    };
    // Any reply settles a model request that was lost in flight.
    run.memo.consulting.clear();
    let note = match (&ask, reply.answer) {
        (Ask::Evidence { .. }, Answer::Evidence { paths }) => {
            if paths.len() > MAX_EVIDENCE_FILES {
                return Err("Choose at most 24 files as evidence.".into());
            }
            let (evidence, without) =
                gather(paths, |path| match space::read(db, &run.space, path) {
                    Ok(View::Source {
                        path, text, sha256, ..
                    }) => Ok(Some(Excerpt { path, text, sha256 })),
                    Ok(_) => Ok(None),
                    Err(e)
                        if [space::ABSENT, space::NOT_TEXT].contains(&e.to_string().as_str()) =>
                    {
                        Ok(None)
                    }
                    Err(e) => Err(e),
                })?;
            let checks = granted(db, run)?;
            let mut note = format!(
                "Read {} as evidence.",
                count(evidence.len(), "file", "files")
            );
            if !without.is_empty() {
                let shown: Vec<String> = without.iter().take(3).map(|p| shown(p)).collect();
                note += &format!(
                    " Left out {}{}, which {} missing, too large or not text.",
                    shown.join(", "),
                    match without.len().saturating_sub(3) {
                        0 => String::new(),
                        n => format!(" and {n} more"),
                    },
                    if without.len() == 1 { "is" } else { "are" }
                );
            }
            run.memo.evidence = evidence.clone();
            run.memo.ask = Some(if run.policy.shift.is_some() {
                let (seen, digest) = parts::standing(db, run, run.memo.portions.len())?;
                // Other work may have begun since the files were chosen.
                run.memo.context = parts::outlook(db, run)?;
                Ask::Survey {
                    goal: run.aim(),
                    evidence,
                    checks: known(db, run, &seen, &digest)?,
                    signs: space::signs(db, &run.space)?,
                    most: parts::room(db, run)?,
                    bounds: bounds(&run.policy),
                }
            } else if run.policy.parts > 0 {
                Ask::Split {
                    goal: run.aim(),
                    evidence,
                    checks,
                    most: run.policy.parts,
                    bounds: bounds(&run.policy),
                }
            } else {
                Ask::Criteria {
                    goal: run.aim(),
                    evidence,
                    checks,
                    feedback: vec![],
                    bounds: bounds(&run.policy),
                }
            });
            run.memo.step += 1;
            run.stage = Stage::Criteria;
            note
        }
        (Ask::Split { most, .. }, Answer::Split { parts }) => {
            if parts.is_empty() {
                return Err("Name at least one part.".into());
            }
            validate_parts(&parts, *most as usize)?;
            parts::propose(run, parts)
        }
        (Ask::Survey { most, .. }, Answer::Survey { mut ideas }) => {
            // The best come first, so more than were asked for cost nothing.
            ideas.truncate(*most as usize);
            validate_ideas(&ideas, *most as usize)?;
            parts::survey(run, ideas)
        }
        (Ask::Criteria { .. }, Answer::Criteria { mut criteria }) => {
            validate_criteria(&criteria)?;
            let (digest, checks) = runner::grant(db, run.project)?.ok_or(NO_GRANT)?;
            if let Some(unknown) = criteria
                .expect
                .iter()
                .find(|e| !checks.iter().any(|c| c.name == e.check))
            {
                return Err(
                    format!("The owner's runner has no check named {}.", unknown.check).into(),
                );
            }
            granting(&run.policy, &checks)?;
            if !criteria.looks.is_empty() {
                runner::saved(db, run.project)?
                    .ok_or(NO_GRANT)?
                    .looking(&criteria.looks)?;
            }
            // Pages that are named are also looked at.
            for views in &criteria.looks {
                if !criteria.expect.iter().any(|e| e.check == views.check) {
                    criteria.expect.push(Expect {
                        check: views.check.clone(),
                        before: Before::Any,
                    });
                }
            }
            // What the owner requires is measured whatever the reply names.
            for check in &run.policy.must {
                if !criteria.expect.iter().any(|e| e.check == *check) {
                    criteria.expect.push(Expect {
                        check: check.clone(),
                        before: Before::Any,
                    });
                }
            }
            // The owner's folders bind tests as they bind a change.
            if let Some(reason) = criteria
                .tests
                .iter()
                .find_map(|e| barred(&run.policy, e.path()))
            {
                let note = format!("Refused the acceptance tests. {reason}");
                let request = Ask::Criteria {
                    goal: run.aim(),
                    evidence: run.memo.evidence.clone(),
                    checks: granted(db, run)?,
                    feedback: vec![Feedback {
                        kind: "refused".into(),
                        name: "tests".into(),
                        detail: reason.into(),
                        output: String::new(),
                    }],
                    bounds: bounds(&run.policy),
                };
                self::ask(run, Stage::Criteria, request);
                run.memo.authors.push(author);
                return save(db, run, Some((did, &note)), emit);
            }
            // Tests from an earlier refused proposal must not be carried in.
            let copy = space::load(db, &run.space)?;
            let start = run.start(&copy).to_owned();
            if copy.head != start {
                space::rollback(db, &run.space, &start)?;
            }
            let found = if criteria.tests.is_empty() {
                vec![]
            } else {
                let (names, _) = space::inventory(db, &run.space)?;
                searching::among(&criteria.tests, &names, |path| {
                    match space::read(db, &run.space, path.to_owned()) {
                        Ok(View::Source { text, .. }) => Some(text),
                        _ => None,
                    }
                })
            };
            if !found.is_empty() && !std::mem::replace(&mut run.memo.urged, true) {
                let note = "A test in the criteria searches the code instead of running it. Asked once for a test that runs it.";
                let request = Ask::Criteria {
                    goal: run.aim(),
                    evidence: run.memo.evidence.clone(),
                    checks: granted(db, run)?,
                    feedback: vec![searching::lesson(&found)],
                    bounds: bounds(&run.policy),
                };
                self::ask(run, Stage::Criteria, request);
                run.memo.authors.push(author);
                return save(db, run, Some((did, note)), emit);
            }
            let frozen = if criteria.tests.is_empty() {
                start
            } else {
                // `apply` takes the tests as asked, so it can tell what they
                // write from what their files already held.
                let tests = Change {
                    schema: CHANGE_SCHEMA.into(),
                    parent: start,
                    summary: "Acceptance tests".into(),
                    edits: criteria.tests.clone(),
                };
                criteria.tests = space::resolve(db, &run.space, &criteria.tests)?;
                space::apply(db, &run.space, &tests)?.0.head
            };
            let memo = &mut run.memo;
            memo.searching = found.into_iter().map(|(path, _)| path).collect();
            memo.protect = criteria.protect.clone();
            memo.protect
                .extend(criteria.tests.iter().map(|e| e.path().to_owned()));
            memo.table = criteria
                .expect
                .iter()
                .map(|e| Row {
                    check: e.check.clone(),
                    expected_before: e.before,
                    before: None,
                    after: None,
                    before_millis: None,
                    after_millis: None,
                    before_result: None,
                    after_result: None,
                })
                .collect();
            memo.criteria_digest = snapshot::hash(&serde_json::to_vec(&criteria)?);
            memo.criteria = Some(*criteria);
            memo.runner_digest = digest;
            memo.frozen = frozen;
            memo.baseline = false;
            memo.ask = None;
            run.state = RunState::Working;
            format!(
                "Froze the acceptance criteria, digest {}.{}",
                &memo.criteria_digest[..12],
                if memo.searching.is_empty() {
                    ""
                } else {
                    " A test in them only searches the code."
                }
            )
        }
        (Ask::Change { .. }, Answer::Change { summary, edits }) => {
            // The shared limits first, with a parent the run fills in later.
            let shaped = validate_change(&Change {
                schema: CHANGE_SCHEMA.into(),
                parent: "0".repeat(40),
                summary: summary.clone(),
                edits: edits.clone(),
            });
            run.attempt += 1;
            run.memo.ask = None;
            run.memo.author = reply.by.clone();
            run.memo.summary = if shaped.is_ok() {
                summary.clone()
            } else {
                String::new()
            };
            run.state = RunState::Working;
            let objection = shaped
                .err()
                .map(str::to_owned)
                .or_else(|| objection(&run.policy, &run.memo.protect, &edits));
            // The copy stands at the frozen checkpoint the proposer saw. The
            // edits stay as asked, so `apply` can tell what they write.
            let unfit = match objection {
                Some(reason) => Some(reason),
                None => match space::resolve(db, &run.space, &edits) {
                    Ok(_) => None,
                    Err(e) => Some(e.downcast::<space::Unfit>()?.to_string()),
                },
            };
            match unfit {
                Some(reason) => {
                    // A reason about one passage names a path, which the
                    // spoken line leaves out.
                    let note = format!(
                        "Refused attempt {}. {}",
                        run.attempt,
                        if reason.contains('/') || reason.len() > 200 {
                            "A passage it replaces could not be matched to its file."
                        } else {
                            &reason
                        }
                    );
                    run.memo.blocked = edits
                        .iter()
                        .map(|e| e.path().to_owned())
                        .filter(|p| run.memo.protect.iter().any(|rule| covers(rule, p)))
                        .collect();
                    refuse(run, reason);
                    note
                }
                None => {
                    let note = format!(
                        "Accepted attempt {} for checking. It changes {}.",
                        run.attempt,
                        count(edits.len(), "file", "files")
                    );
                    run.memo.pending = Some(Proposal { summary, edits });
                    run.stage = Stage::Apply;
                    note
                }
            }
        }
        (Ask::Change { .. }, Answer::Decline { reason }) => {
            if !plain(&reason, 500) {
                return Err("Give a reason in up to 500 plain characters.".into());
            }
            run.attempt += 1;
            run.memo.ask = None;
            run.memo.author = reply.by.clone();
            run.memo.summary = String::new();
            run.state = RunState::Working;
            let earlier = std::mem::take(&mut run.memo.feedback);
            refuse(run, format!("{DECLINED} {reason}"));
            if faulty(run) {
                run.memo.withdrawn = reason;
                // What the last change printed helps to mend the tests.
                run.memo
                    .feedback
                    .extend(earlier.into_iter().filter(|f| f.kind == "check"));
            }
            format!("Attempt {} was declined.", run.attempt)
        }
        (Ask::Review { .. }, Answer::Review { verdict, findings }) => {
            if parts::wrote(run).any(|by| by == reply.by) {
                return Err("A change cannot be reviewed by whoever proposed it.".into());
            }
            if findings.len() > 16 || !findings.iter().all(|f| plain(f, 500)) {
                return Err("Give up to 16 findings of 500 plain characters each.".into());
            }
            run.memo.opinions.push(Opinion {
                attempt: run.attempt,
                by: reply.by.clone(),
                verdict,
                findings,
            });
            run.memo.ask = None;
            run.state = RunState::Working;
            run.stage = Stage::Defects;
            match verdict {
                Verdict::Accept => "An independent reviewer accepted the change.".into(),
                Verdict::Reject => "An independent reviewer rejected the change.".into(),
            }
        }
        _ => return Err("That reply does not answer the open request.".into()),
    };
    run.memo.authors.push(author);
    save(db, run, Some((did, &note)), emit)
}

/// The granted checks, with what each did on the untouched code when the run
/// tried them under this same grant.
pub(super) fn granted(db: &Connection, run: &Run) -> Result<Vec<Granted>> {
    known(db, run, &run.memo.rehearsed, &run.memo.rehearsed_digest)
}

/// The granted checks, with these results of them under that grant.
fn known(db: &Connection, run: &Run, seen: &[Rehearsed], under: &str) -> Result<Vec<Granted>> {
    let (digest, mut checks) = runner::grant(db, run.project)?.ok_or(NO_GRANT)?;
    for check in &mut checks {
        check.must = run.policy.must.contains(&check.name);
    }
    if digest == under {
        for check in &mut checks {
            let Some(seen) = seen.iter().find(|r| r.check == check.name) else {
                continue;
            };
            check.now = Some(seen.outcome);
            if seen.outcome != Outcome::Passed {
                check.output = runner::record(db, seen.result)
                    .map(|r| tail(&r.output, 4096))
                    .unwrap_or_default();
            }
        }
    }
    Ok(checks)
}

/// Whether a declined change may send the tests back. Nobody may touch frozen
/// tests, so a mistake in them would cost every attempt that is left. A second
/// set is asked for once a run, whatever the reason, and criteria that
/// Formation did not ask a model for stay as they are.
fn faulty(run: &Run) -> bool {
    let memo = &run.memo;
    memo.criteria_tries == 0
        && run.attempt < run.policy.attempts
        && memo.criteria.as_ref().is_some_and(|c| !c.tests.is_empty())
        && memo
            .authors
            .iter()
            .rfind(|a| a.request == "criteria")
            .is_some_and(|a| a.asked)
}

/// Ask for criteria again, with what was wrong with the last ones.
pub(super) fn ask_criteria(db: &Connection, run: &mut Run, feedback: Vec<Feedback>) -> Result<()> {
    let request = Ask::Criteria {
        goal: run.aim(),
        evidence: run.memo.evidence.clone(),
        checks: granted(db, run)?,
        feedback,
        bounds: bounds(&run.policy),
    };
    ask(run, Stage::Criteria, request);
    Ok(())
}

/// Put a request in front of whoever answers, and wait.
fn ask(run: &mut Run, stage: Stage, ask: Ask) {
    run.memo.ask = Some(ask);
    run.memo.step += 1;
    run.stage = stage;
    run.state = RunState::Waiting;
}

/// Ask which files matter, of the files the copy holds now.
pub(super) fn look(db: &Connection, run: &mut Run) -> Result<()> {
    let (files, total) = space::inventory(db, &run.space)?;
    if run.policy.shift.is_some() {
        run.memo.context = parts::outlook(db, run)?;
        if run.memo.began == 0 {
            run.memo.began = now();
            steady::forget(&run.id);
        }
    }
    let mut goal = run.aim();
    if !run.memo.evidence.is_empty() {
        // Only a shift looks twice.
        let seen: Vec<&str> = run.memo.evidence.iter().map(|e| e.path.as_str()).collect();
        goal.push_str(&format!(
            "\nFiles read in the last look, so prefer others: {}",
            seen.join(", ")
        ));
    }
    goal.push_str(&reach(&granted(db, run)?));
    let request = Ask::Evidence {
        goal,
        truncated: files.len() < total,
        files,
    };
    ask(run, Stage::Evidence, request);
    Ok(())
}

/// Where the checks run, for a project that has none at its top. Nothing they
/// cannot reach can be shown to work.
fn reach(checks: &[Granted]) -> String {
    if checks.is_empty() || checks.iter().any(|c| c.folder.is_empty()) {
        return String::new();
    }
    let folders: std::collections::BTreeSet<&str> =
        checks.iter().map(|c| c.folder.as_str()).collect();
    format!(
        "\nEvery check runs in {}, so prefer files that the tests there can reach.",
        folders.into_iter().collect::<Vec<_>>().join(" or ")
    )
}

/// What the next proposer hears. A model remembers nothing between requests,
/// so without the earlier reviews it can bring back what one of them rejected.
fn lessons(run: &Run) -> Vec<Feedback> {
    let earlier = run
        .memo
        .opinions
        .iter()
        .filter(|o| o.verdict == Verdict::Reject && o.attempt < run.attempt)
        .map(|o| Feedback {
            kind: "earlier".into(),
            name: format!("attempt {}", o.attempt),
            detail: o.findings.join(" "),
            output: String::new(),
        });
    earlier.chain(run.memo.feedback.iter().cloned()).collect()
}

/// The change that did not stand, for whoever tries next. A long one is not
/// repeated, and one that cannot be shown is no reason to stop.
fn tried(db: &Connection, run: &Run) -> Option<Feedback> {
    const MOST: usize = 32 * 1024;
    let patch = space::since(db, &run.space, &run.memo.frozen).ok()?;
    (!patch.is_empty() && patch.len() <= MOST).then(|| Feedback {
        kind: "tried".into(),
        name: format!("attempt {}", run.attempt),
        detail: "The change that did not stand. It is not in the files.".into(),
        output: patch,
    })
}

/// Give up the frozen criteria, so that another set can be asked for.
pub(super) fn unfreeze(db: &mut Connection, run: &mut Run) -> Result<()> {
    let copy = space::load(db, &run.space)?;
    space::rollback(db, &run.space, run.start(&copy))?;
    let memo = &mut run.memo;
    memo.criteria = None;
    memo.criteria_digest.clear();
    memo.frozen.clear();
    memo.protect.clear();
    memo.table.clear();
    memo.criteria_tries += 1;
    Ok(())
}

/// The files that hold the frozen tests and were there before them, when that
/// is why the last change could not be made. Tests that live beside the code
/// they test, as in many Rust files, would otherwise end the run.
fn walled(db: &Connection, run: &Run) -> Result<Vec<String>> {
    let Some(last) = run.memo.attempts.last() else {
        return Ok(vec![]);
    };
    let declined = last.reason.starts_with(DECLINED);
    if last.standing != Standing::Refused
        || !(declined || last.reason == PROTECTED)
        || run.memo.criteria_tries > 0
        || run.attempt >= run.policy.attempts
        || run
            .memo
            .criteria
            .as_ref()
            .is_none_or(|c| c.tests.is_empty())
    {
        return Ok(vec![]);
    }
    let copy = space::load(db, &run.space)?;
    let start = run.start(&copy).to_owned();
    let mut files = space::touched(db, &run.space, &start, &run.memo.frozen)?;
    // A proposer can decline for any reason. Only one that names the file
    // says that its place was the trouble.
    let named = |path: &str| {
        let name = path.rsplit('/').next().unwrap_or(path);
        declined && last.reason.contains(name)
    };
    // A file of tests is where the tests belong. Whoever tries to change that
    // one is held to it.
    files.retain(|(path, before)| {
        *before && !holds_tests(path) && (named(path) || run.memo.blocked.contains(path))
    });
    Ok(files.into_iter().map(|(path, _)| path).collect())
}

/// Format the tests just frozen, or the change just applied, once each. The
/// line for the journal says so if a file changed.
fn tidy(db: &mut Connection, run: &mut Run, tests: bool) -> Result<Option<String>> {
    let head = space::load(db, &run.space)?.head;
    let memo = &run.memo;
    if memo.tidied == head || memo.together || memo.moving.is_some() {
        return Ok(None);
    }
    let paths: Vec<String> = if tests {
        let criteria = memo.criteria.as_ref().ok_or("No frozen criteria.")?;
        let written = criteria.tests.iter();
        written
            .filter(|e| matches!(e, Edit::Write { .. }))
            .map(|e| e.path().to_owned())
            .collect()
    } else {
        let files = space::touched(db, &run.space, &memo.frozen, &head)?;
        files.into_iter().map(|(path, _)| path).collect()
    };
    let copy = run.space.clone();
    let done = tidy::format(db, run, &paths, &|| halting(&copy))?;
    let head = space::load(db, &run.space)?.head;
    if tests && head != run.memo.frozen {
        // What is frozen is what the checks will read.
        let mut criteria = run.memo.criteria.clone().ok_or("No frozen criteria.")?;
        for edit in &mut criteria.tests {
            if let Edit::Write { path, text, .. } = edit
                && let View::Source { text: now, .. } = space::read(db, &run.space, path.clone())?
            {
                *text = now;
            }
        }
        run.memo.criteria_digest = snapshot::hash(&serde_json::to_vec(&criteria)?);
        run.memo.criteria = Some(criteria);
        run.memo.frozen = head.clone();
    }
    if !halting(&run.space) {
        run.memo.tidied = head;
    }
    Ok(done.map(|(name, files)| {
        format!(
            "Formatted {} of the {} with check {name}.{}",
            count(files, "file", "files"),
            if tests { "acceptance tests" } else { "change" },
            if tests {
                format!(" Their digest is now {}.", &run.memo.criteria_digest[..12])
            } else {
                String::new()
            }
        )
    }))
}

fn change_request(run: &Run) -> Result<Ask> {
    Ok(Ask::Change {
        goal: run.aim(),
        evidence: run.memo.evidence.clone(),
        criteria: Box::new(run.memo.criteria.clone().ok_or("No frozen criteria.")?),
        attempt: run.attempt + 1,
        attempts: run.policy.attempts,
        feedback: lessons(run),
        bounds: bounds(&run.policy),
    })
}

pub(super) fn tail(text: &str, limit: usize) -> String {
    let mut start = text.len().saturating_sub(limit);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    text[start..].to_owned()
}

pub(super) fn passing(table: &[Row], after: bool) -> usize {
    table
        .iter()
        .filter(|r| (if after { r.after } else { r.before }) == Some(Outcome::Passed))
        .count()
}

pub(super) fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn clear_after(memo: &mut Memo) {
    memo.beside.clear();
    memo.sights.clear();
    for row in &mut memo.table {
        (row.after, row.after_millis, row.after_result) = (None, None, None);
    }
}

/// The next granted check that is outside the criteria and gave a plain
/// result before the change under this same grant.
fn left_out(run: &Run) -> Option<Rehearsed> {
    let memo = &run.memo;
    if memo.rehearsed_digest != memo.runner_digest {
        return None;
    }
    let done = |name: &str| {
        memo.table.iter().any(|r| r.check == name) || memo.beside.iter().any(|a| a.check == name)
    };
    memo.rehearsed
        .iter()
        .find(|r| matches!(r.outcome, Outcome::Passed | Outcome::Failed) && !done(&r.check))
        .cloned()
}

enum Measured {
    Done(Box<Record>),
    /// Nothing was measured. The run stops here with this reason.
    Halt(String),
}

/// The grant with the pages the frozen criteria add to its checks.
fn frozen_grant(db: &Connection, run: &Run) -> Result<runner::Saved> {
    let saved = runner::saved(db, run.project)?.ok_or(NO_GRANT)?;
    match &run.memo.criteria {
        Some(criteria) => saved.looking(&criteria.looks),
        None => Ok(saved),
    }
}

/// Compare the pages a check opened with how they looked before the change,
/// and add what was found. Returns why that counts against the change, if it
/// does, and a line for the journal.
fn sights(
    db: &Connection,
    run: &mut Run,
    before: Option<i64>,
    after: &Record,
) -> Result<(Option<String>, String)> {
    let (Some(before), false) = (before, after.looks.is_empty()) else {
        return Ok((None, String::new()));
    };
    let saved = frozen_grant(db, run)?;
    let Some(look) = saved.look(&after.name) else {
        return Ok((None, String::new()));
    };
    let must = run
        .memo
        .criteria
        .iter()
        .flat_map(|c| &c.looks)
        .find(|v| v.check == after.name)
        .map_or(&[][..], |v| &v.differ);
    let dir = space::dir(&run.space)?;
    let found = looks::compare(&dir, look, must, &runner::record(db, before)?, after);
    let faults: Vec<String> = found
        .iter()
        .filter(|s| !s.fault.is_empty())
        .map(|s| format!("{} {}", s.fault, s.say))
        .collect();
    let said = format!(" {}", looks::said(&found));
    run.memo.sights.retain(|s| s.check != after.name);
    run.memo.sights.extend(found);
    Ok(((!faults.is_empty()).then(|| faults.join("\n")), said))
}

/// Run one frozen check at the current checkpoint, or reuse its finished
/// result there after a lost worker.
fn measure(db: &mut Connection, run: &Run, name: &str, emit: &mut Emit) -> Result<Measured> {
    match runner::grant(db, run.project)? {
        None => return Ok(Measured::Halt(NO_GRANT.into())),
        Some((digest, _)) if digest != run.memo.runner_digest => {
            return Ok(Measured::Halt(OTHER_GRANT.into()));
        }
        Some(_) => {}
    }
    let saved = frozen_grant(db, run)?;
    if let Some(record) = runner::known_with(db, &run.space, &saved, name)? {
        return Ok(Measured::Done(Box::new(record)));
    }
    // Racers measure one after another.
    let _turn = if run.memo.entrant.is_empty() {
        None
    } else {
        match race::turn(db, run)? {
            Some(turn) => Some(turn),
            None => return Ok(Measured::Halt(STOPPED.into())),
        }
    };
    let stop = space::dir(&run.space)?.join("stop");
    let record = runner::check_with(
        db,
        &run.space,
        &saved,
        name,
        &mut |seconds, output_bytes| {
            emit(Event::Progress {
                v: VERSION,
                check: name.to_owned(),
                seconds,
                output_bytes,
            });
            // A stop request for the run also ends the check in progress.
            if halting(&run.space) {
                let _ = touch(&stop);
            }
        },
    )?;
    Ok(match record.outcome {
        Outcome::Stopped => Measured::Halt(format!(
            "Check {name} was stopped before it finished. Resume runs it again."
        )),
        Outcome::Interrupted => Measured::Halt(format!(
            "Check {name} has no result. {}",
            record.detail.reason
        )),
        Outcome::Refused | Outcome::Running => Measured::Halt(format!(
            "Check {name} did not run. {}",
            record.detail.reason
        )),
        _ if !record.detail.ended => Measured::Halt(format!(
            "Check {name} ended, but Formation could not confirm every process ended."
        )),
        _ => Measured::Done(Box::new(record)),
    })
}

/// Whether a linked checkout has left the commit this run started from.
fn moved(db: &Connection, copy: &Space) -> Option<bool> {
    repos::left(&repos::heads(db, copy.project)?, copy)
}

/// The same for a finished change. A project that holds its delivered branch
/// has what it needs.
fn moved_past(db: &Connection, copy: &Space, delivered: Option<&Delivered>) -> Option<bool> {
    let held = |there: &Delivered| repos::holding(db, copy.project, there);
    Some(moved(db, copy)? && !delivered.is_some_and(held))
}

/// Whether the project has moved on since this verified change.
pub(super) fn behind(db: &Connection, run: &RunView) -> bool {
    run.state == RunState::Verified
        && run.whole.is_none()
        && space::load(db, &run.space)
            .is_ok_and(|copy| moved_past(db, &copy, run.delivered.as_ref()) == Some(true))
}

/// Finished results the project has moved on since, oldest first. One on a
/// branch, or inside a later result, needs nothing. Beside each is a run that
/// already tried it on this commit without coming out verified.
pub(super) fn late(db: &Connection, project: i64) -> Result<Vec<(String, Option<String>)>> {
    let Some(heads) = repos::heads(db, project) else {
        return Ok(vec![]);
    };
    let ids = db
        .prepare("SELECT id FROM runs WHERE project=? AND whole IS NULL ORDER BY updated,rowid")?
        .query_map([project], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let (mut found, mut within, mut tried) = (vec![], vec![], HashMap::new());
    for id in ids {
        let run = load(db, &id)?;
        let from = run.memo.revises.as_ref();
        let from = from.and_then(|r| Some((r.runs.last()?.clone(), r.how)));
        // One made from other repositories than today's cannot follow them.
        let left = || space::load(db, &run.space).map(|copy| repos::left(&heads, &copy));
        if run.state == RunState::Verified {
            within.extend(from.map(|(earlier, _)| earlier));
            if run.memo.delivered.is_none() && run.memo.kept.is_some() && left()? == Some(true) {
                found.push(id);
            }
        } else if let Some((earlier, From::Move)) = from
            && left()? == Some(false)
        {
            tried.insert(earlier, id);
        }
    }
    found.retain(|id| !within.contains(id));
    Ok(found
        .into_iter()
        .map(|id| {
            let there = tried.remove(&id);
            (id, there)
        })
        .collect())
}

/// Bring each of them along. One that cannot come does not hold up the rest.
pub(super) fn refresh_all(
    db: &mut Connection,
    project: i64,
    only: &[String],
    emit: &mut Emit,
) -> Result<Vec<Followed>> {
    let mut results = vec![];
    let mut stopped = false;
    for (run, there) in late(db, project)? {
        if !only.is_empty() && !only.contains(&run) {
            continue;
        }
        let goal = load(db, &run)?.goal;
        let (became, new, why) = if let Some(there) = there {
            let why = format!(
                "It was already tried on this commit. That run {}.",
                super::stands(&view(db, &there)?)
            );
            (Became::Left, Some(there), why)
        } else if stopped {
            (Became::Left, None, "Not tried after the stop.".into())
        } else {
            match refresh(db, &run).and_then(|new| start(db, &new, emit)) {
                Ok(new) if new.state == RunState::Verified => {
                    (Became::Moved, Some(new.id), String::new())
                }
                Ok(new) => {
                    stopped = new.state == RunState::Stopped;
                    let why = format!("The new run {}.", super::stands(&new));
                    (Became::Left, Some(new.id), why)
                }
                Err(e) => match e.to_string() {
                    why if why == HOLDS || why == STANDS => (Became::Held, None, String::new()),
                    why => (Became::Left, None, why),
                },
            }
        };
        results.push(Followed {
            run,
            goal,
            became,
            new,
            why,
        });
    }
    Ok(results)
}

/// Stop a run where it stands, with the reason in its journal.
pub(super) fn park(db: &mut Connection, run: &mut Run, why: &str, emit: &mut Emit) -> Result<()> {
    let did = run.stage;
    run.state = RunState::Stopped;
    save(db, run, Some((did, why)), emit)?;
    let _ = fs::remove_file(halt_file(&run.space)?);
    Ok(())
}

/// Do deterministic work until the run needs a reply or ends.
pub(super) fn drive(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<()> {
    let space = load(db, id)?.space;
    let Some(_driver) = take(&space)? else {
        return Err(BUSY.into());
    };
    if !runner::settle(db, &space)? {
        return Err(runner::UNCONFIRMED.into());
    }
    loop {
        let mut run = load(db, id)?;
        if !matches!(run.state, RunState::Working | RunState::Waiting) {
            if run.state != RunState::Stopped {
                // Build output is of no use to a finished run and can be large.
                let _ = runner::wipe(&space::dir(&space)?.join("cache/kept"));
                remote::outdated(db, &space)?;
            }
            return Ok(());
        }
        let did = run.stage;
        if halting(&space) {
            // The last racer to end says so to the whole.
            if race::busy(db, &run)? {
                return Ok(());
            }
            return park(db, &mut run, STOPPED, emit);
        }
        if race::on(&run) {
            if race::tend(db, &mut run, emit)? {
                continue;
            }
            return Ok(());
        }
        if run.memo.approved && !run.memo.together {
            if parts::tend(db, &mut run, emit)? {
                continue;
            }
            return Ok(());
        }
        // No recorded reply stands in for the owner's approval either.
        if matches!(run.memo.ask, Some(Ask::Approve { .. })) {
            return Ok(());
        }
        if run.state == RunState::Waiting {
            let next = run
                .script
                .as_ref()
                .and_then(|s| s.replies.get(run.cursor))
                .cloned();
            let Some(next) = next else { return Ok(()) };
            // The reply is used up with the transition it causes, or with
            // the line that records its refusal. It is never tried twice.
            run.cursor += 1;
            let reply = Reply {
                step: run.memo.step,
                by: next.by,
                answer: next.answer,
            };
            if let Err(e) = accept(db, &mut run, reply, emit) {
                let mut run = load(db, id)?;
                run.cursor += 1;
                let note = format!("A recorded reply was refused. {e}");
                save(db, &mut run, Some((did, &note)), emit)?;
            }
            continue;
        }
        let note: String = match did {
            Stage::Understand => {
                run.stage = Stage::Inspect;
                "Recorded the goal.".into()
            }
            Stage::Inspect => {
                let copy = space::load(db, &space)?;
                let Some((digest, checks)) = runner::grant(db, run.project)? else {
                    return park(db, &mut run, NO_GRANT, emit);
                };
                let (_, total) = space::inventory(db, &space)?;
                let opened = format!(
                    "Opened a private copy of {}commit {} with {}. The owner's runner grants {}.{}",
                    if run.further() {
                        "the finished result on "
                    } else {
                        ""
                    },
                    &copy.base[..12.min(copy.base.len())],
                    count(total, "file", "files"),
                    count(checks.len(), "check", "checks"),
                    rules::told(&run.memo.rules, run.memo.unruled),
                );
                // Try the grant before anyone is asked. A grant that changed
                // while the run was stopped is tried again from the start.
                let mut note = opened;
                if run.policy.rehearse || run.moving() {
                    // A moved change needs the checks it has to pass, tried
                    // or not.
                    let checks: Vec<_> = checks
                        .into_iter()
                        .filter(|c| {
                            run.policy.rehearse || run.memo.table.iter().any(|r| r.check == c.name)
                        })
                        .collect();
                    if run.memo.rehearsed_digest != digest {
                        run.memo.rehearsed.clear();
                        run.memo.warned = false;
                        run.memo.rehearsed_digest = digest.clone();
                        run.memo.runner_digest = digest;
                        save(db, &mut run, Some((did, &note)), emit)?;
                        continue;
                    }
                    let left = checks
                        .iter()
                        .find(|c| !run.memo.rehearsed.iter().any(|r| r.check == c.name));
                    if let Some(check) = left {
                        let record = match measure(db, &run, &check.name, emit)? {
                            Measured::Done(record) => record,
                            Measured::Halt(why) => return park(db, &mut run, &why, emit),
                        };
                        let note = format!(
                            "{}, check {} {}.",
                            run.ground(),
                            check.name,
                            record.outcome.said()
                        );
                        run.memo.rehearsed.push(Rehearsed {
                            check: check.name.clone(),
                            outcome: record.outcome,
                            result: record.id,
                        });
                        save(db, &mut run, Some((did, &note)), emit)?;
                        continue;
                    }
                    let passed = run
                        .memo
                        .rehearsed
                        .iter()
                        .filter(|r| r.outcome == Outcome::Passed)
                        .count();
                    if passed == 0 && !run.memo.warned {
                        run.memo.warned = true;
                        return park(db, &mut run, NONE_PASS, emit);
                    }
                    note = format!(
                        "{passed} of {} passed {}.",
                        count(checks.len(), "granted check", "granted checks"),
                        run.ground().replacen('O', "o", 1)
                    );
                }
                if run.moving() {
                    place(db, &mut run)?;
                    note.push_str(" Made the finished change again there.");
                } else {
                    look(db, &mut run)?;
                }
                note
            }
            Stage::Criteria if !run.memo.baseline => {
                // Measure the original before anything is proposed.
                let pending = run.memo.table.iter().position(|r| r.before.is_none());
                if pending == Some(0)
                    && let Some(note) = tidy(db, &mut run, true)?
                {
                    save(db, &mut run, Some((did, &note)), emit)?;
                    continue;
                }
                if let Some(at) = pending {
                    let name = run.memo.table[at].check.clone();
                    let record = match measure(db, &run, &name, emit)? {
                        Measured::Done(record) => record,
                        Measured::Halt(why) => return park(db, &mut run, &why, emit),
                    };
                    let row = &mut run.memo.table[at];
                    row.before = Some(record.outcome);
                    row.before_millis = Some(record.detail.millis);
                    row.before_result = Some(record.id);
                    format!("Before the change, check {name} {}.", record.outcome.said())
                } else {
                    let wrong = run.memo.table.iter().find(|r| match r.expected_before {
                        Before::Passes => r.before != Some(Outcome::Passed),
                        Before::Fails => r.before != Some(Outcome::Failed),
                        Before::Any => false,
                    });
                    if let Some(row) = wrong {
                        // The criteria do not measure what they claim. The
                        // output says why, so a second set need not guess.
                        let surprise = Feedback {
                            kind: "check".into(),
                            name: row.check.clone(),
                            detail: match row.expected_before {
                                Before::Passes => "You said this check passes before the change. With your tests added it did not.",
                                _ => "You said this check fails before the change. With your tests added it did not fail.",
                            }
                            .into(),
                            output: row
                                .before_result
                                .and_then(|id| runner::record(db, id).ok())
                                .map(|r| tail(&r.output, 4096))
                                .unwrap_or_default(),
                        };
                        let mut note = format!(
                            "The criteria did not hold before the change. Check {} {}.",
                            row.check,
                            row.before.map_or("did not run", Outcome::said)
                        );
                        unfreeze(db, &mut run)?;
                        if run.memo.criteria_tries >= 2 {
                            run.state = RunState::Unverified;
                            note.push_str(" That was the second set. Nothing is verified.");
                        } else {
                            let checks = granted(db, &run)?;
                            let request = Ask::Criteria {
                                goal: run.aim(),
                                evidence: run.memo.evidence.clone(),
                                checks,
                                feedback: vec![surprise],
                                bounds: bounds(&run.policy),
                            };
                            ask(&mut run, Stage::Criteria, request);
                        }
                        note
                    } else {
                        run.memo.baseline = true;
                        format!(
                            "Before the change, {} of {} checks passed, as the criteria expect.",
                            passing(&run.memo.table, false),
                            run.memo.table.len()
                        )
                    }
                }
            }
            Stage::Criteria if !run.policy.race.is_empty() => match race::fork(db, &mut run)? {
                Ok(note) => note,
                Err(why) => return park(db, &mut run, why, emit),
            },
            Stage::Criteria => {
                let request = change_request(&run)?;
                ask(&mut run, Stage::Propose, request);
                format!(
                    "Asked for a change, attempt {} of {}.",
                    run.attempt + 1,
                    run.policy.attempts
                )
            }
            Stage::Evidence | Stage::Propose => {
                return Err("This run has no open request. Discard it.".into());
            }
            Stage::Apply => {
                let proposal = run.memo.pending.clone().ok_or("No change is pending.")?;
                let change = Change {
                    schema: CHANGE_SCHEMA.into(),
                    parent: run.memo.frozen.clone(),
                    summary: proposal.summary,
                    edits: proposal.edits,
                };
                clear_after(&mut run.memo);
                // A worker lost after applying left the change in place.
                let copy = space::load(db, &space)?;
                let digest = snapshot::hash(&serde_json::to_vec(&change)?);
                let placed = space::history(db, &space)?
                    .into_iter()
                    .next()
                    .filter(|m| {
                        m.kind == MarkKind::Change
                            && m.change == digest
                            && m.checkpoint == copy.head
                    })
                    .map(|m| m.seq);
                let applied = match placed {
                    Some(seq) => Ok(seq),
                    None => {
                        if copy.head != run.memo.frozen {
                            space::rollback(db, &space, &run.memo.frozen)?;
                        }
                        space::apply(db, &space, &change).map(|(_, mark)| mark.seq)
                    }
                };
                match applied {
                    Ok(seq) => {
                        run.memo.pending = None;
                        run.stage = Stage::Test;
                        format!("Applied attempt {} as checkpoint {seq}.", run.attempt)
                    }
                    // The change's own fault. A workbench fault is returned
                    // and never charged to the attempt.
                    Err(e) => {
                        let unfit = e.downcast::<space::Unfit>()?;
                        let note = format!("Attempt {} could not be applied. {unfit}", run.attempt);
                        refuse(&mut run, unfit.to_string());
                        note
                    }
                }
            }
            Stage::Test => {
                let pending = run.memo.table.iter().position(|r| r.after.is_none());
                if pending == Some(0)
                    && let Some(note) = tidy(db, &mut run, false)?
                {
                    save(db, &mut run, Some((did, &note)), emit)?;
                    continue;
                }
                if let Some(at) = pending {
                    let name = run.memo.table[at].check.clone();
                    let record = match measure(db, &run, &name, emit)? {
                        Measured::Done(record) => record,
                        Measured::Halt(why) => return park(db, &mut run, &why, emit),
                    };
                    let before = run.memo.table[at].before_result;
                    let (fault, seen) = sights(db, &mut run, before, &record)?;
                    // A picture can fail a check that passed. It never makes
                    // one that failed pass.
                    let outcome = match fault {
                        Some(_) if record.outcome == Outcome::Passed => Outcome::Failed,
                        _ => record.outcome,
                    };
                    let row = &mut run.memo.table[at];
                    row.after = Some(outcome);
                    row.after_millis = Some(record.detail.millis);
                    row.after_result = Some(record.id);
                    format!("After the change, check {name} {}.{seen}", outcome.said())
                } else {
                    run.stage = Stage::Evaluate;
                    format!(
                        "After the change, {} of {} checks passed.",
                        passing(&run.memo.table, true),
                        run.memo.table.len()
                    )
                }
            }
            Stage::Evaluate => {
                let all = passing(&run.memo.table, true) == run.memo.table.len();
                if all && let Some(seen) = left_out(&run) {
                    let after = match measure(db, &run, &seen.check, emit)? {
                        Measured::Done(record) => record,
                        Measured::Halt(why) => return park(db, &mut run, &why, emit),
                    };
                    let mut aside = beside::compare(&runner::record(db, seen.result)?, &after);
                    let (fault, pictures) = sights(db, &mut run, Some(seen.result), &after)?;
                    if let Some(fault) = fault {
                        beside::worsen(&mut aside, &fault);
                    }
                    let note = beside::said(&aside) + &pictures;
                    run.memo.beside.push(aside);
                    note
                } else if all && run.memo.together && run.attempt == 1 && run.policy.shift.is_some()
                {
                    run.stage = Stage::Defects;
                    "Every check passes on all the improvements at once. Each was reviewed alone."
                        .into()
                } else if all && run.policy.review != ReviewRule::Off {
                    let got = space::patch(db, &space);
                    let Some(got) = patched(&mut run, got)? else {
                        let note = unshown(&run);
                        save(db, &mut run, Some((did, &note)), emit)?;
                        continue;
                    };
                    let View::Patch { patch, .. } = got else {
                        return Err("The patch could not be read.".into());
                    };
                    if let Some(moving) = &run.memo.moving
                        && moving.print == print(&patch)
                    {
                        run.memo.opinions = moving.opinions.clone();
                        run.stage = Stage::Defects;
                        let note = "Every check passes. The change is line for line the one that was verified before, so nobody was asked again.";
                        save(db, &mut run, Some((did, note)), emit)?;
                        continue;
                    }
                    let mut goal = run.aim();
                    if !run.memo.withdrawn.is_empty() {
                        goal.push_str(&format!(
                            "\nThe tests in these criteria are a second set. The first was withdrawn after an attempt was declined with this reason: {}\nJudge whether these tests still show that the goal is met.",
                            run.memo.withdrawn
                        ));
                    }
                    let request = Ask::Review {
                        goal,
                        criteria: Box::new(run.memo.criteria.clone().ok_or("No frozen criteria.")?),
                        patch,
                        // Without ledger row numbers, which a reviewer once
                        // took for counts of tests.
                        results: run
                            .memo
                            .table
                            .iter()
                            .map(|row| Row {
                                before_result: None,
                                after_result: None,
                                ..row.clone()
                            })
                            .collect(),
                        beside: run
                            .memo
                            .beside
                            .iter()
                            .filter(|a| a.worse())
                            .map(|a| Aside {
                                before_result: None,
                                after_result: None,
                                ..a.clone()
                            })
                            .collect(),
                        sights: run
                            .memo
                            .sights
                            .iter()
                            .map(|s| Sight {
                                before: String::new(),
                                after: String::new(),
                                ..s.clone()
                            })
                            .collect(),
                        searching: run.memo.searching.clone(),
                        author: run.memo.author.clone(),
                    };
                    ask(&mut run, Stage::Evaluate, request);
                    "Every check passes. Asked someone other than the proposer to review the change."
                        .into()
                } else {
                    run.stage = Stage::Defects;
                    if all {
                        "Every check passes. This run asks for no review.".into()
                    } else {
                        "A check does not pass, so no opinion was asked for.".into()
                    }
                }
            }
            Stage::Defects => {
                let mut feedback = vec![];
                for row in &run.memo.table {
                    if row.after == Some(Outcome::Passed) {
                        continue;
                    }
                    let record = row.after_result.and_then(|id| runner::record(db, id).ok());
                    let mut output = record
                        .as_ref()
                        .map(|r| tail(&r.output, 4096))
                        .unwrap_or_default();
                    // The reason comes last, where it is read first.
                    for sight in run.memo.sights.iter().filter(|s| s.check == row.check) {
                        if !sight.fault.is_empty() {
                            output.push_str(&format!("{} {}\n", sight.fault, sight.say));
                        }
                    }
                    feedback.push(Feedback {
                        kind: "check".into(),
                        name: row.check.clone(),
                        detail: if row.before == Some(Outcome::Passed) {
                            "This check passed before the change and does not now.".into()
                        } else {
                            "This check must pass and does not.".into()
                        },
                        output,
                    });
                }
                if !feedback.is_empty()
                    && let Some(undo) = run.memo.undo.take()
                {
                    let note = parts::put_back(db, &mut run, *undo, feedback.len())?;
                    save(db, &mut run, Some((did, &note)), emit)?;
                    continue;
                }
                let mut standing = Standing::Failed;
                let rejected = run
                    .memo
                    .opinions
                    .iter()
                    .rev()
                    .find(|o| o.attempt == run.attempt)
                    .filter(|o| o.verdict == Verdict::Reject);
                if feedback.is_empty()
                    && run.policy.review == ReviewRule::Required
                    && let Some(opinion) = rejected
                {
                    standing = Standing::Rejected;
                    feedback.push(Feedback {
                        kind: "review".into(),
                        name: opinion.by.clone(),
                        detail: opinion.findings.join(" "),
                        output: String::new(),
                    });
                    let worse = run.memo.beside.iter().filter(|a| a.worse());
                    feedback.extend(worse.map(beside::lesson));
                }
                if feedback.is_empty() {
                    run.stage = Stage::Compare;
                    "Found no regressions or defects.".into()
                } else {
                    let regressions = run
                        .memo
                        .table
                        .iter()
                        .filter(|r| {
                            r.before == Some(Outcome::Passed) && r.after != Some(Outcome::Passed)
                        })
                        .count();
                    let reason = match standing {
                        Standing::Rejected => "A required reviewer rejected it.".to_owned(),
                        _ => format!(
                            "{} not pass. {} passed before the change.",
                            if feedback.len() == 1 {
                                "1 check does".to_owned()
                            } else {
                                format!("{} checks do", feedback.len())
                            },
                            match regressions {
                                0 => "None of them".to_owned(),
                                n => format!("{n} of them"),
                            }
                        ),
                    };
                    let note = format!("Attempt {} does not stand. {reason}", run.attempt);
                    run.memo.attempts.push(Attempt {
                        attempt: run.attempt,
                        by: run.memo.author.clone(),
                        summary: run.memo.summary.clone(),
                        checkpoint: Some(space::load(db, &space)?.head),
                        standing,
                        reason,
                        table: run.memo.table.clone(),
                    });
                    // The reasons stay last, closest to the answer.
                    run.memo.feedback = tried(db, &run).into_iter().chain(feedback).collect();
                    run.stage = Stage::Correct;
                    note
                }
            }
            Stage::Correct if run.memo.moving.is_some() => {
                run.state = RunState::Unverified;
                "The same change does not stand on the newer commit. The earlier result is as it was."
                    .into()
            }
            Stage::Correct if !walled(db, &run)?.is_empty() => {
                let walls = walled(db, &run)?;
                let detail = format!(
                    "A change that meets the goal has to edit {}, where you put tests. Every file your tests write is frozen, so no change could be made. Put the tests in a file of their own.",
                    walls.join(" and ")
                );
                let feedback = vec![Feedback {
                    kind: "refused".into(),
                    name: "tests".into(),
                    detail,
                    output: String::new(),
                }];
                if !run.memo.entrant.is_empty() {
                    let note = race::plead(&mut run, feedback);
                    save(db, &mut run, Some((did, &note)), emit)?;
                    continue;
                }
                unfreeze(db, &mut run)?;
                run.memo.feedback.clear();
                run.memo.blocked.clear();
                ask_criteria(db, &mut run, feedback)?;
                "The change has to edit a file that holds the frozen tests. Asked once for tests in a file of their own."
                    .into()
            }
            Stage::Correct if !run.memo.withdrawn.is_empty() && run.memo.criteria_tries == 0 => {
                let mut feedback = std::mem::take(&mut run.memo.feedback);
                if let Some(first) = feedback.first_mut() {
                    first.name = "tests".into();
                    first.detail = format!(
                        "Whoever was to make the change declined, and gave this reason, which may be wrong: {}",
                        run.memo.withdrawn
                    );
                }
                if !run.memo.entrant.is_empty() {
                    let note = race::plead(&mut run, feedback);
                    save(db, &mut run, Some((did, &note)), emit)?;
                    continue;
                }
                unfreeze(db, &mut run)?;
                run.memo.blocked.clear();
                ask_criteria(db, &mut run, feedback)?;
                "The proposer said that a test is at fault. Asked once for the criteria again."
                    .into()
            }
            Stage::Correct => {
                // Every attempt starts from the frozen checkpoint, never from
                // a change that did not stand.
                space::rollback(db, &space, &run.memo.frozen)?;
                clear_after(&mut run.memo);
                if run.attempt < run.policy.attempts {
                    let request = change_request(&run)?;
                    let note = format!(
                        "Returned the copy to its frozen checkpoint. Asked for attempt {} of {}.",
                        run.attempt + 1,
                        run.policy.attempts
                    );
                    ask(&mut run, Stage::Propose, request);
                    note
                } else {
                    run.state = RunState::Unverified;
                    format!(
                        "All {} used. The copy is back at its frozen checkpoint and nothing is verified.",
                        count(run.policy.attempts as usize, "attempt is", "attempts are")
                    )
                }
            }
            Stage::Compare => {
                run.stage = Stage::Preserve;
                format!(
                    "Before the change {} of {total} checks passed. After it {} of {total} passed.",
                    passing(&run.memo.table, false),
                    passing(&run.memo.table, true),
                    total = run.memo.table.len()
                )
            }
            Stage::Preserve => {
                let got = space::patch(db, &space);
                let Some(got) = patched(&mut run, got)? else {
                    let note = unshown(&run);
                    save(db, &mut run, Some((did, &note)), emit)?;
                    continue;
                };
                let View::Patch {
                    head,
                    files,
                    patch,
                    sha256,
                    ..
                } = got
                else {
                    return Err("The patch could not be read.".into());
                };
                let note = format!(
                    "Preserved a patch of {}, digest {}.",
                    count(files.len(), "file", "files"),
                    &sha256[..12]
                );
                run.memo.attempts.push(Attempt {
                    attempt: run.attempt,
                    by: run.memo.author.clone(),
                    summary: run.memo.summary.clone(),
                    checkpoint: Some(head.clone()),
                    standing: Standing::Verified,
                    reason: "Every frozen check passes.".into(),
                    table: run.memo.table.clone(),
                });
                run.memo.undo = None;
                if run.further() {
                    let copy = space::load(db, &space)?;
                    // Text the whole patch no longer has can still be unfit.
                    let own = match space::since(db, &space, run.start(&copy)) {
                        Ok(own) => own,
                        Err(e) => {
                            e.downcast::<space::Unfit>()?;
                            String::new()
                        }
                    };
                    if let Some(earlier) = &mut run.memo.revises {
                        earlier.rewrote = losing(&own);
                    }
                }
                run.memo.kept = Some(Kept {
                    head,
                    files,
                    patch,
                    sha256,
                });
                run.stage = Stage::Prepare;
                note
            }
            Stage::Prepare => {
                run.state = RunState::Verified;
                if run.whole.is_some() {
                    let note = if run.memo.entrant.is_empty() {
                        "Verified. This part is ready to join the others."
                    } else {
                        "Verified. This change can be kept."
                    };
                    save(db, &mut run, Some((did, note)), emit)?;
                    continue;
                }
                let copy = space::load(db, &space)?;
                format!(
                    "Verified. The patch is ready for you to integrate. Formation has not changed the linked repository.{}",
                    match moved(db, &copy) {
                        Some(true) => {
                            " The repository has other commits since this run began. If the branch does not merge, bring the result up to date first."
                        }
                        Some(false) => {
                            " The repository is still at the commit this run started from."
                        }
                        None => "",
                    }
                )
            }
        };
        save(db, &mut run, Some((did, &note)), emit)?;
    }
}

pub(super) fn reply(
    db: &mut Connection,
    id: &str,
    reply: Reply,
    emit: &mut Emit,
) -> Result<RunView> {
    let mut run = load(db, id)?;
    {
        let Some(_driver) = take(&run.space)? else {
            return Err(BUSY.into());
        };
        accept(db, &mut run, reply, emit)?;
    }
    drive(db, id, emit)?;
    parts::follow(db, id, emit)?;
    view(db, id)
}

/// What asking a model came to. A failure is one plain sentence of
/// Formation's own and never carries the model's text.
pub(super) type Asked = std::result::Result<Answer, String>;

/// What a request came to, with whatever the client reported about it.
pub(super) type Outcomes = (Asked, Exchange);

/// Put a waiting run's request to a model through `ask`, then treat what
/// comes back like any other reply. The request is counted and journaled
/// before it leaves, so a lost worker leaves a record that the outcome is
/// unknown, and nothing sends it again by itself. A stop request ends the
/// wait. An answer that arrived anyway is kept, because it was paid for.
pub(super) fn consult(
    db: &mut Connection,
    id: &str,
    step: i64,
    who: &Advisor,
    // Why Formation picked them, or empty when the owner did.
    chosen: &str,
    ask: &mut dyn FnMut(&Ask, &str, &AtomicBool) -> Outcomes,
    emit: &mut Emit,
) -> Result<RunView> {
    let label = who.label();
    let by = label.as_str();
    let mut run = load(db, id)?;
    {
        let Some(_driver) = take(&run.space)? else {
            return Err(BUSY.into());
        };
        if run.script.is_some() {
            return Err(
                "This run takes recorded replies. Start another run to ask a model.".into(),
            );
        }
        if run.state != RunState::Waiting || step != run.memo.step {
            return Err(NOT_WAITING.into());
        }
        if !valid_label(by) {
            return Err("Say who is answering in up to 80 plain characters.".into());
        }
        let request = run
            .memo
            .ask
            .clone()
            .ok_or("This run has no open request.")?;
        if let Some(why) = race::stranger(&run, &request, by) {
            return Err(why.into());
        }
        // Refuse before spending a request the run would not accept.
        if matches!(request, Ask::Review { .. })
            && !parts::wrote(&run).all(|by| who.independent(by))
        {
            return Err(
                "The proposer cannot review its own change. Choose another client or model.".into(),
            );
        }
        if run.policy.consults == 0 {
            return Err("This run allows no model requests. Reply yourself, or start a run that allows them.".into());
        }
        if matches!(request, Ask::Approve { .. }) {
            return Err("The proposed parts wait for you. No model can approve them.".into());
        }
        if matches!(request, Ask::Part { .. }) {
            return Err("Ask about the part this run is on.".into());
        }
        if matches!(request, Ask::Race { .. }) {
            return Err("Each model in this race has a run of its own.".into());
        }
        // The parts of a larger goal count toward its one ceiling.
        let used = run.memo.consults + parts::spent(db, id)?;
        if used >= run.policy.consults {
            return Err(format!(
                "This run has used its {}. Reply yourself, or raise its ceiling.",
                count(
                    run.policy.consults as usize,
                    "model request",
                    "model requests"
                )
            )
            .into());
        }
        // Why the last reply to this same request was of no use.
        let earlier = run.memo.exchanges.iter().rev();
        let last = earlier
            .take_while(|e| e.step == step && !e.used)
            .find(|e| e.reached())
            .map_or_else(String::new, |e| e.unusable.clone());
        let did = run.stage;
        if !run.memo.consulting.is_empty() {
            let lost = format!(
                "An earlier request to {} was interrupted. Whether it was sent or counted is not known.",
                run.memo.consulting
            );
            save(db, &mut run, Some((did, &lost)), emit)?;
        }
        // A stop request nobody was left to honour must not end this one.
        let _ = fs::remove_file(halt_file(&run.space)?);
        run.memo.until = None;
        run.memo.consults += 1;
        run.memo.consulting = by.to_owned();
        let mut note = format!(
            "Asked {by} for {}. Model request {} of {}.",
            match request {
                Ask::Evidence { .. } => "the files that matter",
                Ask::Criteria { .. } => "acceptance criteria",
                Ask::Change { .. } => "a change",
                Ask::Review { .. } => "an independent opinion",
                Ask::Split { .. } => "a way to split the goal",
                Ask::Survey { .. } => "what is worth improving",
                Ask::Approve { .. }
                | Ask::Part { .. }
                | Ask::Race { .. }
                | Ask::Question { .. } => "nothing",
            },
            used + 1,
            run.policy.consults
        );
        if !chosen.is_empty() {
            note.push_str(&format!(" {chosen}"));
        }
        note.push_str(&attach::counted(&run.policy));
        save(db, &mut run, Some((did, &note)), emit)?;

        let (stop, done) = (AtomicBool::new(false), AtomicBool::new(false));
        let space = run.space.clone();
        let started = Instant::now();
        let (asked, mut exchange) = std::thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(Ordering::Acquire) {
                    if halting(&space) {
                        stop.store(true, Ordering::Release);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
            let asked = ask(&request, &last, &stop);
            done.store(true, Ordering::Release);
            asked
        });
        let halted = stop.load(Ordering::Acquire) || halting(&run.space);
        run.memo.consulting.clear();
        exchange = Exchange {
            step,
            request: request.code().into(),
            by: by.to_owned(),
            chosen: chosen.to_owned(),
            millis: started.elapsed().as_millis() as u64,
            at: now(),
            used: false,
            ..exchange
        };
        let unused = match asked {
            // Declining leaves this request open for someone else. Declining
            // to propose a change uses an attempt, as any other answer does.
            Ok(Answer::Decline { reason }) if !matches!(request, Ask::Change { .. }) => {
                exchange.declined = shown(&reason);
                Some(format!(
                    "{by} declined to answer. Its reason is in the evidence."
                ))
            }
            Ok(answer) => {
                if let Answer::Decline { reason } = &answer {
                    exchange.declined = shown(reason);
                }
                run.asked = true;
                run.memo.exchanges.push(Exchange {
                    used: true,
                    ..exchange.clone()
                });
                let reply = Reply {
                    step,
                    by: by.to_owned(),
                    answer,
                };
                match accept(db, &mut run, reply, emit) {
                    Ok(()) => None,
                    Err(e) => {
                        let e = e.to_string();
                        let why = if plain(&e, 200) {
                            e.as_str()
                        } else {
                            "It was not valid."
                        };
                        exchange.unusable = why.to_owned();
                        Some(format!(
                            "{by} answered, and the reply could not be used. {why}"
                        ))
                    }
                }
            }
            Err(why) => {
                let note = format!("{by} gave no usable reply. {why}");
                exchange.unusable = why;
                Some(note)
            }
        };
        if let Some(note) = unused {
            // Nothing of an unused reply is kept. The request stays open.
            run = load(db, id)?;
            run.memo.consulting.clear();
            exchange.stopped = halted;
            run.memo.until = exchange.until.filter(|_| !halted).map(|at| (step, at));
            run.memo.exchanges.push(exchange);
            save(db, &mut run, Some((did, &note)), emit)?;
        }
        if halted {
            park(db, &mut run, STOPPED, emit)?;
        } else if run.state == RunState::Waiting {
            return view(db, id);
        }
    }
    drive(db, id, emit)?;
    parts::follow(db, id, emit)?;
    view(db, id)
}

/// Say in the journal why a waiting run goes no further by itself, or until
/// when.
pub(super) fn remark(
    db: &mut Connection,
    id: &str,
    note: &str,
    until: Option<i64>,
    emit: &mut Emit,
) -> Result<()> {
    let mut run = load(db, id)?;
    let Some(_driver) = take(&run.space)? else {
        return Err(BUSY.into());
    };
    let stage = run.stage;
    let step = run.memo.step;
    let before = run.memo.unasked.filter(|(at, _)| *at == step);
    run.memo.unasked = Some((step, before.map_or(0, |(_, times)| times) + 1));
    run.memo.until = until.map(|at| (step, at));
    save(db, &mut run, Some((stage, note)), emit)
}

/// Until when a run waits for a subscription to have room for its open
/// request. That time may be over. A race waits for the first of its models
/// that has room again, unless one waits for something that may pass sooner.
pub(super) fn until(db: &Connection, id: &str) -> Result<Option<i64>> {
    let mut first = None::<i64>;
    for run in fronts(db, id)? {
        if run.state != RunState::Waiting {
            continue;
        }
        match run.until() {
            Some(at) => first = Some(first.map_or(at, |f| f.min(at))),
            None if idle(&run) > 0 => return Ok(None),
            None => {}
        }
    }
    Ok(first)
}

/// Somebody asks for this run again, so its wait is over. A shift did not
/// work in that time.
pub(super) fn awaken(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<()> {
    // Each model in a race ends its own wait when it is asked.
    let Some(held) = fronts(db, id)?
        .into_iter()
        .find(|run| run.memo.until.is_some())
        .filter(|run| run.id == id || run.memo.entrant.is_empty())
    else {
        return Ok(());
    };
    let Some(_driver) = take(&held.space)? else {
        return Err(BUSY.into());
    };
    let mut run = load(db, &held.id)?;
    if run.memo.until.take().is_none() {
        return Ok(());
    }
    let slept = (now() - run.updated).max(0);
    if run.id == id {
        parts::waited(&mut run);
        return save(db, &mut run, None, emit);
    }
    let mut whole = load(db, id)?;
    let Some(_whole) = take(&whole.space)? else {
        return Err(BUSY.into());
    };
    save(db, &mut run, None, emit)?;
    if whole.memo.began > 0 {
        parts::slept(&mut whole, slept);
        save(db, &mut whole, None, emit)?;
    }
    Ok(())
}

/// What became of the last request a run made for its open step.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Spent {
    /// A whole reply came back and was no use. Asking once more could help.
    Poor,
    /// It said why it will not do this, for example because there is no fault.
    Declined,
    /// A second reply was no use either, or the request cannot be sent.
    Useless,
    /// It left, and no whole reply came back. It may have been counted.
    Lost,
    /// Nothing left, or the owner stopped it.
    Unsent,
}

pub(super) fn spent(db: &Connection, id: &str, step: i64) -> Result<Spent> {
    let memo = load(db, id)?.memo;
    let mut tries = memo.exchanges.iter().filter(|e| e.step == step && !e.used);
    let whole = tries.clone().filter(|e| e.answered).count();
    Ok(match tries.next_back() {
        Some(e) if e.stopped => Spent::Unsent,
        Some(e) if !e.declined.is_empty() => Spent::Declined,
        // Nothing left, and asking again would build the same request.
        Some(e) if super::consult::oversized(&e.unusable) => Spent::Useless,
        Some(e) if e.answered && whole < 2 => Spent::Poor,
        Some(e) if e.answered => Spent::Useless,
        Some(e) if e.reached() => Spent::Lost,
        _ => Spent::Unsent,
    })
}

/// How many requests in a row could not leave, and when the last one tried.
/// `None` when the last one left, or when its owner has to change something
/// in the run itself.
pub(super) fn unsent(db: &Connection, id: &str) -> Result<Option<(usize, i64)>> {
    // In a race every model that is left has to be kept back.
    let mut least = None::<(usize, i64)>;
    for run in fronts(db, id)? {
        // An automatic choice can try several routes at once, so its turns
        // count.
        let times = match run.memo.unasked {
            Some((at, turns)) if at == run.memo.step => turns,
            _ => idle(&run),
        };
        if times == 0 || run.state != RunState::Waiting {
            return Ok(None);
        }
        least = Some(match least {
            Some((n, at)) => (n.min(times), at.max(run.updated)),
            None => (times, run.updated),
        });
    }
    Ok(least)
}

/// How many requests in a row for the open step never left this computer.
fn idle(run: &Run) -> usize {
    let tries = run.memo.exchanges.iter().rev();
    tries
        .take_while(|e| {
            e.step == run.memo.step
                && !(e.reached() || e.used || e.stopped)
                && !super::consult::oversized(&e.unusable)
        })
        .count()
}

/// The runs that hold the open requests: this one, or the part it is on, or
/// every model that is still in its race.
fn fronts(db: &Connection, id: &str) -> Result<Vec<Run>> {
    let run = load(db, id)?;
    if let Some(part) = parts::current(db, &run)? {
        return Ok(vec![load(db, &part.id)?]);
    }
    let racers = race::unfinished(db, &run)?;
    Ok(if racers.is_empty() { vec![run] } else { racers })
}

/// Every request counts, also one that could not leave. When Formation itself
/// tries again for days, those would use up the run, so they are given back.
pub(super) fn give_back(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<()> {
    for run in fronts(db, id)? {
        let Some(_driver) = take(&run.space)? else {
            return Err(BUSY.into());
        };
        let mut run = load(db, &run.id)?;
        let step = run.memo.step;
        let all = idle(&run);
        let done = run.memo.returned.filter(|(at, _)| *at == step);
        let due = all.saturating_sub(done.map_or(0, |(_, n)| n));
        if due == 0 {
            continue;
        }
        run.memo.consults = run.memo.consults.saturating_sub(due as u32);
        run.memo.returned = Some((step, all));
        save(db, &mut run, None, emit)?;
    }
    Ok(())
}

/// Whether this run waits only because its last request did not get through.
pub(super) fn cut(db: &Connection, id: &str) -> Result<bool> {
    Ok(fronts(db, id)?.iter().any(|run| {
        let last = run.memo.exchanges.last();
        run.state == RunState::Waiting
            && (!run.memo.consulting.is_empty()
                || last.is_some_and(|e| {
                    e.step == run.memo.step && !(e.answered || e.used || e.stopped)
                }))
    }))
}

pub(super) const RESUMED: &str = "Resumed after the worker was lost.";

/// Whether the last request for this step was refused before anything left
/// this computer, or by a plan without room, and not because of the run.
pub(super) fn kept_back(db: &Connection, id: &str, step: i64) -> Result<bool> {
    let memo = load(db, id)?.memo;
    let last = memo.exchanges.iter().rfind(|e| e.step == step);
    Ok(last.is_some_and(|e| {
        !e.reached() && !e.used && !e.stopped && !super::consult::oversized(&e.unusable)
    }))
}

pub(super) fn resume(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<RunView> {
    wake(db, id, emit)?;
    if let Some(part) = parts::current(db, &load(db, id)?)?
        && (part.state == RunState::Stopped || part.state == RunState::Working && !part.active)
    {
        wake(db, &part.id, emit)?;
    }
    race::wake(db, id, emit)?;
    drive(db, id, emit)?;
    parts::follow(db, id, emit)?;
    view(db, id)
}

/// Let a run that was stopped or lost its worker go on.
pub(super) fn wake(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<()> {
    let mut run = load(db, id)?;
    if matches!(run.state, RunState::Verified | RunState::Unverified) {
        return Err(FINISHED.into());
    }
    let Some(_driver) = take(&run.space)? else {
        return Err(BUSY.into());
    };
    // A stop request nobody is left to honour must not end the resume.
    let _ = fs::remove_file(halt_file(&run.space)?);
    let did = run.stage;
    match run.state {
        RunState::Stopped => {
            parts::waited(&mut run);
            run.state = if run.memo.ask.is_some() {
                RunState::Waiting
            } else {
                RunState::Working
            };
            save(db, &mut run, Some((did, "Resumed.")), emit)?;
        }
        RunState::Working => {
            parts::waited(&mut run);
            save(db, &mut run, Some((did, RESUMED)), emit)?;
        }
        _ => {}
    }
    Ok(())
}

/// The commits of a verified change, oldest first. What it was asked to
/// change comes before it, exactly as that would have been delivered, so one
/// branch can be moved forward to the other.
pub(super) fn commits(run: &Run) -> Result<Vec<space::Commit>> {
    let kept = run.memo.kept.as_ref().ok_or("No change was kept.")?;
    let opinions = run.memo.opinions.iter().rev();
    let opinion = opinions
        .filter(|o| o.attempt == run.attempt)
        .find(|o| o.verdict == Verdict::Accept)
        .map_or("nobody", |o| &o.by);
    let checks: Vec<&str> = run.memo.table.iter().map(|r| r.check.as_str()).collect();
    let message = format!(
        "{}\n\nGoal: {}\n\nProposed by {}. Reviewed by {opinion}.{}\nChecks passed by Formation: {}.\n\nFormation-Run: {}\nFormation-Patch: {}\n",
        run.memo.summary,
        run.goal,
        run.memo.author,
        if run.script.is_some() {
            " Their replies are simulated."
        } else {
            ""
        },
        checks.join(", "),
        run.id,
        kept.sha256,
    );
    let earlier = run.memo.revises.as_ref();
    let mut commits = earlier.map(|r| r.commits.clone()).unwrap_or_default();
    if run.memo.moving.is_some()
        && let Some(last) = commits.last_mut()
    {
        last.message.push_str(&format!(
            "\nBrought up to date by Formation. Checks passed there: {}.\n\nFormation-Run: {}\nFormation-Patch: {}\n",
            checks.join(", "),
            run.id,
            kept.sha256
        ));
        return Ok(commits);
    }
    let own = parts::commits(run);
    // The last part's commit also carries what the whole came to, unless a
    // correction after the parts has a commit of its own.
    let joined = own.last().is_some_and(|c| c.head == kept.head);
    commits.extend(own);
    match commits.last_mut() {
        Some(last) if joined => last.message.push_str(&format!("\n{message}")),
        _ => commits.push(space::Commit {
            head: kept.head.clone(),
            message,
            at: run.created,
        }),
    }
    Ok(commits)
}

/// Put a verified change on a new branch of the linked repository. The commit
/// is made in the private copy, on top of the commit the run started from,
/// and carries exactly the files the checks measured. Asking twice for the
/// same branch changes nothing, so a lost worker is safe to repeat.
pub(super) fn deliver(
    db: &mut Connection,
    id: &str,
    branch: &str,
    confirmed: bool,
    emit: &mut Emit,
) -> Result<RunView> {
    if !confirmed {
        return Err("Confirm adding a branch to the linked repository.".into());
    }
    let mut run = load(db, id)?;
    {
        let Some(_driver) = take(&run.space)? else {
            return Err(BUSY.into());
        };
        run = load(db, id)?;
        if run.whole.is_some() {
            return Err("This is one part of a larger goal. Deliver the whole instead.".into());
        }
        if run.state != RunState::Verified {
            return Err("Only a verified change can be put on a branch.".into());
        }
        let suggested = match &run.memo.delivered {
            None => repos::begun(db, &run.space)?.map(|cut| cut.branch),
            Some(_) => None,
        }
        .unwrap_or_else(|| branch_for(&run.goal, &run.id));
        let branch = if branch.is_empty() {
            &suggested
        } else {
            branch
        };
        if !valid_branch(branch) {
            return Err("Name the branch with letters, digits, dots, dashes and slashes.".into());
        }
        if let Some(there) = &run.memo.delivered
            && there.branch != branch
        {
            return Err("This change is already on a branch of the linked repository.".into());
        }
        put(db, &mut run, branch, emit)?;
    }
    view(db, id)
}

/// Add the branch and remember it. The caller holds the run.
pub(super) fn put(db: &mut Connection, run: &mut Run, branch: &str, emit: &mut Emit) -> Result<()> {
    let landed = repos::deliver(db, &run.space, &commits(run)?, branch)?;
    if run.memo.delivered.is_none() {
        let note = match landed.places.len() {
            0 | 1 => "Put the verified change on a new branch of the linked repository. Its checkout and files are as they were.".into(),
            n => format!("Put the verified change on a new branch in each of {n} repositories. Their checkouts and files are as they were."),
        };
        run.memo.delivered = Some(Delivered {
            branch: branch.to_owned(),
            commit: landed.commit,
            at: now(),
            places: landed.places,
        });
        save(db, run, Some((Stage::Prepare, &note)), emit)?;
    }
    repos::settled(db, &run.space)
}

/// Take a delivered branch back and keep the change, so it can go on a branch
/// again. A branch that moved, or that a worktree is on, is left alone.
pub(super) fn undeliver(
    db: &mut Connection,
    id: &str,
    confirmed: bool,
    emit: &mut Emit,
) -> Result<RunView> {
    if !confirmed {
        return Err("Confirm removing the branch from the linked repository.".into());
    }
    let mut run = load(db, id)?;
    {
        let Some(_driver) = take(&run.space)? else {
            return Err(BUSY.into());
        };
        run = load(db, id)?;
        // A delivery that was cut off is taken back in the same way.
        let there = match run.memo.delivered.clone() {
            Some(there) => there,
            None => repos::begun(db, &run.space)?.ok_or("This change is not on a branch.")?,
        };
        let note = if repos::undeliver(db, &run.space, &there)? {
            if there.places.len() > 1 {
                "Removed the branch from every repository. The verified change is kept."
            } else {
                "Removed the branch from the linked repository. The verified change is kept."
            }
        } else {
            "The branch was already gone from the linked repository. The verified change is kept."
        };
        run.memo.delivered = None;
        save(db, &mut run, Some((Stage::Prepare, note)), emit)?;
        repos::settled(db, &run.space)?;
    }
    view(db, id)
}

/// Ask a run to stop, as its owner does. One model in a race is taken out of
/// it, and the others go on.
pub(super) fn stop(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<RunView> {
    let run = load(db, id)?;
    if !run.memo.entrant.is_empty() && !remote::is_away(db, run.whole.as_deref().unwrap_or(id))? {
        return race::withdraw(db, id, emit);
    }
    halt(db, id, emit)
}

/// Ask a run to stop. A run with no worker stops at once. A working run sees
/// the request at its next step, and a check in progress is ended.
pub(super) fn halt(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<RunView> {
    let mut run = load(db, id)?;
    let whole = run.whole.clone().unwrap_or_else(|| id.to_owned());
    if remote::is_away(db, &whole)? {
        return remote::halt(db, &whole, emit);
    }
    if matches!(run.state, RunState::Working | RunState::Waiting) {
        // The part first. The whole has stopped only once its part has.
        let mut settled = match parts::current(db, &run)? {
            Some(part) => !matches!(
                halt(db, &part.id, emit)?.state,
                RunState::Working | RunState::Waiting
            ),
            None => true,
        };
        let racers = race::unfinished(db, &run)?;
        if !racers.is_empty() {
            // The race sees that it is to stop, and not that a model failed.
            touch(&halt_file(&run.space)?)?;
        }
        for racer in racers {
            settled &= !matches!(
                halt(db, &racer.id, emit)?.state,
                RunState::Working | RunState::Waiting
            );
        }
        run = load(db, id)?;
        if matches!(run.state, RunState::Working | RunState::Waiting) {
            match drive_lock(&run.space)? {
                Some(_driver) if settled => park(db, &mut run, STOPPED, emit)?,
                _ => touch(&halt_file(&run.space)?)?,
            }
        }
    }
    if run.whole.is_some() {
        parts::follow(db, id, emit)?;
    }
    view(db, id)
}

/// Verified changes of a project that are not on a branch, newest first. One
/// that a later verified run already holds is left out.
pub(super) fn finished(db: &Connection, project: i64) -> Result<Vec<String>> {
    let held: Vec<String> = db
        .prepare(
            "SELECT j.value FROM runs, json_each(runs.memo,'$.revises.runs') j
             WHERE project=? AND whole IS NULL AND state='verified'",
        )?
        .query_map([project], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut found: Vec<String> = db
        .prepare(
            "SELECT id FROM runs WHERE project=? AND whole IS NULL AND state='verified'
             AND json_extract(memo,'$.delivered') IS NULL ORDER BY updated DESC,rowid DESC",
        )?
        .query_map([project], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    found.retain(|id| !held.contains(id));
    Ok(found)
}

/// What a run's kept change is, for someone who cannot see it.
pub(super) fn told(db: &Connection, id: &str) -> Result<super::Told> {
    let run = load(db, id)?;
    Ok(super::Told {
        files: run.memo.kept.map_or(0, |k| k.files.len()),
        accepted: run
            .memo
            .opinions
            .into_iter()
            .rfind(|o| o.attempt == run.attempt && o.verdict == Verdict::Accept)
            .map(|o| o.by),
        summary: run.memo.summary,
    })
}

pub(super) fn evidence(db: &Connection, id: &str) -> Result<Bundle> {
    let run = load(db, id)?;
    let copy = space::load(db, &run.space)?;
    let repository: String = db.query_row(
        "SELECT identity FROM links WHERE project=?",
        [run.project],
        |r| r.get(0),
    )?;
    // The baseline once, then every attempt's results in order.
    let table = &run.memo.table;
    let mut wanted: Vec<i64> = table.iter().filter_map(|r| r.before_result).collect();
    for attempt in &run.memo.attempts {
        wanted.extend(attempt.table.iter().filter_map(|r| r.after_result));
    }
    wanted.extend(table.iter().filter_map(|r| r.after_result));
    for aside in &run.memo.beside {
        wanted.extend(aside.before_result.into_iter().chain(aside.after_result));
    }
    let mut results: Vec<Record> = vec![];
    for id in wanted {
        if !results.iter().any(|r| r.id == id)
            && let Ok(record) = runner::record(db, id)
        {
            results.push(record);
        }
    }
    let portions = parts::views(db, &run)?;
    let (racers, _) = race::views(db, &run)?;
    let altered = altered(db, &run)?;
    let searching = searches(db, &run)?;
    let kept = run.memo.kept;
    Ok(Bundle {
        altered,
        searching,
        schema: EVIDENCE_SCHEMA.into(),
        journal: journal(db, &run.id)?,
        parts: portions,
        racers,
        moved: moved_past(db, &copy, run.memo.delivered.as_ref()),
        revises: run.memo.revises.as_ref().map(Revision::shown),
        rules: run.memo.rules.iter().map(Rule::shown).collect(),
        run: run.id,
        goal: run.goal,
        state: run.state,
        simulated: run.script.is_some(),
        repository,
        members: copy.members,
        base: copy.base,
        head: kept.as_ref().map_or(copy.head, |k| k.head.clone()),
        runner_digest: run.memo.runner_digest,
        criteria: run.memo.criteria.map(Box::new),
        criteria_digest: run.memo.criteria_digest,
        policy: run.policy,
        table: run.memo.table,
        beside: run.memo.beside,
        sights: run.memo.sights,
        results,
        opinions: run.memo.opinions,
        authors: run.memo.authors,
        exchanges: run.memo.exchanges,
        attempts: run.memo.attempts,
        files: kept.as_ref().map(|k| k.files.clone()).unwrap_or_default(),
        patch_sha256: kept.as_ref().map(|k| k.sha256.clone()).unwrap_or_default(),
        patch: kept.map(|k| k.patch).unwrap_or_default(),
    })
}

/// The owner's note with what they said about lines of this run's result.
pub(super) fn remarked(
    db: &Connection,
    id: &str,
    note: String,
    remarks: &[Remark],
) -> Result<String> {
    if remarks.is_empty() {
        return Ok(note);
    }
    let run = load(db, id)?;
    let kept = run.memo.kept.as_ref().ok_or("No change was kept.")?;
    let note = with_remarks(&note, &quote(&kept.patch, remarks)?);
    if !valid_goal(&note) {
        return Err("Your note and comments are too long together. Keep them under 4000 characters with the lines they are about, or send some of them later.".into());
    }
    Ok(note)
}

pub(super) fn discard(db: &mut Connection, id: &str, confirmed: bool) -> Result<()> {
    if !confirmed {
        return Err("Confirm removal of this run, its private copy and its results.".into());
    }
    let run = load(db, id)?;
    if run.whole.is_some() {
        return Err("This is one part of a larger goal. Remove the whole instead.".into());
    }
    repos::whole(db, &run.space)?;
    let mut spaces = vec![];
    {
        // Nothing may be working in any of them. The locks are held together
        // until every record is gone.
        let mut held = vec![];
        let ids: Vec<_> = (parts::ids(db, id)?.into_iter())
            .chain([id.to_owned()])
            .collect();
        for id in &ids {
            let space = load(db, id)?.space;
            held.push(take(&space)?.ok_or(BUSY)?);
            held.push(questions::hold(&space)?.ok_or(questions::BUSY)?);
            spaces.push(space);
        }
        let tx = db.transaction()?;
        used::runs_go(&tx, &ids)?;
        // An unfinished entry left without its run would begin the goal again.
        tx.execute(
            "DELETE FROM queue WHERE state IN ('queued','running')
             AND run IN (SELECT id FROM runs WHERE id=?1 OR whole=?1)",
            [id],
        )?;
        tx.execute("DELETE FROM runs WHERE whole=?", [id])?;
        tx.execute("DELETE FROM runs WHERE id=?", [id])?;
        tx.commit()?;
    }
    for space in spaces {
        space::close(db, &space, true)?;
    }
    attach::sweep(db, &run.policy.attached)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &str, bytes: usize) -> Edit {
        Edit::Write {
            path: path.into(),
            text: "x".repeat(bytes),
            executable: None,
        }
    }

    #[test]
    fn a_patch_that_rewrites_earlier_tests_is_known_by_its_lost_lines() {
        let patch = "diff --git a/src/a.py b/src/a.py\n--- a/src/a.py\n+++ b/src/a.py\n@@ -1 +1 @@\n-x\n+y\n\
            diff --git a/tests/more.py b/tests/more.py\n--- a/tests/more.py\n+++ b/tests/more.py\n@@ -1 +1,2 @@\n x\n+--- a/tests/no.py\n\
            diff --git a/tests/new.py b/tests/new.py\nnew file mode 100644\n--- /dev/null\n+++ b/tests/new.py\n@@ -0,0 +1 @@\n+x\n\
            diff --git a/tests/my own.py b/tests/my own.py\n--- a/tests/my own.py\t\n+++ b/tests/my own.py\t\n@@ -1,2 +1 @@\n--- a/tests/no.py\n-x\n+y\n";
        assert_eq!(losing(patch), ["src/a.py", "tests/my own.py"]);
        for path in [
            "tests/a.py",
            "pkg/a_test.go",
            "test_a.py",
            "web/a.spec.ts",
            "src/AppTest.java",
            "crate/tests/b/c.rs",
        ] {
            assert!(holds_tests(path), "{path}");
        }
        for path in ["src/latest.py", "src/contest/a.rs", "attestation.go"] {
            assert!(!holds_tests(path), "{path}");
        }
    }

    #[test]
    fn a_change_stays_inside_policy_and_outside_protected_paths() {
        let policy = Policy {
            max_files: 2,
            max_bytes: 100,
            allow: vec!["src".into(), "docs/guide.md".into()],
            deny: vec!["src/generated".into()],
            ..Default::default()
        };
        let protect = vec!["tests".into(), "src/contract.rs".into()];
        let ok = |edits: &[Edit]| objection(&policy, &protect, edits);
        assert_eq!(
            ok(&[write("src/lib.rs", 10), write("docs/guide.md", 10)]),
            None
        );
        let delete = Edit::Delete {
            path: "tests/unit.rs".into(),
        };
        for (edits, needle) in [
            (vec![], "1 to 2"),
            (
                vec![write("src/a", 1), write("src/b", 1), write("src/c", 1)],
                "1 to 2",
            ),
            (vec![write("src/lib.rs", 101)], "101 bytes"),
            (vec![write("tests/unit.rs", 1)], "frozen criteria protect"),
            (vec![delete], "frozen criteria protect"),
            (vec![write("src/contract.rs", 1)], "frozen criteria protect"),
            (vec![write("src/generated/api.rs", 1)], "policy closes"),
            (
                vec![write("docs/other.md", 1)],
                "outside the owner's allowed",
            ),
            (vec![write("srcs/lib.rs", 1)], "outside the owner's allowed"),
        ] {
            let said = ok(&edits).unwrap_or_default();
            assert!(said.contains(needle), "{said} / {needle}");
        }
        // The same folders bind the tests that criteria add.
        for (path, open) in [
            ("src/tests.rs", true),
            ("src/generated/t.rs", false),
            ("build.rs", false),
            ("scripts/check.py", false),
        ] {
            assert_eq!(barred(&policy, path).is_none(), open, "{path}");
        }
        // With no allow list the whole repository is open, except closed paths.
        let open = Policy::default();
        assert_eq!(
            objection(&open, &protect, &[write("anywhere/file", 1)]),
            None
        );
        assert!(objection(&open, &protect, &[write("tests/deep/file", 1)]).is_some());
    }

    #[test]
    fn a_model_is_named_aloud_without_its_maker() {
        assert_eq!(
            aloud("Asked OrcaRouter anthropic/claude-haiku-5.5 for a change. Request 1 of 8."),
            "Asked OrcaRouter claude-haiku-5.5 for a change. Request 1 of 8."
        );
        assert_eq!(
            aloud("Read 2 files as evidence."),
            "Read 2 files as evidence."
        );
    }

    #[test]
    fn output_tails_respect_character_boundaries() {
        assert_eq!(tail("abcdef", 3), "def");
        assert_eq!(tail("abc", 10), "abc");
        assert_eq!(tail("aé", 1), "");
        assert_eq!(tail("aé", 2), "é");
        assert_eq!(count(1, "file", "files"), "1 file");
        assert_eq!(count(0, "file", "files"), "0 files");
    }
}
