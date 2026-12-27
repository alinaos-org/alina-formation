//! A larger goal as several runs, one after another.
//!
//! The whole is an ordinary run that asks for parts instead of criteria. The
//! owner approves them, unless the policy already did. Each part is then an
//! ordinary run of its own, with its own frozen criteria, checks and review,
//! in a copy opened where the part before it ended. A verified part joins the
//! whole as one checkpoint. When every part has joined, the whole runs the
//! checks and the review again on everything together, and only that can
//! verify it. A model can propose parts. It cannot approve them.
use super::{
    cycle::{self, BUSY, Emit, Memo, NOT_WAITING, Rehearsed, Run},
    runner, space,
};
use crate::{Result, bench::*, protocol::nonce, snapshot};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// One part as its whole keeps it.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Piece {
    goal: String,
    /// Its run. Chosen before that run exists, so a lost worker opens it once.
    run: String,
    /// The private copy for that run, chosen with it.
    space: String,
    /// The whole's checkpoint once this part joined it.
    head: String,
    summary: String,
    author: String,
    reviewer: String,
    /// Test files this part added. Later parts leave them alone.
    tests: Vec<String>,
    failed: Vec<String>,
    /// Why the last failed run did not stand, for the next one.
    lesson: String,
}

impl Piece {
    fn new(goal: String) -> Self {
        Self {
            goal,
            ..Self::default()
        }
    }
    fn done(&self) -> bool {
        !self.head.is_empty()
    }
}

fn numbered<'a>(goals: impl Iterator<Item = (usize, &'a str)>) -> String {
    goals
        .map(|(i, goal)| format!("\n{}. {goal}", i + 1))
        .collect()
}

/// Everyone who wrote part of the change a run would have reviewed.
pub(super) fn wrote(run: &Run) -> impl Iterator<Item = &str> {
    run.memo
        .portions
        .iter()
        .map(|p| p.author.as_str())
        .chain([run.memo.author.as_str()])
        .filter(|by| !by.is_empty())
}

/// Every run that was ever a part of this one.
pub(super) fn ids(db: &Connection, whole: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare("SELECT id FROM runs WHERE whole=? ORDER BY part,created")?
        .query_map([whole], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Model requests all parts have used, whatever became of them.
pub(super) fn spent(db: &Connection, whole: &str) -> Result<u32> {
    Ok(db.query_row(
        "SELECT coalesce(sum(coalesce(json_extract(memo,'$.consults'),0)),0)
         FROM runs WHERE whole=?",
        [whole],
        |r| r.get(0),
    )?)
}

fn exists(db: &Connection, id: &str) -> Result<bool> {
    Ok(db.prepare("SELECT 1 FROM runs WHERE id=?")?.exists([id])?)
}

/// The part a split run is on, once it has a run.
pub(super) fn current(db: &Connection, run: &Run) -> Result<Option<RunView>> {
    if !run.memo.approved || run.memo.together {
        return Ok(None);
    }
    match run.memo.portions.iter().find(|p| !p.done()) {
        Some(p) if !p.run.is_empty() && exists(db, &p.run)? => cycle::view(db, &p.run).map(Some),
        _ => Ok(None),
    }
}

pub(super) fn views(db: &Connection, run: &Run) -> Result<Vec<Portion>> {
    run.memo
        .portions
        .iter()
        .map(|p| {
            let state: Option<String> = db
                .query_row("SELECT state FROM runs WHERE id=?", [&p.run], |r| r.get(0))
                .optional()?;
            Ok(Portion {
                goal: p.goal.clone(),
                run: p.run.clone(),
                state: state.as_deref().and_then(RunState::parse),
                summary: p.summary.clone(),
                done: p.done(),
                failed: p.failed.clone(),
            })
        })
        .collect()
}

/// Take a proposed split. Returns its journal line.
pub(super) fn propose(run: &mut Run, goals: Vec<String>) -> String {
    let parts = cycle::count(goals.len(), "part", "parts");
    run.memo.portions = goals.iter().cloned().map(Piece::new).collect();
    if run.policy.preapproved {
        run.memo.approved = true;
        run.memo.ask = None;
        run.stage = Stage::Propose;
        run.state = RunState::Working;
        return format!("Split the goal into {parts}. The policy approved them in advance.");
    }
    run.memo.ask = Some(Ask::Approve {
        goal: run.goal.clone(),
        parts: goals,
    });
    run.memo.step += 1;
    format!("Proposed {parts}. They wait for your approval.")
}

/// The owner's decision on the parts. It also replaces the parts that are
/// left after a run stopped, and can end the work with those that are done.
pub(super) fn approve(
    db: &mut Connection,
    id: &str,
    step: i64,
    goals: Option<Vec<String>>,
    confirmed: bool,
    emit: &mut Emit,
) -> Result<RunView> {
    if !confirmed {
        return Err("Confirm the parts before they start.".into());
    }
    {
        let space = cycle::load(db, id)?.space;
        let Some(_driver) = cycle::take(&space)? else {
            return Err(BUSY.into());
        };
        let mut run = cycle::load(db, id)?;
        let first =
            run.state == RunState::Waiting && matches!(run.memo.ask, Some(Ask::Approve { .. }));
        let later = run.state == RunState::Stopped && run.memo.approved && !run.memo.together;
        if step != run.memo.step || !(first || later) {
            return Err(NOT_WAITING.into());
        }
        if let Some(goals) = goals {
            let done = run.memo.portions.iter().filter(|p| p.done()).count();
            if done + goals.len() == 0 {
                return Err("Name at least one part.".into());
            }
            validate_parts(&goals, MAX_SPLIT - done)?;
            if let Some(part) = current(db, &run)? {
                if part.state == RunState::Verified {
                    return Err(
                        "The part this run is on is verified. Resume to join it first.".into(),
                    );
                }
                set_aside(db, &part.id, emit)?;
            }
            run.memo.portions.truncate(done);
            run.memo.portions.extend(goals.into_iter().map(Piece::new));
        } else if later {
            return Err("Name the parts that are left, or resume.".into());
        }
        run.memo.approved = true;
        run.memo.ask = None;
        run.state = RunState::Working;
        run.stage = Stage::Propose;
        let left = run.memo.portions.iter().filter(|p| !p.done()).count();
        let note = match left {
            0 => "You chose to end with the parts that are done.".into(),
            n => format!("You approved {}.", cycle::count(n, "part", "parts")),
        };
        cycle::save(db, &mut run, Some((Stage::Criteria, &note)), emit)?;
    }
    cycle::drive(db, id, emit)?;
    cycle::view(db, id)
}

/// End a part's run that the owner replaced. Its record stays.
fn set_aside(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<()> {
    let mut run = cycle::load(db, id)?;
    let Some(_driver) = cycle::take(&run.space)? else {
        return Err(BUSY.into());
    };
    if run.state != RunState::Unverified {
        run.state = RunState::Unverified;
        run.memo.ask = None;
        let did = run.stage;
        let note = "Set aside because the owner changed the parts.";
        cycle::save(db, &mut run, Some((did, note)), emit)?;
    }
    Ok(())
}

/// Once a part has ended or stopped, let its whole see that and go on.
pub(super) fn follow(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<()> {
    let run = cycle::load(db, id)?;
    let (Some(whole), false) = (
        run.whole,
        matches!(run.state, RunState::Working | RunState::Waiting),
    ) else {
        return Ok(());
    };
    match cycle::drive(db, &whole, emit) {
        // Whoever holds it is looking at its parts already.
        Err(e) if e.to_string() == BUSY => Ok(()),
        done => done,
    }
}

/// Move a split run on by one transition while its parts are done. Returns
/// false when nothing more can happen without someone else.
pub(super) fn tend(db: &mut Connection, run: &mut Run, emit: &mut Emit) -> Result<bool> {
    let of = run.memo.portions.len();
    let Some(at) = run.memo.portions.iter().position(|p| !p.done()) else {
        return gather(db, run, emit);
    };
    let name = format!("Part {} of {of}", at + 1);
    let part = run.memo.portions[at].run.clone();
    if part.is_empty() {
        run.memo.portions[at].run = nonce()?;
        run.memo.portions[at].space = nonce()?;
        run.memo.ask = None;
        run.state = RunState::Working;
        let note = format!("Starting part {} of {of}.", at + 1);
        cycle::save(db, run, Some((Stage::Propose, &note)), emit)?;
        return Ok(true);
    }
    if !exists(db, &part)? {
        open(db, run, at)?;
    }
    let mut child = cycle::load(db, &part)?;
    if matches!(child.state, RunState::Working | RunState::Waiting) {
        match cycle::drive(db, &part, emit) {
            Err(e) if e.to_string() != BUSY => return Err(e),
            _ => child = cycle::load(db, &part)?,
        }
    }
    match child.state {
        RunState::Working | RunState::Waiting => {
            let ask = Ask::Part {
                run: part,
                number: at as u32 + 1,
                of: of as u32,
            };
            if run.state != RunState::Waiting || run.memo.ask.as_ref() != Some(&ask) {
                run.memo.ask = Some(ask);
                run.memo.step += 1;
                run.state = RunState::Waiting;
                cycle::save(db, run, None, emit)?;
            }
            Ok(false)
        }
        RunState::Stopped => {
            let why = format!("{name} was stopped. Resume continues from here.");
            cycle::park(db, run, &why, emit)?;
            Ok(false)
        }
        RunState::Unverified => {
            let piece = &mut run.memo.portions[at];
            piece.failed.push(std::mem::take(&mut piece.run));
            piece.lesson = child
                .memo
                .attempts
                .last()
                .map(|a| a.reason.clone())
                .unwrap_or_default();
            run.memo.ask = None;
            let why = format!(
                "{name} ended without a verified change. Resume tries it again, or change the parts that are left."
            );
            cycle::park(db, run, &why, emit)?;
            Ok(false)
        }
        RunState::Verified => {
            let kept = child.memo.kept.as_ref().ok_or("No change was kept.")?;
            let head = space::join(
                db,
                &run.space,
                &child.space,
                &kept.head,
                &child.memo.summary,
                kept.files.len(),
            )?;
            let added = |path: &str| kept.files.iter().any(|f| f.status == "A" && f.path == path);
            let tests = child.memo.criteria.iter().flat_map(|c| &c.tests);
            let piece = &mut run.memo.portions[at];
            piece.tests = tests
                .map(|e| e.path().to_owned())
                .filter(|p| added(p))
                .collect();
            piece.head = head;
            piece.summary = child.memo.summary.clone();
            piece.author = child.memo.author.clone();
            piece.reviewer = child
                .memo
                .opinions
                .iter()
                .rev()
                .find(|o| o.attempt == child.attempt && o.verdict == Verdict::Accept)
                .map(|o| o.by.clone())
                .unwrap_or_default();
            run.memo.ask = None;
            run.state = RunState::Working;
            let note = format!("{name} is verified and joined to the whole.");
            cycle::save(db, run, Some((Stage::Preserve, &note)), emit)?;
            Ok(true)
        }
    }
}

/// The requests a part may still make. One ceiling covers every part, and one
/// request is kept for the review of the whole.
fn share(db: &Connection, run: &Run) -> Result<u32> {
    let used = run.memo.consults + spent(db, &run.id)?;
    let review = u32::from(run.policy.review != ReviewRule::Off);
    Ok(run.policy.consults.saturating_sub(used + review))
}

/// Raise a run's ceiling on model requests, and that of the part it is on.
pub(super) fn allow(
    db: &mut Connection,
    id: &str,
    consults: u32,
    confirmed: bool,
    emit: &mut Emit,
) -> Result<RunView> {
    if !confirmed {
        return Err("Confirm the new ceiling on model requests.".into());
    }
    let mut run = cycle::load(db, id)?;
    if run.whole.is_some() {
        return Err("This is one part of a larger goal. Raise the ceiling of the whole.".into());
    }
    let Some(_driver) = cycle::take(&run.space)? else {
        return Err(BUSY.into());
    };
    run = cycle::load(db, id)?;
    if matches!(run.state, RunState::Verified | RunState::Unverified) {
        return Err("This run has finished.".into());
    }
    let mut policy = run.policy.clone();
    if consults <= policy.consults {
        return Err("Name a higher ceiling than the run has now.".into());
    }
    policy.consults = consults;
    validate_policy(&policy)?;
    run.policy = policy;
    let part = match current(db, &run)? {
        Some(part) => {
            let part = cycle::load(db, &part.id)?;
            let Some(held) = cycle::take(&part.space)? else {
                return Err(BUSY.into());
            };
            let mut policy = cycle::load(db, &part.id)?.policy;
            policy.consults = part.memo.consults + share(db, &run)?;
            Some((part.id, policy, held))
        }
        None => None,
    };
    let tx = db.transaction()?;
    let set = "UPDATE runs SET policy=? WHERE id=?";
    tx.execute(set, [serde_json::to_string(&run.policy)?.as_str(), id])?;
    if let Some((part, policy, _held)) = &part {
        tx.execute(set, [&serde_json::to_string(policy)?, part])?;
    }
    tx.commit()?;
    let note = format!("You raised the ceiling to {consults} model requests.");
    let did = run.stage;
    cycle::save(db, &mut run, Some((did, &note)), emit)?;
    cycle::view(db, id)
}

/// Open the run of one part, in a copy that starts where the last one ended.
fn open(db: &mut Connection, run: &Run, at: usize) -> Result<()> {
    let pieces = &run.memo.portions;
    let piece = &pieces[at];
    let goals = |from: usize, to: usize| numbered((from..to).map(|i| (i, pieces[i].goal.as_str())));
    let mut context = format!(
        "This is part {} of {} of a larger goal. Do only this part.\nThe larger goal: {}",
        at + 1,
        pieces.len(),
        run.goal
    );
    if at > 0 {
        context.push_str(&format!("\nDone already:{}", goals(0, at)));
    }
    if at + 1 < pieces.len() {
        context.push_str(&format!(
            "\nLeft for later parts:{}",
            goals(at + 1, pieces.len())
        ));
    }
    if !piece.lesson.is_empty() {
        context.push_str(&format!(
            "\nAn earlier run of this part did not stand. {}",
            piece.lesson
        ));
    }
    let mut policy = Policy {
        parts: 0,
        preapproved: false,
        consults: share(db, run)?,
        ..run.policy.clone()
    };
    for test in pieces[..at].iter().flat_map(|p| &p.tests) {
        if policy.deny.len() < 64 && !policy.deny.iter().any(|d| covers(d, test)) {
            policy.deny.push(test.clone());
        }
    }
    // The last part measured these files already.
    let (rehearsed, digest) = if !run.policy.rehearse {
        (vec![], String::new())
    } else if at == 0 {
        (
            run.memo.rehearsed.clone(),
            run.memo.rehearsed_digest.clone(),
        )
    } else {
        let before = cycle::load(db, &pieces[at - 1].run)?.memo;
        let inside = before.table.iter().filter_map(|r| {
            Some(Rehearsed {
                check: r.check.clone(),
                outcome: r.after?,
                result: r.after_result?,
            })
        });
        let outside = before.beside.iter().filter_map(|a| {
            Some(Rehearsed {
                check: a.check.clone(),
                outcome: a.after,
                result: a.after_result?,
            })
        });
        (inside.chain(outside).collect(), before.runner_digest)
    };
    let memo = Memo {
        context,
        rehearsed,
        rehearsed_digest: digest.clone(),
        runner_digest: digest,
        ..Memo::default()
    };
    let script = run.script.as_ref().map(|s| Script {
        schema: SCRIPT_SCHEMA.into(),
        replies: s.parts.get(at).cloned().unwrap_or_default(),
        parts: vec![],
    });
    let copy = space::beside(db, &run.space, &piece.space)?;
    cycle::enter(
        db,
        &piece.run,
        run.project,
        &copy.id,
        &piece.goal,
        &policy,
        script,
        &serde_json::to_string(&memo)?,
        Some((&run.id, at as u32 + 1)),
    )
}

/// Every part has joined. Check the whole change as one, by every check that
/// passed on the untouched code or that a part had to pass.
fn gather(db: &mut Connection, run: &mut Run, emit: &mut Emit) -> Result<bool> {
    let Some((digest, checks)) = runner::grant(db, run.project)? else {
        cycle::park(db, run, cycle::NO_GRANT, emit)?;
        return Ok(false);
    };
    let mut asked = vec![];
    for piece in &run.memo.portions {
        let part = cycle::load(db, &piece.run)?.memo;
        asked.extend(part.table.into_iter().map(|r| r.check));
    }
    let same = digest == run.memo.rehearsed_digest;
    let mut table = vec![];
    for check in checks {
        let seen = run
            .memo
            .rehearsed
            .iter()
            .find(|r| same && r.check == check.name);
        if !asked.contains(&check.name) && seen.is_none_or(|r| r.outcome != Outcome::Passed) {
            continue;
        }
        table.push(Row {
            before_millis: seen
                .and_then(|r| runner::record(db, r.result).ok())
                .map(|r| r.detail.millis),
            before_result: seen.map(|r| r.result),
            before: seen.map(|r| r.outcome),
            check: check.name,
            expected_before: Before::Any,
            after: None,
            after_millis: None,
            after_result: None,
        });
    }
    if table.is_empty() {
        let why = "The runner no longer grants a check that the parts had to pass. Restore it, then resume.";
        cycle::park(db, run, why, emit)?;
        return Ok(false);
    }
    // Whoever reviews or corrects the whole sees its files as they are now.
    let View::Patch { files, .. } = space::patch(db, &run.space)? else {
        return Err("The patch could not be read.".into());
    };
    let changed = files.into_iter().map(|f| f.path);
    let known = std::mem::take(&mut run.memo.evidence);
    let (mut evidence, mut bytes) = (Vec::<Excerpt>::new(), 0);
    for path in changed.chain(known.into_iter().map(|e| e.path)) {
        if evidence.len() == MAX_EVIDENCE_FILES || evidence.iter().any(|e| e.path == path) {
            continue;
        }
        // A deleted or binary file has nothing to show.
        if let Ok(View::Source {
            path, text, sha256, ..
        }) = space::read(db, &run.space, path)
            && bytes + text.len() <= MAX_EVIDENCE_BYTES / 2
        {
            bytes += text.len();
            evidence.push(Excerpt { path, text, sha256 });
        }
    }
    let head = space::load(db, &run.space)?.head;
    let pieces = &run.memo.portions;
    let tests: Vec<String> = pieces.iter().flat_map(|p| p.tests.clone()).collect();
    let criteria = Criteria {
        schema: CRITERIA_SCHEMA.into(),
        statement:
            "The parts together meet the goal, and every check passes on all of them at once."
                .into(),
        expect: table
            .iter()
            .map(|r| Expect {
                check: r.check.clone(),
                before: r.expected_before,
            })
            .collect(),
        tests: vec![],
        protect: tests.iter().take(64).cloned().collect(),
    };
    let done = numbered(pieces.iter().map(|p| p.goal.as_str()).enumerate());
    let author = pieces.last().map(|p| p.author.clone()).unwrap_or_default();
    let parts = cycle::count(pieces.len(), "part", "parts");
    let memo = &mut run.memo;
    memo.evidence = evidence;
    memo.criteria_digest = snapshot::hash(&serde_json::to_vec(&criteria)?);
    memo.criteria = Some(criteria);
    memo.runner_digest = digest;
    memo.frozen = head;
    memo.baseline = true;
    memo.protect = tests;
    memo.ask = None;
    memo.table = table;
    memo.context = format!("It was done in these parts:{done}");
    memo.author = author;
    memo.summary = format!("The whole goal, in {parts}");
    memo.together = true;
    run.attempt = 1;
    run.state = RunState::Working;
    run.stage = Stage::Test;
    let note = format!("Joined {parts}. Checking the whole change as one.");
    cycle::save(db, run, Some((Stage::Preserve, &note)), emit)?;
    Ok(true)
}

/// One checkpoint and commit message for each part that joined.
pub(super) fn commits(run: &Run) -> Vec<(String, String)> {
    let of = run.memo.portions.len();
    run.memo
        .portions
        .iter()
        .enumerate()
        .filter(|(_, p)| p.done())
        .map(|(i, p)| {
            let reviewer = if p.reviewer.is_empty() {
                "nobody"
            } else {
                &p.reviewer
            };
            (
                p.head.clone(),
                format!(
                    "{}\n\nPart {} of {of}: {}\n\nProposed by {}. Reviewed by {reviewer}.{}\n\nFormation-Run: {}\n",
                    p.summary,
                    i + 1,
                    p.goal,
                    p.author,
                    if run.script.is_some() {
                        " Their replies are simulated."
                    } else {
                        ""
                    },
                    p.run
                ),
            )
        })
        .collect()
}
