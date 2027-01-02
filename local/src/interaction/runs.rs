//! Controls for the selected project's development run: read where it stands,
//! ask it to stop, continue the checks its owner already granted and put a
//! verified change on a new local branch. The queue can be read and stopped.
//! A session can start work its owner saved to repeat, or a new goal in a
//! project where they allowed that. The models and limits are always the ones
//! chosen then, on a trusted screen. It never answers a run, chooses a model
//! or a limit, or publishes. A stop is a request. A resume or a branch is one separate worker
//! that this session starts and never waits for.
use super::{intent::plain, library::Available, *};
use crate::{
    bench::{self, RunState, RunView},
    snapshot, workbench,
};
use std::{
    io::Write,
    os::unix::process::CommandExt,
    process::{Command, Stdio},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Status,
    /// One finished change, with what it does.
    Read,
    Stop,
    Resume,
    Deliver,
    /// Make a finished change again on the project's newer commit.
    Refresh,
    Approve,
    /// Take this improvement out of finished work.
    Leave(u8),
    /// Keep the change of this model in a race instead.
    Keep(u8),
}

/// The exact run its owner was shown.
struct Reviewed {
    run: String,
    mark: String,
}

pub(super) struct Control {
    kind: Kind,
    /// Which finished change, when the words named one.
    number: Option<u8>,
    reviewed: Option<Reviewed>,
}

/// The most a session can number.
const NUMBERED: usize = 12;
const PAGE: usize = 3;

/// The finished changes of one project, as a session last listed them.
#[derive(Default)]
pub(super) struct Listed {
    project: i64,
    runs: Vec<String>,
    /// What was looked for, when a search made this list.
    words: Option<String>,
}

impl Listed {
    /// A page of the list. The first page looks again. The others keep the
    /// numbers its owner has heard.
    pub fn show(&mut self, project: i64, page: u8, widest: bool) -> Answer<Card> {
        let all = if page == 1 || self.project != project || self.runs.is_empty() {
            let (all, runs) = workbench::finished(project, NUMBERED).available()?;
            *self = Self {
                project,
                runs,
                words: None,
            };
            all
        } else {
            self.runs.len()
        };
        let mut card = self.page(page, all)?;
        if widest && self.words.is_none() {
            prepare::behind(&mut card, workbench::late(project).available()?.len());
        }
        Ok(card)
    }

    /// The first page of what these words are found in. The list then stands
    /// in place of the finished changes until those are asked for again.
    pub fn find(&mut self, project: i64, words: &str) -> Answer<Card> {
        let (all, runs) = workbench::found(project, words, NUMBERED).available()?;
        *self = Self {
            project,
            runs,
            words: Some(words.to_owned()),
        };
        self.page(1, all)
    }

    fn page(&self, page: u8, all: usize) -> Answer<Card> {
        let runs = &self.runs;
        let first = (usize::from(page) - 1) * PAGE;
        if first > 0 && first >= runs.len() {
            return Err(Reason::Missing);
        }
        let mut shown = vec![];
        for id in runs.iter().skip(first).take(PAGE) {
            shown.push(workbench::glance(self.project, Some(id)).available()?);
        }
        let words = self.words.as_deref();
        let card = prepare::results(page, first, &shown, runs.len(), all, words);
        for part in &card.fields {
            plain(&part.text, 420, false)?;
        }
        Ok(card)
    }

    /// The change a number stands for. Without a list so far, the newest
    /// ones are numbered now.
    pub(super) fn at(&mut self, project: i64, number: u8) -> Answer<(&str, bool)> {
        if self.project != project || self.runs.is_empty() {
            let (_, runs) = workbench::finished(project, NUMBERED).available()?;
            *self = Self {
                project,
                runs,
                words: None,
            };
        }
        let at = usize::from(number);
        let run = self.runs.get(at - 1).ok_or(Reason::Missing)?;
        Ok((run, at < self.runs.len()))
    }
}

/// What a confirmation is bound to. A working run keeps moving while its
/// owner reads the card, so a stop names the run alone. A resume also names
/// where the run stood. Every transition adds a journal line, so any change
/// since the card makes the confirmation stale.
fn mark(kind: Kind, run: &RunView) -> Answer<String> {
    let place = matches!(
        kind,
        Kind::Resume
            | Kind::Deliver
            | Kind::Refresh
            | Kind::Approve
            | Kind::Leave(_)
            | Kind::Keep(_)
    )
    .then(|| {
        (
            run.state.code(),
            run.stage.code(),
            run.attempt,
            run.step,
            run.updated,
            run.journal.len(),
        )
    });
    let action = match kind {
        Kind::Status => "status",
        Kind::Read => "read",
        Kind::Stop => "stop",
        Kind::Resume => "resume",
        Kind::Deliver => "deliver",
        Kind::Refresh => "refresh",
        Kind::Approve => "approve",
        Kind::Leave(_) => "leave",
        Kind::Keep(_) => "keep",
    };
    let one = match kind {
        Kind::Leave(n) | Kind::Keep(n) => n,
        _ => 0,
    };
    Ok(snapshot::hash(
        &serde_json::to_vec(&(action, one, &run.id, place)).available()?,
    ))
}

/// Only a run with no worker can be continued. One that waits needs a reply,
/// which no session can give.
fn resumable(run: &RunView) -> bool {
    let part = run.current.as_deref();
    run.state == RunState::Stopped
        || !run.active
            && (run.state == RunState::Working
                || part.is_some_and(|p| p.state == RunState::Working)
                || run
                    .racers
                    .iter()
                    .any(|r| matches!(r.state, Some(RunState::Working | RunState::Stopped))))
}

/// Work a stop request can end: a run with a worker, or a request to a
/// subscription client that is still out.
fn stoppable(run: &RunView) -> bool {
    run.state == RunState::Working || run.active || !run.asking.is_empty()
}

/// A verified change that is not on a branch yet.
fn deliverable(run: &RunView) -> bool {
    run.state == RunState::Verified && run.delivered.is_none()
}

/// A verified change whose project has moved on since.
pub(super) fn refreshable(glance: &workbench::Glance) -> bool {
    changeable(&glance.run) && glance.behind
}

/// Finished work of several improvements, one of which can still go.
pub(super) fn leavable(run: &RunView) -> bool {
    deliverable(run)
        && run.policy.shift.is_some()
        && run.parts.iter().filter(|p| p.done).count() > 1
}

fn holds(run: &RunView, number: u8) -> bool {
    let at = usize::from(number).checked_sub(1);
    at.and_then(|i| run.parts.get(i)).is_some_and(|p| p.done)
}

/// A finished race in which another change stands.
pub(super) fn exchangeable(run: &RunView) -> bool {
    deliverable(run) && run.racers.iter().any(|r| r.stands() && !r.kept)
}

/// The result already holds this racer's change.
fn kept(run: &RunView, number: u8) -> bool {
    let at = usize::from(number).checked_sub(1);
    at.and_then(|i| run.racers.get(i)).is_some_and(|r| r.kept)
}

/// Whether this model's change can take the place of the kept one.
fn stands(run: &RunView, number: u8) -> bool {
    let at = usize::from(number).checked_sub(1);
    at.and_then(|i| run.racers.get(i))
        .is_some_and(|r| r.stands() && !r.kept)
}

/// Parts that wait for the owner's word.
fn approvable(run: &RunView) -> bool {
    run.state == RunState::Waiting && matches!(run.ask.as_deref(), Some(bench::Ask::Approve { .. }))
}

/// The requests a session can send a detached worker.
fn request(kind: Kind, run: &str, step: i64) -> Answer<Vec<u8>> {
    let mut line = serde_json::to_vec(&bench::Request {
        v: bench::VERSION,
        action: match kind {
            Kind::Resume => bench::Action::Resume {
                run: run.to_owned(),
            },
            // The branch the card named is the one Formation picks itself.
            Kind::Deliver => bench::Action::Deliver {
                run: run.to_owned(),
                branch: String::new(),
                confirmed: true,
            },
            Kind::Refresh => bench::Action::Refresh {
                run: run.to_owned(),
                redo: false,
                policy: None,
                script: None,
            },
            // The parts exactly as the card read them out.
            Kind::Approve => bench::Action::Approve {
                run: run.to_owned(),
                step,
                parts: None,
                confirmed: true,
            },
            Kind::Leave(number) => bench::Action::LeaveOut {
                run: run.to_owned(),
                numbers: vec![number.into()],
                confirmed: true,
            },
            Kind::Keep(number) => bench::Action::Keep {
                run: run.to_owned(),
                number: number.into(),
                confirmed: true,
            },
            Kind::Status | Kind::Read | Kind::Stop => return Err(Reason::Denied),
        },
    })
    .available()?;
    line.push(b'\n');
    Ok(line)
}

/// Start this same program as a workbench worker for one request. It gets one
/// request line, four variables and no descriptor of this session. It has
/// its own process group, so it outlives the session and the session never
/// waits for it. Its results are in the run's journal.
fn start(kind: Kind, run: &str, step: i64) -> Answer<()> {
    send(&request(kind, run, step)?)
}

pub(super) fn send(line: &[u8]) -> Answer<()> {
    let mut worker = Command::new(std::env::current_exe().available()?);
    worker
        .arg("--workbench")
        .env_clear()
        .envs(
            // The last reaches another computer whose key only the agent holds.
            ["HOME", "XDG_DATA_HOME", "PATH", "SSH_AUTH_SOCK"]
                .into_iter()
                .chain(crate::bench::TOOL_FOLDERS)
                .filter_map(|k| std::env::var_os(k).map(|v| (k, v))),
        )
        .current_dir("/")
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: one async-signal-safe system call between fork and exec. The
    // owner and input sockets are already replaced as descriptors 0 and 1.
    // This keeps anything else the host passed in away from a check.
    unsafe {
        worker.pre_exec(|| {
            let (first, last): (libc::c_uint, libc::c_uint) = (3, libc::c_uint::MAX);
            if libc::syscall(
                libc::SYS_close_range,
                first,
                last,
                libc::CLOSE_RANGE_CLOEXEC,
            ) != 0
            {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut worker = worker.spawn().available()?;
    let sent = worker
        .stdin
        .take()
        .ok_or(Reason::Unavailable)
        .and_then(|mut input| input.write_all(line).available());
    // Collect its exit status whenever it comes. Nothing reads the outcome.
    let _ = std::thread::Builder::new()
        .name("formation-resume".into())
        .spawn(move || {
            let _ = worker.wait();
        });
    sent
}

impl Control {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            number: None,
            reviewed: None,
        }
    }

    pub fn numbered(kind: Kind, number: u8) -> Self {
        Self {
            number: Some(number),
            ..Self::new(kind)
        }
    }

    /// The card for the selected project's run, and a binding when it asks
    /// for a confirmation. `None` when there is no run to act on.
    pub fn present(
        &mut self,
        project: i64,
        listed: &mut Listed,
        widest: bool,
    ) -> Answer<Option<(Card, Option<String>)>> {
        self.reviewed = None;
        let (id, more) = match self.number {
            Some(n) => {
                let (id, more) = listed.at(project, n)?;
                (Some(id), more)
            }
            None => (None, false),
        };
        let found = workbench::glance(project, id).available()?;
        if id.is_some() && found.is_none() {
            // It was discarded after the list was read.
            return Err(Reason::Missing);
        }
        let run = found.as_ref().map(|g| &g.run);
        match self.kind {
            Kind::Status | Kind::Read => {}
            Kind::Stop if run.is_some_and(stoppable) => {}
            Kind::Resume if run.is_some_and(resumable) => {}
            Kind::Deliver if run.is_some_and(deliverable) => {}
            Kind::Refresh if found.as_ref().is_some_and(refreshable) => {}
            Kind::Approve if run.is_some_and(approvable) => {}
            Kind::Leave(n) if run.is_some_and(|r| leavable(r) && holds(r, n)) => {}
            Kind::Leave(_) if run.is_some_and(leavable) => return Err(Reason::Missing),
            Kind::Keep(n) if run.is_some_and(|r| exchangeable(r) && stands(r, n)) => {}
            Kind::Keep(n) if run.is_some_and(|r| kept(r, n)) => return Err(Reason::Unchanged),
            Kind::Keep(_) if run.is_some_and(exchangeable) => return Err(Reason::Missing),
            Kind::Deliver | Kind::Refresh | Kind::Approve | Kind::Leave(_) | Kind::Keep(_)
                if run.is_some() =>
            {
                return Err(Reason::Unchanged);
            }
            Kind::Resume
                if run
                    .is_some_and(|r| matches!(r.state, RunState::Working | RunState::Waiting)) =>
            {
                return Err(Reason::Unchanged);
            }
            Kind::Stop
            | Kind::Resume
            | Kind::Deliver
            | Kind::Refresh
            | Kind::Approve
            | Kind::Leave(_)
            | Kind::Keep(_) => {
                return Ok(None);
            }
        }
        let mut card = prepare::run(self.kind, found.as_ref());
        if let (Kind::Read, Some(number)) = (self.kind, self.number) {
            let keep = widest && run.is_some_and(deliverable);
            let renew = widest && found.as_ref().is_some_and(refreshable);
            prepare::beside(&mut card, number, more, keep, renew);
            if widest && let Some(run) = run.filter(|r| leavable(r)) {
                prepare::choose(&mut card, run, number);
            }
            if widest && let Some(run) = run.filter(|r| exchangeable(r)) {
                prepare::exchange(&mut card, run, number);
            }
        }
        // The same plain-text rule as every other card, whatever built it.
        // The note is the workbench's own sentence, so it is held to it too.
        let texts = card.fields.iter().map(|part| part.text.as_str());
        for text in texts.chain([card.note.as_str()]) {
            if !text.is_empty() {
                plain(text, 420, false)?;
            }
        }
        let binding = match (self.kind, run) {
            (
                Kind::Stop
                | Kind::Resume
                | Kind::Deliver
                | Kind::Refresh
                | Kind::Approve
                | Kind::Leave(_)
                | Kind::Keep(_),
                Some(run),
            ) => {
                let mark = mark(self.kind, run)?;
                self.reviewed = Some(Reviewed {
                    run: run.id.clone(),
                    mark: mark.clone(),
                });
                Some(mark)
            }
            _ => None,
        };
        Ok(Some((card, binding)))
    }

    /// Act on the reviewed run, never on whichever run is newest now.
    pub fn confirm(self, project: i64, live: impl Fn() -> Answer<()>) -> Answer<Reply> {
        let seen = self.reviewed.ok_or(Reason::Stale)?;
        match self.kind {
            Kind::Status | Kind::Read => Err(Reason::Denied),
            Kind::Stop => {
                live()?;
                if workbench::halt(project, &seen.run).available()? {
                    Ok(Reply::StopRequested)
                } else {
                    Ok(Reply::NoRun)
                }
            }
            kind @ (Kind::Resume
            | Kind::Deliver
            | Kind::Refresh
            | Kind::Approve
            | Kind::Leave(_)
            | Kind::Keep(_)) => {
                let now = workbench::glance(project, Some(&seen.run))
                    .available()?
                    .ok_or(Reason::Stale)?;
                let (fits, reply) = match kind {
                    Kind::Resume => (resumable(&now.run), Reply::ResumeRequested),
                    Kind::Approve => (approvable(&now.run), Reply::ApproveRequested),
                    Kind::Refresh => (refreshable(&now), Reply::RefreshRequested),
                    Kind::Leave(n) => (
                        leavable(&now.run) && holds(&now.run, n),
                        Reply::LeaveRequested,
                    ),
                    Kind::Keep(n) => (
                        exchangeable(&now.run) && stands(&now.run, n),
                        Reply::KeepRequested,
                    ),
                    _ => (deliverable(&now.run), Reply::DeliverRequested),
                };
                if !fits || mark(kind, &now.run)? != seen.mark {
                    return Err(Reason::Stale);
                }
                live()?;
                start(kind, &seen.run, now.run.step)?;
                Ok(reply)
            }
        }
    }
}

/// The queue in counts. Other projects are counted and never named. `None`
/// when a stop has nothing to act on.
pub(super) fn queue(project: i64, stop: bool) -> Answer<Option<(Card, Option<String>)>> {
    let Some(q) = workbench::queue_glance(project).available()? else {
        return Ok((!stop).then(|| (prepare::queue(None, false), None)));
    };
    if stop && !q.working && q.running == 0 {
        return Ok(None);
    }
    Ok(Some((
        prepare::queue(Some(&q), stop),
        stop.then(|| "stop queue".into()),
    )))
}

/// How the project's own rules stand, in counts that name no file.
pub(super) fn rules(project: i64) -> Answer<Card> {
    let glance = workbench::rules_glance(project).available()?;
    Ok(prepare::rules(glance.as_ref()))
}

/// How far back a session hears of use.
const WEEK: u32 = 7;

/// What this project's work asked for in the last week, model by model.
pub(super) fn used(project: i64) -> Answer<Card> {
    let (say, rows) = workbench::used(project, WEEK).available()?;
    let card = prepare::used(&say, &rows);
    for part in &card.fields {
        plain(&part.text, 420, false)?;
    }
    Ok(card)
}

/// The work this project repeats, read out in full before it starts. `None`
/// when it repeats nothing.
pub(super) fn repeat(project: i64) -> Answer<Option<(Card, Option<String>)>> {
    let Some((saved, busy, paused)) = workbench::repeated(project).available()? else {
        return Ok(None);
    };
    if busy {
        return Err(Reason::Unchanged);
    }
    let binding = format!("{} {paused}", saved.id);
    Ok(Some((prepare::repeat(&saved, paused), Some(binding))))
}

/// Every finished result the project has moved on since, read out before a
/// worker brings them along.
pub(super) fn follow(project: i64) -> Answer<(Card, Vec<String>)> {
    let late = workbench::late(project).available()?;
    if late.is_empty() {
        return Err(Reason::Unchanged);
    }
    let (runs, goals): (Vec<_>, Vec<_>) = late.into_iter().unzip();
    let card = prepare::follow(&goals);
    for part in &card.fields {
        plain(&part.text, 420, false)?;
    }
    Ok((card, runs))
}

/// Bring exactly the results along that were read out.
pub(super) fn follow_now(
    project: i64,
    seen: Vec<String>,
    live: impl Fn() -> Answer<()>,
) -> Answer<Reply> {
    let now = workbench::late(project).available()?;
    if seen.is_empty() || !now.iter().map(|(run, _)| run).eq(&seen) {
        return Err(Reason::Stale);
    }
    let line = one(bench::Action::RefreshAll {
        project,
        runs: seen,
    })?;
    live()?;
    send(&line)?;
    Ok(Reply::RefreshRequested)
}

/// Start exactly the saved work that was read out.
pub(super) fn repeat_now(project: i64, seen: &str, live: impl Fn() -> Answer<()>) -> Answer<Reply> {
    let (saved, busy, paused) = workbench::repeated(project)
        .available()?
        .ok_or(Reason::Stale)?;
    if busy || format!("{} {paused}", saved.id) != seen {
        return Err(Reason::Stale);
    }
    let line = one(bench::Action::RepeatNow {
        repeat: saved.id,
        confirmed: true,
    })?;
    live()?;
    send(&line)?;
    Ok(Reply::RepeatRequested)
}

pub(super) fn one(action: bench::Action) -> Answer<Vec<u8>> {
    let mut line = serde_json::to_vec(&bench::Request {
        v: bench::VERSION,
        action,
    })
    .available()?;
    line.push(b'\n');
    Ok(line)
}

/// A new goal, or changes to a finished result, as its owner said it.
pub(super) struct Work {
    goal: String,
    attached: Vec<bench::Attached>,
    changes: Option<Changes>,
    /// Minutes after midnight, when it does not start now.
    at: Option<u16>,
}

struct Changes {
    /// Which finished change, when the words named one.
    number: Option<u8>,
    /// The one its owner was shown.
    run: Option<String>,
}

/// A verified change that further changes can start from.
fn changeable(run: &RunView) -> bool {
    run.state == RunState::Verified && run.away.is_none()
}

/// What a confirmation of new work is bound to.
fn arranged(name: &str, paused: bool, run: Option<&str>) -> String {
    format!("{name} {paused} {}", run.unwrap_or_default())
}

impl Work {
    pub fn new(goal: String, at: Option<u16>, attached: Vec<bench::Attached>) -> Self {
        Self {
            goal,
            attached,
            changes: None,
            at,
        }
    }

    pub fn changing(note: String, number: Option<u8>) -> Self {
        Self {
            goal: note,
            attached: vec![],
            changes: Some(Changes { number, run: None }),
            at: None,
        }
    }

    /// The work and everything it may use, read out before it starts. A
    /// project whose owner did not allow this gets a card that says so.
    /// `None` when there is no run to change.
    pub fn present(
        &mut self,
        project: i64,
        listed: &mut Listed,
    ) -> Answer<Option<(Card, Option<String>)>> {
        let mut earlier = None;
        if let Some(changes) = &mut self.changes {
            let id = match changes.number {
                Some(n) => Some(listed.at(project, n)?.0),
                None => None,
            };
            let Some(found) = workbench::glance(project, id).available()? else {
                // One from the list was discarded after it was read.
                return if id.is_some() {
                    Err(Reason::Missing)
                } else {
                    Ok(None)
                };
            };
            if !changeable(&found.run) {
                return Err(Reason::Unchanged);
            }
            changes.run = Some(found.run.id.clone());
            earlier = Some(found.run);
        }
        let found = workbench::allowed(project).available()?;
        let ready = found.as_ref().filter(|(a, ..)| a.used < a.daily);
        let run = earlier.as_ref().map(|r| r.id.as_str());
        let binding = ready.map(|(_, name, paused)| arranged(name, *paused, run));
        let known = found.as_ref().map(|(a, _, paused)| (a, *paused));
        let begins = self.at.map(|at| workbench::begins(at.into()));
        let card = prepare::work(
            &self.goal,
            &self.attached,
            earlier.as_ref(),
            known,
            begins.as_deref(),
        );
        for part in &card.fields {
            plain(&part.text, 420, false)?;
        }
        Ok(Some((card, binding)))
    }

    /// Start exactly the work that was read out, as it was allowed then.
    pub fn confirm(self, project: i64, seen: &str, live: impl Fn() -> Answer<()>) -> Answer<Reply> {
        let (allowed, name, paused) = workbench::allowed(project)
            .available()?
            .ok_or(Reason::Stale)?;
        let revises = match self.changes {
            Some(changes) => {
                let run = changes.run.ok_or(Reason::Stale)?;
                let now = workbench::glance(project, Some(&run)).available()?;
                now.filter(|g| changeable(&g.run)).ok_or(Reason::Stale)?;
                Some(run)
            }
            None => None,
        };
        if allowed.used >= allowed.daily || arranged(&name, paused, revises.as_deref()) != seen {
            return Err(Reason::Stale);
        }
        let line = one(bench::Action::Spoken {
            project,
            goal: self.goal,
            seen: name,
            confirmed: true,
            revises,
            attached: self.attached,
            start: self.at.map(|at| bench::Start {
                days: 0,
                at: at.into(),
            }),
        })?;
        live()?;
        send(&line)?;
        Ok(Reply::WorkRequested)
    }
}

#[cfg(test)]
pub(super) fn fixture(state: RunState, stage: bench::Stage) -> RunView {
    RunView {
        rules: vec![],
        sights: vec![],
        id: "0123456789abcdef".repeat(2),
        project: 1,
        space: "a".repeat(32),
        goal: "Add a triple function.".into(),
        state,
        stage,
        attempt: 1,
        policy: bench::Policy::default(),
        simulated: false,
        active: false,
        halting: false,
        consults: 0,
        asking: String::new(),
        unconfirmed: String::new(),
        ask: None,
        step: 3,
        criteria: None,
        criteria_digest: String::new(),
        branch: String::new(),
        delivered: None,
        lands: vec![],
        unfinished: None,
        pull: None,
        origin: None,
        table: vec![],
        beside: vec![],
        altered: vec![],
        searching: vec![],
        journal: vec![],
        parts: vec![],
        racers: vec![],
        current: None,
        whole: None,
        away: None,
        revises: None,
        resumes: None,
        created: 0,
        updated: 100,
    }
}

#[cfg(test)]
mod tests {
    use super::{fixture as run, *};
    use crate::bench::{Stage, Step};

    #[test]
    fn a_resume_is_bound_to_where_the_run_stood_and_a_stop_to_the_run() {
        let stopped = run(RunState::Stopped, Stage::Test);
        let resume = mark(Kind::Resume, &stopped).unwrap();
        let stop = mark(Kind::Stop, &stopped).unwrap();
        assert_ne!(resume, stop);
        let changes: [fn(&mut RunView); 7] = [
            |r| r.id = "f".repeat(32),
            |r| r.state = RunState::Working,
            |r| r.stage = Stage::Evaluate,
            |r| r.attempt = 2,
            |r| r.step = 4,
            |r| r.updated = 101,
            |r| {
                r.journal.push(Step {
                    seq: 1,
                    stage: Stage::Test,
                    summary: "Resumed.".into(),
                    at: 100,
                })
            },
        ];
        for (n, change) in changes.into_iter().enumerate() {
            let mut moved = run(RunState::Stopped, Stage::Test);
            change(&mut moved);
            assert_ne!(mark(Kind::Resume, &moved).unwrap(), resume, "{n}");
            // Progress alone never makes a stop stale. Another run does.
            assert_eq!(mark(Kind::Stop, &moved).unwrap() == stop, n > 0, "{n}");
        }
    }

    #[test]
    fn a_request_to_a_client_can_be_stopped_like_a_working_run() {
        assert!(stoppable(&run(RunState::Working, Stage::Test)));
        let mut waiting = run(RunState::Waiting, Stage::Propose);
        assert!(!stoppable(&waiting));
        waiting.asking = "Claude Code".into();
        assert!(stoppable(&waiting));
        for state in [RunState::Stopped, RunState::Verified, RunState::Unverified] {
            assert!(!stoppable(&run(state, Stage::Propose)));
        }
    }

    #[test]
    fn only_a_run_without_a_worker_resumes() {
        let mut working = run(RunState::Working, Stage::Test);
        assert!(resumable(&working) && resumable(&run(RunState::Stopped, Stage::Test)));
        working.active = true;
        assert!(!resumable(&working));
        for state in [RunState::Waiting, RunState::Verified, RunState::Unverified] {
            assert!(!resumable(&run(state, Stage::Propose)));
        }
    }

    #[test]
    fn the_detached_worker_gets_one_resume_line_and_nothing_else() {
        let id = "0123456789abcdef".repeat(2);
        assert_eq!(
            request(Kind::Resume, &id, 0).unwrap(),
            format!("{{\"v\":1,\"action\":{{\"action\":\"resume\",\"run\":\"{id}\"}}}}\n")
                .into_bytes()
        );
        let branch = String::from_utf8(request(Kind::Deliver, &id, 0).unwrap()).unwrap();
        assert!(branch.contains("\"confirmed\":true") && branch.contains(&id));
        assert!(request(Kind::Stop, &id, 0).is_err());
        let mut done = run(RunState::Verified, Stage::Prepare);
        assert!(deliverable(&done));
        done.delivered = Some(bench::Delivered {
            branch: "formation/x".into(),
            commit: String::new(),
            at: 1,
            places: vec![],
        });
        assert!(!deliverable(&done) && !deliverable(&run(RunState::Stopped, Stage::Test)));
        // Unreviewed controls cannot be confirmed.
        let approve = String::from_utf8(request(Kind::Approve, &id, 7).unwrap()).unwrap();
        assert!(approve.contains("\"step\":7") && approve.contains("\"confirmed\":true"));
        assert!(!approve.contains("parts"));
        for kind in [
            Kind::Status,
            Kind::Stop,
            Kind::Resume,
            Kind::Deliver,
            Kind::Approve,
        ] {
            let unseen = Control::new(kind).confirm(1, || Ok(()));
            assert!(matches!(unseen, Err(Reason::Stale)));
        }
    }
}
