//! GPUI client for the one-request local worker. The demo never opens the profile.
use super::*;
#[path = "attempts.rs"]
mod attempts;
#[path = "comparison.rs"]
mod comparison;
#[path = "develop.rs"]
mod develop;
pub use develop::DevAction;
#[path = "passage.rs"]
mod passage;
#[path = "reviews.rs"]
mod reviews;
use crate::protocol::{Command, Event, Model, Origin, PlanStatus, Project, Request, Thread, Turn};
use reviews::Review;
pub use reviews::{ReviewAction, SynthesisStep};
use std::{
    io::{self, BufRead, BufReader, Write},
    process::{Child, Stdio},
    sync::mpsc::{self, Receiver},
};

impl Model {
    // Display only. Admission and grouping always retain the exact raw identity.
    fn short_digest(&self, n: usize) -> String {
        self.digest
            .strip_prefix("sha256:")
            .unwrap_or(&self.digest)
            .chars()
            .take(n)
            .collect()
    }

    fn version_label(&self) -> String {
        if self.digest.is_empty() {
            self.name.clone()
        } else {
            format!("{} · {}", self.name, self.short_digest(8))
        }
    }
}

#[derive(Clone, Copy)]
pub enum LibraryMove {
    First,
    Previous,
    Next,
    Last,
}

#[derive(Clone, Copy)]
pub enum LocalAction {
    Develop(DevAction),
    MoveList(LibraryMove),
    Review(ReviewAction),
    Rate(i64, protocol::Preference),
    SendSnapshot,
    RetryLocal(usize),
    List,
    Refresh,
    Pair(bool),
    ToggleSerial,
    Target(Option<usize>),
    Switch(i64),
    Form(Form),
    Apply,
    Edit(usize),
    Branch(i64),
    StopLane(usize),
    CheckUsage,
    CompareAttempts([i64; 2]),
    Retry(i64),
    Follow(usize),
    SendFollow,
    ShowPrivate,
    ShowQuestion,
    EqualWidths,
    ConfirmRetry(i64),
    Pick(usize),
    Open(i64),
    Send,
    Stop,
    Delete,
    Confirm,
    Cancel,
    Copy(usize),
}

// A worker may flush its final message before releasing the database and
// exiting. Never paint a new screen while its first action could still be
// ignored or treated as Stop. Only progress crosses the boundary early.
#[derive(Default)]
struct PendingReply {
    finishing: Option<std::time::Instant>,
    result: Option<Box<Event>>,
    error: Option<String>,
}

impl PendingReply {
    fn closing(&mut self) {
        self.finishing.get_or_insert_with(std::time::Instant::now);
    }

    fn receive(&mut self, event: Event) -> Result<Option<Event>, &'static str> {
        // When one lane fails, the worker sends the persisted history first
        // and then a single error describing the partial result.
        if self.error.is_some()
            || (self.result.is_some()
                && !matches!(
                    (&event, self.result.as_deref()),
                    (Event::Error { .. }, Some(Event::History { .. }))
                ))
        {
            return Err(
                "Unexpected worker response. Reopen saved chats to verify the latest state.",
            );
        }
        if matches!(
            event,
            Event::History { .. }
                | Event::Development { .. }
                | Event::Scores { .. }
                | Event::ReplayReady { .. }
                | Event::CleanupPlanned { .. }
                | Event::Rated { .. }
                | Event::RouteRecommended { .. }
                | Event::Subscriptions { .. }
                | Event::Snapshot { .. }
                | Event::Receipt { .. }
                | Event::AttemptDiff { .. }
                | Event::ComparisonChoices { .. }
                | Event::Models { .. }
                | Event::Limits { .. }
                | Event::Preview { .. }
                | Event::UsageChecked
                | Event::ClaudeStatus
                | Event::CodexStatus { .. }
                | Event::ReportReady { .. }
                | Event::Exported { .. }
        ) {
            self.closing();
            self.result = Some(Box::new(event));
        } else if let Event::Error { message } = event {
            self.closing();
            self.error = Some(message);
        } else {
            return Ok(Some(event));
        }
        Ok(None)
    }

    fn finish(self, success: bool) -> (Option<Box<Event>>, Option<String>) {
        if self.error.is_some() || (success && self.result.is_some()) {
            (self.result, self.error)
        } else {
            (
                None,
                Some("Worker exited. Reopen saved chats to check the latest state.".into()),
            )
        }
    }
}

#[cfg(test)]
mod worker_reply_tests {
    use super::*;

    #[test]
    fn progress_is_live_but_a_result_needs_successful_exit() {
        for success in [true, false] {
            let mut reply = PendingReply::default();
            assert!(matches!(
                reply.receive(Event::Delta {
                    lane: 0,
                    text: "a".into()
                }),
                Ok(Some(Event::Delta { .. }))
            ));
            assert!(reply.finishing.is_none());
            assert!(matches!(reply.receive(Event::UsageChecked), Ok(None)));
            assert!(reply.finishing.is_some());
            let (result, error) = reply.finish(success);
            assert_eq!(result.is_some(), success);
            assert_eq!(error.is_none(), success);
        }
    }

    #[test]
    fn partial_history_and_the_explanation_both_survive() {
        let mut reply = PendingReply::default();
        let saved: Event = serde_json::from_str(
            r#"{"event":"history","project":1,"projects":[],"query":"","threads":[],"turns":[]}"#,
        )
        .unwrap();
        assert!(matches!(reply.receive(saved), Ok(None)));
        assert!(matches!(
            reply.receive(Event::Error {
                message: "one lane failed".into()
            }),
            Ok(None)
        ));
        let (result, error) = reply.finish(false);
        assert!(matches!(result.as_deref(), Some(Event::History { .. })));
        assert_eq!(error.as_deref(), Some("one lane failed"));
    }

    #[test]
    fn missing_and_conflicting_final_replies_fail_closed() {
        assert!(PendingReply::default().finish(true).1.is_some());
        let mut reply = PendingReply::default();
        assert!(matches!(reply.receive(Event::UsageChecked), Ok(None)));
        assert!(reply.receive(Event::UsageChecked).is_err());
        assert!(
            reply
                .receive(Event::Error {
                    message: "late".into()
                })
                .is_err()
        );
    }
}

struct Worker {
    child: Option<Child>,
    stop_requested: Option<std::time::Instant>,
    events: Receiver<Result<Event, &'static str>>,
    reply: PendingReply,
    reading: bool,
}
impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take()
            && !matches!(child.try_wait(), Ok(Some(_)))
        {
            let _ = child.kill();
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}
impl Worker {
    fn start(command: Command) -> io::Result<Self> {
        let exe = std::env::current_exe()?.with_file_name("formation-local");
        let child = std::process::Command::new(exe)
            .env_clear()
            .envs(
                ["HOME", "PATH", "XDG_DATA_HOME"]
                    .into_iter()
                    .filter_map(|k| std::env::var_os(k).map(|v| (k, v))),
            )
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let (tx, events) = mpsc::sync_channel(64);
        let mut worker = Self {
            child: Some(child),
            stop_requested: None,
            events,
            reply: PendingReply::default(),
            reading: matches!(
                command,
                Command::Scores { .. }
                    | Command::History { .. }
                    | Command::ReplayHistory { .. }
                    | Command::PreviewCleanup { .. }
            ),
        };
        let stdout = worker.child.as_mut().unwrap().stdout.take().unwrap();
        let input = worker.child.as_mut().unwrap().stdin.as_mut().unwrap();
        let request_id = match &command {
            Command::RunRole { delivery } => Some(delivery.ticket.request_id.clone()),
            _ => command.inference().then(protocol::nonce).transpose()?,
        };
        serde_json::to_writer(
            &mut *input,
            &Request {
                v: if request_id.is_some() { 2 } else { 1 },
                request_id,
                command,
            },
        )?;
        writeln!(input)?;
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Some(event) = line.ok().and_then(|line| serde_json::from_str(&line).ok())
                else {
                    let _ = tx.send(Err("Unreadable worker response. Reopen saved chats to verify the latest state."));
                    break;
                };
                if tx.send(Ok(event)).is_err() {
                    break;
                }
            }
        });
        Ok(worker)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    Search,
    NewProject,
    RenameProject,
    RenameChat,
    Source,
}

// In-memory plain text from stdin. This file format deliberately has no
// permission, request ID, payer, executable, or path field.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionDraft {
    project: i64,
    prompt: String,
    codex: bool,
    claude: bool,
    gemini: bool,
}

impl SubscriptionDraft {
    pub fn read(input: impl io::Read) -> Result<Self, &'static str> {
        use std::io::Read;
        let mut bytes = Vec::new();
        input
            .take(40_001)
            .read_to_end(&mut bytes)
            .map_err(|_| "Could not read the draft.")?;
        if bytes.len() > 40_000 {
            return Err("Draft input too long.");
        }
        let draft: Self = serde_json::from_slice(&bytes)
            .map_err(|_| "Expected a plain subscription draft on stdin.")?;
        let q = draft.prompt.trim();
        if draft.project < 1
            || q.is_empty()
            || q.starts_with('/')
            || draft.prompt.len() > 6144
            || draft
                .prompt
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
        {
            return Err("Use a project and plain text up to 6,144 bytes with no leading slash.");
        }
        Ok(draft)
    }
}
pub struct Local {
    dev: develop::Desk,
    review: Review,
    start_live: bool,
    prefer_subscriptions: bool,
    start_draft: Option<SubscriptionDraft>,
    pub input: Entity<Editor>,
    pub field: Entity<Editor>,
    files: Vec<protocol::FileReference>,
    scroll: gpui::ScrollHandle,
    follow_tail: bool,
    project: i64,
    projects: Vec<Project>,
    query: String,
    form: Option<Form>,
    snapshot: Option<(protocol::Selection, Box<protocol::Snapshot>)>,
    models: Vec<Model>,
    pairing: bool,
    serial: bool,
    first: Option<Model>,
    model: Option<Model>,
    second: Option<Model>,
    target: Option<usize>,
    edit: Option<(usize, String)>,
    threads: Vec<Thread>,
    chat_page: usize,
    decision_page: usize,
    id: Option<i64>,
    turns: Vec<Turn>,
    ratings: std::collections::BTreeMap<i64, protocol::Rating>,
    followups: Vec<Turn>,
    following: Option<usize>,
    follow_input: [Entity<Editor>; 4],
    comparison: comparison::Comparison,
    passage: Option<passage::Passage>,
    reviewed: Option<String>,
    worker: Option<Worker>,
    notice: Option<String>,
    confirm: bool,
    retry: Option<i64>,
    attempts: Vec<protocol::Attempt>,
    difference: Option<attempts::Difference>,
    plans: [Option<(PlanStatus, std::time::Instant)>; 3],
    waiting: Vec<usize>,
    checking: bool,
    refocus: bool,
}

impl Local {
    pub fn new(start_draft: Option<SubscriptionDraft>, cx: &mut Context<Desktop>) -> Self {
        let input = cx.new(|cx| Editor::new("Write a local message…", 2, 6144, cx));
        let field = cx.new(|cx| Editor::new("Type here…", 1, 4096, cx));
        let follow_input = std::array::from_fn(|_| {
            cx.new(|cx| Editor::new("Ask this model a follow-up…", 2, 6144, cx))
        });
        for editor in [&input, &field].into_iter().chain(&follow_input) {
            cx.observe(editor, |_, _, cx| cx.notify()).detach();
        }
        let prefer_subscriptions = std::env::args().any(|a| a == "--subscriptions");
        Self {
            dev: develop::Desk::new(cx),
            review: Review::default(),
            start_live: prefer_subscriptions
                || start_draft.is_some()
                || std::env::args().any(|a| a == "--live"),
            prefer_subscriptions,
            start_draft,
            input,
            field,
            files: vec![],
            project: 1,
            projects: vec![],
            query: String::new(),
            form: None,
            snapshot: None,
            scroll: gpui::ScrollHandle::new(),
            follow_tail: false,
            models: vec![],
            pairing: false,
            serial: false,
            first: None,
            second: None,
            target: None,
            edit: None,
            model: None,
            threads: vec![],
            chat_page: 0,
            decision_page: 0,
            id: None,
            turns: vec![],
            ratings: Default::default(),
            followups: vec![],
            following: None,
            follow_input,
            comparison: comparison::Comparison::new(cx),
            passage: None,
            reviewed: None,
            worker: None,
            notice: None,
            refocus: false,
            confirm: false,
            retry: None,
            attempts: vec![],
            difference: None,
            plans: [None; 3],
            waiting: vec![],
            checking: false,
        }
    }
    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }
    pub fn previewing(&self) -> bool {
        self.snapshot.is_some()
    }
    pub fn composing(&self) -> bool {
        self.model.is_some()
    }
    pub fn dismissible(&self) -> bool {
        self.snapshot.is_some()
            || self.difference.is_some()
            || self.following.is_some()
            || self.retry.is_some()
            || self.form.is_some()
            || self.edit.is_some()
            || self.confirm
            || self.review.visible()
    }
    pub fn project_name(&self) -> &str {
        self.projects
            .iter()
            .find(|p| p.id == self.project)
            .map_or("", |p| p.name.as_str())
    }
    fn thread(&self) -> Option<&Thread> {
        self.threads.iter().find(|t| Some(t.id) == self.id)
    }
    fn live(&self) -> bool {
        self.thread().is_some_and(|t| t.live)
    }
    fn unified(&self) -> bool {
        self.thread().is_some_and(Thread::unified)
    }
    fn route(&self, lane: usize) -> Option<&Model> {
        if let Some(thread) = self.thread().filter(|t| t.unified()) {
            return thread.route(lane);
        }
        if lane == 0 {
            self.model.as_ref()
        } else {
            self.second.as_ref()
        }
    }
    fn clear_conversation(&mut self, cx: &mut Context<Desktop>) {
        self.comparison.show_private = false;
        self.comparison.show_question = false;
        self.ratings.clear();
        self.files.clear();
        self.following = None;
        self.reviewed = None;
        for field in &self.follow_input {
            field.update(cx, |input, cx| input.set("", cx));
        }
    }
    fn pending(&mut self, lane: usize) -> Option<&mut Turn> {
        self.turns
            .iter_mut()
            .chain(&mut self.followups)
            .rev()
            .find(|t| t.lane == lane && t.state == "streaming")
    }
    fn apply(&mut self, event: Event, cx: &mut Context<Desktop>) {
        if self.development_event(&event, cx) {
            cx.notify();
            return;
        }
        // Open a review at its title. A pending scroll-to-bottom overrides
        // set_offset even when a local comparison opens a saved decision.
        let follow = match &event {
            Event::History {
                id: Some(id),
                threads,
                ..
            } => {
                !matches!(
                    self.review.pending,
                    Some(reviews::Next::Read | reviews::Next::Synthesis)
                ) && threads.iter().any(|t| t.id == *id && !t.unified())
            }
            Event::Started { live, .. } => live.is_none(),
            Event::FollowStarted { .. } => true,
            Event::Delta { .. } => !self.live() || self.following.is_some(),
            _ => false,
        };
        // The window owns focus. Defer the decision until render so a
        // keyboard reader can keep their place while replies grow.
        self.follow_tail |= follow && self.passage.is_none();
        match event {
            Event::Development { view } => self.development_view(*view, cx),
            Event::Queue{waiting}=>{self.comparison.dequeue(&self.waiting,&waiting); self.waiting=waiting;},
            Event::CleanupPlanned{plan}=>{
                if plan.ticket.project==self.project {
                    self.review.show_cleanup(plan,cx);
                    self.scroll.set_offset(Default::default());
                }
            }
            Event::Cleaned{scope,count,checkpointed}=>{
                if scope!=protocol::CleanupScope::Ratings && count>0 {
                    self.dev = develop::Desk::new(cx);
                }
                let kind=match (scope==protocol::CleanupScope::Ratings,count){
                (true,1)=>"rating cleared",(true,_)=>"ratings cleared",(false,1)=>"chat deleted",(false,_)=>"chats deleted"};
                let disk=if checkpointed {""}else{" Database checkpoint deferred."};
                self.notice=Some(format!("{count} {kind}. Backups and exports are unchanged.{disk}"));
            }
            Event::Scores{report}=>{
                if report.project==self.project {
                    self.review.show_scores(report,cx);
                    self.scroll.set_offset(Default::default());
                }
            }
            Event::ReplayReady{report}=>{
                if report.project==self.project {
                    self.review.show_replay(*report);
                    self.scroll.set_offset(Default::default());
                }
            }
            Event::Rated{id,rating}=>{
                if self.id==Some(id) {
                    self.ratings.insert(rating.turn,rating);
                    self.notice=Some(if rating.preference.is_some() {"Preference saved locally. Select it again to clear."} else {"Preference removed."}.into());
                }
            }
            Event::RouteRecommended{preview}=>{
                self.review.route_received(preview,cx);
                self.scroll.set_offset(Default::default());
            }
            Event::Subscriptions{policy,saved}=>{
                self.review.load_subscriptions(policy,cx);
                if saved { self.notice=Some("Subscription controls saved for all personal projects.".into()); }
                self.scroll.set_offset(Default::default());
            }
            Event::Snapshot{selection,snapshot}=>{
                self.snapshot=Some((selection,snapshot));
                self.form=None;
                self.scroll.set_offset(Default::default());
            }
            Event::Receipt{thread,phases,..}=>{
                self.notice=Some(format!("Already recorded in chat {thread:?} · {}. Open saved chats to review.",phases.join(", ")));
            }
            Event::AttemptDiff{turns,answers}=>{
                self.difference=Some(attempts::Difference::new(turns,answers));
                self.scroll.set_offset(Default::default());
            }
            Event::ReviewProgress{step,total,origin}=>{
                let phase = if step==0 {"Checking subscriptions".to_string()} else if total==1 {"Updating recommendation".to_string()} else if step==total {format!("Combining reviews · {step} of {total}")} else {format!("Independent review · {step} of {total}")};
                self.review.progress=Some(format!("{phase} · {}",origin.label()));
            }
            Event::Plan{origin,status}=>{
                if let Some(i)=Self::plan_index(origin){
                    self.plans[i]=Some((status,std::time::Instant::now()));
                }
            }
            Event::UsageChecked=>{}
            Event::Limits {
                revision,
                caps,
                profile,
                project,
                saved,
            } => {
                self.review
                    .load_limits(revision, caps, profile, project, cx);
                self.scroll.set_offset(Default::default());
                if saved {
                    self.notice = Some("Limits saved. Paid dispatch remains off.".into());
                }
            }
            Event::Preview { total } => {
                self.notice = Some(format!(
                    "${total} fits the saved limits. No charge or hold."
                ))
            }
            Event::ClaudeStatus => self.notice=Some("Claude Code  ·  Personal profile has a Claude.ai login. Check plan, quota and extra usage in Claude Code.".into()),
            Event::CodexStatus {
                credits_available,
                included,
                primary,
                secondary,
            } => {
                let percent = |v: Option<u64>| v.map_or("unknown".into(), |n| format!("{n}%"));
                let status = match included {
                    Some(true) => "available",
                    Some(false) => "limited",
                    None if credits_available==Some(true) => "blocked · Credits available",
                    None => "unconfirmed",
                };
                self.notice = Some(format!(
                    "ChatGPT connected  ·  Included usage {status}  ·  Primary {} used  ·  Secondary {} used  ·  Auto-send off",
                    percent(primary),
                    percent(secondary)
                ));
            }
            Event::ReportReady{preview}=>{
                let o=preview.ticket.options;
                if o.project==self.project && self.id==Some(o.id){
                    self.review.show_report(preview,cx);
                    self.scroll.set_offset(Default::default());
                }
            }
            Event::Exported { path } => {
                self.review.report_saved();
                self.scroll.set_offset(Default::default());
                self.notice = Some(format!("Exported to {path}"));
            }
            Event::ComparisonChoices { choices } => {
                let previous = self.thread().map(|t|t.sources.clone()).unwrap_or_default();
                self.review.choose(choices,&previous);
                self.scroll.set_offset(Default::default());
            }
            Event::History {
                files,
                ratings,
                subscriptions,
                followups,
                attempts,
                deliberation,
                synthesis,
                decision,
                project,
                projects,
                query,
                threads,
                id,
                turns,
            } => {
                self.comparison.policy=subscriptions;
                self.comparison.start(&[]);
                self.waiting.clear();
                self.followups=followups;
                self.attempts=attempts;
                self.difference=None;
                if id != self.id || id.is_none() {
                    self.clear_conversation(cx);
                    self.target = None;
                    self.first = None;
                    self.edit = None;
                    self.input.update(cx, |input, cx| input.set("", cx));
                }
                if id.is_none() {
                    self.scroll.set_offset(Default::default());
                }
                self.files=files;
                self.ratings=ratings.into_iter().map(|rating|(rating.turn,rating)).collect();
                self.form = None;
                if self.project != project {
                    self.plans=[None;3];
                    self.decision_page=0;
                }
                if self.project != project || self.query != query {
                    self.chat_page=0;
                }
                self.clamp_pages(&threads);
                if self.project != project && self.dev.project_mismatch(project) {
                    self.dev = develop::Desk::new(cx);
                }
                self.project = project;
                self.projects = projects;
                self.query = query;
                self.id = id;
                self.threads = threads;
                self.model = self.thread().map(|t| t.model.clone());
                self.second = self.thread().and_then(|t| t.route(1)).cloned();
                self.turns = turns;
                if matches!(self.review.pending,Some(reviews::Next::Notes)){
                    self.notice=Some("Workspace saved locally. Press Ctrl+D to write a decision.".into());
                }
                self.review.synthesis=synthesis;
                self.review.notes=deliberation;
                if self.following.is_some() {
                    self.scroll.scroll_to_bottom();
                } else {
                    self.review.loaded(decision, if self.unified(){&self.turns}else{&[]});
                    if self.review.visible() || self.unified() {
                        self.scroll.set_offset(Default::default());
                    }
                }
            }
            Event::Models { models } => self.models = models,
            Event::ModelIdentified {lane,name}=>{
                if let Some(source)=self.threads.iter_mut().find(|t|Some(t.id)==self.id && t.live).and_then(|t|t.sources.get_mut(lane)){
                    source.model.name=name;
                }
            }
            Event::FollowStarted{turn}=>{
                self.comparison.start(std::slice::from_ref(&turn));
                self.follow_input[turn.lane].update(cx,|input,cx|input.set("",cx));
                self.followups.push(turn);
                self.reviewed=None;
            }
            Event::Started { id, turns,live,subscriptions } => {
                self.comparison.policy=subscriptions;
                self.clear_conversation(cx);
                self.comparison.start(&turns);
                self.followups.clear();
                self.waiting.clear();
                if let Some(thread)=live{
                    self.difference=None;
                    self.attempts.clear();
                    self.review=Review::default();
                    self.scroll.set_offset(Default::default());
                    self.model=Some(thread.model.clone());
                    self.second=None;
                    self.edit=None;
                    self.target=None;
                    self.threads.insert(0,*thread);
                }
                if let Some((i, _)) = self.edit.take() {
                    self.model = self.route(self.turns[i].lane).cloned();
                    self.second = None;
                    self.target = None;
                }
                self.id = Some(id);
                self.input.update(cx, |input, cx| input.set("", cx));
                self.turns = turns;
            }
            Event::Delta { lane, text } => {
                if let Some(t) = self.pending(lane) {
                    t.answer.push_str(&text)
                }
            }
            Event::Settled {
                lane,
                state,
                problem,
            } => {
                let elapsed=self.comparison.settle(lane);
                if let Some(t) = self.pending(lane) {
                    t.duration_ns=elapsed;
                    t.problem=problem.clone();
                    t.state = state
                }
                if !self.live() && let Some(reason) = problem {
                    self.notice = Some(reason)
                }
            }
            Event::Error { message } => {
                self.review.pending = None;
                self.interrupted(&message)
            }
        }
        cx.notify();
    }
    fn poll(&mut self, cx: &mut Context<Desktop>) -> bool {
        if self.comparison.tick() {
            cx.notify();
        }
        // Give input and cancellation a turn even with a continuously full queue.
        for _ in 0..64 {
            let Some(worker) = self.worker.as_mut() else {
                return false;
            };
            if worker
                .stop_requested
                .into_iter()
                .chain(worker.reply.finishing)
                .any(|start| start.elapsed() >= std::time::Duration::from_secs(3))
            {
                let stopping = worker.stop_requested.is_some();
                self.worker = None;
                self.checking = false;
                self.interrupted(if stopping {
                    "Worker exceeded the stop deadline. Forced termination requested. Reopen saved chats to verify recovery."
                } else {
                    "Worker did not exit after its reply. Forced termination requested. Reopen saved chats to verify the latest state."
                });
                cx.notify();
                return false;
            }
            match worker.events.try_recv() {
                Ok(event) => match event.and_then(|event| worker.reply.receive(event)) {
                    Ok(Some(progress)) => self.apply(progress, cx),
                    Ok(None) => {}
                    Err(message) => {
                        self.worker = None;
                        self.checking = false;
                        self.interrupted(message);
                        cx.notify();
                        return false;
                    }
                },
                Err(mpsc::TryRecvError::Empty) => return true,
                Err(mpsc::TryRecvError::Disconnected) => {
                    let success = match worker.child.as_mut().unwrap().try_wait() {
                        Ok(None) => {
                            worker.reply.closing();
                            return true;
                        }
                        Ok(Some(exit)) => exit.success(),
                        Err(_) => false,
                    };
                    self.checking = false;
                    let mut worker = self.worker.take().unwrap();
                    let (result, error) = std::mem::take(&mut worker.reply).finish(success);
                    if let Some(result) = result {
                        self.apply(*result, cx);
                    }
                    if let Some(message) = error {
                        self.apply(Event::Error { message }, cx);
                    }
                    self.refocus =
                        self.passage.is_none() && (self.composing() || self.form.is_some());

                    cx.notify();
                    return false;
                }
            }
        }
        true
    }

    fn interrupted(&mut self, message: &str) {
        self.dev.interrupt();
        self.review.invalidate_cleanup();
        self.comparison.start(&[]);
        for t in self.turns.iter_mut().chain(&mut self.followups) {
            if t.state == "streaming" {
                t.state = "interrupted".into()
            }
        }
        self.refocus = true;
        self.review.pending = None;
        self.notice = Some(message.into());
    }
    fn send(&self, prompt: String) -> Option<Command> {
        if self.unified() || prompt.is_empty() {
            return None;
        }
        if let Some((i, _)) = self.edit {
            return Some(Command::Fork {
                id: self.id?,
                turn: self.turns.get(i)?.id,
                edit: Some(prompt),
            });
        }
        if let Some(second) = &self.second
            && self.target.is_none()
        {
            return Some(Command::Compare {
                project: self.project,
                id: self.id,
                models: [self.model.clone()?, second.clone()],
                serial: self.serial,
                prompt,
            });
        }
        let lane = self.target.unwrap_or(0);
        Some(Command::Send {
            task: None,
            route: None,
            project: Some(self.project),
            id: self.id,
            lane,
            model: self.route(lane)?.clone(),
            prompt,
        })
    }
}

impl Desktop {
    pub fn local_action(
        &mut self,
        action: LocalAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use self::Form as Dialog;
        use LocalAction::*;
        let l = &mut self.local;
        cx.notify();
        if let MoveList(movement) = action {
            l.move_list(movement, window, cx);
            return;
        }
        let live = l.live()
            && l.turns
                .iter()
                .chain(&l.followups)
                .any(|t| t.state == "streaming");
        if matches!(action, ShowQuestion) {
            l.comparison.show_question = !l.comparison.show_question;
            return;
        }
        if matches!(action, EqualWidths) {
            l.comparison.reset();
            return;
        }
        if let Some(worker) = &mut l.worker {
            if matches!(action, Stop)
                && worker
                    .stop_requested
                    .replace(std::time::Instant::now())
                    .is_some()
            {
                l.worker = None;
                l.interrupted(
                    "Forced termination requested. Shutdown and final usage unconfirmed.",
                );
                return;
            }
            match action {
                Stop if matches!(l.review.pending, Some(reviews::Next::Synthesis)) => {
                    let _ = writeln!(
                        worker.child.as_mut().unwrap().stdin.as_mut().unwrap(),
                        "{{\"stop\":0}}"
                    );
                    l.notice =
                        Some("Stop requested. Remote shutdown and usage are unconfirmed.".into());
                }
                Stop if l.dev.running()
                    || l.turns
                        .iter()
                        .chain(&l.followups)
                        .any(|t| t.state == "streaming") =>
                {
                    let _ = writeln!(
                        worker.child.as_mut().unwrap().stdin.as_mut().unwrap(),
                        "{{\"stop_all\":true}}"
                    );
                    l.notice = Some(
                        if live {
                            "Stop requested. Remote shutdown and usage are unconfirmed."
                        } else {
                            "Stop requested. Model shutdown unconfirmed."
                        }
                        .into(),
                    );
                }
                Stop => {
                    let reading = worker.reading;
                    l.worker = None;
                    l.checking = false;
                    l.interrupted(if reading {
                        "Stopped loading saved data."
                    } else {
                        "Local connection closed. Model shutdown is unconfirmed."
                    });
                }
                StopLane(stop) => {
                    let stdin = worker.child.as_mut().unwrap().stdin.as_mut().unwrap();
                    let sent = serde_json::to_writer(&mut *stdin, &protocol::StopLane { stop })
                        .is_ok()
                        && writeln!(stdin).is_ok();
                    l.notice = Some(
                        if sent {
                            "Stop requested. Provider shutdown and usage are unconfirmed."
                        } else {
                            "Could not send stop request."
                        }
                        .into(),
                    );
                }
                _ => {}
            }
            return;
        }
        if window.viewport_size().width <= px(940.) {
            self.sidebar = None;
        }
        if l.snapshot.is_some() && !matches!(action, SendSnapshot) {
            l.snapshot = None;
            l.refocus = true;
            if matches!(action, Cancel | Send | Apply) {
                return;
            }
        }
        if !matches!(action, SendFollow) {
            l.reviewed = None;
        }
        if !matches!(action, SendFollow | CheckUsage) && l.following.take().is_some() {
            self.focus.focus(window, cx);
            l.scroll.set_offset(Default::default());
            if matches!(action, Cancel) {
                return;
            }
        }
        let retrying = l.retry.take();
        if matches!(action, Cancel)
            && let Some(t) = l.turns.iter().find(|t| Some(t.id) == retrying)
        {
            l.comparison.answers[t.lane].focus(window, cx);
            return;
        }
        let confirming = std::mem::take(&mut l.confirm);
        l.notice = None;
        if !matches!(action, CompareAttempts(_)) && l.difference.take().is_some() {
            l.scroll.set_offset(Default::default());
            if matches!(action, Cancel) {
                return;
            }
        }
        let command = match action {
            Develop(a) => {
                // A page change can unmount the focused editor. Keep the
                // window in the keyboard chain until the next field takes focus.
                self.focus.focus(window, cx);
                let Some(command) = l.development_action(a, window, cx) else {
                    return;
                };
                command
            }
            ShowPrivate if l.live() && !l.review.visible() => {
                l.comparison.show_private = !l.comparison.show_private;
                return;
            }
            Follow(i)
                if l.live()
                    && l.thread().is_some_and(|t| !t.role_run)
                    && !l.review.visible()
                    && l.turns
                        .get(i)
                        .is_some_and(|t| t.lane == i && t.state == "complete") =>
            {
                let provider = l.thread().unwrap().origin(i).label();
                l.follow_input[i].update(cx, |e, cx| {
                    e.accessible_name = Some(format!("Follow up with {provider} only"));
                    cx.notify();
                });
                l.following = Some(i);
                l.refocus = true;
                l.scroll.scroll_to_bottom();
                return;
            }
            SendFollow => {
                let Some(lane) = l.following else { return };
                let Some(thread) = l.thread() else { return };
                let source = &thread.sources[lane];
                let root = l.turns[lane].id;
                let prompt = l.follow_input[lane].read(cx).value().trim().to_owned();
                if prompt.is_empty() {
                    l.notice = Some("Write a follow-up first.".into());
                    return;
                }
                let remote = source.origin != Origin::Ollama;
                if remote && l.reviewed.as_ref() != Some(&prompt) {
                    l.reviewed = Some(prompt);
                    return;
                }
                let after = l
                    .followups
                    .iter()
                    .rev()
                    .find(|t| t.lane == lane)
                    .map_or(root, |t| t.id);
                let request = protocol::FollowRequest {
                    project: l.project,
                    id: thread.id,
                    root,
                    after,
                    origin: source.origin,
                    model: source.model.clone(),
                    prompt,
                    included_only_confirmed: remote,
                };
                l.reviewed = None;
                Command::FollowUp(request)
            }
            CompareAttempts(turns) if l.live() && !l.review.visible() => {
                let Some(id) = l.id else {
                    return;
                };
                Command::CompareAttempts {
                    project: l.project,
                    id,
                    turns,
                }
            }
            CheckUsage => {
                let Some([codex, claude, gemini]) = l.usage_targets() else {
                    return;
                };
                Command::CheckUsage {
                    codex,
                    claude,
                    gemini,
                }
            }
            Retry(turn)
                if l.live()
                    && l.thread().is_some_and(|t| !t.role_run)
                    && !l.review.visible()
                    && l.turns.iter().any(|t| t.id == turn) =>
            {
                l.retry = Some(turn);
                l.comparison.cancel_retry.focus(window, cx);
                l.scroll.set_offset(Default::default());
                return;
            }
            ConfirmRetry(turn) if l.live() && retrying == Some(turn) && !l.review.visible() => {
                let Some(id) = l.id else {
                    return;
                };
                Command::RetryLive {
                    project: l.project,
                    id,
                    turn,
                    included_only_confirmed: true,
                }
            }
            Rate(turn, value) if !l.review.visible() => {
                let (Some(id), Some(saved)) = (l.id, l.ratings.get(&turn)) else {
                    return;
                };
                let preference = if Some(value) == saved.preference {
                    protocol::Preference::Clear
                } else {
                    value
                };
                Command::Rate {
                    project: l.project,
                    id,
                    turn,
                    revision: saved.revision,
                    preference,
                }
            }
            Review(a) => {
                // Switching panels can remove the clicked button from the focus tree.
                // Keep keyboard shortcuts available unless an editor takes focus.
                if matches!(
                    a,
                    ReviewAction::Consensus
                        | ReviewAction::Board(_)
                        | ReviewAction::Attach(_)
                        | ReviewAction::Synthesis(_)
                ) {
                    self.focus.focus(window, cx);
                }
                match l.review_action(a, window, cx) {
                    Some(cmd) => cmd,
                    None => return,
                }
            }
            Cancel if l.review.back_to_ask() => {
                l.scroll.set_offset(Default::default());
                return;
            }
            Cancel if l.review.visible() => {
                self.focus.focus(window, cx);
                l.review.close();
                l.scroll.set_offset(Default::default());
                l.refocus = true;
                return;
            }
            _ if l.review.editing() => {
                l.notice = Some("Save or close the editor before changing chats.".into());
                return;
            }
            List => Command::History { id: None },
            Switch(id) => Command::SelectProject { id },
            Open(id) => Command::History { id: Some(id) },
            SendSnapshot => {
                let Some((selection, snapshot)) = l.snapshot.take() else {
                    return;
                };
                Command::Source {
                    selection,
                    proof: Some(snapshot.proof),
                }
            }
            Form(Dialog::Source)
                if !l.composing()
                    || l.unified()
                    || l.imported()
                    || l.target.is_some()
                    || l.edit.is_some()
                    || l.review.visible() =>
            {
                return;
            }
            Form(form) => {
                if l.review.visible() {
                    l.review.hide();
                }
                let text = match form {
                    Dialog::Search => l.query.as_str(),
                    Dialog::RenameProject => l.project_name(),
                    Dialog::RenameChat => l.thread().map_or("", |t| t.title.as_str()),
                    _ => "",
                };
                l.field.update(cx, |p, cx| {
                    let (rows,label)=match form {
                        Dialog::Source => (2,"Local text files. Enter up to four absolute paths. Shift Enter separates paths. Append #L2-5 to choose lines. Leave blank for chat only."),
                        Dialog::Search => (1,"Search titles and messages in this project"),
                        Dialog::NewProject => (1,"New project name"),
                        Dialog::RenameProject => (1,"Rename project"),
                        Dialog::RenameChat => (1,"Rename conversation"),
                    };
                    p.entry(rows,label);
                    p.set(text, cx);
                });
                l.form = Some(form);
                l.field.read(cx).focus.clone().focus(window, cx);
                return;
            }
            Apply => {
                let name = l.field.read(cx).value().trim().to_owned();
                match l.form {
                    Some(Dialog::Source) => {
                        let Some(model) = l.model.clone() else { return };
                        if l.target.is_some() || l.imported() || l.unified() || l.edit.is_some() {
                            l.notice = Some(
                                "Select Both or use a single local chat before previewing files."
                                    .into(),
                            );
                            return;
                        }
                        let mut attachments = match parse_attachments(&name) {
                            Ok(value) => value,
                            Err(message) => {
                                l.notice = Some(message.into());
                                return;
                            }
                        };
                        let (path, lines) = match attachments.next() {
                            Some(file) => (Some(file.path), file.lines),
                            None => (None, None),
                        };
                        Command::Source {
                            selection: protocol::Selection {
                                second: l.second.clone(),
                                serial: l.second.is_some() && l.serial,
                                additional: attachments.collect(),
                                project: l.project,
                                id: l.id,
                                model,
                                prompt: l.input.read(cx).value().to_owned(),
                                path,
                                lines,
                            },
                            proof: None,
                        }
                    }
                    Some(Dialog::Search) => Command::Search { query: name },
                    Some(Dialog::NewProject) => Command::CreateProject { name },
                    Some(Dialog::RenameProject) => Command::RenameProject {
                        id: l.project,
                        name,
                    },
                    Some(Dialog::RenameChat) if l.id.is_some() => Command::Rename {
                        id: l.id.unwrap(),
                        title: name,
                    },
                    _ => return,
                }
            }
            Refresh | Pair(_) => {
                l.first = None;
                if let Pair(pairing) = action {
                    l.pairing = pairing;
                    if !l.models.is_empty() {
                        return;
                    }
                }
                l.models.clear();
                Command::Models
            }
            Pick(i) => {
                let Some(m) = l.models.get(i).cloned() else {
                    return;
                };
                if l.pairing {
                    let Some(first) = l.first.take() else {
                        l.first = Some(m);
                        return;
                    };
                    if first.digest == m.digest || first.name == m.name {
                        return;
                    }
                    l.model = Some(first);
                    l.second = Some(m);
                } else {
                    l.model = Some(m);
                    l.second = None;
                }
                l.target = None;
                l.form = None;
                l.scroll.set_offset(Default::default());
                l.input.read(cx).focus.clone().focus(window, cx);
                return;
            }
            ToggleSerial => {
                if l.second.is_some()
                    && l.target.is_none()
                    && !l.imported()
                    && !l.unified()
                    && !l.dismissible()
                {
                    l.serial = !l.serial;
                    l.input.read(cx).focus.clone().focus(window, cx);
                }
                return;
            }
            Target(lane) => {
                l.target = lane;
                l.refocus = true;
                return;
            }
            RetryLocal(i) if !l.unified() && !l.imported() && l.second.is_none() => {
                let (Some(id), Some(turn)) = (l.id, l.turns.get(i)) else {
                    return;
                };
                Command::Fork {
                    id,
                    turn: turn.id,
                    edit: Some(turn.prompt.clone()),
                }
            }
            Edit(i) => {
                let Some(turn) = l.turns.get(i) else { return };
                let draft = l
                    .edit
                    .take()
                    .map_or_else(|| l.input.read(cx).value().to_owned(), |(_, draft)| draft);
                l.edit = Some((i, draft));
                l.input.update(cx, |p, cx| p.set_excerpt(&turn.prompt, cx));
                l.refocus = true;
                return;
            }
            Branch(turn) if l.id.is_some() => Command::Fork {
                id: l.id.unwrap(),
                turn,
                edit: None,
            },
            Send => {
                let Some(command) = l.send(l.input.read(cx).value().trim().to_owned()) else {
                    return;
                };
                command
            }
            Delete => {
                l.confirm = true;
                return;
            }
            Confirm if confirming => {
                if let Some(id) = l.id {
                    l.dev.forget_thread(id, cx);
                    Command::Delete { id }
                } else {
                    Command::DeleteProject { id: l.project }
                }
            }
            Copy(i) => {
                if let Some(t) = l.turns.get(i) {
                    cx.write_to_clipboard(ClipboardItem::new_string(t.answer.clone()));
                    l.notice = Some("Answer copied".into())
                }
                return;
            }
            Cancel => {
                if l.form.take().is_none()
                    && !confirming
                    && let Some((_, draft)) = l.edit.take()
                {
                    l.input.update(cx, |p, cx| p.set(&draft, cx));
                }
                l.refocus = true;
                return;
            }
            _ => return,
        };
        let checking = matches!(
            command,
            Command::CheckUsage { .. } | Command::RecommendRoute { .. }
        );
        match &command {
            Command::CheckUsage {
                codex,
                claude,
                gemini,
            } => {
                for (plan, check) in l.plans.iter_mut().zip([*codex, *claude, *gemini]) {
                    if check {
                        *plan = None;
                    }
                }
            }
            Command::Ask { .. }
            | Command::AskSubscriptions { .. }
            | Command::RunRole { .. }
            | Command::RecommendRoute { .. } => l.plans = [None; 3],
            Command::FollowUp(request) => {
                if let Some(i) = Local::plan_index(request.origin) {
                    l.plans[i] = None;
                }
            }
            Command::RetryLive { turn, .. } => {
                if let Some(i) = l
                    .turns
                    .iter()
                    .find(|t| t.id == *turn)
                    .and_then(|t| l.thread().map(|h| h.origin(t.lane)))
                    .and_then(Local::plan_index)
                {
                    l.plans[i] = None;
                }
            }
            _ => {}
        }
        // Busy state briefly removes the rating control. Keep keyboard focus
        // inside the desktop while the worker saves the edit.
        if !matches!(command, Command::Models | Command::CheckUsage { .. }) || !l.review.visible() {
            self.focus.focus(window, cx);
        }
        match Worker::start(command) {
            Ok(worker) => {
                l.checking = checking;
                l.worker = Some(worker);
                cx.spawn(async move |view, cx| {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(24))
                            .await;
                        if !matches!(view.update(cx, |this, cx| this.local.poll(cx)), Ok(true)) {
                            break;
                        }
                    }
                })
                .detach();
            }
            Err(_) => {
                l.review.pending = None;
                l.notice =
                    Some("Local worker unavailable. Use the packaged Formation build.".into())
            }
        }
        cx.notify();
    }
}

#[path = "local_views.rs"]
mod local_views;

fn parse_source(name: &str) -> Result<(Option<String>, Option<[usize; 2]>), &'static str> {
    if name.is_empty() {
        return Ok((None, None));
    }
    let Some((path, span)) = name.rsplit_once("#L") else {
        return Ok((Some(name.into()), None));
    };
    let (a, b) = span.split_once('-').unwrap_or((span, span));
    let parse = |s: &str| {
        s.parse::<usize>()
            .map_err(|_| "Use #L2-5 for lines 2 through 5")
    };
    Ok((Some(path.into()), Some([parse(a)?, parse(b)?])))
}

fn parse_attachments(
    input: &str,
) -> Result<std::vec::IntoIter<protocol::Attachment>, &'static str> {
    let mut parts = vec![];
    for line in input.lines().map(str::trim).filter(|s| !s.is_empty()) {
        if parts.len() == protocol::FILES_PER_PREVIEW {
            return Err("Select at most four files or ranges.");
        }
        let (path, lines) = parse_source(line)?;
        parts.push(protocol::Attachment {
            path: path.ok_or("Missing file path.")?,
            lines,
        });
    }
    Ok(parts.into_iter())
}
