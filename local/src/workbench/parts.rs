//! A larger goal as several runs, one after another.
//!
//! The whole is an ordinary run that asks for parts instead of criteria. The
//! owner approves them, unless the policy already did. Each part is then an
//! ordinary run of its own, with its own frozen criteria, checks and review,
//! in a copy opened where the part before it ended. A verified part joins the
//! whole as one checkpoint. When every part has joined, the whole runs the
//! checks and the review again on everything together, and only that can
//! verify it. A model can propose parts. It cannot approve them.
//!
//! A shift uses the same machinery with no goal to split. A model says what is
//! worth improving, each improvement is one part, and one that does not stand
//! is left out instead of stopping the rest. When its parts are done it looks
//! again, until nothing is left to do or a limit the owner set is reached.
use super::{
    cycle::{self, BUSY, Emit, Memo, NOT_WAITING, Rehearsed, Run},
    now, race, runner, space, steady,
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
    /// Why a shift chose it, in the words of whoever proposed it.
    why: String,
    /// Why a shift left it out. Nothing of it is in the whole.
    left: String,
}

/// The runs of the parts that are in the whole.
pub(super) fn joined(memo: &cycle::Memo) -> impl Iterator<Item = &str> {
    memo.portions
        .iter()
        .filter(|p| p.done() && p.left.is_empty())
        .map(|p| p.run.as_str())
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
    fn settled(&self) -> bool {
        self.done() || !self.left.is_empty()
    }
}

pub(super) fn numbered<'a>(goals: impl Iterator<Item = (usize, &'a str)>) -> String {
    goals
        .map(|(i, goal)| format!("\n{}. {goal}", i + 1))
        .collect()
}

/// What each part that is in the result was to do.
pub(super) fn goals(memo: &Memo) -> impl Iterator<Item = String> {
    let done = memo.portions.iter().filter(|p| p.done());
    done.map(|p| p.goal.clone())
}

/// Everyone who wrote part of the change a run would have reviewed.
pub(super) fn wrote(run: &Run) -> impl Iterator<Item = &str> {
    run.memo
        .portions
        .iter()
        .map(|p| p.author.as_str())
        .chain([run.memo.author.as_str()])
        .chain(
            run.memo
                .moving
                .iter()
                .flat_map(|m| m.authors.iter().map(String::as_str)),
        )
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

pub(super) fn exists(db: &Connection, id: &str) -> Result<bool> {
    Ok(db.prepare("SELECT 1 FROM runs WHERE id=?")?.exists([id])?)
}

/// The part a split run is on, once it has a run.
pub(super) fn current(db: &Connection, run: &Run) -> Result<Option<RunView>> {
    if !run.memo.approved || run.memo.together {
        return Ok(None);
    }
    match run.memo.portions.iter().find(|p| !p.settled()) {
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
                why: p.why.clone(),
                left: p.left.clone(),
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
        let shift = run.policy.shift;
        if step != run.memo.step || !(first || later) {
            return Err(NOT_WAITING.into());
        }
        if let Some(goals) = goals {
            // Finished parts come first, so these are the ones that are left.
            let done = run.memo.portions.iter().filter(|p| p.settled()).count();
            if done + goals.len() == 0 && shift.is_none() {
                return Err("Name at least one part.".into());
            }
            let most = shift.map_or(MAX_SPLIT, |s| s.most as usize);
            validate_parts(&goals, most.saturating_sub(done))?;
            if let Some(part) = current(db, &run)? {
                if part.state == RunState::Verified {
                    return Err(
                        "The part this run is on is verified. Resume to join it first.".into(),
                    );
                }
                set_aside(
                    db,
                    &part.id,
                    "Set aside because the owner changed the parts.",
                    emit,
                )?;
            }
            // An owner who wants none of them has ended the shift.
            run.memo.dry |= goals.is_empty();
            let before = run.memo.portions.split_off(done);
            run.memo.portions.extend(goals.into_iter().map(|goal| {
                let why = before.iter().find(|p| p.goal == goal);
                Piece {
                    why: why.map(|p| p.why.clone()).unwrap_or_default(),
                    ..Piece::new(goal)
                }
            }));
        } else if later {
            return Err("Name the parts that are left, or resume.".into());
        }
        run.memo.approved = true;
        run.memo.ask = None;
        run.state = RunState::Working;
        run.stage = Stage::Propose;
        // The time a shift waited for its owner or sat stopped is not time it worked.
        waited(&mut run);
        let left = run.memo.portions.iter().filter(|p| !p.settled()).count();
        let note = match left {
            0 if shift.is_some() => "You chose to end with the improvements that are done.".into(),
            0 => "You chose to end with the parts that are done.".into(),
            n if shift.is_some() => format!(
                "You approved {}.",
                cycle::count(n, "improvement", "improvements")
            ),
            n => format!("You approved {}.", cycle::count(n, "part", "parts")),
        };
        cycle::save(db, &mut run, Some((Stage::Criteria, &note)), emit)?;
    }
    cycle::drive(db, id, emit)?;
    cycle::view(db, id)
}

/// End a part's run that nobody will finish. Its record stays.
pub(super) fn set_aside(db: &mut Connection, id: &str, why: &str, emit: &mut Emit) -> Result<()> {
    let mut run = cycle::load(db, id)?;
    let Some(_driver) = cycle::take(&run.space)? else {
        return Err(BUSY.into());
    };
    if run.state != RunState::Unverified {
        run.state = RunState::Unverified;
        run.memo.ask = None;
        run.memo.aside = why.to_owned();
        let did = run.stage;
        cycle::save(db, &mut run, Some((did, why)), emit)?;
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
    let Some(at) = run.memo.portions.iter().position(|p| !p.settled()) else {
        if look_again(db, run, emit)? {
            return Ok(true);
        }
        return gather(db, run, emit);
    };
    let shift = run.policy.shift.is_some();
    let name = if shift {
        format!("Improvement {}", at + 1)
    } else {
        format!("Part {} of {of}", at + 1)
    };
    let part = run.memo.portions[at].run.clone();
    if part.is_empty() {
        if let Some(why) = over(db, run, SHIFT_PIECE)? {
            for piece in &mut run.memo.portions[at..] {
                piece.left = format!("Not started. {why}");
            }
            let note = format!("{why} Nothing new is started.");
            cycle::save(db, run, Some((Stage::Propose, &note)), emit)?;
            return Ok(true);
        }
        run.memo.portions[at].run = nonce()?;
        run.memo.portions[at].space = nonce()?;
        run.memo.ask = None;
        run.state = RunState::Working;
        let note = if shift {
            format!("Starting improvement {}.", at + 1)
        } else {
            format!("Starting part {} of {of}.", at + 1)
        };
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
        RunState::Unverified if shift => {
            let piece = &mut run.memo.portions[at];
            piece.failed.push(piece.run.clone());
            piece.left = shortfall(&child);
            run.memo.ask = None;
            run.state = RunState::Working;
            let note = format!("{name} was left out. {}", piece.left);
            cycle::save(db, run, Some((Stage::Propose, &note)), emit)?;
            Ok(true)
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
            let origin = space::load(db, &child.space)?.origin;
            let head = space::join(
                db,
                &run.space,
                &child.space,
                &origin,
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
    // A shift has no larger goal to review its parts against.
    let review = run.policy.review != ReviewRule::Off && run.policy.shift.is_none();
    Ok(run.policy.consults.saturating_sub(used + u32::from(review)))
}

/// Take what a survey found. Returns its journal line.
pub(super) fn survey(run: &mut Run, mut ideas: Vec<Idea>) -> String {
    let memo = &mut run.memo;
    ideas.retain(|i| !memo.portions.iter().any(|p| p.goal == i.goal));
    memo.round = memo.portions.len();
    let found = cycle::count(ideas.len(), "improvement", "improvements");
    memo.dry = ideas.is_empty();
    memo.portions.extend(ideas.into_iter().map(|i| Piece {
        why: i.why,
        ..Piece::new(i.goal)
    }));
    if memo.dry || run.policy.preapproved {
        memo.approved = true;
        memo.ask = None;
        run.stage = Stage::Propose;
        run.state = RunState::Working;
        return if memo.dry {
            "Found nothing more that is worth changing.".into()
        } else {
            format!("Found {found} worth making. The policy approved them in advance.")
        };
    }
    memo.ask = Some(Ask::Approve {
        goal: run.goal.clone(),
        parts: memo.portions[memo.round..]
            .iter()
            .map(|p| p.goal.clone())
            .collect(),
    });
    memo.step += 1;
    format!("Found {found} worth making. They wait for your approval.")
}

/// Leave out the time a shift spent waiting or stopped.
pub(super) fn waited(run: &mut Run) {
    slept(run, (now() - run.updated).max(0));
}

/// The same for a time that is known.
pub(super) fn slept(run: &mut Run, seconds: i64) {
    if run.memo.began > 0 {
        run.memo.began += seconds;
        steady::forget(&run.id);
    }
}

/// The limit of its owner's that a shift has reached, if any, for work that
/// takes this many requests.
fn over(db: &Connection, run: &Run, needs: u32) -> Result<Option<&'static str>> {
    let Some(shift) = run.policy.shift else {
        return Ok(None);
    };
    let seconds = i64::from(shift.minutes) * 60;
    let worked = now() - run.memo.began - steady::unsettled(&run.id);
    if seconds > 0 && run.memo.began > 0 && worked >= seconds {
        return Ok(Some("The time you set is over."));
    }
    // With no model requests at all, a person or a script answers.
    if run.policy.consults > 0 && share(db, run)? < needs {
        return Ok(Some("Too few model requests are left."));
    }
    Ok(None)
}

/// How many improvements a survey may name.
pub(super) fn room(db: &Connection, run: &Run) -> Result<u32> {
    let shift = run.policy.shift.ok_or("This run is not a shift.")?;
    let left = shift.most.saturating_sub(run.memo.portions.len() as u32);
    let paid = match run.policy.consults {
        0 => u32::MAX,
        _ => share(db, run)?.saturating_sub(1) / SHIFT_PIECE,
    };
    Ok(left.min(paid).clamp(1, MAX_SPLIT as u32))
}

/// Once every improvement a shift found is settled, look for more. Returns
/// false when it should end instead.
fn look_again(db: &mut Connection, run: &mut Run, emit: &mut Emit) -> Result<bool> {
    let Some(shift) = run.policy.shift else {
        return Ok(false);
    };
    let last = &run.memo.portions[run.memo.round.min(run.memo.portions.len())..];
    // A round in which nothing stood is a reason to stop spending.
    if run.memo.dry
        || run.memo.portions.len() >= shift.most as usize
        || !last.iter().any(Piece::done)
        || over(db, run, 2 + SHIFT_PIECE)?.is_some()
    {
        return Ok(false);
    }
    run.memo.approved = false;
    cycle::look(db, run)?;
    let note = "Every improvement found so far is settled. Looking for more.";
    cycle::save(db, run, Some((Stage::Propose, note)), emit)?;
    Ok(true)
}

/// What a request in a shift should know besides the owner's words.
pub(super) fn outlook(db: &Connection, run: &Run) -> Result<String> {
    let mut text = "Formation is looking for improvements to make to this project by itself. The line above says what the owner wants it to look for.".to_owned();
    let list = |title: &str, pick: &dyn Fn(&Piece) -> bool| {
        let chosen = run
            .memo
            .portions
            .iter()
            .enumerate()
            .filter(|(_, p)| pick(p));
        let goals = numbered(chosen.map(|(i, p)| (i, p.goal.as_str())));
        if goals.is_empty() {
            goals
        } else {
            format!("\n{title}:{goals}")
        }
    };
    text.push_str(&list("Done already", &Piece::done));
    text.push_str(&list(
        "Tried and left out, so do not propose it again",
        &|p| !p.left.is_empty(),
    ));
    let others = elsewhere(db, run)?;
    if !others.is_empty() {
        text.push_str("\nOther work on this project is doing or has done these. They may be missing from the files you see, so do not propose them again:");
        text.push_str(&numbered(others.iter().map(String::as_str).enumerate()));
    }
    Ok(text)
}

/// What the project's other runs do or did, the newest first. Two shifts in
/// one night otherwise find the same fault, because neither result is in the
/// project yet.
fn elsewhere(db: &Connection, run: &Run) -> Result<Vec<String>> {
    const MOST: usize = 24;
    let ids = db
        .prepare(
            "SELECT id FROM runs WHERE project=? AND id<>? AND whole IS NULL
             AND state<>'unverified' ORDER BY updated DESC,rowid DESC LIMIT 24",
        )?
        .query_map((run.project, &run.id), |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut found: Vec<String> = vec![];
    for id in ids {
        let other = cycle::load(db, &id)?;
        let goals: Vec<String> = if other.policy.shift.is_some() {
            let kept = other.memo.portions.iter().filter(|p| p.left.is_empty());
            kept.map(|p| p.goal.clone()).collect()
        } else {
            let line = other.goal.split_whitespace().collect::<Vec<_>>().join(" ");
            vec![line.chars().take(400).collect()]
        };
        for goal in goals {
            if !found.contains(&goal) {
                found.push(goal);
            }
        }
    }
    found.truncate(MOST);
    Ok(found)
}

/// Why an improvement did not stand, in Formation's own words.
fn shortfall(child: &Run) -> String {
    if !child.memo.aside.is_empty() {
        return child.memo.aside.clone();
    }
    match child.memo.attempts.last().map(|a| a.standing) {
        Some(Standing::Rejected) => "The reviewer rejected it.",
        Some(Standing::Failed) => "Its checks did not pass.",
        Some(_) => "No usable change was proposed.",
        None => "Its acceptance test did not show the fault it was meant to.",
    }
    .into()
}

pub(super) const USELESS: &str = "No usable answer came back for it.";
pub(super) const LOST: &str =
    "A request for it failed on the way. It was not sent again, because it may have been counted.";

/// The model's own reason for leaving one out, cut to fit a line.
pub(super) fn declined(db: &Connection, id: &str) -> Result<String> {
    let memo = cycle::load(db, id)?.memo;
    let reason = memo.exchanges.last().map_or("", |e| e.declined.as_str());
    let mut short: String = reason.chars().take(200).collect();
    if short.len() < reason.len() {
        short.push('…');
    }
    Ok(format!("Looking closer, the model declined it. {short}"))
}

/// Whether the last improvement a shift settled was lost to a failed request.
pub(super) fn lost_last(db: &Connection, id: &str) -> Result<bool> {
    let run = cycle::load(db, id)?;
    let last = run.memo.portions.iter().rfind(|p| p.settled());
    Ok(last.is_some_and(|p| p.left == LOST))
}

/// End the improvement a shift is on and let the shift go on without it.
pub(super) fn give_up(db: &mut Connection, id: &str, why: &str, emit: &mut Emit) -> Result<()> {
    set_aside(db, id, why, emit)?;
    follow(db, id, emit)
}

/// Stop a shift from looking for more work and finish with what it has.
pub(super) fn enough(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<()> {
    {
        let space = cycle::load(db, id)?.space;
        let Some(_driver) = cycle::take(&space)? else {
            return Err(BUSY.into());
        };
        let mut run = cycle::load(db, id)?;
        if run.policy.shift.is_none() || run.memo.approved || run.state != RunState::Waiting {
            return Ok(());
        }
        let did = run.stage;
        run.memo.dry = true;
        run.memo.approved = true;
        run.memo.ask = None;
        run.state = RunState::Working;
        let note = "No usable answer said what to improve next, so nothing more is started.";
        cycle::save(db, &mut run, Some((did, note)), emit)?;
    }
    cycle::drive(db, id, emit)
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
    let racers = race::shares(db, &run)?;
    let tx = db.transaction()?;
    let set = "UPDATE runs SET policy=? WHERE id=?";
    for (racer, policy, _held) in &racers {
        tx.execute(set, [&serde_json::to_string(policy)?, racer])?;
    }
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

/// What each granted check does on the code this part starts from.
pub(super) fn standing(db: &Connection, run: &Run, at: usize) -> Result<(Vec<Rehearsed>, String)> {
    let Some(last) = run.memo.portions[..at].iter().rev().find(|p| p.done()) else {
        return Ok((
            run.memo.rehearsed.clone(),
            run.memo.rehearsed_digest.clone(),
        ));
    };
    let before = cycle::load(db, &last.run)?.memo;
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
    Ok((inside.chain(outside).collect(), before.runner_digest))
}

/// Open the run of one part, in a copy that starts where the last one ended.
fn open(db: &mut Connection, run: &Run, at: usize) -> Result<()> {
    let pieces = &run.memo.portions;
    let piece = &pieces[at];
    let shift = run.policy.shift.is_some();
    let goals = |from: usize, to: usize| {
        let chosen = (from..to).filter(|i| *i >= at || pieces[*i].done());
        numbered(chosen.map(|i| (i, pieces[i].goal.as_str())))
    };
    let mut context = if shift {
        format!(
            "This is one of several improvements made one after another. Do only this one.\nWhy it was chosen: {}",
            piece.why
        )
    } else {
        format!(
            "This is part {} of {} of a larger goal. Do only this part.\nThe larger goal: {}",
            at + 1,
            pieces.len(),
            run.goal
        )
    };
    let done = goals(0, at);
    if !done.is_empty() {
        context.push_str(&format!("\nDone already:{done}"));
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
    // The last part measured these files already.
    let (rehearsed, digest) = if run.policy.rehearse {
        standing(db, run, at)?
    } else {
        (vec![], String::new())
    };
    let mut policy = Policy {
        parts: 0,
        preapproved: false,
        shift: None,
        // One hard improvement must not use up what the others need.
        consults: if shift {
            share(db, run)?.min(3 * SHIFT_PIECE)
        } else {
            share(db, run)?
        },
        ..run.policy.clone()
    };
    if shift {
        // Nobody watches a shift, so what works has to go on working.
        for seen in &rehearsed {
            if seen.outcome == Outcome::Passed
                && policy.must.len() < 16
                && !policy.must.contains(&seen.check)
            {
                policy.must.push(seen.check.clone());
            }
        }
    }
    for test in pieces[..at].iter().flat_map(|p| &p.tests) {
        if policy.deny.len() < 64 && !policy.deny.iter().any(|d| covers(d, test)) {
            policy.deny.push(test.clone());
        }
    }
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

/// Whether a check that was asked for is not among those granted.
fn ungranted<'a>(asked: &[String], granted: impl Iterator<Item = &'a str>) -> bool {
    let granted: Vec<&str> = granted.collect();
    asked.iter().any(|a| !granted.contains(&a.as_str()))
}

/// Every part has joined. Check the whole change as one, by every check that
/// passed on the untouched code or that a part had to pass.
fn gather(db: &mut Connection, run: &mut Run, emit: &mut Emit) -> Result<bool> {
    let shift = run.policy.shift.is_some();
    if shift && !run.memo.portions.iter().any(Piece::done) {
        run.state = RunState::Unverified;
        run.memo.ask = None;
        let note = match run.memo.portions.len() {
            0 => "Nothing was changed.".into(),
            n => format!(
                "None of {} stood, so nothing was changed.",
                cycle::count(n, "improvement", "improvements")
            ),
        };
        cycle::save(db, run, Some((Stage::Preserve, &note)), emit)?;
        return Ok(false);
    }
    let Some((digest, checks)) = runner::grant(db, run.project)? else {
        cycle::park(db, run, cycle::NO_GRANT, emit)?;
        return Ok(false);
    };
    let mut asked = run.policy.must.clone();
    for piece in run.memo.portions.iter().filter(|p| p.done()) {
        let part = cycle::load(db, &piece.run)?.memo;
        asked.extend(part.table.into_iter().map(|r| r.check));
    }
    // Without one of them, less would be shown than the owner asked for.
    if ungranted(&asked, checks.iter().map(|c| c.name.as_str())) {
        let why = "The runner no longer grants a check that the parts had to pass. Restore it, then resume.";
        cycle::park(db, run, why, emit)?;
        return Ok(false);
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
    let pieces: Vec<&Piece> = run.memo.portions.iter().filter(|p| p.done()).collect();
    let tests: Vec<String> = pieces.iter().flat_map(|p| p.tests.clone()).collect();
    let criteria = Criteria {
        schema: CRITERIA_SCHEMA.into(),
        statement:
            if shift {
                "Each improvement was checked and reviewed alone, and every check passes on all of them at once."
            } else {
                "The parts together meet the goal, and every check passes on all of them at once."
            }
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
        looks: vec![],
    };
    let done = numbered(pieces.iter().map(|p| p.goal.as_str()).enumerate());
    let author = pieces.last().map(|p| p.author.clone()).unwrap_or_default();
    let parts = if shift {
        cycle::count(pieces.len(), "improvement", "improvements")
    } else {
        cycle::count(pieces.len(), "part", "parts")
    };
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
    memo.context = if shift {
        format!("These improvements were made one after another:{done}")
    } else {
        format!("It was done in these parts:{done}")
    };
    memo.author = author;
    memo.summary = if shift {
        format!("Made {parts}")
    } else {
        format!("The whole goal, in {parts}")
    };
    memo.together = true;
    run.attempt = 1;
    run.state = RunState::Working;
    run.stage = Stage::Test;
    let note = format!("Joined {parts}. Checking the whole change as one.");
    cycle::save(db, run, Some((Stage::Preserve, &note)), emit)?;
    Ok(true)
}

/// How a line ends when an improvement could not be left out.
pub(crate) const AS_IT_WAS: &str = "The finished work is as it was.";

/// Take improvements out of a finished shift and check the others again.
pub(super) fn leave_out(
    db: &mut Connection,
    id: &str,
    numbers: &[u32],
    confirmed: bool,
    emit: &mut Emit,
) -> Result<RunView> {
    if !confirmed {
        return Err("Confirm leaving that out. The other improvements are checked again.".into());
    }
    {
        let space = cycle::load(db, id)?.space;
        let Some(_driver) = cycle::take(&space)? else {
            return Err(BUSY.into());
        };
        let mut run = cycle::load(db, id)?;
        if run.policy.shift.is_none() {
            return Err(
                "Only an improvement that Formation found by itself can be left out.".into(),
            );
        }
        if run.memo.delivered.is_some() {
            return Err("This change is already on a branch of the linked repository.".into());
        }
        let (RunState::Verified, Some(kept)) = (run.state, &run.memo.kept) else {
            return Err("Improvements can be left out once the work is finished.".into());
        };
        let out = |i: usize| numbers.contains(&(i as u32 + 1));
        let done = |i: usize| run.memo.portions.get(i).is_some_and(Piece::done);
        if numbers.is_empty() || !numbers.iter().all(|n| *n > 0 && done(*n as usize - 1)) {
            return Err("Name improvements that are in the result, by number.".into());
        }
        let stays: Vec<usize> = (0..run.memo.portions.len())
            .filter(|i| done(*i) && !out(*i))
            .collect();
        if stays.is_empty() {
            return Err("Nothing would be left. Remove the run instead.".into());
        }
        if runner::grant(db, run.project)?.is_none() {
            return Err(cycle::NO_GRANT.into());
        }
        // An earlier try may have been lost on its way.
        let origin = space::rollback(db, &run.space, &kept.head.clone())?.origin;
        let mut steps = vec![];
        let mut before = origin;
        for (i, piece) in run
            .memo
            .portions
            .iter()
            .enumerate()
            .filter(|(_, p)| p.done())
        {
            steps.push(space::Step {
                number: i as u32 + 1,
                from: std::mem::replace(&mut before, piece.head.clone()),
                to: piece.head.clone(),
                summary: piece.summary.clone(),
                keep: !out(i),
            });
        }
        let heads = match space::without(db, &run.space, &steps) {
            Ok(heads) => heads,
            Err(e) => {
                // A session that asked reads this in the run's status.
                let why = e.to_string();
                if why.ends_with(AS_IT_WAS) {
                    cycle::save(db, &mut run, Some((Stage::Prepare, &why)), emit)?;
                }
                return Err(e);
            }
        };
        let undo = cycle::Undo {
            memo: serde_json::from_str(&serde_json::to_string(&run.memo)?)?,
            attempt: run.attempt,
        };
        let _ = std::fs::remove_file(cycle::halt_file(&run.space)?);
        let memo = &mut run.memo;
        for (i, piece) in memo.portions.iter_mut().enumerate() {
            if out(i) && piece.done() {
                piece.head.clear();
                piece.left = "You left it out of the finished work.".into();
            }
        }
        for (i, head) in stays.into_iter().zip(heads) {
            memo.portions[i].head = head;
        }
        memo.undo = Some(Box::new(undo));
        memo.kept = None;
        memo.together = false;
        memo.approved = true;
        // Nothing more is looked for, whatever limits are left.
        memo.dry = true;
        memo.ask = None;
        run.state = RunState::Working;
        run.stage = Stage::Propose;
        let mut said: Vec<String> = numbers.iter().map(u32::to_string).collect();
        said.sort();
        said.dedup();
        let note = format!(
            "The owner left out improvement {}. Checking the others again.",
            said.join(" and ")
        );
        cycle::save(db, &mut run, Some((Stage::Prepare, &note)), emit)?;
    }
    cycle::drive(db, id, emit)?;
    let view = cycle::view(db, id)?;
    let back = |n: &u32| view.parts.get(*n as usize - 1).is_some_and(|p| p.done);
    if view.state == RunState::Verified && numbers.iter().any(back) {
        let why = view.journal.last().map(|j| j.summary.clone());
        return Err(why.unwrap_or_default().into());
    }
    Ok(view)
}

/// The rest did not pass without what was left out, so the finished work
/// comes back as it was.
pub(super) fn put_back(
    db: &mut Connection,
    run: &mut Run,
    undo: cycle::Undo,
    failed: usize,
) -> Result<String> {
    let head = undo.memo.kept.as_ref().map(|k| k.head.clone());
    space::rollback(db, &run.space, &head.ok_or("No change was kept.")?)?;
    run.memo = undo.memo;
    run.attempt = undo.attempt;
    run.stage = Stage::Prepare;
    run.state = RunState::Verified;
    Ok(format!(
        "{} not pass without it, so nothing was left out. {AS_IT_WAS}",
        if failed == 1 {
            "1 check does".to_owned()
        } else {
            format!("{failed} checks do")
        }
    ))
}

/// One checkpoint and commit message for each part that joined.
pub(super) fn commits(run: &Run) -> Vec<space::Commit> {
    let shift = run.policy.shift.is_some();
    let of = run.memo.portions.iter().filter(|p| p.done()).count();
    run.memo
        .portions
        .iter()
        .filter(|p| p.done())
        .enumerate()
        .map(|(i, p)| {
            let reviewer = if p.reviewer.is_empty() {
                "nobody"
            } else {
                &p.reviewer
            };
            space::Commit {
                head: p.head.clone(),
                at: run.created,
                message: format!(
                    "{}\n\n{} {} of {of}: {}{}\n\nProposed by {}. Reviewed by {reviewer}.{}\n\nFormation-Run: {}\n",
                    p.summary,
                    if shift { "Improvement" } else { "Part" },
                    i + 1,
                    p.goal,
                    if p.why.is_empty() {
                        String::new()
                    } else {
                        format!("\nWhy: {}", p.why)
                    },
                    p.author,
                    if run.script.is_some() {
                        " Their replies are simulated."
                    } else {
                        ""
                    },
                    p.run
                ),
            }
        })
        .collect()
}

#[cfg(test)]
mod granted_tests {
    use super::ungranted;

    #[test]
    fn one_check_that_went_is_noticed_while_others_remain() {
        let asked = ["tests", "lint"].map(String::from);
        assert!(ungranted(&asked, ["tests", "format"].into_iter()));
        assert!(!ungranted(&asked, ["lint", "format", "tests"].into_iter()));
        assert!(!ungranted(&[], [].into_iter()));
    }
}
