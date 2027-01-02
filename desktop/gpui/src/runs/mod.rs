//! Development runs. Choose a linked project, describe an improvement, watch
//! Formation work, stop it, resume it and review the result. Every request
//! goes to the headless workbench, so this page adds no rule of its own.
mod accounts;
mod ask;
mod attached;
pub(super) mod change;
mod choosing;
mod issues;
mod machines;
mod pages;
mod past;
mod plan;
mod pull;
mod queue;
mod rules;
mod setup;
mod view;
pub(super) use view::state_name;

use super::{bench as wb, *};
use std::{
    collections::VecDeque,
    io::{self, BufRead},
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::mpsc,
    time::Instant,
};

pub(super) const UNAVAILABLE: &str = "The local worker is unavailable. Check the installation.";
const BUSY: &str = "Formation is still working on the last request.";
/// A recorded script or reply is a small document. Refuse anything larger.
const MAX_FILE: u64 = 4 * 1024 * 1024;

/// A place in this page that the rest of the window can lead to.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Visit {
    /// The field that describes an improvement.
    Describe,
    Project(i64),
    /// What Formation may run to prove a change, for the first project that
    /// has nothing allowed yet.
    Checks,
    Accounts,
    /// What waits, what repeats and whether Formation goes on by itself.
    Queue,
    /// One of the listed runs of the open project.
    Run(usize),
}

/// What the answer to one request does. It travels with the request, so no
/// other answer can do it instead.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Then {
    /// Its sentence is shown.
    Say,
    /// It was only a read, and the status line stays.
    Hush,
    /// The described improvement was added.
    Add,
    /// Changes to the open run were added.
    Change,
    /// A pause ended, so the queue can start.
    Start,
    /// A read after a refusal. The open run's sentence does not replace it.
    Keep,
    /// A picture of a page. Without it the words still say what changed.
    Picture,
}

impl Then {
    /// How the open run is read once a long request has ended.
    fn after(refused: bool) -> Self {
        if refused { Self::Keep } else { Self::Hush }
    }

    /// Whether a view of the open run puts its sentence in the status line.
    fn shows_run(self) -> bool {
        self != Self::Keep
    }
}

/// One workbench request. The worker is never ended from here. A run keeps
/// going when this window closes, and the next window finds it in the ledger.
pub(super) struct Job {
    pub(super) events: mpsc::Receiver<wb::Event>,
    then: Then,
}

pub(super) fn request(action: wb::Action, then: Then) -> io::Result<Job> {
    #[cfg(test)]
    if cfg!(test) {
        let events = window_tests::answered(&action);
        return Ok(Job { events, then });
    }
    let mut child = Command::new(std::env::current_exe()?.with_file_name("formation-local"))
        .arg("--workbench")
        .env_clear()
        .envs(
            [
                "HOME",
                "XDG_DATA_HOME",
                "XDG_CONFIG_HOME",
                "PATH",
                // Another computer may take a key that only the agent holds.
                "SSH_AUTH_SOCK",
                // A check's folder that stands in for the service manager.
                "FORMATION_SYNTHETIC_SERVICES",
            ]
            .into_iter()
            .chain(wb::TOOL_FOLDERS)
            .chain(wb::MIRRORS)
            .filter_map(|k| std::env::var_os(k).map(|v| (k, v))),
        )
        .current_dir("/")
        // Its own process group, so closing the desktop does not end a run.
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let broken = || io::Error::from(io::ErrorKind::BrokenPipe);
    let stdin = child.stdin.take().ok_or_else(broken)?;
    let out = child.stdout.take().ok_or_else(broken)?;
    serde_json::to_writer(
        stdin,
        &wb::Request {
            v: wb::VERSION,
            action,
        },
    )?;
    let (tx, events) = mpsc::channel();
    std::thread::spawn(move || {
        // Keep reading after the window is gone so the worker never blocks.
        for line in io::BufReader::new(out).lines().map_while(Result::ok) {
            let event = serde_json::from_str(&line).unwrap_or(wb::Event::Error {
                message: "The worker sent an answer this window cannot read.".into(),
            });
            let _ = tx.send(event);
        }
        let _ = child.wait();
    });
    Ok(Job { events, then })
}

/// One request that is answered at once, for a page that only reads.
pub(super) fn once(action: wb::Action) -> Result<(String, wb::View), String> {
    let job = request(action, Then::Hush).map_err(|_| UNAVAILABLE.to_owned())?;
    for event in job.events {
        match event {
            wb::Event::View { say, view, .. } => return Ok((say, *view)),
            wb::Event::Error { message } => return Err(message),
            _ => {}
        }
    }
    Err(UNAVAILABLE.into())
}

fn document<T: serde::de::DeserializeOwned>(path: &str) -> Option<T> {
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() || file.metadata().ok()?.len() > MAX_FILE {
        return None;
    }
    serde_json::from_reader(io::BufReader::new(file)).ok()
}

impl wb::RunBrief {
    /// Something is still to happen in it.
    pub(super) fn open(&self) -> bool {
        !matches!(
            self.state,
            wb::RunState::Verified | wb::RunState::Unverified
        )
    }
}

/// The run whose request is open: the part a split run is on, or the run.
fn front(run: &wb::RunView) -> &wb::RunView {
    match run.ask.as_deref() {
        Some(wb::Ask::Part { .. }) => run.current.as_deref().unwrap_or(run),
        _ => run,
    }
}

/// One part for each line that holds text.
fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The run a Begin made that has not been on screen yet. A stage of the
/// driver opens no other run.
#[derive(Default)]
struct Unshown(Option<String>);

impl Unshown {
    fn made(&mut self, run: &str) {
        self.0 = Some(run.to_owned());
    }

    fn wants(&self, run: &str) -> bool {
        self.0.as_deref() == Some(run)
    }

    fn seen(&mut self, run: &str) {
        if self.wants(run) {
            self.0 = None;
        }
    }
}

/// The run this window began or started parts on and has not yet offered to
/// ask a client for.
#[derive(Default)]
struct Unasked(Option<String>);

impl Unasked {
    fn made(&mut self, run: &str) {
        self.0 = Some(run.to_owned());
    }

    /// True once, and only for that run.
    fn take(&mut self, run: &str) -> bool {
        let due = self.0.as_deref() == Some(run);
        if due {
            self.0 = None;
        }
        due
    }
}

/// Whether the run a driver advances is this run or the part it is on.
fn drives(driven: Option<&str>, run: &str, part: Option<&str>) -> bool {
    driven.is_some_and(|d| d == run || part == Some(d))
}

/// What Formation is doing with a run. Only the run this window's worker is
/// advancing has that worker's lines.
fn progress(
    driving: bool,
    doing: &[String],
    checking: Option<&(String, u64)>,
    stage: wb::Stage,
) -> Vec<String> {
    let mut lines = Vec::new();
    if driving {
        lines.extend_from_slice(doing);
        if let Some((check, seconds)) = checking {
            lines.push(format!("Check {check} has been running for {seconds} s."));
        }
    }
    if lines.is_empty() {
        lines.push(format!("Formation is {}.", stage.doing()));
    }
    lines
}

/// Which controls a run offers. `driving` is true while this window's own
/// worker is advancing it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Offer {
    stop: bool,
    resume: bool,
    reply: bool,
    remove: bool,
    /// A verified change that is not on a branch yet.
    deliver: bool,
    /// A branch Formation added, which can be taken back.
    undeliver: bool,
    /// A verified change that is or can become a pull request.
    pull: bool,
    /// A verified change the owner can ask to have changed.
    revise: bool,
    /// Finished improvements of which some can still be left out.
    leave: bool,
    /// Another change that stands after a race, which can be kept instead.
    keep: bool,
    /// Parts the owner can approve, or change after a run stopped.
    parts: bool,
    /// The run needs a model and may not ask one again until its owner
    /// raises the ceiling. This is the next one to offer.
    allow: Option<u32>,
    /// Who this window would ask, and how many requests the run's cap still
    /// allows.
    consult: Option<(wb::Advisor, u32)>,
}

fn offer(run: &wb::RunView, driving: bool, team: setup::Team) -> Offer {
    if run.away.is_some() {
        // Only the other computer can change it. A stop also brings it back.
        return Offer {
            stop: !run.halting,
            resume: false,
            reply: false,
            remove: false,
            deliver: false,
            undeliver: false,
            pull: false,
            revise: false,
            leave: false,
            keep: false,
            parts: false,
            allow: None,
            consult: None,
        };
    }
    // A request to a client is work in progress, whoever started it.
    let busy = run.active || driving || !run.asking.is_empty();
    let waiting = !busy && run.state == wb::RunState::Waiting;
    let at = front(run);
    let approve = matches!(run.ask.as_deref(), Some(wb::Ask::Approve { .. }));
    // A part whose worker was lost needs a resume, not a reply.
    let lost = at.id != run.id && at.state == wb::RunState::Working
        || run
            .racers
            .iter()
            .any(|r| matches!(r.state, Some(wb::RunState::Working | wb::RunState::Stopped)));
    let open = waiting && !approve && !lost;
    let most = if run.policy.shift.is_some() {
        wb::MAX_SHIFT_CONSULTS
    } else {
        wb::MAX_CONSULTS
    };
    let left =
        run.policy
            .consults
            .saturating_sub(run.consults)
            .min(if at.policy.consults > at.consults {
                most
            } else {
                0
            });
    Offer {
        // A working run, or a wait for a client, for a reply being checked or
        // for a subscription to have room.
        stop: (busy || run.resumes.is_some())
            && matches!(run.state, wb::RunState::Working | wb::RunState::Waiting)
            && !run.halting,
        resume: !busy
            && (matches!(run.state, wb::RunState::Stopped | wb::RunState::Working)
                || waiting && lost),
        reply: open,
        parts: !busy
            && (waiting && approve
                || run.state == wb::RunState::Stopped
                    && run.parts.iter().any(|p| !settled(p))
                    && run
                        .ask
                        .as_deref()
                        .is_none_or(|a| matches!(a, wb::Ask::Part { .. }))),
        allow: (open && !run.simulated && left == 0 && run.policy.consults < most)
            .then(|| (run.policy.consults + 12).min(most)),
        remove: !busy,
        deliver: !busy && run.state == wb::RunState::Verified && run.delivered.is_none(),
        undeliver: !busy && run.placed().is_some(),
        pull: !busy
            && run.state == wb::RunState::Verified
            && run.whole.is_none()
            && run.lands.len() < 2,
        revise: !busy && run.state == wb::RunState::Verified && run.whole.is_none(),
        leave: !busy
            && run.state == wb::RunState::Verified
            && run.delivered.is_none()
            && run.policy.shift.is_some()
            && run.parts.iter().filter(|p| p.done).count() > 1,
        keep: !busy
            && run.state == wb::RunState::Verified
            && run.delivered.is_none()
            && run.racers.iter().any(|r| r.stands() && !r.kept),
        consult: (open && !run.simulated && left > 0)
            .then(|| Some((team.asked(at.ask.as_deref()?)?, left)))
            .flatten(),
    }
}

/// Nothing more happens to this part: it joined, or a shift left it out.
fn settled(part: &wb::Portion) -> bool {
    part.done || !part.left.is_empty()
}

/// This model has not ended yet.
fn running(racer: &wb::Racer) -> bool {
    !racer.run.is_empty()
        && matches!(
            racer.state,
            Some(wb::RunState::Working | wb::RunState::Waiting)
        )
}

/// What a waiting run needs, without source text or paths.
fn needs(ask: &wb::Ask) -> String {
    match ask {
        wb::Ask::Evidence { .. } => "It needs to know which files matter for this goal.".into(),
        wb::Ask::Criteria { .. } => {
            "It needs acceptance criteria. They are frozen before any change.".into()
        }
        wb::Ask::Change {
            attempt, attempts, ..
        } => format!("It needs a proposed change. This is attempt {attempt} of {attempts}."),
        wb::Ask::Review { author, .. } => {
            format!("Every check passes. It needs a review by someone other than {author}.")
        }
        wb::Ask::Split { most, .. } => {
            format!("It needs the goal split into at most {most} parts.")
        }
        wb::Ask::Survey { .. } => "It needs to know what is worth improving.".into(),
        wb::Ask::Approve { .. } => {
            "Read the proposed parts. Nothing is written until you start them.".into()
        }
        wb::Ask::Part { number, of, .. } => format!("It is on part {number} of {of}."),
        wb::Ask::Race { of } => {
            format!("{of} models race for this goal. Those that are not done wait to be asked.")
        }
        // No run waits for an answer to its owner's question.
        wb::Ask::Question { .. } => String::new(),
    }
}

fn took(millis: Option<u64>) -> String {
    match millis {
        None => String::new(),
        Some(ms) if ms < 1000 => " in under a second".into(),
        Some(ms) if ms < 120_000 => format!(" in {} s", ms / 1000),
        Some(ms) => format!(" in {} min", ms / 60_000),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tap {
    Refresh,
    Project(usize),
    Begin,
    Open(usize),
    /// Bring every finished result along.
    UpdateAll,
    /// Mark an improvement to be left out, or keep it after all.
    Leave(usize),
    ConfirmLeave,
    /// Keep another model's change after a race.
    Keep(usize),
    /// Take a model out of a race that is on.
    Withdraw(usize),
    Back,
    Stop,
    Resume,
    Details,
    Advanced,
    /// Choose files that go with the goal, or take a copied picture.
    Attach,
    Paste,
    /// Leave one of them out again.
    LeaveOut(usize),
    Reply,
    Remove,
    ConfirmRemove,
    Consult,
    ConfirmConsult,
    Deliver,
    ConfirmDeliver,
    /// Remove a branch whose delivery was cut off.
    TakeBack,
    /// Show what a pull request would send, or how the one there stands.
    Pull,
    /// Send what was shown, or answer what was said there.
    ConfirmPull,
    CopyPull,
    /// Write what to change about a finished result, or close that again.
    Revise,
    ConfirmRevise,
    /// Make a finished change again on the project's newest commit.
    Update,
    /// Have a model do it again there.
    Redo,
    /// Let the changes wait in the queue.
    QueueRevise,
    CopyMerge,
    Read,
    Linking,
    Target(usize),
    /// Add the folder to the open project, beside its first repository.
    Beside,
    ReadOnly,
    /// Take a repository out of the open project, once asked and once sure.
    Detach(usize),
    Pick,
    Link,
    Suggest,
    LoadRunner,
    Command,
    /// Propose a check that looks at the project's pages.
    Pages,
    Packages,
    Download,
    SetAside,
    StopTrying,
    Grant,
    /// The rules every run here follows, and one file or check of them.
    Rules,
    RulesRead(usize),
    /// Approve the words on screen, or show the next ones that wait.
    RulesFollow,
    RulesDrop(usize),
    RulesMust(usize),
    RulesOpen(usize),
    RulesClose,
    RulesTake,
    Answers,
    Reviews,
    Suggested,
    /// Leave who answers and who reviews to Formation, or take it back.
    Itself,
    AnyRoute,
    Route(usize),
    /// Give one kind of request to one model, by its place in `REQUESTS`.
    Fix(usize),
    Unfix(usize),
    /// Use the typed model for this request whenever it is offered.
    Prefer(usize),
    Offers,
    Split,
    /// Race several models, and which.
    Race,
    Racer(usize),
    Find,
    Most,
    Minutes,
    Alone,
    Every,
    Hour,
    Must(usize),
    Parts,
    StartParts,
    EndParts,
    Allow,
    /// Another computer of the owner's, and what to do with it.
    Machines,
    Machine(usize),
    MachineNew,
    MachineEdit,
    MachineSave,
    MachineMatch,
    MachineLook,
    MachineWant(machines::Want),
    MachineHere,
    ConfirmMachine,
    /// Send the open run elsewhere, or take it back.
    Send,
    ConfirmSend,
    Elsewhere,
    Follow,
    /// Do a queued entry on another computer, or here again.
    Place(usize),
    Accounts,
    Account(usize),
    AccountOn,
    AccountOff,
    Enqueue,
    Lines,
    WorkQueue,
    StopQueue,
    Slots,
    Dequeue(usize),
    EndRepeat(usize),
    RepeatNow(usize),
    Spoken,
    Daily,
    Background,
    Notice,
    /// Write a question about the open run, or close that again.
    Question,
    SendQuestion,
    StopQuestion,
    EarlierQuestions,
    /// Read this answer aloud, or the latest one.
    Aloud(Option<i64>),
    /// How many questions private sessions may ask in a day.
    Asks,
    Awake,
    News,
    /// Write a time at which queued work starts by itself.
    Later,
    /// Give an entry that time, or take its time back.
    StartAt(usize),
    /// Earlier runs, use over time and old results.
    Past,
    Seek,
    Hit(usize),
    Usage,
    Old,
    RemoveOld,
    CleanDaily,
    /// List the open issues on GitHub, use one, or let go of it.
    Issues,
    Issue(usize),
    NoIssue,
    /// Let issues or failed checks of this project start work, or end that.
    Labels,
    Failures,
    WatchNow(usize),
    WatchDaily(usize),
    EndWatch(usize),
}

pub(super) struct Panel {
    root: FocusHandle,
    result: FocusHandle,
    scroll: gpui::ScrollHandle,
    goal: Entity<Editor>,
    file: Entity<Editor>,
    /// Pictures and text files for the next goal, cleaned and kept.
    attached: Vec<wb::Attached>,
    /// The parts of a split goal, one for each line.
    parts: Entity<Editor>,
    /// How the next run works.
    plan: plan::Plan,
    /// The owner is changing the parts of a stopped run.
    changing: bool,
    /// What to change about a finished result.
    note: Entity<Editor>,
    /// The owner is writing that.
    revising: bool,
    /// The finished run a new one was just asked to start from.
    revised: Option<String>,
    /// The run the owner's note is about.
    noted: Option<String>,
    setup: setup::Setup,
    choosing: choosing::Choosing,
    accounts: accounts::Accounts,
    rules: rules::Rules,
    machines: machines::Machines,
    lines: queue::Queue,
    past: past::Past,
    /// When the next queued work starts by itself, and whether that shows.
    begins: Entity<Editor>,
    later: bool,
    issues: issues::Issues,
    projects: Vec<wb::Linked>,
    project: Option<i64>,
    runs: Vec<wb::RunBrief>,
    /// Listed results the project has moved on since.
    late: Vec<String>,
    /// The driver is bringing all of them along.
    following: bool,
    /// What became of them.
    followed: Vec<wb::Followed>,
    opening: Option<String>,
    run: Option<Box<wb::RunView>>,
    bundle: Option<Box<wb::Bundle>>,
    /// Pictures of the open run's pages.
    pictures: pages::Pictures,
    /// The run, and when it last changed, whose evidence was asked for.
    evidence: Option<(String, i64)>,
    /// The change in that evidence, and comments on its lines.
    review: change::Review,
    details: bool,
    advanced: bool,
    removing: bool,
    /// The owner asked to consult a client and has not confirmed yet.
    consulting: bool,
    /// The owner asked to add a branch and has not confirmed yet.
    delivering: bool,
    pulls: pull::Pulls,
    questions: ask::Questions,
    /// Improvements marked to be left out of the finished work, by number.
    leaving: Vec<u32>,
    unasked: Unasked,
    /// What the goal field held when a run was asked for. It is emptied only
    /// once that run exists, so a refusal loses nothing.
    described: Option<String>,
    loaded: bool,
    /// The owner asked to describe work and the page is not ready for it yet.
    eager: bool,
    /// The owner asked to allow checks and the page is not ready for it yet.
    allowing: bool,
    status: String,
    /// The last few things the driving worker said it did.
    doing: Vec<String>,
    checking: Option<(String, u64)>,
    quick: Option<Job>,
    queue: VecDeque<(wb::Action, Then)>,
    driver: Option<Job>,
    /// The run the driver advances. A new run is known from its first stage.
    driven: Option<String>,
    unshown: Unshown,
    /// How the last long request ended is still to be read. The refresh that
    /// follows it leaves that sentence in place.
    ended: bool,
    /// The long request now ending was refused.
    refused: bool,
    /// A queue worker this window started. Only a refusal is read from it.
    launched: Option<Job>,
    /// The button just pressed leaves the screen.
    unfocused: bool,
    refreshed: Instant,
}

impl Panel {
    pub(super) fn new(project: Option<i64>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let root = cx.focus_handle();
        root.focus(window, cx);
        let goal = cx.new(|cx| {
            let mut e = Editor::new(
                "Describe one improvement to this project…",
                3,
                wb::MAX_GOAL,
                cx,
            );
            e.entry(3, "Improvement");
            e
        });
        let file = cx.new(|cx| {
            let mut e = Editor::new("Full path of a recorded script or reply file…", 1, 1024, cx);
            e.entry(1, "Recorded file");
            e
        });
        let parts = cx.new(|cx| {
            let mut e = Editor::new("One part on each line, in order…", 8, 4000, cx);
            e.entry(8, "Parts, one on each line");
            e
        });
        let note = cx.new(|cx| {
            let mut e = Editor::new("Say what should be different…", 4, wb::MAX_GOAL, cx);
            e.entry(4, "What to change");
            e
        });
        let begins = cx.new(|cx| {
            let mut e = Editor::new("22:30, tomorrow 06:00 or 3d 06:00", 1, 40, cx);
            e.entry(1, "Start at this time");
            e
        });
        cx.observe(&begins, |_, _, cx| cx.notify()).detach();
        cx.observe(&note, |_, _, cx| cx.notify()).detach();
        cx.observe(&goal, |_, _, cx| cx.notify()).detach();
        cx.observe(&parts, |_, _, cx| cx.notify()).detach();
        cx.observe(&file, |_, _, cx| cx.notify()).detach();
        cx.spawn_in(window, async move |view, cx| {
            let mut delay = 30;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let Ok(next) = view.update_in(cx, |this, window, cx| this.tick(window, cx)) else {
                    break;
                };
                delay = next;
            }
        })
        .detach();
        let mut panel = Self {
            root,
            result: cx.focus_handle(),
            scroll: gpui::ScrollHandle::default(),
            goal,
            file,
            attached: vec![],
            parts,
            plan: plan::Plan::default(),
            changing: false,
            note,
            revising: false,
            revised: None,
            noted: None,
            setup: setup::Setup::new(cx),
            choosing: choosing::Choosing::default(),
            accounts: accounts::Accounts::new(cx),
            rules: rules::Rules::new(cx),
            machines: machines::Machines::new(cx),
            lines: queue::Queue::default(),
            past: past::Past::new(cx),
            begins,
            later: false,
            issues: issues::Issues::default(),
            projects: Vec::new(),
            project,
            runs: Vec::new(),
            late: vec![],
            following: false,
            followed: vec![],
            opening: None,
            run: None,
            bundle: None,
            pictures: pages::Pictures::default(),
            evidence: None,
            review: change::Review::new(cx),
            details: false,
            advanced: false,
            removing: false,
            consulting: false,
            delivering: false,
            pulls: pull::Pulls::default(),
            questions: ask::Questions::new(cx),
            leaving: Vec::new(),
            unasked: Unasked::default(),
            described: None,
            loaded: false,
            eager: false,
            allowing: false,
            status: "Reading your linked projects…".into(),
            doing: Vec::new(),
            checking: None,
            quick: None,
            queue: VecDeque::new(),
            driver: None,
            driven: None,
            unshown: Unshown::default(),
            ended: false,
            refused: false,
            launched: None,
            unfocused: false,
            refreshed: Instant::now(),
        };
        panel.ask(wb::Action::Projects, true);
        panel.ask(wb::Action::Accounts, true);
        panel.ask(wb::Action::Machines, true);
        panel.ask(wb::Action::Queue, true);
        panel
    }

    pub(super) fn focus(&self, window: &mut Window, cx: &mut App) {
        self.root.focus(window, cx);
    }
    pub(super) fn projects(&self) -> &[wb::Linked] {
        &self.projects
    }
    pub(super) fn project(&self) -> Option<i64> {
        self.project
    }
    pub(super) fn runs(&self) -> &[wb::RunBrief] {
        &self.runs
    }
    /// The run on screen.
    pub(super) fn showing(&self) -> Option<&str> {
        self.open_run()
    }
    /// Read the projects and their runs again.
    pub(super) fn refresh(&mut self) {
        self.ask(wb::Action::Projects, true);
    }
    /// Lead to a part of this page from elsewhere in the window.
    pub(super) fn visit(&mut self, to: Visit, window: &mut Window, cx: &mut Context<Self>) {
        if self.run.is_some() {
            self.close();
        }
        self.root.focus(window, cx);
        match to {
            Visit::Describe => {
                self.eager = true;
                self.settle(window, cx);
            }
            Visit::Checks => {
                self.allowing = true;
                self.settle(window, cx);
            }
            Visit::Accounts => {
                if !self.accounts.open {
                    self.act(Tap::Accounts, window, cx);
                }
            }
            Visit::Queue => {
                if !self.lines.open {
                    self.act(Tap::Lines, window, cx);
                }
            }
            Visit::Project(id) => {
                let place = self.projects.iter().position(|p| p.project == id);
                if let Some(i) = place.filter(|_| self.project != Some(id)) {
                    self.act(Tap::Project(i), window, cx);
                }
            }
            Visit::Run(i) => self.act(Tap::Open(i), window, cx),
        }
        cx.notify();
    }
    /// Send the keys to the field that comes next, once it is known which one
    /// is on the page. A project has to be linked before work is described.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.loaded && std::mem::take(&mut self.eager) {
            let next = if self.projects.is_empty() {
                &self.setup.root
            } else {
                &self.goal
            };
            next.read(cx).focus.clone().focus(window, cx);
        }
        if self.loaded
            && std::mem::take(&mut self.allowing)
            && let Some(i) = self.projects.iter().position(|p| p.checks == 0)
        {
            if self.project != Some(self.projects[i].project) {
                self.act(Tap::Project(i), window, cx);
            }
            if self.setup.grant.is_none() {
                self.act(Tap::Suggest, window, cx);
            }
        }
    }
    /// Put the owner's words in the field. Nothing starts.
    pub(super) fn describe(&mut self, goal: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.visit(Visit::Describe, window, cx);
        if !goal.is_empty() {
            self.issues.forget();
            self.goal.update(cx, |e, cx| e.set(goal, cx));
        }
    }

    fn ask(&mut self, action: wb::Action, quiet: bool) {
        self.ask_for(action, if quiet { Then::Hush } else { Then::Say });
    }

    fn ask_for(&mut self, action: wb::Action, then: Then) {
        self.queue.push_back((action, then));
    }

    fn drive(&mut self, action: wb::Action) {
        if self.driver.is_some() {
            self.status = BUSY.into();
            return;
        }
        // These act on the open run. Begin names its run with its first stage.
        let driven = match action {
            wb::Action::Resume { .. }
            | wb::Action::Reply { .. }
            | wb::Action::Consult { .. }
            | wb::Action::LeaveOut { .. }
            | wb::Action::Keep { .. }
            | wb::Action::SendRun { .. }
            | wb::Action::FollowRun { .. }
            | wb::Action::ReclaimRun { .. }
            | wb::Action::Approve { .. } => self.open_run().map(str::to_owned),
            _ => None,
        };
        match request(action, Then::Say) {
            Ok(job) => {
                self.driven = driven;
                self.doing.clear();
                self.checking = None;
                self.described = None;
                self.revised = None;
                self.driver = Some(job);
                self.lines.carried = false;
            }
            Err(_) => self.status = UNAVAILABLE.into(),
        }
    }

    /// Whether the project has moved on since the finished result on screen.
    fn behind(&self) -> bool {
        let shown = self.bundle.as_ref();
        shown.is_some_and(|b| self.open_run() == Some(b.run.as_str()) && b.moved == Some(true))
    }

    fn open_run(&self) -> Option<&str> {
        self.run.as_ref().map(|r| r.id.as_str())
    }

    /// Whether this window's worker is advancing this run.
    fn driving(&self, run: &wb::RunView) -> bool {
        let part = run.current.as_deref().map(|p| p.id.as_str());
        drives(self.driven.as_deref(), &run.id, part)
    }

    /// What is open. A change can take the focused field off the screen.
    fn screen(&self) -> [bool; 11] {
        [
            self.run.is_some(),
            self.revising,
            self.questions.open,
            self.setup.linking,
            self.setup.grant.is_some(),
            self.accounts.open,
            self.rules.open,
            self.lines.open,
            self.machines.form(),
            self.past.open,
            self.later,
        ]
    }

    /// Drain both workers. Returns the delay before the next look.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> u64 {
        // An emptied field is no longer about an issue.
        let mut changed = self.goal.read(cx).value().is_empty() && self.issues.forget();
        let screen = self.screen();
        for driving in [true, false] {
            let slot = if driving {
                &mut self.driver
            } else {
                &mut self.quick
            };
            let Some(job) = slot.take() else {
                continue;
            };
            let ended = loop {
                match job.events.try_recv() {
                    Ok(event) => {
                        self.heard(event, driving, job.then, cx);
                        changed = true;
                    }
                    Err(mpsc::TryRecvError::Empty) => break false,
                    Err(mpsc::TryRecvError::Disconnected) => break true,
                }
            };
            if !ended {
                *if driving {
                    &mut self.driver
                } else {
                    &mut self.quick
                } = Some(job);
            } else if driving {
                changed = true;
                self.checking = None;
                self.driven = None;
                self.following = false;
                self.ended = self.run.is_none();
                let then = Then::after(std::mem::take(&mut self.refused));
                self.ask(wb::Action::Projects, true);
                self.ask(wb::Action::Accounts, true);
                self.ask(wb::Action::Machines, true);
                if let Some(run) = self.open_run().map(str::to_owned) {
                    self.ask_for(wb::Action::Run { run: run.clone() }, then);
                    if self.details {
                        self.ask(wb::Action::Evidence { run }, true);
                    }
                }
            }
        }
        changed |= self.listen(window, cx);
        if let Some(job) = self.launched.take() {
            let ended = loop {
                match job.events.try_recv() {
                    Ok(wb::Event::Error { message }) => {
                        self.status = message;
                        self.lines.working = false;
                        changed = true;
                    }
                    Ok(_) => {}
                    Err(e) => break e == mpsc::TryRecvError::Disconnected,
                }
            };
            if !ended {
                self.launched = Some(job);
            }
        }
        // A run someone is advancing is read again once a second.
        let watched = self
            .run
            .as_ref()
            .is_some_and(|r| r.active || self.driver.is_some() || r.resumes.is_some());
        let every = match &self.run {
            // It changes when its subscription has room again.
            Some(r) if r.resumes.is_some() => 10,
            _ => 1,
        };
        if watched
            && self.quick.is_none()
            && self.queue.is_empty()
            && self.refreshed.elapsed() >= Duration::from_secs(every)
            && let Some(run) = self.open_run().map(str::to_owned)
        {
            self.ask(wb::Action::Run { run }, true);
        }
        if self.quick.is_none() && self.queue.is_empty() && self.lines.stale() {
            self.ask(wb::Action::Queue, true);
        }
        if self.quick.is_none()
            && let Some((action, then)) = self.queue.pop_front()
        {
            self.refreshed = Instant::now();
            match request(action, then) {
                Ok(job) => self.quick = Some(job),
                Err(_) => {
                    self.status = UNAVAILABLE.into();
                    self.queue.clear();
                    changed = true;
                }
            }
        }
        if std::mem::take(&mut self.unfocused) || screen != self.screen() {
            // The focused field left the screen. Keep the keys reachable.
            self.root.focus(window, cx);
        }
        self.settle(window, cx);
        if changed {
            cx.notify();
        }
        if self.driver.is_some() || self.quick.is_some() || self.questions.busy() {
            30
        } else {
            150
        }
    }

    fn heard(&mut self, event: wb::Event, driving: bool, then: Then, cx: &mut Context<Self>) {
        match event {
            wb::Event::Error { .. } if then == Then::Picture => {}
            wb::Event::Error { message } => {
                // Before the first project there is nothing more to read, and
                // the page already says what to do.
                let expected = then == Then::Hush && self.loaded && self.projects.is_empty();
                if driving || !expected {
                    self.status = message;
                }
                self.refused |= driving;
                self.opening = None;
                self.unprepared();
                self.unaccounted();
                self.unruled();
            }
            wb::Event::Progress { check, seconds, .. } => self.checking = Some((check, seconds)),
            wb::Event::Stage {
                run, stage, say, ..
            } => {
                self.checking = None;
                if driving && let Some(sent) = self.described.take() {
                    // The first stage of a Begin names the run it made.
                    self.driven = Some(run.clone());
                    self.unshown.made(&run);
                    self.unasked.made(&run);
                    let from = if self.revised.is_some() {
                        &self.note
                    } else {
                        &self.goal
                    };
                    if from.read(cx).value() == sent {
                        from.update(cx, |e, cx| e.set("", cx));
                    }
                    self.attached.clear();
                    if self.revised.is_some() {
                        self.review.sent();
                    }
                }
                if driving && self.following && self.driven.as_ref() != Some(&run) {
                    self.driven = Some(run.clone());
                    // The list shows it, so it can be opened.
                    if let Some(project) = self.project {
                        self.ask(wb::Action::Runs { project }, true);
                    }
                }
                self.doing.push(say);
                let extra = self.doing.len().saturating_sub(4);
                self.doing.drain(..extra);
                match &mut self.run {
                    Some(open) if open.id == run => open.stage = stage,
                    // A run this window just began. Show it as soon as it exists.
                    // The finished run it changes gives way to it.
                    open if driving
                        && self.opening.is_none()
                        && self.unshown.wants(&run)
                        && open.as_ref().map(|r| &r.id) == self.revised.as_ref() =>
                    {
                        self.opening = Some(run.clone());
                        self.ask(wb::Action::Run { run }, true);
                    }
                    _ => {}
                }
            }
            wb::Event::View { say, view, .. } => {
                if let Some(view) = self.prepared(&say, *view) {
                    self.shown(say, view, then, cx);
                }
            }
            // The conversation page reads its own worker.
            wb::Event::Said { .. } | wb::Event::Typing { .. } => {}
        }
    }

    fn shown(&mut self, say: String, view: wb::View, then: Then, cx: &mut Context<Self>) {
        match view {
            wb::View::Projects { projects, unlinked } => {
                self.loaded = true;
                self.setup.unlinked = unlinked;
                self.projects = projects;
                if !self
                    .projects
                    .iter()
                    .any(|p| Some(p.project) == self.project)
                {
                    self.project = self.projects.first().map(|p| p.project);
                }
                match self.project {
                    Some(project) => {
                        self.ask(wb::Action::Runs { project }, true);
                        self.ask(wb::Action::Runner { project }, true);
                        self.ask(wb::Action::Scorecard { project }, true);
                        self.reread();
                    }
                    None => self.runs.clear(),
                }
                if !std::mem::take(&mut self.ended)
                    && self.run.is_none()
                    && self.driver.is_none()
                    && self.setup.grant.is_none()
                {
                    self.status = say;
                }
            }
            wb::View::Runs {
                project,
                runs,
                late,
            } if Some(project) == self.project => {
                self.runs = runs;
                self.late = late;
                if then != Then::Hush {
                    self.status = say;
                }
            }
            wb::View::Run { run } => {
                let opening = self.opening.as_deref() == Some(run.id.as_str());
                if opening {
                    self.opening = None;
                    self.forget();
                    self.details = false;
                    self.removing = false;
                    self.consulting = false;
                    self.delivering = false;
                    self.leaving.clear();
                    self.changing = false;
                    self.revising = false;
                    self.scroll.set_offset(Default::default());
                }
                self.offered_parts(&run, cx);
                if opening || self.open_run() == Some(run.id.as_str()) {
                    if then.shows_run() {
                        self.status = say;
                    }
                    if run.state != wb::RunState::Working
                        && self.driver.is_none()
                        && self.unasked.take(&run.id)
                    {
                        // The next step of a new run is to ask. Show what
                        // that sends, and wait for the owner to confirm.
                        self.consulting = offer(&run, false, self.setup.team).consult.is_some();
                    }
                    self.unshown.seen(&run.id);
                    if opening {
                        self.ask(
                            wb::Action::Questions {
                                run: run.id.clone(),
                            },
                            true,
                        );
                    }
                    // A finished run shows its change without being asked.
                    let now = (run.id.clone(), run.updated);
                    if matches!(run.state, wb::RunState::Verified | wb::RunState::Unverified)
                        && self.evidence.as_ref() != Some(&now)
                    {
                        self.ask(wb::Action::Evidence { run: now.0.clone() }, true);
                        self.evidence = Some(now);
                    }
                    let waits = run.resumes.is_some();
                    for action in self.pictures.missing(&run) {
                        self.ask_for(action, Then::Picture);
                    }
                    self.run = Some(run);
                    if waits {
                        self.carry_on();
                    }
                }
            }
            wb::View::Runner {
                project, runner, ..
            } if Some(project) == self.project => {
                let checks = runner.map(|r| r.checks).unwrap_or_default();
                self.plan
                    .checks(checks.into_iter().map(|c| c.name).collect());
            }
            wb::View::Scorecard {
                project,
                suggested,
                why,
                ..
            } if Some(project) == self.project => self.setup.advice = Some((suggested, why)),
            wb::View::Rules { rules } => self.ruled(say, rules),
            wb::View::Queue {
                items,
                policy,
                working,
                repeats,
                allowed,
                watches,
                background,
            } => {
                self.lines.watches = watches;
                self.lines.repeats = repeats;
                self.lines.allowed = allowed;
                self.lines.background = background;
                self.queued(say, items, policy, working, then, cx)
            }
            wb::View::Choices {
                project,
                offers,
                choices,
            } => {
                if then == Then::Say {
                    self.status = say;
                }
                self.chose(project, offers, choices);
            }
            wb::View::Machines {
                machines,
                about,
                note,
            } => {
                if then == Then::Say {
                    self.status = say;
                }
                self.machines_listed(machines, about, note);
            }
            wb::View::Accounts { accounts, priced } => self.accounted(accounts, priced),
            wb::View::Found {
                hits,
                days,
                removed,
                ..
            } => {
                self.status = say.clone();
                self.past.found(say, hits, days.map(|d| (d, removed)));
            }
            wb::View::Used { days, rows } => {
                self.status = say.clone();
                self.past.used(say, days, rows);
            }
            wb::View::Followed { results, .. } => {
                self.status = say;
                self.followed = results;
            }
            wb::View::PullOffer { offer } => {
                if self
                    .pulls
                    .offered(self.run.as_ref().map(|r| r.id.as_str()), offer)
                {
                    self.status = say;
                }
            }
            wb::View::Pull { status } => {
                let open = self.run.as_ref().and_then(|r| r.pull.as_ref());
                if self.pulls.read(open, status) {
                    self.status = say;
                }
            }
            wb::View::Issues {
                project,
                repository,
                issues,
                ..
            } if Some(project) == self.project => {
                self.status.clone_from(&say);
                self.issues.listed(project, repository, issues, say);
            }
            wb::View::Evidence { bundle } if self.open_run() == Some(bundle.run.as_str()) => {
                if self
                    .bundle
                    .as_ref()
                    .is_none_or(|b| b.patch_sha256 != bundle.patch_sha256)
                {
                    self.review.set(&bundle.patch);
                }
                self.bundle = Some(bundle);
            }
            wb::View::Attached { files } => self.attach(say, files),
            wb::View::Picture { sha256, png, .. } => self.pictures.add(sha256, &png),
            wb::View::Questions { run, questions, .. } => {
                if then != Then::Hush {
                    self.status = say;
                }
                self.questioned(&run, questions);
            }
            wb::View::Discarded { run } => {
                if self.open_run() == Some(run.as_str()) {
                    self.close();
                }
                self.followed.clear();
                self.status = say;
                self.ask(wb::Action::Projects, true);
            }
            _ => {}
        }
    }

    /// Whether the owner said what to change, in words or on lines.
    fn asked(&self, note: &str) -> bool {
        wb::valid_goal(note) || (note.is_empty() && !self.review.remarks.is_empty())
    }

    fn forget(&mut self) {
        self.pulls.clear();
        self.questions.clear();
        self.bundle = None;
        self.pictures.clear();
        self.evidence = None;
        self.review.clear();
    }

    fn close(&mut self) {
        self.run = None;
        self.opening = None;
        self.forget();
        self.details = false;
        self.removing = false;
        self.consulting = false;
        self.machines.quiet();
        self.delivering = false;
        self.leaving.clear();
        self.changing = false;
        self.revising = false;
        self.unasked = Unasked::default();
        self.doing.clear();
        self.scroll.set_offset(Default::default());
    }

    fn act(&mut self, tap: Tap, window: &mut Window, cx: &mut Context<Self>) {
        let working = self.driver.is_some();
        let offer = self
            .run
            .as_ref()
            .map(|r| offer(r, self.driving(r), self.setup.team));
        let run = self.open_run().map(str::to_owned);
        match (tap, run, offer) {
            (Tap::Refresh, run, _) => {
                self.ask(wb::Action::Projects, true);
                self.ask(wb::Action::Accounts, true);
                self.ask(wb::Action::Machines, true);
                if let Some(run) = run {
                    self.ask(wb::Action::Run { run }, false);
                }
            }
            // A working driver is never replaced. What the owner marked stays.
            (
                Tap::Resume
                | Tap::Reply
                | Tap::ConfirmConsult
                | Tap::ConfirmLeave
                | Tap::ConfirmRevise
                | Tap::Update
                | Tap::Redo
                | Tap::QueueRevise
                | Tap::StartParts
                | Tap::EndParts,
                Some(_),
                _,
            ) if working => self.status = BUSY.into(),
            (Tap::Project(i), None, _) if !working => {
                if let Some(p) = self.projects.get(i) {
                    self.project = Some(p.project);
                    self.issues.leave();
                    self.setup.grant = None;
                    self.runs.clear();
                    self.late.clear();
                    self.followed.clear();
                    self.setup.advice = None;
                    self.ask(wb::Action::Runs { project: p.project }, false);
                    let project = self.projects[i].project;
                    self.ask(wb::Action::Scorecard { project }, true);
                    self.plan.checks(vec![]);
                    self.ask(wb::Action::Runner { project }, true);
                    self.reread();
                }
            }
            (Tap::Begin, None, _) => self.begin(cx),
            (tap @ (Tap::Attach | Tap::Paste | Tap::LeaveOut(_)), run, _)
                if run.is_none() || self.revising =>
            {
                self.attaching(tap, cx)
            }
            (Tap::Open(i), None, _) => {
                if let Some(brief) = self.runs.get(i) {
                    self.opening = Some(brief.id.clone());
                    self.ask(
                        wb::Action::Run {
                            run: brief.id.clone(),
                        },
                        false,
                    );
                }
            }
            (Tap::UpdateAll, None, _) if working => self.status = BUSY.into(),
            (Tap::UpdateAll, None, _) if !self.late.is_empty() => {
                if let Some(project) = self.project {
                    self.status =
                        "Making the same changes on your newest commit. No model is asked for this."
                            .into();
                    self.followed.clear();
                    self.drive(wb::Action::RefreshAll {
                        project,
                        runs: vec![],
                    });
                    self.following = self.driver.is_some();
                }
            }
            (Tap::Stop, None, _) if self.following => {
                if let Some(run) = self.driven.clone() {
                    self.ask(wb::Action::Halt { run }, false);
                }
            }
            (Tap::Back, Some(_), _) => {
                self.close();
                self.root.focus(window, cx);
                self.ask(wb::Action::Projects, true);
            }
            (Tap::Stop, Some(run), Some(Offer { stop: true, .. })) => {
                self.ask(wb::Action::Halt { run }, false);
            }
            (Tap::Resume, Some(run), Some(Offer { resume: true, .. })) => {
                self.status = "Resuming from the last recorded step…".into();
                self.drive(wb::Action::Resume { run });
            }
            (Tap::Details, Some(run), _) => {
                self.details = !self.details;
                if self.details {
                    self.ask(wb::Action::Evidence { run }, true);
                }
            }
            (Tap::Advanced, ..) => self.advanced = !self.advanced,
            (Tap::Reply, Some(run), Some(Offer { reply: true, .. })) => {
                let path = self.file.read(cx).value().trim().to_owned();
                let step = self.run.as_ref().map_or(0, |r| r.step);
                match document::<wb::Scripted>(&path) {
                    Some(wb::Scripted { by, answer }) => {
                        // A split run's reply goes to the part that asked.
                        let (run, step) = self
                            .run
                            .as_deref()
                            .map(front)
                            .map_or((run, step), |r| (r.id.clone(), r.step));
                        self.status = "Formation is checking that reply…".into();
                        self.drive(wb::Action::Reply {
                            run,
                            reply: Box::new(wb::Reply { step, by, answer }),
                        });
                    }
                    None => {
                        self.status = "That file is not a recorded reply. Nothing was sent.".into();
                    }
                }
            }
            (Tap::Remove, Some(_), Some(Offer { remove: true, .. })) => {
                self.removing = !self.removing;
                self.consulting = false;
            }
            (
                Tap::Consult,
                Some(_),
                Some(Offer {
                    consult: Some(_), ..
                }),
            ) => {
                self.consulting = !self.consulting;
                self.removing = false;
            }
            (
                Tap::ConfirmConsult,
                Some(run),
                Some(Offer {
                    consult: Some((asked, left)),
                    ..
                }),
            ) if self.consulting => {
                self.consulting = false;
                let step = self.run.as_ref().map_or(0, |r| r.step);
                self.status = format!("Asking {}…", asked.label());
                self.drive(wb::Action::Consult {
                    run,
                    step,
                    advisor: self.setup.team.answers(),
                    reviewer: self.setup.team.reviews(),
                    rounds: left,
                });
            }
            (Tap::ConfirmRemove, Some(run), Some(Offer { remove: true, .. })) if self.removing => {
                self.ask(
                    wb::Action::Discard {
                        run,
                        confirmed: true,
                    },
                    false,
                );
            }
            (Tap::Deliver, Some(_), Some(offer)) if offer.deliver || offer.undeliver => {
                self.delivering = !self.delivering;
                self.leaving.clear();
                self.removing = false;
            }
            (Tap::ConfirmDeliver, Some(run), Some(Offer { deliver: true, .. }))
                if self.delivering =>
            {
                self.delivering = false;
                self.status = match &self.run {
                    Some(r) if r.lands.len() > 1 => {
                        format!("Adding a branch to {}…", r.target())
                    }
                    _ => "Adding a branch to your repository…".into(),
                };
                self.ask(
                    wb::Action::Deliver {
                        run,
                        branch: String::new(),
                        confirmed: true,
                    },
                    false,
                );
            }
            (
                Tap::ConfirmDeliver,
                Some(run),
                Some(Offer {
                    undeliver: true, ..
                }),
            ) if self.delivering => {
                self.delivering = false;
                self.status = "Taking the branch back…".into();
                self.ask(
                    wb::Action::Undeliver {
                        run,
                        confirmed: true,
                    },
                    false,
                );
            }
            (
                Tap::TakeBack,
                Some(run),
                Some(Offer {
                    undeliver: true, ..
                }),
            ) => {
                self.status = "Taking the branch back…".into();
                self.ask(
                    wb::Action::Undeliver {
                        run,
                        confirmed: true,
                    },
                    false,
                );
            }
            (Tap::Pull, Some(run), Some(Offer { pull: true, .. })) => self.pull(run),
            (Tap::ConfirmPull, Some(run), Some(Offer { pull: true, .. })) => {
                self.confirm_pull(run, window, cx);
            }
            (Tap::CopyPull, Some(_), _) => {
                if let Some(pull) = self.run.as_ref().and_then(|r| r.pull.as_ref()) {
                    cx.write_to_clipboard(ClipboardItem::new_string(pull.url.clone()));
                    self.status = "Copied the link.".into();
                }
            }
            (Tap::Leave(i), Some(_), Some(Offer { leave: true, .. })) => {
                let parts = self.run.as_ref().map_or(&[][..], |r| &r.parts);
                let number = i as u32 + 1;
                self.status = "".into();
                if self.leaving.contains(&number) {
                    self.leaving.retain(|n| *n != number);
                } else if parts.get(i).is_some_and(|p| p.done) {
                    if parts.iter().filter(|p| p.done).count() == self.leaving.len() + 1 {
                        self.status =
                            "At least one improvement has to stay. To keep none, remove the run."
                                .into();
                    } else {
                        self.leaving.push(number);
                        self.leaving.sort_unstable();
                    }
                }
                self.delivering = false;
                self.removing = false;
            }
            (Tap::ConfirmLeave, Some(run), Some(Offer { leave: true, .. }))
                if !self.leaving.is_empty() =>
            {
                self.status = "Checking the others again without it. No model is asked.".into();
                let numbers = std::mem::take(&mut self.leaving);
                self.drive(wb::Action::LeaveOut {
                    run,
                    numbers,
                    confirmed: true,
                });
            }
            (Tap::Leave(_) | Tap::ConfirmLeave, ..) => {}
            (Tap::Keep(_), Some(_), _) if working => self.status = BUSY.into(),
            (Tap::Keep(i), Some(run), Some(Offer { keep: true, .. })) => {
                let racer = self.run.as_ref().and_then(|r| r.racers.get(i));
                match racer {
                    Some(r) if r.kept => {
                        self.status = "That change is the one that is kept.".into();
                    }
                    Some(r) if r.stands() => {
                        self.status = format!("Keeping the change by {} instead…", r.by);
                        (self.delivering, self.removing) = (false, false);
                        self.drive(wb::Action::Keep {
                            run,
                            number: i as u32 + 1,
                            confirmed: true,
                        });
                    }
                    Some(_) => self.status = "Only a change that passed can be kept.".into(),
                    None => {}
                }
            }
            (Tap::Withdraw(i), Some(_), Some(Offer { stop: true, .. })) => {
                let racer = self.run.as_ref().and_then(|r| r.racers.get(i));
                let racer = racer.filter(|r| running(r)).map(|r| r.run.clone());
                if let Some(run) = racer {
                    // The answer is about that model's run. The next look at
                    // this one shows it.
                    self.ask(wb::Action::Halt { run }, true);
                    self.status =
                        "It leaves the race once its running step has ended. The others go on."
                            .into();
                }
            }
            (Tap::Keep(_) | Tap::Withdraw(_), ..) => {}
            (Tap::Revise, Some(run), Some(Offer { revise: true, .. })) => {
                self.revising = !self.revising;
                self.delivering = false;
                self.removing = false;
                self.leaving.clear();
                self.questions.open = false;
                if self.revising {
                    if self.noted.as_ref() != Some(&run) {
                        self.note.update(cx, |e, cx| e.set("", cx));
                        self.noted = Some(run);
                    }
                    // The field appears with the next frame.
                    cx.on_next_frame(window, |this, window, cx| {
                        this.note.read(cx).focus.clone().focus(window, cx);
                    });
                } else {
                    self.root.focus(window, cx);
                }
            }
            (Tap::ConfirmRevise, Some(run), Some(Offer { revise: true, .. })) if self.revising => {
                let note = self.note.read(cx).value().to_owned();
                if !self.asked(note.trim()) {
                    self.status = "Say what should be different in a sentence or two first.".into();
                } else {
                    self.status = "Formation is opening a private copy of this result…".into();
                    self.drive(wb::Action::Revise {
                        run: run.clone(),
                        note: note.trim().to_owned(),
                        remarks: self.review.remarks.clone(),
                        policy: self.changed_policy().map(Box::new),
                        script: None,
                    });
                    if self.driver.is_some() {
                        self.described = Some(note);
                        self.revised = Some(run);
                    }
                }
            }
            (tap @ (Tap::Update | Tap::Redo), Some(run), Some(Offer { revise: true, .. }))
                if self.behind() =>
            {
                let redo = matches!(tap, Tap::Redo);
                self.status = if redo {
                    "Formation is opening a private copy of your newest commit…"
                } else {
                    "Making the same change on your newest commit. No model is asked for this."
                }
                .into();
                self.drive(wb::Action::Refresh {
                    run: run.clone(),
                    redo,
                    policy: None,
                    script: None,
                });
                if self.driver.is_some() {
                    self.described = Some(String::new());
                    self.revised = Some(run);
                }
            }
            (Tap::QueueRevise, Some(run), Some(Offer { revise: true, .. })) if self.revising => {
                let goal = self.note.read(cx).value().trim().to_owned();
                let Some(open) = self.run.as_ref() else {
                    return;
                };
                if !self.asked(&goal) {
                    self.status = "Say what should be different in a sentence or two first.".into();
                    return;
                }
                self.ask_for(
                    wb::Action::Enqueue {
                        project: open.project,
                        goal,
                        policy: self.changed_policy().unwrap_or(open.policy.single()),
                        advisor: self.setup.team.answers(),
                        reviewer: self.setup.team.reviews(),
                        revises: Some(run),
                        remarks: self.review.remarks.clone(),
                        start: None,
                        origin: None,
                    },
                    Then::Change,
                );
            }
            (Tap::CopyMerge, Some(_), _) => {
                if let Some(there) = self.run.as_ref().and_then(|r| r.delivered.as_ref()) {
                    cx.write_to_clipboard(ClipboardItem::new_string(format!(
                        "git merge {}",
                        there.branch
                    )));
                    self.status = match there.places.len() {
                        0 | 1 => "Copied. Run it in your repository when you are ready.".into(),
                        _ => format!(
                            "Copied. Run it in {} when you are ready.",
                            there.whereabouts()
                        ),
                    };
                }
            }
            (Tap::Read, ..) => self.result.focus(window, cx),
            (
                Tap::Split
                | Tap::Find
                | Tap::Most
                | Tap::Minutes
                | Tap::Alone
                | Tap::Every
                | Tap::Hour
                | Tap::Must(_),
                None,
                _,
            ) => self.status = self.plan.tap(tap),
            (Tap::Race | Tap::Racer(_), None, _) => {
                self.status = self.plan.enter(tap, self.setup.team);
            }
            (Tap::Parts, Some(_), Some(Offer { parts: true, .. })) => {
                self.changing = !self.changing;
                if self.changing {
                    cx.on_next_frame(window, |this, window, cx| {
                        this.parts.read(cx).focus.clone().focus(window, cx);
                    });
                } else {
                    self.root.focus(window, cx);
                }
            }
            (Tap::StartParts | Tap::EndParts, Some(run), Some(Offer { parts: true, .. })) => {
                let goals = if tap == Tap::EndParts {
                    Vec::new()
                } else {
                    let goals = lines(self.parts.read(cx).value());
                    if goals.is_empty() {
                        self.status = "Write at least one part first.".into();
                        cx.notify();
                        return;
                    }
                    goals
                };
                if let Err(why) = wb::validate_parts(&goals, wb::MAX_SPLIT) {
                    self.status = why.into();
                    cx.notify();
                    return;
                }
                let step = self.run.as_ref().map_or(0, |r| r.step);
                self.changing = false;
                self.unasked.made(&run);
                self.root.focus(window, cx);
                self.status = "Formation is opening a private copy for the next part…".into();
                self.drive(wb::Action::Approve {
                    run,
                    step,
                    parts: Some(goals),
                    confirmed: true,
                });
            }
            (
                Tap::Allow,
                Some(run),
                Some(Offer {
                    allow: Some(consults),
                    ..
                }),
            ) => self.ask(
                wb::Action::Allow {
                    run,
                    consults,
                    confirmed: true,
                },
                false,
            ),
            (Tap::Accounts | Tap::Account(_) | Tap::AccountOn | Tap::AccountOff, None, _) => {
                self.account(tap, window, cx)
            }
            (
                Tap::Enqueue
                | Tap::Lines
                | Tap::WorkQueue
                | Tap::StopQueue
                | Tap::Slots
                | Tap::Dequeue(_)
                | Tap::EndRepeat(_)
                | Tap::RepeatNow(_)
                | Tap::Spoken
                | Tap::Daily
                | Tap::Asks
                | Tap::Background
                | Tap::Notice
                | Tap::Awake
                | Tap::News
                | Tap::Later
                | Tap::StartAt(_)
                | Tap::Labels
                | Tap::Failures
                | Tap::WatchNow(_)
                | Tap::WatchDaily(_)
                | Tap::EndWatch(_),
                None,
                _,
            ) => self.queueing(tap, window, cx),
            (
                Tap::Question
                | Tap::SendQuestion
                | Tap::StopQuestion
                | Tap::EarlierQuestions
                | Tap::Aloud(_),
                Some(_),
                _,
            ) => self.questioning(tap, window, cx),
            (
                Tap::Past
                | Tap::Seek
                | Tap::Hit(_)
                | Tap::Usage
                | Tap::Old
                | Tap::RemoveOld
                | Tap::CleanDaily,
                None,
                _,
            ) => self.recall(tap, window, cx),
            (Tap::Issues | Tap::Issue(_) | Tap::NoIssue, None, _) => self.issue(tap, window, cx),
            (Tap::Answers | Tap::Reviews | Tap::Suggested, ..) if !working => {
                self.prepare(tap, window, cx)
            }
            (Tap::Itself, ..) if !working => self.choose(tap, cx),
            (
                Tap::Rules
                | Tap::RulesRead(_)
                | Tap::RulesFollow
                | Tap::RulesDrop(_)
                | Tap::RulesMust(_)
                | Tap::RulesOpen(_)
                | Tap::RulesClose
                | Tap::RulesTake,
                None,
                _,
            ) => self.rule(tap, window, cx),
            (
                Tap::Machines
                | Tap::Machine(_)
                | Tap::MachineNew
                | Tap::MachineEdit
                | Tap::MachineSave
                | Tap::MachineMatch
                | Tap::MachineLook
                | Tap::MachineWant(_)
                | Tap::MachineHere
                | Tap::ConfirmMachine,
                None,
                _,
            ) => self.machine(tap, window, cx),
            (Tap::Send | Tap::ConfirmSend | Tap::Elsewhere | Tap::Follow | Tap::Place(_), ..) => {
                self.moving(tap)
            }
            (
                Tap::AnyRoute
                | Tap::Route(_)
                | Tap::Fix(_)
                | Tap::Unfix(_)
                | Tap::Prefer(_)
                | Tap::Offers,
                None,
                _,
            ) => self.choose(tap, cx),
            (
                Tap::Linking
                | Tap::Target(_)
                | Tap::Beside
                | Tap::ReadOnly
                | Tap::Detach(_)
                | Tap::Pick
                | Tap::Link
                | Tap::Suggest
                | Tap::LoadRunner
                | Tap::Command
                | Tap::Pages
                | Tap::Packages
                | Tap::Download
                | Tap::SetAside
                | Tap::StopTrying
                | Tap::Grant,
                None,
                _,
            ) => self.prepare(tap, window, cx),
            _ => {}
        }
        self.rechoose();
        cx.notify();
    }

    /// Put the parts that are left in the field, unless the owner is
    /// already changing them.
    fn offered_parts(&mut self, run: &wb::RunView, cx: &mut Context<Self>) {
        let step = |r: &wb::RunView| (r.id.clone(), r.step, r.state);
        if self.run.as_deref().map(step) == Some(step(run)) {
            return;
        }
        let left: Vec<&str> = run
            .parts
            .iter()
            .filter(|p| !settled(p))
            .map(|p| p.goal.as_str())
            .collect();
        self.parts.update(cx, |e, cx| e.set(&left.join("\n"), cx));
    }

    fn begin(&mut self, cx: &mut Context<Self>) {
        let goal = self.plan.aim(self.goal.read(cx).value().trim());
        let path = self.file.read(cx).value().trim().to_owned();
        let Some(project) = self.project else {
            self.status = "Link a project to a repository first.".into();
            return;
        };
        if self.driver.is_some() {
            self.status = BUSY.into();
            return;
        }
        if !wb::valid_goal(&goal) {
            self.status = "Describe the improvement in a sentence or two first.".into();
            return;
        }
        if let Some(why) = self.plan.refuses(self.setup.team.reviews().is_some()) {
            self.status = why.into();
            return;
        }
        let script = if path.is_empty() {
            None
        } else {
            match document::<wb::Script>(&path) {
                Some(script) => Some(Box::new(script)),
                None => {
                    self.status = "That file is not a recorded script. Nothing was started.".into();
                    return;
                }
            }
        };
        self.status = "Formation is opening a private copy of the repository…".into();
        self.drive(wb::Action::Begin {
            project,
            goal,
            policy: self.policy(),
            script,
            origin: self.issues.origin(project),
        });
        if self.driver.is_some() {
            self.described = Some(self.goal.read(cx).value().to_owned());
        }
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if e.is_held || k.modifiers.alt || e.prefer_character_input {
            return;
        }
        if let Some(what) = self.review.key(e).filter(|_| self.run.is_some()) {
            change::mark(self, what, window, cx);
            // One that could not be added is still being written.
            if !self.review.writing {
                self.root.focus(window, cx);
            }
            window.prevent_default();
            cx.stop_propagation();
            return;
        }
        let tap = if k.modifiers.control || k.modifiers.platform {
            match k.key.as_str() {
                "enter" if self.run.is_none() && k.modifiers.shift => Tap::Enqueue,
                "enter" if self.run.is_none() => Tap::Begin,
                "j" if self.run.is_none() && k.modifiers.shift => Tap::WorkQueue,
                "j" if self.run.is_none() => Tap::Lines,
                "j" if k.modifiers.shift => Tap::Aloud(None),
                "j" => Tap::Question,
                "h" if self.run.is_none() && k.modifiers.shift => Tap::Background,
                "t" if self.run.is_none() && k.modifiers.shift => Tap::Notice,
                "t" if self.run.is_none() => Tap::Machines,
                "t" if k.modifiers.shift => Tap::ConfirmSend,
                "t" if self.run.as_ref().is_some_and(|r| r.away.is_some()) => Tap::Follow,
                "t" => Tap::Send,
                "n" if self.run.is_none() && k.modifiers.shift => Tap::Spoken,
                "enter" if self.questions.open => Tap::SendQuestion,
                "enter" if self.revising && k.modifiers.shift => Tap::QueueRevise,
                "enter" if self.revising => Tap::ConfirmRevise,
                "." if self.trying() => Tap::StopTrying,
                "." if self.run.is_none() && self.following => Tap::Stop,
                "." if self.run.is_none() => Tap::StopQueue,
                "." => Tap::Stop,
                "r" if self.run.is_none() && k.modifiers.shift => Tap::ConfirmMachine,
                "r" => Tap::Resume,
                "d" if self.setup.grant.is_some() && k.modifiers.shift => Tap::Command,
                // The same keys copy packages when there is nothing to download.
                "k" if k.modifiers.shift && self.run.is_none() && self.downloads() => Tap::Download,
                "d" => Tap::Details,
                "e" if self.run.is_none() && k.modifiers.shift => Tap::Later,
                "e" => {
                    self.advanced = !self.advanced;
                    if self.advanced {
                        // The field appears with the next frame.
                        cx.on_next_frame(window, |this, window, cx| {
                            this.file.read(cx).focus.clone().focus(window, cx);
                        });
                    } else {
                        self.root.focus(window, cx);
                    }
                    cx.notify();
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                "a" if k.modifiers.shift => Tap::Attach,
                "v" => Tap::Paste,
                "delete" if k.modifiers.shift => Tap::ConfirmRemove,
                "delete" => Tap::Remove,
                "g" if self.run.is_none() && !k.modifiers.shift => Tap::Issues,
                "g" if k.modifiers.shift => Tap::ConfirmConsult,
                "g" => Tap::Consult,
                "p" if self.run.is_some() && k.modifiers.shift => Tap::ConfirmDeliver,
                "p" if self.run.is_some() => Tap::Deliver,
                "p" if !k.modifiers.shift => Tap::UpdateAll,
                "h" if self.run.is_some() && k.modifiers.shift => Tap::ConfirmPull,
                "h" if self.run.is_some() => Tap::Pull,
                "l" if self.run.is_none() && k.modifiers.shift => Tap::Link,
                "l" if self.run.is_none() => Tap::Linking,
                "u" if self.run.is_none() && k.modifiers.shift => Tap::Grant,
                "u" if self.run.is_none() => Tap::Suggest,
                "b" if self.run.is_none() && k.modifiers.shift => Tap::AccountOn,
                "b" if self.run.is_none() => Tap::Accounts,
                "f" if self.run.is_none() && k.modifiers.shift => Tap::Every,
                "f" if self.run.is_none() => Tap::Find,
                "s" if self.run.is_none() && k.modifiers.shift => Tap::Past,
                "s" if self.run.is_none() => Tap::Split,
                "y" if self.run.is_none() && k.modifiers.shift => Tap::Usage,
                "x" if self.run.is_none() && k.modifiers.shift => Tap::Pages,
                "y" if self.run.is_none() => Tap::Race,
                "s" if k.modifiers.shift => Tap::StartParts,
                "s" => Tap::Parts,
                "m" if k.modifiers.shift => Tap::Reviews,
                "m" => Tap::Answers,
                "i" if self.run.is_none() && k.modifiers.shift => Tap::Offers,
                "i" if !k.modifiers.shift => Tap::Itself,
                "k" if self.run.is_none() && k.modifiers.shift => Tap::Packages,
                "o" if self.run.is_none() && k.modifiers.shift && self.rules.open => {
                    Tap::RulesFollow
                }
                "o" if self.run.is_none() && k.modifiers.shift => Tap::SetAside,
                "o" if self.run.is_none() => Tap::Rules,
                "k" if self.run.is_none() => {
                    self.goal.read(cx).focus.clone().focus(window, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                "k" if !k.modifiers.shift => Tap::Revise,
                "u" if k.modifiers.shift => Tap::Redo,
                "u" => Tap::Update,
                "x" if self.run.is_some() && k.modifiers.shift => Tap::ConfirmLeave,
                digit @ ("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9") => {
                    let at = digit.parse::<usize>().unwrap_or(1) - 1;
                    if self.run.as_ref().is_some_and(|r| !r.racers.is_empty()) {
                        Tap::Keep(at)
                    } else if self.run.is_some() {
                        Tap::Leave(at)
                    } else if self.issues.open {
                        Tap::Issue(at)
                    } else {
                        Tap::Open(at)
                    }
                }
                _ => return,
            }
        } else {
            match k.key.as_str() {
                "tab" => {
                    if k.modifiers.shift {
                        window.focus_prev(cx)
                    } else {
                        window.focus_next(cx)
                    }
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                "pageup" | "pagedown" => {
                    let mut off = self.scroll.offset();
                    let amount = (self.scroll.bounds().size.height - px(48.)).max(px(28.));
                    let bottom = -self.scroll.max_offset().y;
                    off.y = if k.key == "pageup" {
                        off.y + amount
                    } else {
                        off.y - amount
                    }
                    .clamp(bottom, px(0.));
                    self.scroll.set_offset(off);
                    cx.notify();
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                "enter"
                    if self.run.is_none()
                        && self.past.open
                        && self.past.words.read(cx).focus.is_focused(window) =>
                {
                    Tap::Seek
                }
                "escape" if self.removing => Tap::Remove,
                "escape" if self.run.is_some() && self.machines.sending => Tap::Send,
                "escape" if self.run.is_none() && self.machines.asking() => {
                    self.machines.quiet();
                    self.status = "Nothing was changed.".into();
                    cx.notify();
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                "escape" if self.consulting => Tap::Consult,
                "escape" if self.delivering => Tap::Deliver,
                "escape" if self.pulls.asking() => Tap::Pull,
                "escape" if !self.leaving.is_empty() => {
                    self.leaving.clear();
                    self.status = "Every improvement stays.".into();
                    cx.notify();
                    // The window around this page would leave it.
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                "escape" if self.questions.hush() => {
                    self.status = "Reading stopped.".into();
                    cx.notify();
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                "escape" if self.questions.open => Tap::Question,
                "escape" if self.changing => Tap::Parts,
                "escape" if self.revising => Tap::Revise,
                "escape" if self.run.is_some() => Tap::Back,
                "escape" if self.setup.grant.is_some() => Tap::Suggest,
                "escape" if self.rules.open => Tap::Rules,
                "escape" if self.setup.linking => Tap::Linking,
                "escape" if self.accounts.open => Tap::Accounts,
                "escape" if self.machines.open => Tap::Machines,
                "escape" if self.past.open => Tap::Past,
                "escape" if self.later => Tap::Later,
                "escape" if self.lines.open => Tap::Lines,
                "f5" => Tap::Refresh,
                "f6" => Tap::Read,
                _ => return,
            }
        };
        self.act(tap, window, cx);
        window.prevent_default();
        cx.stop_propagation();
    }
}

#[cfg(test)]
pub(super) mod window_tests;

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn run(state: wb::RunState, active: bool) -> wb::RunView {
        wb::RunView {
            id: "0123456789abcdef0123456789abcdef".into(),
            project: 1,
            space: "fedcba9876543210fedcba9876543210".into(),
            goal: "Add a triple function.".into(),
            rules: vec![],
            state,
            stage: wb::Stage::Test,
            attempt: 1,
            policy: wb::Policy::default(),
            simulated: false,
            active,
            halting: false,
            consults: 0,
            asking: String::new(),
            unconfirmed: String::new(),
            ask: None,
            step: 3,
            criteria: None,
            criteria_digest: String::new(),
            table: Vec::new(),
            beside: Vec::new(),
            sights: Vec::new(),
            altered: Vec::new(),
            searching: Vec::new(),
            branch: String::new(),
            delivered: None,
            lands: vec![],
            unfinished: None,
            pull: None,
            journal: Vec::new(),
            parts: vec![],
            racers: vec![],
            current: None,
            whole: None,
            away: None,
            revises: None,
            origin: None,
            resumes: None,
            created: 0,
            updated: 0,
        }
    }

    #[test]
    fn a_client_is_offered_only_for_an_open_request_within_the_cap() {
        let goal = String::new;
        let team = setup::Team::default();
        let offered = |run: &wb::RunView, driving| offer(run, driving, team);
        let claude = || team.answers();
        let mut waiting = run(wb::RunState::Waiting, false);
        // The fixture has no open request, so there is nothing to ask about.
        assert_eq!(offered(&waiting, false).consult, None);
        waiting.ask = Some(Box::new(wb::Ask::Evidence {
            goal: goal(),
            files: vec![],
            truncated: false,
        }));
        let cap = waiting.policy.consults;
        assert_eq!(offered(&waiting, false).consult, Some((claude(), cap)));
        waiting.consults = cap - 1;
        assert_eq!(offered(&waiting, false).consult, Some((claude(), 1)));
        // Spent, simulated, already asking or driven here: no offer.
        let mut spent = waiting.clone();
        spent.consults = cap;
        let mut simulated = waiting.clone();
        simulated.simulated = true;
        let mut asking = waiting.clone();
        asking.asking = "Codex".into();
        for closed in [&spent, &simulated, &asking] {
            assert_eq!(offered(closed, false).consult, None);
        }
        assert_eq!(offered(&waiting, true).consult, None);
        // Someone is busy with it: it can be stopped and nothing else.
        for busy in [offered(&asking, false), offered(&waiting, true)] {
            assert!(busy.stop && !busy.reply && !busy.remove && !busy.resume);
        }
        assert!(!offered(&waiting, false).stop);
        // A proposer never reviews its own change.
        let review = |author: &str| wb::Ask::Review {
            goal: goal(),
            criteria: Box::new(wb::Criteria {
                schema: wb::CRITERIA_SCHEMA.into(),
                statement: String::new(),
                expect: vec![],
                tests: vec![],
                protect: vec![],
                looks: vec![],
            }),
            patch: String::new(),
            results: vec![],
            beside: vec![],
            sights: vec![],
            searching: vec![],
            author: author.into(),
        };
        // Nobody is asked for a review until the owner names a reviewer.
        assert_eq!(team.asked(&review("Claude Code")), None);
        let mut chosen = team;
        chosen.next_reviews(None);
        let codex = chosen.asked(&review("Claude Code")).unwrap();
        assert_eq!(codex.client, wb::Client::Codex);
        assert_eq!(chosen.asked(&review("Codex gpt")), None);
    }

    #[test]
    fn controls_follow_who_is_advancing_the_run() {
        let offered =
            |state, active, driving| offer(&run(state, active), driving, setup::Team::default());
        let none = Offer {
            stop: false,
            resume: false,
            reply: false,
            remove: false,
            deliver: false,
            undeliver: false,
            pull: false,
            revise: false,
            leave: false,
            keep: false,
            parts: false,
            allow: None,
            consult: None,
        };
        // Someone is working: only stop. It does not matter whose worker it is.
        for (active, driving) in [(true, false), (false, true), (true, true)] {
            assert_eq!(
                offered(wb::RunState::Working, active, driving),
                Offer {
                    stop: true,
                    ..none.clone()
                }
            );
        }
        // A working run with no worker was interrupted. It can resume or go.
        let lost = Offer {
            resume: true,
            remove: true,
            ..none.clone()
        };
        assert_eq!(offered(wb::RunState::Working, false, false), lost);
        assert_eq!(offered(wb::RunState::Stopped, false, false), lost);
        assert_eq!(
            offered(wb::RunState::Waiting, false, false),
            Offer {
                reply: true,
                remove: true,
                ..none.clone()
            }
        );
        for done in [wb::RunState::Verified, wb::RunState::Unverified] {
            assert_eq!(
                offered(done, false, false),
                Offer {
                    remove: true,
                    deliver: done == wb::RunState::Verified,
                    pull: done == wb::RunState::Verified,
                    revise: done == wb::RunState::Verified,
                    ..none.clone()
                }
            );
        }
        // A change goes on one branch, once.
        let mut placed = run(wb::RunState::Verified, false);
        placed.delivered = Some(wb::Delivered {
            branch: "formation/x".into(),
            commit: String::new(),
            at: 0,
            places: vec![],
        });
        let after = offer(&placed, false, setup::Team::default());
        assert!(!after.deliver && after.undeliver && after.revise);
        assert!(!offer(&placed, true, setup::Team::default()).undeliver);
        // A stop already asked for is not offered twice.
        let mut halting = run(wb::RunState::Working, true);
        halting.halting = true;
        assert_eq!(offer(&halting, false, setup::Team::default()), none);
    }

    #[test]
    fn a_split_run_offers_its_parts_and_asks_for_the_one_at_work() {
        let offered = |run: &wb::RunView| offer(run, false, setup::Team::default());
        let portion = |goal: &str, done| wb::Portion {
            goal: goal.into(),
            run: String::new(),
            state: None,
            summary: String::new(),
            why: String::new(),
            left: String::new(),
            done,
            failed: vec![],
        };
        // Only the owner answers the proposal. No model or file is offered.
        let mut whole = run(wb::RunState::Waiting, false);
        whole.policy = wb::Policy {
            parts: 6,
            consults: 48,
            ..wb::Policy::default()
        };
        whole.parts = vec![portion("One.", false), portion("Two.", false)];
        whole.ask = Some(Box::new(wb::Ask::Approve {
            goal: String::new(),
            parts: vec!["One.".into(), "Two.".into()],
        }));
        let approve = offered(&whole);
        assert!(approve.parts && !approve.reply && !approve.resume);
        assert_eq!((approve.consult, approve.allow), (None, None));

        // On a part, the part's own request is the one to answer.
        let mut part = run(wb::RunState::Waiting, false);
        part.id = "f".repeat(32);
        part.ask = Some(Box::new(wb::Ask::Evidence {
            goal: String::new(),
            files: vec![],
            truncated: false,
        }));
        whole.ask = Some(Box::new(wb::Ask::Part {
            run: part.id.clone(),
            number: 1,
            of: 2,
        }));
        whole.current = Some(Box::new(part));
        assert_eq!(front(&whole).id, "f".repeat(32));
        let open = offered(&whole);
        assert!(open.reply && !open.parts && open.consult.is_some());
        assert_eq!(open.allow, None);

        // A part that used its share asks for a higher ceiling, up to the most.
        let spent = |total: u32| {
            let mut run = whole.clone();
            run.policy.consults = total;
            let part = run.current.as_mut().unwrap();
            part.policy.consults = 4;
            part.consults = 4;
            offered(&run)
        };
        assert_eq!((spent(20).consult, spent(20).allow), (None, Some(32)));
        assert_eq!((spent(60).allow, spent(64).allow), (Some(64), None));

        // A part whose worker was lost needs a resume first.
        let mut lost = whole.clone();
        lost.current.as_mut().unwrap().state = wb::RunState::Working;
        let lost = offered(&lost);
        assert!(lost.resume && !lost.reply && lost.consult.is_none());

        // Stopped between parts, what is left can be changed. Once every part
        // is done there is nothing left to change.
        let mut stopped = whole.clone();
        stopped.state = wb::RunState::Stopped;
        stopped.parts[0].done = true;
        assert!(offered(&stopped).parts && offered(&stopped).resume);
        stopped.parts[1].done = true;
        assert!(!offered(&stopped).parts);

        assert_eq!(lines(" One. \n\n\tTwo.\n"), ["One.", "Two."]);
    }

    #[test]
    fn progress_and_needs_are_plain_words() {
        assert_eq!(took(None), "");
        assert_eq!(took(Some(400)), " in under a second");
        assert_eq!(took(Some(85_000)), " in 85 s");
        assert_eq!(took(Some(600_000)), " in 10 min");
        let ask = wb::Ask::Change {
            goal: String::new(),
            evidence: vec![wb::Excerpt {
                path: "src/private.rs".into(),
                text: "secret source".into(),
                sha256: String::new(),
            }],
            criteria: Box::new(wb::Criteria {
                looks: vec![],
                schema: wb::CRITERIA_SCHEMA.into(),
                statement: "It triples.".into(),
                expect: Vec::new(),
                tests: Vec::new(),
                protect: Vec::new(),
            }),
            attempt: 2,
            attempts: 3,
            feedback: Vec::new(),
            bounds: Default::default(),
        };
        let said = needs(&ask);
        assert_eq!(said, "It needs a proposed change. This is attempt 2 of 3.");
        assert!(!said.contains("private") && !said.contains("secret"));
    }

    #[test]
    fn a_recorded_file_must_be_a_small_document_of_the_right_kind() {
        let dir = std::env::temp_dir().join(format!("formation-runs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
        std::fs::write(
            path("script.json"),
            r#"{"schema":"formation.script/1","replies":[{"by":"recorded: builder","answer":{"answer":"decline","reason":"Nothing to do."}}]}"#,
        )
        .unwrap();
        std::fs::write(path("other.json"), r#"{"schema":"formation.script/1"}"#).unwrap();
        let script = document::<wb::Script>(&path("script.json")).unwrap();
        assert_eq!(script.replies.len(), 1);
        assert_eq!(script.replies[0].by, "recorded: builder");
        assert!(document::<wb::Script>(&path("other.json")).is_none());
        assert!(document::<wb::Script>(&path("missing.json")).is_none());
        assert!(document::<wb::Script>(&dir.to_string_lossy()).is_none());
        assert!(document::<wb::Scripted>(&path("script.json")).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
