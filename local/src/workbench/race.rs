//! One goal given to several models at once.
//!
//! The run reads the files and freezes its criteria once, and measures the
//! untouched code once. Then it opens one run for each model, in a copy of its
//! own that stands on the same frozen checkpoint. Each makes its change there,
//! is corrected there and is reviewed there, and nobody is told that others
//! are at work. Requests go out at the same time. Checks take turns, so a race
//! needs no more memory than one run and no change is measured while another
//! loads the computer.
//!
//! Which change is kept follows from what was measured, in a fixed order, and
//! the journal says what decided it. No model judges the race. The owner can
//! keep another change that stands until the result is on a branch. A model
//! that fails, is stopped or is lost never ends the race for the others, and a
//! request whose end is not known is never sent again by itself.
use super::{
    consult,
    cycle::{self, BUSY, Emit, Kept, Memo, Run, Spent},
    looks, parts, space,
};
use crate::{Result, bench::*, protocol::nonce};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    fs::{File, TryLockError},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::mpsc,
    time::Duration,
};

/// One model as the run that holds the race keeps it.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Entry {
    by: Advisor,
    /// Its run and its copy. Chosen before either exists, so a lost worker
    /// opens them once.
    run: String,
    space: String,
    kept: bool,
    /// Why it was kept.
    #[serde(default)]
    why: String,
}

/// Whether this run waits for its racers.
pub(super) fn on(run: &Run) -> bool {
    !run.memo.racers.is_empty() && !run.memo.racers.iter().any(|r| r.kept)
}

fn open_still(state: RunState) -> bool {
    matches!(state, RunState::Working | RunState::Waiting)
}

/// The racers' runs, for those that exist.
fn runs(db: &Connection, run: &Run) -> Result<Vec<Run>> {
    let mut all = vec![];
    for racer in &run.memo.racers {
        if parts::exists(db, &racer.run)? {
            all.push(cycle::load(db, &racer.run)?);
        }
    }
    Ok(all)
}

/// The runs of racers that have not ended, while the race is on.
pub(super) fn unfinished(db: &Connection, run: &Run) -> Result<Vec<Run>> {
    if !on(run) {
        return Ok(vec![]);
    }
    let mut all = runs(db, run)?;
    all.retain(|r| !matches!(r.state, RunState::Verified | RunState::Unverified));
    Ok(all)
}

/// A racer's own worker holds its run now.
fn driven(run: &Run) -> Result<bool> {
    Ok(cycle::drive_lock(&run.space)?.is_none())
}

/// Whether anything still works for this race.
pub(super) fn busy(db: &Connection, run: &Run) -> Result<bool> {
    for racer in unfinished(db, run)? {
        if driven(&racer)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn mark(space: &str) -> Result<PathBuf> {
    Ok(space::dir(space)?.join("withdrawn"))
}

/// The owner took this racer out. A file says so, because its worker may be
/// busy and writes the run's record itself.
fn withdrawn(run: &Run) -> bool {
    mark(&run.space).is_ok_and(|p| p.symlink_metadata().is_ok())
}

/// Start the race on criteria that hold. Returns its journal line, or why it
/// cannot start yet.
pub(super) fn fork(
    db: &Connection,
    run: &mut Run,
) -> Result<std::result::Result<String, &'static str>> {
    let of = run.policy.race.len();
    let round = 1 + u32::from(run.policy.review != ReviewRule::Off);
    if left(db, run)? < of as u32 * round {
        return Ok(Err(
            "Too few model requests are left for each model to make a change and have it reviewed. Raise the ceiling, then resume.",
        ));
    }
    run.memo.racers = run
        .policy
        .race
        .iter()
        .map(|by| {
            Ok(Entry {
                by: by.clone(),
                run: nonce()?,
                space: nonce()?,
                kept: false,
                why: String::new(),
            })
        })
        .collect::<Result<_>>()?;
    run.stage = Stage::Propose;
    Ok(Ok(format!(
        "Gave the goal to {} at once. Each works in its own copy, against the same criteria and checks.",
        run.policy.racing()
    )))
}

fn left(db: &Connection, run: &Run) -> Result<u32> {
    let used = run.memo.consults + parts::spent(db, &run.id)?;
    Ok(run.policy.consults.saturating_sub(used))
}

/// Open one racer's run in a copy that holds what was frozen.
fn open(db: &mut Connection, run: &Run, at: usize, share: u32) -> Result<()> {
    let racer = &run.memo.racers[at];
    // The same checkpoints from the same commit, so that its patch and the
    // patch of the whole are one and the same.
    let origin = space::load(db, &run.space)?.origin;
    let revises = run.memo.revises.as_ref();
    let mut steps: Vec<(String, String)> = revises
        .iter()
        .flat_map(|r| &r.commits)
        .map(|c| {
            let title = c.message.lines().next().unwrap_or_default();
            (c.head.clone(), title.to_owned())
        })
        .collect();
    let earlier = steps.len();
    let start = steps.last().map_or(origin, |(head, _)| head.clone());
    if run.memo.frozen != start {
        steps.push((run.memo.frozen.clone(), "Acceptance tests".into()));
    }
    let heads = space::follow(db, &run.space, &racer.space, &steps)?;
    let frozen = space::load(db, &racer.space)?.head;
    let policy = Policy {
        race: vec![],
        consults: share,
        ..run.policy.clone()
    };
    // Everything that was found out and agreed before anyone began.
    let mut memo: Memo = serde_json::from_str(&serde_json::to_string(&run.memo)?)?;
    memo.racers.clear();
    memo.exchanges.clear();
    memo.consults = 0;
    memo.ask = None;
    memo.step = 0;
    // These name steps of the run that holds the race.
    (memo.until, memo.unasked, memo.returned) = (None, None, None);
    memo.tidied = frozen.clone();
    memo.frozen = frozen;
    memo.entrant = racer.by.label();
    if let Some(earlier_work) = &mut memo.revises {
        for (commit, head) in earlier_work.commits.iter_mut().zip(&heads[..earlier]) {
            commit.head = head.clone();
        }
    }
    let number: u32 = db.query_row(
        "SELECT coalesce(max(part),0)+1 FROM runs WHERE whole=?",
        [&run.id],
        |r| r.get(0),
    )?;
    cycle::enter_at(
        db,
        &racer.run,
        run.project,
        &racer.space,
        &run.goal,
        &policy,
        None,
        &serde_json::to_string(&memo)?,
        Some((&run.id, number)),
        Stage::Criteria,
    )
}

/// Move the race on by one transition. Returns false while it waits for a
/// racer. It never does a racer's own work, which belongs to whoever drives
/// that racer.
pub(super) fn tend(db: &mut Connection, run: &mut Run, emit: &mut Emit) -> Result<bool> {
    let of = run.memo.racers.len();
    let mut missing = vec![];
    for (at, racer) in run.memo.racers.iter().enumerate() {
        if !parts::exists(db, &racer.run)? {
            missing.push(at);
        }
    }
    if !missing.is_empty() {
        // Every racer may use as much as the others, whoever is first.
        let share = left(db, run)? / of as u32;
        space::rooms(db, run.project, missing.len(), missing.len())?;
        for at in missing {
            open(db, run, at, share)?;
            cycle::drive(db, &run.memo.racers[at].run.clone(), emit)?;
        }
    }
    let mut racers = runs(db, run)?;
    for racer in &mut racers {
        if racer.state == RunState::Stopped && withdrawn(racer) {
            parts::set_aside(db, &racer.id, "You took it out of the race.", emit)?;
            racer.state = RunState::Unverified;
        }
    }
    if racers.iter().any(|r| open_still(r.state)) {
        let ask = Ask::Race { of: of as u32 };
        if run.state != RunState::Waiting || run.memo.ask.as_ref() != Some(&ask) {
            run.memo.ask = Some(ask);
            run.memo.step += 1;
            run.state = RunState::Waiting;
            cycle::save(db, run, None, emit)?;
        }
        return Ok(false);
    }
    let stands = racers.iter().any(|r| r.state == RunState::Verified);
    let stopped: Vec<(String, String)> = racers
        .iter()
        .filter(|r| r.state == RunState::Stopped)
        .map(|r| (r.id.clone(), r.memo.entrant.clone()))
        .collect();
    if !stopped.is_empty() && !stands {
        let names: Vec<String> = stopped.into_iter().map(|(_, by)| by).collect();
        let why = format!(
            "No change stands yet, and {} stopped before the end. Resume continues from here.",
            together(&names)
        );
        cycle::park(db, run, &why, emit)?;
        return Ok(false);
    }
    for (id, _) in stopped {
        let why = "It stopped before the end, and another change stands.";
        parts::set_aside(db, &id, why, emit)?;
    }
    if !stands {
        return nobody(db, run, &racers, emit);
    }
    let standing: Vec<(usize, Measure)> = racers
        .iter()
        .enumerate()
        .filter(|(_, r)| r.state == RunState::Verified)
        .map(|(at, r)| Ok((at, Measure::of(db, r)?)))
        .collect::<Result<_>>()?;
    let wanted = run
        .memo
        .wanted
        .filter(|w| standing.iter().any(|(at, _)| at == w));
    let (at, why) = match wanted {
        Some(at) => (at, CHOSEN.to_owned()),
        None => best(&standing, of),
    };
    adopt(db, run, at, &why)?;
    let note = format!("Kept the change by {}. {why}", run.memo.author);
    cycle::save(db, run, Some((Stage::Compare, &note)), emit)?;
    Ok(true)
}

const CHOSEN: &str = "You chose it.";

/// What a race decides by.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Measure {
    worse: usize,
    altered: usize,
    accepted: bool,
    lines: usize,
}

impl Measure {
    fn of(db: &Connection, run: &Run) -> Result<Self> {
        Ok(Self {
            worse: run.memo.beside.iter().filter(|a| a.worse()).count(),
            altered: cycle::altered(db, run)?.len(),
            accepted: accepted(run).is_some(),
            lines: run.memo.kept.as_ref().map_or(0, lines),
        })
    }

    /// Less is better, in this order.
    fn rank(&self) -> (usize, usize, Reverse<bool>, usize) {
        (self.worse, self.altered, Reverse(self.accepted), self.lines)
    }
}

fn accepted(run: &Run) -> Option<&str> {
    let mut opinions = run.memo.opinions.iter().rev();
    opinions
        .find(|o| o.attempt == run.attempt)
        .filter(|o| o.verdict == Verdict::Accept)
        .map(|o| o.by.as_str())
}

/// Lines a patch adds or removes.
fn lines(kept: &Kept) -> usize {
    let (mut count, mut within) = (0, false);
    for line in kept.patch.lines() {
        if line.starts_with("diff --git ") {
            within = false;
        } else if line.starts_with("@@ ") {
            within = true;
        } else if within && line.starts_with(['+', '-']) {
            count += 1;
        }
    }
    count
}

/// The best of the changes that stand, and what decided it. Among equals the
/// owner's order does.
fn best(standing: &[(usize, Measure)], of: usize) -> (usize, String) {
    let mut order: Vec<&(usize, Measure)> = standing.iter().collect();
    order.sort_by_key(|(at, m)| (m.rank(), *at));
    let (at, first) = order[0];
    let Some((_, next)) = order.get(1) else {
        return (*at, format!("It is the only one of {of} that stands."));
    };
    let all = match standing.len() {
        2 if of == 2 => "Both changes stand.".into(),
        n if n == of => format!("All {of} changes stand."),
        n => format!("{n} of {of} changes stand."),
    };
    let why = if first.worse != next.worse {
        format!(
            "It leaves {} outside the criteria worse than before, and the next best {}.",
            cycle::count(first.worse, "check", "checks"),
            next.worse
        )
    } else if first.altered != next.altered {
        format!(
            "It rewrites {} from before, and the next best {}.",
            cycle::count(first.altered, "test file", "test files"),
            next.altered
        )
    } else if first.accepted != next.accepted {
        "A reviewer accepted it, and did not accept the next best.".into()
    } else if first.lines != next.lines {
        format!(
            "It passes the same checks with the smallest change, {} against {} for the next.",
            cycle::count(first.lines, "line", "lines"),
            next.lines
        )
    } else {
        "They measure the same, so your order decided.".into()
    };
    (*at, format!("{all} {why}"))
}

/// Every racer ended without a change that stands.
fn nobody(db: &mut Connection, run: &mut Run, racers: &[Run], emit: &mut Emit) -> Result<bool> {
    let plea = racers.iter().find(|r| !r.memo.plea.is_empty());
    if let Some(plea) = plea.filter(|_| run.memo.criteria_tries == 0) {
        let note = format!(
            "No change stands, and {} says the frozen tests are in the way. Asked once for the criteria again.",
            plea.memo.entrant
        );
        let feedback = plea.memo.plea.clone();
        cycle::unfreeze(db, run)?;
        run.memo.withdrawn.clone_from(&plea.memo.withdrawn);
        run.memo.racers.clear();
        run.memo.baseline = false;
        cycle::ask_criteria(db, run, feedback)?;
        cycle::save(db, run, Some((Stage::Correct, &note)), emit)?;
        return Ok(true);
    }
    run.memo.ask = None;
    run.state = RunState::Unverified;
    let note = format!(
        "None of the {} changes stands, so nothing is verified. The copy is at its frozen checkpoint.",
        racers.len()
    );
    cycle::save(db, run, Some((Stage::Compare, &note)), emit)?;
    Ok(true)
}

/// Make one racer's change the run's own. Nothing is measured again, because
/// the files are the ones its checks ran on.
fn adopt(db: &mut Connection, run: &mut Run, at: usize, why: &str) -> Result<()> {
    let child = cycle::load(db, &run.memo.racers[at].run)?;
    let kept = child.memo.kept.as_ref().ok_or("No change was kept.")?;
    if space::load(db, &run.space)?.head != run.memo.frozen {
        space::rollback(db, &run.space, &run.memo.frozen.clone())?;
    }
    space::join(
        db,
        &run.space,
        &child.space,
        &child.memo.frozen,
        &kept.head,
        &child.memo.summary,
        kept.files.len(),
    )?;
    for (i, racer) in run.memo.racers.iter_mut().enumerate() {
        racer.kept = i == at;
        racer.why = if i == at {
            why.to_owned()
        } else {
            String::new()
        };
    }
    let now = child.attempt;
    let own = |a: &Author| matches!(a.request.as_str(), "change" | "review");
    let memo = &mut run.memo;
    memo.wanted = None;
    memo.kept = None;
    memo.ask = None;
    memo.author = child.memo.author;
    memo.summary = child.memo.summary;
    memo.table = child.memo.table;
    memo.beside = child.memo.beside;
    looks::bring(&child.space, &run.space, &child.memo.sights)?;
    memo.sights = child.memo.sights;
    memo.opinions = child.memo.opinions;
    memo.attempts = child.memo.attempts;
    // The run adds that one itself when it preserves the patch.
    memo.attempts.retain(|a| a.attempt != now);
    memo.authors.retain(|a| !own(a));
    memo.authors
        .extend(child.memo.authors.into_iter().filter(own));
    run.attempt = now;
    run.state = RunState::Working;
    run.stage = Stage::Compare;
    Ok(())
}

/// Keep another change than Formation did or would.
pub(super) fn keep(
    db: &mut Connection,
    id: &str,
    number: u32,
    confirmed: bool,
    emit: &mut Emit,
) -> Result<RunView> {
    if !confirmed {
        return Err("Confirm which change to keep.".into());
    }
    let at = (number as usize).wrapping_sub(1);
    let others = {
        let Some(_driver) = cycle::take(&cycle::load(db, id)?.space)? else {
            return Err(BUSY.into());
        };
        let mut run = cycle::load(db, id)?;
        let Some(racer) = run.memo.racers.get(at).cloned() else {
            return Err("No model in this race has that number.".into());
        };
        if run.memo.delivered.is_some() {
            return Err("This change is already on a branch of the linked repository.".into());
        }
        if racer.kept {
            return Err("That change is the one that is kept.".into());
        }
        if !parts::exists(db, &racer.run)?
            || cycle::load(db, &racer.run)?.state != RunState::Verified
        {
            return Err("Only a change that stands can be kept.".into());
        }
        if on(&run) {
            run.memo.wanted = Some(at);
            let did = run.stage;
            let note = format!("You chose the change by {}.", racer.by.label());
            cycle::save(db, &mut run, Some((did, &note)), emit)?;
            unfinished(db, &run)?
        } else if run.state == RunState::Verified {
            adopt(db, &mut run, at, CHOSEN)?;
            let note = format!("You kept the change by {} instead.", run.memo.author);
            cycle::save(db, &mut run, Some((Stage::Prepare, &note)), emit)?;
            vec![]
        } else {
            return Err("This run is still preparing its result. Resume it first.".into());
        }
    };
    for other in others {
        withdraw(db, &other.id, emit)?;
    }
    quietly(cycle::drive(db, id, emit))?;
    cycle::view(db, id)
}

/// Whoever holds a run already sees to it.
fn quietly(done: Result<()>) -> Result<()> {
    match done {
        Err(e) if e.to_string() == BUSY => Ok(()),
        done => done,
    }
}

/// Take one racer out. The others go on.
pub(super) fn withdraw(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<RunView> {
    let run = cycle::load(db, id)?;
    if !matches!(run.state, RunState::Verified | RunState::Unverified) {
        File::options()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(mark(&run.space)?)?;
        cycle::halt(db, id, emit)?;
    }
    cycle::view(db, id)
}

/// Wake every racer that stopped or lost its worker, and do what each can do
/// without a reply. Checks take turns anyway.
pub(super) fn wake(db: &mut Connection, id: &str, emit: &mut Emit) -> Result<()> {
    for racer in unfinished(db, &cycle::load(db, id)?)? {
        if withdrawn(&racer) || driven(&racer)? {
            continue;
        }
        if racer.state != RunState::Waiting {
            cycle::wake(db, &racer.id, emit)?;
        }
        quietly(cycle::drive(db, &racer.id, emit))?;
    }
    Ok(())
}

/// Wait for this racer's turn to run a check. `None` when it was asked to
/// stop first. The turn ends with the file, and so with its process.
pub(super) fn turn(db: &Connection, run: &Run) -> Result<Option<File>> {
    let whole = run.whole.as_deref().ok_or("This run is in no race.")?;
    let path = space::dir(&cycle::load(db, whole)?.space)?.join("turn.lock");
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(e)) => return Err(e.into()),
        }
        if cycle::halting(&run.space) {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Who reviews this author's change: the reviewer the owner named, or else
/// whoever answers for the run, or another model in the race. Each of them is
/// one the owner chose for this run.
fn judge<'a>(
    policy: &'a Policy,
    advisor: &'a Advisor,
    reviewer: Option<&'a Advisor>,
    author: &str,
) -> Option<&'a Advisor> {
    reviewer
        .into_iter()
        .chain([advisor])
        .chain(&policy.race)
        .find(|who| who.independent(author))
}

/// How the last request of a waiting racer leaves it.
fn doubtful(db: &Connection, run: &Run) -> Result<bool> {
    Ok(!run.memo.consulting.is_empty() || cycle::spent(db, &run.id, run.memo.step)? == Spent::Lost)
}

enum Heard {
    Event(String, Event),
    /// A racer wants to send one more request.
    May(mpsc::Sender<bool>),
}

/// Ask for every racer at the same time, until each has ended or can go no
/// further. Returns how many requests were allowed to leave.
#[allow(clippy::too_many_arguments)]
pub(super) fn ask(
    db: &mut Connection,
    id: &str,
    advisor: &Advisor,
    reviewer: Option<&Advisor>,
    rounds: u32,
    go: &mut dyn FnMut() -> bool,
    emit: &mut Emit,
) -> Result<u32> {
    let run = cycle::load(db, id)?;
    let waiting: Vec<Run> = unfinished(db, &run)?
        .into_iter()
        .filter(|r| r.state == RunState::Waiting && !withdrawn(r))
        .collect();
    // Asking again after a request that may have been counted is for the owner
    // to decide, so it happens only when nobody else can go on.
    let mut clear = vec![];
    for racer in &waiting {
        if !doubtful(db, racer)? {
            clear.push(racer);
        }
    }
    let stands = runs(db, &run)?
        .iter()
        .any(|r| r.state == RunState::Verified);
    if clear.is_empty() && !stands {
        clear = waiting.iter().collect();
    }
    let spent = |r: &&Run| r.memo.consults >= r.policy.consults;
    if !stands && !clear.is_empty() && clear.iter().all(spent) {
        return Err("This race has used its model requests. Raise its ceiling to go on.".into());
    }
    let (mut asked, mut held) = (0, false);
    let mut failed = vec![];
    std::thread::scope(|scope| {
        let (tx, rx) = mpsc::channel::<Heard>();
        let mut workers = vec![];
        for racer in clear {
            let by = racer.memo.entrant.clone();
            let Some(who) = run.policy.race.iter().find(|a| a.label() == by) else {
                continue;
            };
            let judge = judge(&run.policy, advisor, reviewer, &by);
            let (tx, id) = (tx.clone(), racer.id.as_str());
            workers.push(scope.spawn(move || {
                let events = tx.clone();
                let done = alone(
                    id,
                    who,
                    judge,
                    &mut || {
                        let (answer, heard) = mpsc::channel();
                        tx.send(Heard::May(answer)).is_ok() && heard.recv().unwrap_or(false)
                    },
                    &mut |event| {
                        let _ = events.send(Heard::Event(by.clone(), event));
                    },
                );
                done.map_err(|e| e.to_string())
            }));
        }
        drop(tx);
        while let Ok(heard) = rx.recv() {
            match heard {
                Heard::Event(by, event) => emit(told(&by, id, event)),
                Heard::May(answer) => {
                    let may = asked < rounds && go();
                    held |= !may;
                    asked += u32::from(may);
                    let _ = answer.send(may);
                }
            }
        }
        for worker in workers {
            match worker.join() {
                Ok(Ok(())) => {}
                Ok(Err(why)) => failed.push(why),
                Err(_) => failed.push("Formation itself failed for one of the models.".into()),
            }
        }
    });
    let run = cycle::load(db, id)?;
    if on(&run) && !held && !cycle::halting(&run.space) {
        leave_behind(db, &run, emit)?;
    }
    quietly(cycle::drive(db, id, emit))?;
    let run = cycle::load(db, id)?;
    match failed.pop() {
        Some(why) if on(&run) && run.state == RunState::Waiting => Err(why.into()),
        _ => Ok(asked),
    }
}

/// Say whose step it is, where several are at work.
fn told(by: &str, whole: &str, event: Event) -> Event {
    match event {
        Event::Stage { v, run, stage, say } if run != whole => Event::Stage {
            v,
            run,
            stage,
            say: format!("{by}: {say}"),
        },
        other => other,
    }
}

/// Take one racer as far as its own requests go. It has its own connection,
/// because a check or a request can take long.
fn alone(
    id: &str,
    who: &Advisor,
    judge: Option<&Advisor>,
    go: &mut dyn FnMut() -> bool,
    emit: &mut Emit,
) -> Result<()> {
    let mut db = super::ledger()?;
    let mut again = None;
    loop {
        let view = cycle::view(&db, id)?;
        let review = matches!(view.ask.as_deref(), Some(Ask::Review { .. }));
        if view.state != RunState::Waiting
            || view.consults >= view.policy.consults
            || review && judge.is_none()
        {
            return Ok(());
        }
        let mut stop = false;
        let view = consult::run(
            &mut db,
            id,
            view.step,
            who,
            judge,
            MAX_CONSULTS,
            &mut || {
                let may = go();
                stop |= !may;
                may
            },
            emit,
        )?;
        // A whole reply that was no use is worth one more try, as in a shift.
        if stop
            || view.state != RunState::Waiting
            || again == Some(view.step)
            || cycle::spent(&db, id, view.step)? != Spent::Poor
        {
            return Ok(());
        }
        again = Some(view.step);
    }
}

/// Once a change stands, those that can go no further by themselves no longer
/// hold it up. While none stands, they wait for the owner instead.
fn leave_behind(db: &mut Connection, run: &Run, emit: &mut Emit) -> Result<()> {
    let all = runs(db, run)?;
    if !all.iter().any(|r| r.state == RunState::Verified) {
        return Ok(());
    }
    for racer in all.iter().filter(|r| r.state == RunState::Waiting) {
        if driven(racer)? {
            continue;
        }
        let why = if doubtful(db, racer)? {
            parts::LOST.to_owned()
        } else if racer.memo.consults >= racer.policy.consults {
            "It used all the requests it could have.".into()
        } else {
            match cycle::spent(db, &racer.id, racer.memo.step)? {
                Spent::Declined => parts::declined(db, &racer.id)?,
                Spent::Poor | Spent::Useless => "No usable answer came back for it.".into(),
                _ if matches!(racer.memo.ask, Some(Ask::Review { .. })) => {
                    "Nobody independent could review it.".into()
                }
                _ if racer.until().is_some() => "Its subscription had no room.".into(),
                _ => "It could not be asked.".into(),
            }
        };
        parts::set_aside(db, &racer.id, &why, emit)?;
    }
    Ok(())
}

/// Divide what is left again after the owner raised the ceiling. Returns each
/// racer's new policy, with its lock.
pub(super) fn shares(db: &Connection, run: &Run) -> Result<Vec<(String, Policy, File)>> {
    let mut held = vec![];
    for racer in unfinished(db, run)? {
        let lock = cycle::take(&racer.space)?.ok_or(BUSY)?;
        held.push((cycle::load(db, &racer.id)?, lock));
    }
    let each = left(db, run)? / held.len().max(1) as u32;
    Ok(held
        .into_iter()
        .map(|(racer, lock)| {
            let policy = Policy {
                consults: racer.memo.consults + each,
                ..racer.policy
            };
            (racer.id, policy, lock)
        })
        .collect())
}

/// Whether the worker that was lost left at least one racer that can go on
/// without repeating a request.
pub(super) fn can_go_on(db: &Connection, id: &str) -> Result<bool> {
    let run = cycle::load(db, id)?;
    if !on(&run) {
        return Ok(false);
    }
    let all = runs(db, &run)?;
    Ok(all.len() < run.memo.racers.len()
        || all.iter().any(|r| {
            r.state == RunState::Verified
                || !matches!(r.state, RunState::Unverified) && r.memo.consulting.is_empty()
        }))
}

/// The racers as the owner sees them, and the views of those at work.
pub(super) fn views(db: &Connection, run: &Run) -> Result<(Vec<Racer>, Vec<RunView>)> {
    let (mut shown, mut open) = (vec![], vec![]);
    for racer in &run.memo.racers {
        let mut one = Racer {
            by: racer.by.label(),
            run: String::new(),
            state: None,
            doing: "has not started".into(),
            attempt: 0,
            consults: 0,
            summary: String::new(),
            accepted: String::new(),
            files: 0,
            lines: 0,
            worse: 0,
            altered: 0,
            kept: racer.kept,
            why: racer.why.clone(),
        };
        if parts::exists(db, &racer.run)? {
            let child = cycle::load(db, &racer.run)?;
            let view = cycle::view(db, &racer.run)?;
            one.run.clone_from(&racer.run);
            one.state = Some(child.state);
            one.attempt = child.attempt;
            one.consults = child.memo.consults;
            one.doing = doing(&child, &view);
            if let Some(kept) = &child.memo.kept {
                one.summary.clone_from(&child.memo.summary);
                one.accepted = accepted(&child).unwrap_or_default().to_owned();
                one.files = kept.files.len() as u32;
                one.lines = lines(kept) as u32;
                one.worse = child.memo.beside.iter().filter(|a| a.worse()).count() as u32;
                one.altered = view.altered.len() as u32;
            }
            if !matches!(child.state, RunState::Verified | RunState::Unverified) {
                open.push(view);
            }
        }
        shown.push(one);
    }
    Ok((shown, open))
}

fn doing(run: &Run, view: &RunView) -> String {
    if !view.asking.is_empty() {
        let for_what = match view.ask.as_deref() {
            Some(Ask::Review { .. }) => format!("is being reviewed by {}", view.asking),
            _ => format!("is writing attempt {}", run.attempt + 1),
        };
        return for_what;
    }
    if !view.unconfirmed.is_empty() {
        return "was interrupted during a request. Whether that was counted is not known".into();
    }
    match run.state {
        RunState::Verified => format!(
            "passed {} on attempt {}",
            match run.memo.table.len() {
                1 => "its check".to_owned(),
                n => format!("all {n} checks"),
            },
            run.attempt
        ),
        RunState::Unverified if !run.memo.aside.is_empty() => {
            format!("did not finish. {}", run.memo.aside.trim_end_matches('.'))
        }
        RunState::Unverified => format!(
            "did not pass in {}",
            cycle::count(run.attempt as usize, "attempt", "attempts")
        ),
        RunState::Waiting if run.until().is_some() => {
            "waits for its subscription to have room".into()
        }
        _ => super::stands(view),
    }
}

/// Whether a race may start here: room for the run and each of its racers.
pub(super) fn room(db: &Connection, project: i64, policy: &Policy) -> Result<()> {
    if policy.race.is_empty() {
        return Ok(());
    }
    let copies = 1 + policy.race.len();
    space::rooms(db, project, copies, copies)
}

/// The routes a race names have to exist.
pub(super) fn check(policy: &Policy) -> Result<()> {
    policy.race.iter().try_for_each(consult::check)
}

/// The tests are in the way of a racer, which ends here. The race asks for
/// others once, if nobody else gets past them.
pub(super) fn plead(run: &mut Run, feedback: Vec<Feedback>) -> String {
    run.memo.plea = feedback;
    run.memo.aside = "The frozen tests are in its way.".into();
    run.state = RunState::Unverified;
    "The frozen tests are in the way of this change. The race decides whether others are asked for."
        .into()
}

/// A racer's copy takes changes from that racer alone, or the race would
/// credit the wrong one.
pub(super) fn stranger(run: &Run, ask: &Ask, by: &str) -> Option<String> {
    (matches!(ask, Ask::Change { .. }) && !run.memo.entrant.is_empty() && run.memo.entrant != by)
        .then(|| {
            format!(
                "In this race, {} makes the changes in this copy.",
                run.memo.entrant
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure(worse: usize, altered: usize, accepted: bool, lines: usize) -> Measure {
        Measure {
            worse,
            altered,
            accepted,
            lines,
        }
    }

    #[test]
    fn what_was_measured_decides_in_a_fixed_order() {
        let small = measure(0, 0, true, 4);
        for (other, said) in [
            (measure(1, 0, true, 1), "outside the criteria"),
            (measure(0, 2, true, 1), "test files"),
            (measure(0, 0, false, 1), "reviewer accepted"),
            (measure(0, 0, true, 9), "4 lines against 9"),
        ] {
            let all = [(0, other), (1, small.clone())];
            let (at, why) = best(&all, 3);
            assert_eq!(at, 1, "{why}");
            assert!(
                why.contains(said) && why.starts_with("2 of 3 changes stand."),
                "{why}"
            );
            assert!(cycle::plain(&why, 300), "{why}");
        }
        let same = [(0, small.clone()), (1, small.clone())];
        assert_eq!(best(&same, 2).0, 0);
        assert!(best(&same, 2).1.contains("your order"));
        let one = best(&[(2, small)], 3);
        assert_eq!(one, (2, "It is the only one of 3 that stands.".to_owned()));
    }

    #[test]
    fn nobody_reviews_a_change_of_their_own() {
        let name = |client, model: &str| Advisor {
            client,
            model: model.into(),
        };
        let (claude, codex) = (name(Client::Claude, ""), name(Client::Codex, ""));
        let policy = Policy {
            race: vec![claude.clone(), codex.clone()],
            ..Policy::default()
        };
        // The named reviewer first, and someone else for its own change.
        let of = |reviewer, by: &str| judge(&policy, &claude, reviewer, by);
        assert_eq!(of(Some(&codex), "Claude Code"), Some(&codex));
        assert_eq!(of(Some(&codex), "Codex"), Some(&claude));
        assert_eq!(of(None, "Claude Code"), Some(&codex));
        let alone = Policy {
            race: vec![claude.clone(), name(Client::Claude, "a")],
            ..Policy::default()
        };
        assert_eq!(judge(&alone, &claude, None, "Claude Code"), None);
    }

    #[test]
    fn lines_count_only_what_a_patch_changes() {
        let kept = Kept {
            head: String::new(),
            files: vec![],
            patch: "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,2 +1,2 @@\n x\n-y\n+z\ndiff --git a/b b/b\n--- a/b\n+++ b/b\n@@ -0,0 +1 @@\n+--- a/b\n".into(),
            sha256: String::new(),
        };
        assert_eq!(lines(&kept), 3);
    }
}
