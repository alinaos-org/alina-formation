//! The development page uses the same supervised, one-command worker as chats.
use super::*;
use protocol::develop::*;
use std::time::Instant;

fn goal_status(focus: GoalFocus) -> &'static str {
    match focus {
        GoalFocus::Empty => "No project goals.",
        GoalFocus::Paused => "Goal guidance paused for new handoffs.",
        GoalFocus::Selected => "Goal selected for new handoffs.",
    }
}

#[path = "develop/advice.rs"]
mod advice;
use advice::{Advice, Chosen, SuggestAction as U};
#[path = "develop/browser.rs"]
mod browser;
#[path = "develop/decision.rs"]
mod decision;
use decision::{RecordAction as R, Records};
#[path = "develop/passages.rs"]
mod passages;
use passages::{Attached, PassageAction as G, Selection as PassageSelection};
#[path = "develop/patch.rs"]
mod patch;
use patch::{PatchAction as P, Scratch};
#[path = "develop/goals.rs"]
mod project_goals;
use project_goals::{GoalAction as O, Goals};
#[path = "develop/tasks.rs"]
mod tasks;
use tasks::{TaskAction as T, Tasks};
#[path = "develop/templates.rs"]
mod templates;
use templates::{Gallery, TemplateAction as K};
#[path = "develop/tools.rs"]
mod tools;
use tools::{Picker, Transfer};
#[path = "develop/view.rs"]
mod view;
use browser::{Browser, FileAction as B};

impl Recipient {
    pub fn delivery(self) -> &'static str {
        match self {
            Self::ClaudeCode | Self::Codex => "Subscription · client default",
            Self::Gemini => "Subscription · Gemini Medium",
            Self::Ollama => "Local model · on this device",
            _ => "Copy and paste · external usage unknown",
        }
    }
}

impl Recipient {
    fn subscription(self) -> Option<usize> {
        match self {
            Self::Codex => Some(0),
            Self::ClaudeCode => Some(1),
            Self::Gemini => Some(2),
            _ => None,
        }
    }
}

const PROVIDERS: [Recipient; 6] = [
    Recipient::ClaudeCode,
    Recipient::Gemini,
    Recipient::Codex,
    Recipient::Ollama,
    Recipient::GrokBuild,
    Recipient::Other,
];
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DevAction {
    Open,
    GoalsHome,
    Goals(O),
    Leave,
    Brief,
    Example,
    Reset,
    Expanded,
    Choose(usize),
    Recipient(Recipient),
    Also(Recipient),
    PickFile,
    Files(B),
    Patch(P),
    Task(T),
    Record(R),
    Suggest(U),
    Passages(G),
    Template(K),
    RemoveFile,
    SearchModels,
    LocalModel(usize),
    Team,
    Save,
    Add,
    Remove,
    Duplicate,
    Restore,
    Version(i64),
    CopyTeam,
    PasteTeam,
    RemoveTeam,
    ConfirmRemove,
    Preview,
    Usage,
    Approve,
    Evidence,
    Send,
    CopyPacket,
    Tools,
    CloseTools,
    ResumeTransfer,
    PasteTransfer,
    RecordTransfer,
    DiscardTransfer,
    Read(i64),
    FromChat(i64),
    OpenRole,
    Collect,
    BackToAnswers,
    Recent,
    SelectReply(i64),
    FlipReplies(bool),
    PreviewReplies,
    ShowInputs,
    AcceptInputs,
    SaveReplies,
    UseAnswer,
    CopyAnswer,
    RemoveQuote,
    OpenChat,
}
impl DevAction {
    pub(super) fn from_record(key: DecisionKey) -> Self {
        Self::Record(R::Open(key))
    }
}
use DevAction as A;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Goals,
    Templates,
    Passages,
    Suggest,
    Tools,
    Return,
    Draft,
    Files,
    Patch,
    Team,
    Delete,
    Review,
    Running,
    Answer,
    Records,
    Record,
    Tasks,
    Task,
    RemoveTask,
    Recent,
    Compare,
}

#[derive(Default)]
struct SavedReplies {
    scope: Option<(i64, Vec<AnswerLink>)>,
    turns: Vec<i64>,
    page: usize,
    preview: Option<Box<ReviewPreview>>,
    accepted: bool,
    expanded: bool,
    opening: bool,
}
const PER_PAGE: usize = 9;

fn input(
    name: &'static str,
    hint: &'static str,
    rows: usize,
    max: usize,
    cx: &mut Context<Desktop>,
) -> Entity<Editor> {
    let field = cx.new(|cx| {
        let mut edit = Editor::new(hint, rows, max, cx);
        edit.accessible_name = Some(name.into());
        edit
    });
    cx.observe(&field, |_, _, cx| cx.notify()).detach();
    field
}
fn put(field: &Entity<Editor>, value: &str, cx: &mut Context<Desktop>) {
    field.update(cx, |e, cx| e.set(value, cx));
}
fn value(field: &Entity<Editor>, cx: &App) -> String {
    field.read(cx).value().trim().to_owned()
}
fn focus(field: &Entity<Editor>, window: &mut Window, cx: &mut Context<Desktop>) {
    field.read(cx).focus.clone().focus(window, cx);
}

struct Fields {
    goal: Entity<Editor>,
    constraints: Entity<Editor>,
    acceptance: Entity<Editor>,
    decisions: Entity<Editor>,
    questions: Entity<Editor>,
    quote: Entity<Editor>,
    lines: Entity<Editor>,
    team: Entity<Editor>,
    role: Entity<Editor>,
    instructions: Entity<Editor>,
    deliverable: Entity<Editor>,
    confirmation: Entity<Editor>,
}
impl Fields {
    fn new(cx: &mut Context<Desktop>) -> Self {
        Self {
            goal: input(
                "Objective",
                "Describe the change or ask a technical question…",
                3,
                1400,
                cx,
            ),
            constraints: input(
                "Constraints",
                "Boundaries, compatibility and safety",
                2,
                1200,
                cx,
            ),
            acceptance: input(
                "Acceptance criteria",
                "What would a good result demonstrate?",
                2,
                1000,
                cx,
            ),
            decisions: input(
                "Prior decisions",
                "Include only relevant decisions",
                2,
                1200,
                cx,
            ),
            questions: input("Open questions", "What still needs an answer?", 2, 900, cx),
            quote: input(
                "Exact passage from previous answer",
                "Keep one continuous excerpt",
                4,
                3500,
                cx,
            ),
            lines: input("Selected lines", "1-20", 1, 24, cx),
            team: input("Team name", "Team name", 1, 60, cx),
            role: input("Role name", "Role name", 1, 48, cx),
            instructions: input(
                "Role instructions",
                "What is this role responsible for?",
                3,
                700,
                cx,
            ),
            deliverable: input("Expected output", "Required output", 2, 400, cx),
            confirmation: input(
                "Name of team to delete",
                "Type the exact team name",
                1,
                60,
                cx,
            ),
        }
    }
    fn load(&self, b: &Brief, cx: &mut Context<Desktop>) {
        for (input, text) in [
            (&self.goal, &b.objective),
            (&self.constraints, &b.constraints),
            (&self.acceptance, &b.acceptance),
            (&self.decisions, &b.decisions),
            (&self.questions, &b.questions),
        ] {
            put(input, text, cx)
        }
    }
    fn brief(&self, cx: &App) -> Brief {
        Brief {
            objective: value(&self.goal, cx),
            constraints: value(&self.constraints, cx),
            acceptance: value(&self.acceptance, cx),
            decisions: value(&self.decisions, cx),
            questions: value(&self.questions, cx),
        }
    }
    fn role(&self, m: &Member, cx: &mut Context<Desktop>) {
        put(&self.role, &m.role, cx);
        put(&self.instructions, &m.instructions, cx);
        put(&self.deliverable, &m.deliverable, cx);
    }
}

struct Reviewed {
    draft: Draft,
    packet: Preview,
    reviewed_at: Instant,
    approved: bool,
    evidence: bool,
}

impl Reviewed {
    fn targets(&self) -> impl Iterator<Item = Recipient> + '_ {
        std::iter::once(self.draft.member.provider).chain(self.draft.also.iter().copied())
    }
    fn names(&self) -> String {
        self.targets()
            .map(Recipient::label)
            .collect::<Vec<_>>()
            .join(" + ")
    }
    fn subscriptions(&self) -> [bool; 3] {
        let mut selected = [false; 3];
        for i in self.targets().filter_map(Recipient::subscription) {
            selected[i] = true;
        }
        selected
    }
    fn eligible(&self, plans: &[Option<(PlanStatus, Instant)>; 3]) -> bool {
        self.targets()
            .all(|p| p.subscription().is_some_and(|i| eligible(&plans[i])))
    }
}

pub(super) struct Desk {
    active: bool,
    home: Option<Home>,
    step: Step,
    fields: Fields,
    goals: Goals,
    tools: Picker,
    gallery: Option<Gallery>,
    team: Team,
    edition: Option<Edition>,
    saved: Team,
    role: usize,
    expanded: bool,
    file: Option<String>,
    proof: Option<SourceProof>,
    proposal: Option<Replacement>,
    scratch: Option<Scratch>,
    browser: Browser,
    passages: Option<Attached>,
    selection: Option<PassageSelection>,
    prior: Option<AnswerLink>,
    answer: Option<Answer>,
    review: Option<Reviewed>,
    tasks: Tasks,
    records: Records,
    advice: Option<Advice>,
    chosen: Option<Chosen>,
    replies: SavedReplies,
    pending: Option<Draft>,
    selected: Option<Model>,
    also: Vec<Recipient>,
    scroll: gpui::ScrollHandle,
    epoch: u64,
    focus_goal: bool,
    auto_use: bool,
    saving: bool,
    read_focus: FocusHandle,
}

impl Desk {
    pub(super) fn new(cx: &mut Context<Desktop>) -> Self {
        let mut desk = Self {
            active: false,
            home: None,
            step: Step::Draft,
            fields: Fields::new(cx),
            goals: Goals::new(cx),
            tools: Picker::new(cx),
            gallery: None,
            team: Team::default(),
            saved: Team::default(),
            edition: None,
            role: 0,
            expanded: false,
            file: None,
            proof: None,
            proposal: None,
            scratch: None,
            browser: Browser::new(cx),
            passages: None,
            selection: None,
            prior: None,
            answer: None,
            review: None,
            tasks: Tasks::new(cx),
            records: Records::new(cx),
            advice: None,
            chosen: None,
            replies: SavedReplies::default(),
            pending: None,
            selected: None,
            also: Vec::new(),
            scroll: gpui::ScrollHandle::new(),
            epoch: 0,
            focus_goal: false,
            auto_use: false,
            saving: false,
            read_focus: cx.focus_handle().tab_stop(true),
        };
        desk.load_team(Team::default(), None, cx);
        desk.reset(cx);
        desk
    }
    pub(super) fn forget_thread(&mut self, id: i64, cx: &mut Context<Desktop>) {
        if self.clear_passages(id) {
            self.change(Step::Draft);
        }
        if let Some((_, links)) = &self.replies.scope
            && links.iter().any(|l| l.thread == id)
        {
            self.replies = SavedReplies::default();
            if self.step == Step::Compare {
                self.change(Step::Recent);
            }
        }
        if let Some(item) = &mut self.tasks.opened {
            item.replies.retain(|a| a.thread != id);
        }
        if let Some(h) = self.home.as_mut() {
            if h.recent
                .iter()
                .any(|link| link.thread == id && self.replies.turns.contains(&link.turn))
            {
                self.replies = SavedReplies::default();
                if self.step == Step::Compare {
                    self.step = Step::Recent;
                }
            }
            h.recent.retain(|link| link.thread != id);
        }
        if self
            .records
            .selected
            .as_ref()
            .is_some_and(|a| a.choice.key.thread == id)
            || self
                .records
                .opened
                .as_ref()
                .is_some_and(|a| a.info.key.thread == id)
        {
            self.records = Records::new(cx);
            self.change(Step::Draft);
        }
        if self.prior.as_ref().is_some_and(|link| link.thread == id)
            || self.answer.as_ref().is_some_and(|a| a.link.thread == id)
        {
            self.reset(cx);
        }
    }
    fn update_project(&mut self, mut home: Home, cx: &mut Context<Desktop>) {
        if self.project() != Some(home.project) {
            self.reset(cx);
            self.browser = Browser::new(cx);
            self.load_team(
                home.newest.take().unwrap_or_default(),
                home.teams.first().cloned(),
                cx,
            );
        }
        self.replies.turns.retain(|t| {
            home.recent
                .iter()
                .any(|link| link.turn == *t && link.state == "complete")
        });
        self.replies.page = self
            .replies
            .page
            .min(home.recent.len().saturating_sub(1) / PER_PAGE);
        self.home = Some(home);
    }
    fn reset(&mut self, cx: &mut Context<Desktop>) {
        self.fields.load(
            &Brief {
                constraints: "Use the supplied context only. Keep existing behavior intact.".into(),
                acceptance: "Give a concrete next step and a way to verify it.".into(),
                ..Default::default()
            },
            cx,
        );
        self.passages = None;
        self.selection = None;
        self.prior = None;
        put(&self.fields.quote, "", cx);
        put(&self.fields.lines, "", cx);
        put(&self.fields.confirmation, "", cx);
        self.file = None;
        self.proof = None;
        self.proposal = None;
        self.answer = None;
        self.selected = None;
        self.also.clear();
        self.expanded = false;
        self.scratch = None;
        self.tools.transfer = None;
        self.replies = SavedReplies::default();
        self.tasks = Tasks::new(cx);
        self.records = Records::new(cx);
        self.chosen = None;
        self.pending = None;
        self.change(Step::Draft);
    }
    fn load_team(&mut self, team: Team, edition: Option<Edition>, cx: &mut Context<Desktop>) {
        self.saved = team.clone();
        self.team = team;
        self.edition = edition;
        self.role = 0;
        self.selected = None;
        self.also.clear();
        put(&self.fields.team, &self.team.name, cx);
        self.fields.role(&self.team.members[0], cx);
    }
    fn current(&self, cx: &App) -> Member {
        Member {
            role: value(&self.fields.role, cx),
            provider: self.team.members[self.role].provider,
            instructions: value(&self.fields.instructions, cx),
            deliverable: value(&self.fields.deliverable, cx),
        }
    }
    fn spec(&self, cx: &App) -> Team {
        let mut result = self.team.clone();
        result.name = value(&self.fields.team, cx);
        result.members[self.role] = self.current(cx);
        result
    }
    fn choose(&mut self, n: usize, cx: &mut Context<Desktop>) {
        if n >= self.team.members.len() {
            return;
        }
        self.team = self.spec(cx);
        self.role = n;
        self.fields.role(&self.team.members[n], cx);
        self.selected = None;
        self.also.clear();
        self.change(if self.step == Step::Team {
            Step::Team
        } else {
            Step::Draft
        });
    }
    fn change(&mut self, s: Step) {
        if s != Step::Templates {
            self.gallery = None;
        }
        if s != Step::Passages {
            self.selection = None;
        }
        if s != Step::Suggest {
            self.advice = None;
        }
        self.step = s;
        self.epoch += 1;
        self.review = None;
        self.replies.preview = None;
        self.replies.accepted = false;
        self.replies.expanded = false;
        self.replies.opening = false;
        self.scroll.set_offset(Default::default());
    }
    pub(super) fn running(&self) -> bool {
        self.active && self.step == Step::Running
    }
    pub(super) fn interrupt(&mut self) {
        if self.running() {
            if let Some(a) = self.answer.as_mut() {
                a.link.state = "interrupted".into();
                a.problem=Some("Check Recent work before making a new request. Delivery and usage are uncertain.".into());
                self.change(Step::Answer)
            } else {
                self.change(Step::Draft)
            }
        }
        self.saving = false;
        self.tasks.pending = None;
        self.replies.opening = false;
        self.auto_use = false;
        self.pending = None;
        if let Some(r) = self.review.as_mut() {
            r.approved = false;
            r.evidence = false;
        }
    }
    pub(super) fn project_mismatch(&self, project: i64) -> bool {
        self.project().is_some_and(|p| p != project)
    }
    fn project(&self) -> Option<i64> {
        self.home.as_ref().map(|h| h.project)
    }
    fn draft(&self, cx: &App) -> Result<Draft, &'static str> {
        let project = self
            .project()
            .ok_or("Reopen Develop to load the current project.")?;
        let team = self.spec(cx);
        let member = team.members[self.role].clone();
        let team_revision = self
            .edition
            .as_ref()
            .filter(|_| team == self.saved)
            .map(|e| e.id);
        let file = if let Some(path) = &self.file {
            Some(FileChoice {
                path: path.clone(),
                lines: browser::range(&value(&self.fields.lines, cx))?,
                proof: self.proof.clone(),
                proposal: self.proposal.clone(),
            })
        } else {
            None
        };
        let prior = self.prior.as_ref().map(|a| Prior {
            turn: a.turn,
            quote: self.fields.quote.read(cx).value().into(),
        });
        let brief = self.fields.brief(cx);
        if brief.objective.is_empty() || brief.constraints.is_empty() || brief.acceptance.is_empty()
        {
            return Err("Add the objective, constraints and acceptance criteria first.");
        }
        Ok(Draft {
            goals_revision: self
                .home
                .as_ref()
                .map(|h| h.goals.revision)
                .filter(|&r| r > 0),
            passages: self.passages.as_ref().map(|g| g.choice.clone()),
            suggestion: self.suggestion(cx),
            project,
            task: self.tasks.active,
            team_revision,
            member,
            also: self.also.clone(),
            brief,
            prior,
            decision: self
                .records
                .selected
                .as_ref()
                .map(|item| item.choice.clone()),
            file,
            local: self.selected.clone(),
        })
    }
    fn attach_answer(&mut self, cx: &mut Context<Desktop>) -> bool {
        let Some(a) = take_attachable(&mut self.answer) else {
            return false;
        };
        self.tasks.link(a.task);
        if let Some(brief) = a.brief.as_ref() {
            self.fields.load(brief, cx);
            self.expanded = !brief.decisions.is_empty() || !brief.questions.is_empty();
        }
        if let Some(member) = a.member.as_ref()
            && let Some(i) = self.team.members.iter().position(|m| m == member)
        {
            self.choose((i + 1).min(self.team.members.len() - 1), cx);
        }
        self.also.clear();
        self.records = Records::new(cx);
        self.passages = None;
        self.prior = Some(a.link);
        self.file = None;
        self.proof = None;
        self.proposal = None;
        let end = a
            .text
            .char_indices()
            .take(1801)
            .take_while(|(n, _)| *n <= 2200)
            .last()
            .map_or(0, |(n, c)| n + c.len_utf8());
        self.fields
            .quote
            .update(cx, |e, cx| e.set_excerpt(&a.text[..end], cx));
        self.change(Step::Draft);
        end < a.text.len()
    }
}

/// Removes the shown answer only if it can be passed to the next handoff.
fn take_attachable(shown: &mut Option<Answer>) -> Option<Answer> {
    shown.take_if(|a| a.link.state == "complete" && !a.text.trim().is_empty())
}

fn development(request: Operation) -> Command {
    Command::Develop {
        request: Box::new(request),
    }
}

fn eligible(plan: &Option<(PlanStatus, Instant)>) -> bool {
    plan.is_some_and(|(status, t)| {
        t.elapsed().as_secs() < 60
            && matches!(
                status,
                PlanStatus::Codex {
                    included: Some(true),
                    credits_available: Some(false),
                    ..
                } | PlanStatus::Claude { limited: false, .. }
                    | PlanStatus::Gemini {
                        available: true,
                        ..
                    }
            )
    })
}

impl Local {
    pub(crate) fn developing(&self) -> bool {
        self.dev.active
    }

    /// The project Develop is showing, or the conversation's project.
    pub(crate) fn current_project(&self) -> i64 {
        self.dev.project().unwrap_or(self.project)
    }

    pub(crate) fn project_controls_saved(&mut self, operation: &str) {
        let d = &mut self.dev;
        if !d.active {
            return;
        }
        if matches!(d.step, Step::Review | Step::Compare | Step::Suggest) {
            d.change(Step::Draft);
        }
        d.chosen = None;
        self.plans = [None; 3];
        self.notice=Some(match operation {
            "open"|"create"|"rename" => "Project controls changed the library. This window still shows the old view. Preserve any draft before reopening Develop.",
            _ => "Project controls changed the goals. Keep any unsaved edits and reopen Goals from the draft with F7 for the latest version.",
        }.into());
    }

    pub(super) fn development_event(&mut self, event: &Event, cx: &mut Context<Desktop>) -> bool {
        let d = &mut self.dev;
        if !d.active {
            return false;
        }
        if let Event::Error { message } = event {
            d.interrupt();
            self.notice = Some(message.clone());
            return true;
        }
        if d.replies.opening && matches!(event, Event::History { id: Some(_), .. }) {
            d.replies = SavedReplies::default();
            d.change(Step::Draft);
            d.active = false;
            self.plans = [None; 3];
            self.project = d.project().unwrap_or(self.project);
            return false;
        }
        if !d.running() {
            return false;
        }
        match event {
            // Once the supervised worker has committed a set, use the existing
            // simultaneous reader, lane controls, citations and decision editor.
            Event::Started {
                turns,
                live: Some(thread),
                ..
            } if thread.role_run && turns.len() > 1 => {
                d.active = false;
                d.pending = None;
                d.also.clear();
                d.change(Step::Draft);
                self.project = d.project().unwrap_or(self.project);
                return false;
            }
            Event::Started {
                turns,
                id,
                live: Some(thread),
                ..
            } if turns.len() == 1 => {
                let t = &turns[0];
                let Some(draft) = d.pending.as_ref() else {
                    return false;
                };
                d.answer = Some(Answer {
                    task: draft.task,
                    link: AnswerLink {
                        turn: t.id,
                        thread: *id,
                        title: thread.title.clone(),
                        state: t.state.clone(),
                        model: thread.model.name.clone(),
                    },
                    text: String::new(),
                    problem: None,
                    brief: Some(draft.brief.clone()),
                    member: Some(draft.member.clone()),
                    team_revision: draft.team_revision,
                });
            }
            Event::Queue { .. } => {}
            Event::Delta { lane: 0, text } => {
                if let Some(a) = d.answer.as_mut() {
                    a.text.push_str(text);
                }
            }
            Event::ModelIdentified { lane: 0, name } => {
                if let Some(a) = d.answer.as_mut() {
                    a.link.model = name.clone();
                }
            }
            Event::Settled {
                lane: 0, problem, ..
            } => {
                if let Some(a) = d.answer.as_mut() {
                    a.problem = problem.clone();
                }
            }
            Event::History {
                id: Some(id),
                turns,
                ..
            } if turns.len() == 1 => {
                if let Some(a) = d
                    .answer
                    .as_mut()
                    .filter(|a| a.link.turn == turns[0].id && a.link.thread == *id)
                {
                    a.text = turns[0].answer.clone();
                    a.link.state = turns[0].state.clone();
                    a.problem = turns[0].problem.clone();
                    if let Some(h) = d.home.as_mut() {
                        h.recent.insert(0, a.link.clone());
                        h.recent.truncate(30);
                    }
                    d.change(Step::Answer);
                    d.pending = None;
                    self.notice = None;
                } else {
                    d.interrupt();
                    self.notice = Some("Reopen Recent work to check the saved result.".into());
                }
            }
            Event::Receipt { .. } => {
                d.interrupt();
                self.notice=Some("This handoff already has a receipt. Check Recent work before doing anything else.".into());
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    pub(super) fn development_view(&mut self, view: View, cx: &mut Context<Desktop>) {
        let d = &mut self.dev;
        match view {
            View::Suggestions { preview } => {
                if let Some(s) = d.advice.as_mut() {
                    s.received(preview, cx);
                    d.scroll.set_offset(Default::default());
                    d.focus_goal = true;
                }
            }
            View::DecisionMatches {
                matches,
                page,
                total,
            } => {
                d.records.matches = matches;
                d.records.page = page;
                d.records.total = total;
                d.records.opened = None;
                d.change(Step::Records);
                d.focus_goal = true;
            }
            View::DecisionSource { home, source } => {
                d.update_project(*home, cx);
                d.records.opened = Some(*source);
                d.records.restore(cx);
                d.change(Step::Record);
            }
            View::Tasks { tasks, page, total } => {
                d.tasks.entries = tasks;
                d.tasks.total = total;
                d.tasks.page = page;
                d.tasks.opened = None;
                d.change(Step::Tasks);
                d.focus_goal = true;
            }
            View::Task { key, data, replies } => {
                d.tasks.opened = Some(tasks::Opened {
                    key,
                    data: *data,
                    replies,
                });
                d.change(Step::Task);
            }
            View::TaskSaved { key } => {
                d.tasks.active = Some(key);
                d.tasks.clean = d.tasks.pending.take();
                self.notice=Some("Task saved locally. Attachments, local model and approvals stay out of the saved brief.".into());
            }
            View::TaskRemoved { key } => {
                if d.tasks.active.is_some_and(|a| a.id == key.id) {
                    d.tasks.link(None);
                }
                d.tasks.entries.clear();
                d.tasks.opened = None;
                d.replies = SavedReplies::default();
                d.change(Step::Draft);
                self.notice = Some(
                    "Saved task deleted. Conversations and the open brief are unchanged.".into(),
                );
            }
            View::CurrentReplies { home, preview } => {
                if home.project != self.project
                    || preview.comparison != self.id
                    || preview.items.len() != self.turns.len()
                    || preview.items.iter().zip(&self.turns).any(|(item, t)| {
                        t.state != "complete" || t.answer != item.answer || t.prompt != item.prompt
                    })
                {
                    self.notice =
                        Some("The displayed comparison changed. Reopen the answers.".into());
                    return;
                }
                d.active = true;
                d.update_project(*home, cx);
                d.replies = SavedReplies::default();
                d.change(Step::Compare);
                d.replies.preview = Some(preview);
                d.chosen = None;
                self.plans = [None; 3];
                d.focus_goal = true;
            }
            View::Review { preview } => {
                if d.step == Step::Recent
                    && preview.items.iter().map(|item| item.source.turn).eq(d
                        .replies
                        .turns
                        .iter()
                        .copied())
                {
                    d.change(Step::Compare);
                    d.replies.preview = Some(preview);
                }
            }
            View::Tools { found } => {
                d.tools.found = found;
                d.tools.loaded = true;
                d.focus_goal = true;
            }
            View::GoalBrief {
                project,
                revision,
                focus,
                ..
            } => {
                // Never put private detail text in a status notification.
                if d.home
                    .as_ref()
                    .is_some_and(|h| h.project == project && h.goals.revision == revision)
                {
                    self.notice = Some(goal_status(focus).into());
                }
            }
            View::Goals { project, book } => {
                let Some(home) = d.home.as_mut().filter(|h| h.project == project) else {
                    self.notice = Some("Project changed. Choose the project again.".into());
                    return;
                };
                home.goals = book;
                if d.step == Step::Goals {
                    self.notice = Some(format!(
                        "Saved locally. {}",
                        goal_status(home.goals.plan.focus())
                    ));
                    d.goals.load(&home.goals.plan, None, cx);
                    d.change(Step::Draft);
                    d.focus_goal = true;
                } else {
                    d.show_goals(cx);
                }
            }
            View::Home { home } => {
                let recent = d.step == Step::Recent;
                d.update_project(home, cx);
                if recent {
                    d.change(Step::Recent);
                }
                d.focus_goal = d.step == Step::Draft;
                if d.goals.opening {
                    d.show_goals(cx);
                }
            }
            View::Patch { preview } => {
                if let Some(s) = &mut d.scratch {
                    s.preview = Some(*preview);
                    d.change(Step::Patch);
                }
            }
            View::PatchCopy { text } => {
                if d.scratch
                    .as_ref()
                    .and_then(|s| s.preview.as_ref())
                    .is_some_and(|p| p.diff == text)
                {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    self.notice = Some(
                        "Patch copied with its relative file name. The project is unchanged."
                            .into(),
                    );
                }
            }
            View::PatchSaved { path } => {
                self.notice = Some(format!("Saved {path}. The project is unchanged."));
            }
            View::Listing { listing } => {
                d.browser.set_list(*listing, cx);
                d.change(Step::Files);
            }
            View::Source { page } => {
                d.browser.set_page(*page, cx);
                d.change(Step::Files);
            }
            View::Version { edition, team } => {
                if let Some(h) = d.home.as_mut()
                    && edition.latest == edition.id
                {
                    h.teams
                        .retain(|t| t.id != edition.id && Some(t.id) != edition.previous);
                    h.teams.insert(0, edition.clone());
                }
                let reason = if d.saving {
                    "Team saved in this project."
                } else {
                    "Team version loaded."
                };
                d.saving = false;
                d.load_team(team, Some(edition), cx);
                d.change(Step::Team);
                self.notice = Some(reason.into());
            }
            View::Answer { answer, home } => {
                if d.step == Step::Return {
                    d.tools.transfer = None;
                    self.notice = Some(
                        "Pasted reply saved locally. No model call or performance rating.".into(),
                    );
                }
                d.update_project(*home, cx);
                d.answer = Some(*answer);
                if std::mem::take(&mut d.auto_use) {
                    let partial = d.attach_answer(cx);
                    self.notice = Some(
                        if partial {
                            "Only the first passage is selected. Check the excerpt."
                        } else {
                            "A completed answer is selected. Review the excerpt before sharing."
                        }
                        .into(),
                    );
                } else {
                    d.change(Step::Answer)
                }
            }
            View::Preview { preview } => {
                if let Some(draft) = d.pending.take() {
                    if !d
                        .home
                        .as_ref()
                        .is_some_and(|h| project_goals::matches_packet(&h.goals.plan, &preview))
                    {
                        self.notice = Some("The preview does not match this project’s goal. Reopen Goals and try again.".into());
                        return;
                    }
                    d.change(Step::Review);
                    self.plans = [None; 3];
                    d.review = Some(Reviewed {
                        draft,
                        packet: preview,
                        reviewed_at: Instant::now(),
                        approved: false,
                        evidence: false,
                    });
                }
            }
            View::Copied { text } => {
                if d.review.as_ref().is_some_and(|r| r.packet.text == text) {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    if d.review
                        .as_ref()
                        .is_some_and(|r| r.draft.member.provider.manual())
                    {
                        d.tools.transfer = d.review.take().map(|reviewed| Transfer {
                            reviewed,
                            reply: String::new(),
                        });
                        d.change(Step::Return);
                        self.notice=Some("Handoff copied. No tool started. Verify included usage before using another app.".into());
                    } else {
                        self.notice = Some(
                            "Exact handoff copied to the system clipboard. No model called.".into(),
                        );
                    }
                }
            }
        }
    }
}

impl Local {
    pub(super) fn development_action(
        &mut self,
        a: A,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) -> Option<Command> {
        if a == A::Collect {
            return self.can_collect().then(|| {
                development(Operation::ReviewCurrent {
                    project: self.project,
                    thread: self.id.unwrap_or_default(),
                })
            });
        }
        let d = &mut self.dev;
        if !d.active
            && !matches!(
                a,
                A::Open
                    | A::GoalsHome
                    | A::FromChat(_)
                    | A::OpenRole
                    | A::Collect
                    | A::Recent
                    | A::Record(R::Open(_))
            )
        {
            return None;
        }
        let project = d.project().unwrap_or(self.project);
        // The annotation describes only this choice, and never follows an
        // override, another role, an attachment change or a second run.
        if !matches!(
            a,
            A::Preview
                | A::Usage
                | A::Approve
                | A::Evidence
                | A::Send
                | A::CopyPacket
                | A::Brief
                | A::Task(T::Save(_))
        ) {
            d.chosen = None;
        }
        match a {
            A::BackToAnswers if d.step == Step::Compare => {
                if d.replies.preview.as_ref()?.comparison.is_some() {
                    d.replies = SavedReplies::default();
                    d.change(Step::Draft);
                    d.active = false;
                    self.plans = [None; 3];
                    return None;
                }
                return self.development_action(A::Recent, window, cx);
            }
            A::Template(action) => self.template_action(action, cx),
            A::Passages(action) => return self.passages_action(action, window, cx),
            A::Suggest(action) => return self.suggest_action(action, cx),
            A::Record(action) => return self.record_action(action, cx),
            A::Task(action) => return self.task_action(action, cx),
            A::Goals(action) => return self.goal_action(action, window, cx),
            A::Open | A::GoalsHome => {
                d.goals.opening = a == A::GoalsHome;
                d.active = true;
                d.change(Step::Draft);
                self.plans = [None; 3];
                return Some(development(Operation::Home));
            }
            A::Leave | A::OpenChat => {
                d.active = false;
                d.change(Step::Draft);
                self.plans = [None; 3];
                let id = if a == A::OpenChat {
                    Some(d.answer.as_ref()?.link.thread)
                } else {
                    None
                };
                return Some(Command::History { id });
            }
            A::Brief => d.change(Step::Draft),
            A::Reset => {
                d.reset(cx);
                focus(&d.fields.goal, window, cx);
            }
            A::Example => {
                if !value(&d.fields.goal, cx).is_empty()
                    || d.passages.is_some()
                    || d.prior.is_some()
                    || d.records.selected.is_some()
                    || d.file.is_some()
                    || !value(&d.fields.decisions, cx).is_empty()
                    || !value(&d.fields.questions, cx).is_empty()
                    || value(&d.fields.constraints, cx)
                        != "Use the supplied context only. Keep existing behavior intact."
                    || value(&d.fields.acceptance, cx)
                        != "Give a concrete next step and a way to verify it."
                {
                    self.notice = Some("Start a new task first to keep your current edits.".into());
                    return None;
                }
                if d.home
                    .as_ref()
                    .and_then(|h| h.goals.plan.current())
                    .is_some()
                {
                    d.fields.load(&Brief {
                        objective: "Identify the highest-impact next change for the active project goal. Address its feedback.".into(),
                        constraints: "Keep the acceptance criteria fixed. Preserve existing behavior outside the goal.".into(),
                        acceptance: "Describe the change, an independent check and when to keep the current version.".into(),
                        ..Default::default()
                    },cx);
                    focus(&d.fields.goal, window, cx);
                    return None;
                }
                d.fields.load(&Brief{
                    objective:"A request can finish just before the app crashes. Design a restart flow that avoids sending the same job twice.".into(),
                    constraints:"Keep partial replies visible. Never retry automatically or change billing settings.".into(),
                    acceptance:"Show how to test a crash before the first token and after a partial reply.".into(),
                    ..Default::default()
                },cx);
                focus(&d.fields.goal, window, cx);
            }
            A::Expanded => d.expanded = !d.expanded,
            A::Choose(i) if i < d.team.members.len() => {
                d.choose(i, cx);
                d.read_focus.focus(window, cx);
                self.plans = [None; 3];
            }
            A::Also(peer) if d.step == Step::Draft => {
                let first = d.current(cx).provider;
                if d.also.contains(&peer) {
                    d.also.retain(|p| *p != peer);
                } else if recipients(first, &[peer]).is_ok() {
                    d.also.push(peer);
                }
                self.plans = [None; 3];
            }
            A::Tools => {
                if d.step != Step::Tools {
                    d.tools.origin = if d.step == Step::Team {
                        Step::Team
                    } else {
                        Step::Draft
                    };
                    put(&d.tools.query, "", cx);
                }
                d.tools.loaded = false;
                d.change(Step::Tools);
                return Some(development(Operation::Tools));
            }
            A::CloseTools => d.change(d.tools.origin),
            A::ResumeTransfer if d.tools.transfer.is_some() => d.change(Step::Return),
            A::DiscardTransfer if d.step == Step::Return => {
                d.tools.transfer = None;
                d.change(Step::Draft);
                self.notice = Some(
                    "Handoff closed here. The system clipboard and external copies are separate."
                        .into(),
                );
            }
            A::PasteTransfer if d.step == Step::Return => {
                if let Err(reason) = d.tools.paste(cx) {
                    self.notice = Some(reason.into());
                } else {
                    d.change(Step::Return);
                }
            }
            A::RecordTransfer if d.step == Step::Return => {
                let Some(op) = d.tools.recording() else {
                    self.notice = Some("Paste a reply to review before saving it.".into());
                    return None;
                };
                return Some(development(op));
            }
            A::Recipient(target) => {
                d.team.members[d.role].provider = target;
                d.selected = None;
                d.also.clear();
                d.change(
                    if d.step == Step::Team
                        || (d.step == Step::Tools && d.tools.origin == Step::Team)
                    {
                        Step::Team
                    } else {
                        Step::Draft
                    },
                );
                self.plans = [None; 3];
            }
            A::Patch(p) => {
                return match d.patch_action(p, project, window, cx) {
                    Ok(op) => op.map(development),
                    Err(why) => {
                        self.notice = Some(why.into());
                        None
                    }
                };
            }
            A::Files(b) => {
                return match d.file_action(b, project, window, cx) {
                    Ok(op) => op.map(development),
                    Err(why) => {
                        self.notice = Some(why.into());
                        None
                    }
                };
            }
            A::PickFile => {
                d.epoch += 1;
                let epoch = d.epoch;
                let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some("Choose source text".into()),
                });
                cx.spawn(async move |view, cx| {
                    let result = picker.await;
                    let _ = view.update(cx, |this, cx| {
                        let l = &mut this.local;
                        if l.busy()
                            || !l.dev.active
                            || l.dev.step != Step::Draft
                            || l.dev.epoch != epoch
                        {
                            return;
                        }
                        let d = &mut l.dev;
                        match result {
                            Ok(Ok(Some(paths)))
                                if paths.len() == 1 && paths[0].to_str().is_some() =>
                            {
                                d.file = paths[0].to_str().map(str::to_owned);
                                d.proof = None;
                                d.proposal = None;
                                put(&d.fields.lines, "1-1", cx);
                                l.notice = Some(
                                    "Set the exact lines to include. The local path stays here."
                                        .into(),
                                );
                            }
                            Ok(Ok(None)) => {}
                            _ => {
                                l.notice = Some(
                                    "File picker unavailable. Check the desktop portal.".into(),
                                )
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            A::RemoveFile => {
                d.file = None;
                d.proof = None;
                d.proposal = None;
                d.epoch += 1;
            }
            A::SearchModels if d.current(cx).provider == Recipient::Ollama => {
                d.selected = None;
                d.also.clear();
                self.models.clear();
                return Some(Command::Models);
            }
            A::LocalModel(i) if d.current(cx).provider == Recipient::Ollama => {
                d.selected = Some(self.models.get(i)?.clone());
            }
            A::Team => {
                d.change(Step::Team);
                d.focus_goal = true;
            }
            A::Save if d.step == Step::Team => {
                let team = d.spec(cx);
                d.saving = true;
                return Some(development(Operation::SaveTeam {
                    project,
                    parent: d.edition.as_ref().map(|e| e.id),
                    team,
                }));
            }
            A::Add if d.team.members.len() < 8 => {
                d.team.members.push(Member {
                    role: format!("Role {}", d.team.members.len() + 1),
                    provider: Recipient::ClaudeCode,
                    instructions: String::new(),
                    deliverable: String::new(),
                });
                d.choose(d.team.members.len() - 1, cx);
                focus(&d.fields.role, window, cx);
            }
            A::Remove if d.team.members.len() > 1 => {
                d.team = d.spec(cx);
                d.team.members.remove(d.role);
                d.role = d.role.min(d.team.members.len() - 1);
                d.fields.role(&d.team.members[d.role], cx);
                d.selected = None;
                d.also.clear();
            }
            A::Duplicate => {
                let mut copy = d.spec(cx);
                copy.name = format!("{} copy", copy.name.chars().take(55).collect::<String>());
                d.load_team(copy, None, cx);
                d.change(Step::Team);
                focus(&d.fields.team, window, cx);
            }
            A::Restore => {
                d.load_team(d.saved.clone(), d.edition.clone(), cx);
                d.change(Step::Team);
            }
            A::Version(revision) => {
                return Some(development(Operation::Version { project, revision }));
            }
            A::CopyTeam => {
                if d.edition.is_none() || d.spec(cx) != d.saved {
                    self.notice = Some("Save the role definitions before exporting a team.".into());
                    return None;
                }
                cx.write_to_clipboard(ClipboardItem::new_string(
                    serde_json::to_string_pretty(&d.saved).ok()?,
                ));
                self.notice = Some(
                    "Team JSON copied. No brief, approvals, files or chat history included.".into(),
                );
            }
            A::PasteTeam => {
                let raw = cx
                    .read_from_clipboard()
                    .and_then(|i| i.text())
                    .unwrap_or_default();
                let Some(team) = read_team(&raw) else {
                    self.notice=Some("Cannot import this definition. Copy a valid formation.team/1 document with no credentials or extra settings.".into());
                    return None;
                };
                d.load_team(team, None, cx);
                d.change(Step::Team);
                self.notice = Some(
                    "Imported as an unsaved copy. Inspect each role before saving or sharing."
                        .into(),
                );
            }
            A::RemoveTeam if d.edition.is_some() => {
                d.change(Step::Delete);
                put(&d.fields.confirmation, "", cx);
                focus(&d.fields.confirmation, window, cx);
            }
            A::ConfirmRemove if d.step == Step::Delete => {
                let info = d.edition.as_ref()?;
                let name = value(&d.fields.confirmation, cx);
                if info.id != info.latest || name != info.name {
                    self.notice =
                        Some("Open the latest version and type the exact team name.".into());
                    return None;
                }
                let latest = info.latest;
                d.load_team(Team::default(), None, cx);
                d.change(Step::Team);
                return Some(development(Operation::DeleteTeam {
                    project,
                    latest,
                    confirm_name: name,
                }));
            }
            A::Preview if d.step == Step::Draft => {
                let draft = match d.draft(cx) {
                    Ok(draft) => draft,
                    Err(reason) => {
                        self.notice = Some(reason.into());
                        return None;
                    }
                };
                d.pending = Some(draft.clone());
                return Some(development(Operation::Preview { draft }));
            }
            A::Usage if d.step == Step::Review => {
                let r = d.review.as_mut()?;
                r.approved = false;
                r.draft.member.provider.subscription()?;
                let [codex, claude, gemini] = r.subscriptions();
                return Some(Command::CheckUsage {
                    codex,
                    claude,
                    gemini,
                });
            }
            A::Approve if d.step == Step::Review => {
                let r = d.review.as_mut()?;
                if r.eligible(&self.plans) {
                    r.approved = !r.approved;
                } else {
                    self.notice =
                        Some("Check included usage and paid extras before confirming.".into());
                }
            }
            A::Evidence if d.step == Step::Review => {
                let r = d.review.as_mut()?;
                if r.packet.needs_evidence {
                    r.evidence = !r.evidence;
                }
            }
            A::Send | A::CopyPacket if d.step == Step::Review => {
                let r = d.review.as_ref()?;
                if r.reviewed_at.elapsed().as_secs() > 300 {
                    d.change(Step::Draft);
                    self.notice = Some("Review expired. Preview the current handoff again.".into());
                    return None;
                }
                if r.packet.needs_evidence != r.evidence {
                    self.notice = Some("Review and confirm the selected evidence first.".into());
                    return None;
                }
                let draft = r.draft.clone();
                let ticket = r.packet.ticket.clone();
                let share_evidence_confirmed = r.evidence;
                if a == A::CopyPacket {
                    if draft.member.provider.manual() && d.tools.transfer.is_some() {
                        d.change(Step::Return);
                        self.notice=Some("Finish or discard the previous manual transfer before copying another.".into());
                        return None;
                    }
                    return Some(development(Operation::CopyPacket {
                        draft,
                        ticket,
                        share_evidence_confirmed,
                    }));
                }
                let included_only_confirmed = match draft.member.provider {
                    Recipient::Ollama => false,
                    target => {
                        target.subscription()?;
                        if !r.approved || !r.eligible(&self.plans) {
                            self.notice = Some(
                                "A fresh subscription check and confirmation are required.".into(),
                            );
                            return None;
                        }
                        true
                    }
                };
                d.chosen = None;
                d.pending = Some(draft.clone());
                d.answer = None;
                d.change(Step::Running);
                return Some(Command::RunRole {
                    delivery: Box::new(Delivery {
                        draft,
                        ticket,
                        share_evidence_confirmed,
                        included_only_confirmed,
                    }),
                });
            }
            A::SelectReply(turn) if d.step == Step::Recent => {
                if !d
                    .entries(false)
                    .iter()
                    .any(|a| a.turn == turn && a.state == "complete")
                {
                    return None;
                }
                let selected = &mut d.replies.turns;
                if let Some(index) = selected.iter().position(|id| *id == turn) {
                    selected.remove(index);
                } else if selected.len() < 4 {
                    selected.push(turn);
                } else {
                    self.notice =
                        Some("Four replies selected. Remove one before adding another.".into());
                }
            }
            A::FlipReplies(forward) if d.step == Step::Recent => {
                let last = d.entries(false).len().saturating_sub(1) / PER_PAGE;
                let page = d.replies.page;
                d.replies.page = if forward {
                    (page + 1).min(last)
                } else {
                    page.saturating_sub(1)
                };
                d.change(Step::Recent);
            }
            A::PreviewReplies if d.step == Step::Recent => {
                if !(2..=4).contains(&d.replies.turns.len()) {
                    self.notice = Some("Choose two to four completed replies.".into());
                } else {
                    return Some(development(Operation::PreviewReview {
                        project,
                        turns: d.replies.turns.clone(),
                    }));
                }
            }
            A::ShowInputs if d.step == Step::Compare => d.replies.expanded = !d.replies.expanded,
            A::AcceptInputs if d.step == Step::Compare && d.replies.preview.as_ref()?.different => {
                d.replies.accepted = !d.replies.accepted
            }
            A::SaveReplies if d.step == Step::Compare => {
                let data = d.replies.preview.as_ref()?;
                if data.comparison.is_some() {
                    return None;
                }
                if data.different != d.replies.accepted {
                    self.notice =
                        Some("Confirm you want to compare different inputs first. Ctrl E".into());
                } else {
                    d.replies.opening = true;
                    return Some(Command::CompareRoles {
                        project,
                        turns: d.replies.turns.clone(),
                        ticket: data.ticket.clone(),
                        accept_different: d.replies.accepted,
                    });
                }
            }
            A::Recent => {
                if d.replies.scope.is_some() {
                    if d.step == Step::Compare {
                        d.change(Step::Recent);
                        return None;
                    }
                    d.replies = SavedReplies::default();
                }
                d.active = true;
                d.change(Step::Recent);
                return Some(development(Operation::Home));
            }
            A::OpenRole => {
                let [turn] = self.turns.as_slice() else {
                    return None;
                };
                d.active = true;
                d.auto_use = false;
                d.change(Step::Draft);
                return Some(development(Operation::ReadAnswer {
                    project: self.project,
                    turn: turn.id,
                }));
            }
            A::FromChat(turn) => {
                if !self
                    .turns
                    .iter()
                    .any(|t| t.id == turn && t.state == "complete")
                {
                    return None;
                }
                d.active = true;
                d.change(Step::Draft);
                d.auto_use = true;
                return Some(development(Operation::ReadAnswer {
                    project: self.project,
                    turn,
                }));
            }
            A::Read(turn) => return Some(development(Operation::ReadAnswer { project, turn })),
            A::UseAnswer if d.step == Step::Answer => {
                if d.attach_answer(cx) {
                    self.notice = Some(
                        "First passage selected. Check the excerpt and next recipient.".into(),
                    );
                }
            }
            A::CopyAnswer => {
                let answer = d.answer.as_ref().filter(|a| !a.text.is_empty())?;
                cx.write_to_clipboard(ClipboardItem::new_string(answer.text.clone()));
                self.notice = Some("Reply copied.".into());
            }
            A::RemoveQuote => {
                d.prior = None;
                put(&d.fields.quote, "", cx);
            }
            _ => {}
        }
        None
    }
}

fn read_team(raw: &str) -> Option<Team> {
    if raw.len() > 49152 {
        return None;
    }
    let t: Team = serde_json::from_str(raw).ok()?;
    validate_team(&t).ok()?;
    Some(t)
}

impl Desktop {
    pub(crate) fn development_key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &e.keystroke;
        let ctrl = key.modifiers.control || key.modifiers.platform;
        let desk = &self.local.dev;
        let step = desk.step;
        if ctrl && matches!(key.key.as_str(), "q" | "w") {
            window.remove_window();
            return;
        }
        let action = if key.key == "escape" && self.local.busy() {
            LocalAction::Stop
        } else {
            let action = if ctrl {
                match key.key.as_str() {
                    _ if step == Step::Goals => A::Goals(match key.key.as_str() {
                        "1" | "2" | "3" => O::Focus(key.key.parse::<usize>().unwrap() - 1),
                        "s" | "enter" => O::Save,
                        "n" => O::Add,
                        "0" => O::Pause,
                        "d" if desk.goals.confirm_delete => O::ConfirmDelete,
                        "d" => O::Delete,
                        "r" => O::Language,
                        "t" => O::Platform,
                        "m" => O::Workload,
                        "p" => O::Settings,
                        "pageup" | "pagedown" => desk.goals.step(
                            desk.home.as_ref().map_or(0, |h| h.goals.plan.goals.len()),
                            key.key == "pagedown",
                        ),
                        _ => return,
                    }),
                    "i" if matches!(step, Step::Team | Step::Draft) => A::Template(K::Open),
                    "1" | "2" | "3" | "4" | "5" | "6" if step == Step::Templates => {
                        A::Template(K::Inspect(key.key.parse::<usize>().unwrap() - 1))
                    }
                    "e" if step == Step::Templates => A::Template(K::Replace),
                    "enter" if step == Step::Templates => A::Template(K::Apply),
                    "pageup" | "pagedown" if matches!(step, Step::Team | Step::Draft) => {
                        let len = desk.team.members.len();
                        let delta = if key.key == "pagedown" { 1 } else { len - 1 };
                        A::Choose((desk.role + delta) % len)
                    }
                    "j" if step == Step::Compare => A::Passages(G::Open),
                    "j" if step == Step::Draft && key.modifiers.shift => A::Passages(G::Remove),
                    "j" if step == Step::Draft && desk.passages.is_some() => A::Passages(G::Edit),
                    "1" | "2" | "3" | "4" if step == Step::Passages => {
                        A::Passages(G::Focus(key.key.parse::<usize>().unwrap() - 1))
                    }
                    "pageup" | "pagedown" if step == Step::Passages => {
                        A::Passages(G::Page(key.key == "pagedown"))
                    }
                    "r" if step == Step::Passages => A::Passages(G::Reset),
                    "enter" if step == Step::Passages => A::Passages(G::Attach),
                    "u" if step == Step::Draft => A::Suggest(U::Open),
                    "t" if step == Step::Suggest => {
                        let Some(a) = &desk.advice else { return };
                        A::Suggest(U::Task(a.next_task()))
                    }
                    "p" if step == Step::Suggest => {
                        let Some(a) = &desk.advice else { return };
                        A::Suggest(U::Mode(a.next_mode()))
                    }
                    "r" if step == Step::Suggest => A::Suggest(U::Detect),
                    "l" if step == Step::Suggest => A::Suggest(U::Inventory),
                    "0" if step == Step::Suggest => A::Suggest(U::Omit),
                    "1" | "2" | "3" if step == Step::Suggest => {
                        A::Suggest(U::Toggle(key.key.parse::<usize>().unwrap() - 1))
                    }
                    "4" | "5" | "6" | "7" | "8" | "9" if step == Step::Suggest => {
                        A::Suggest(U::Model(key.key.parse::<usize>().unwrap() - 4))
                    }
                    "enter" if step == Step::Suggest => A::Suggest(U::Check),
                    "s" if step == Step::Suggest => A::Suggest(U::Apply),
                    "d" if step == Step::Draft && key.modifiers.shift => A::Record(R::Remove),
                    "d" if step == Step::Draft => A::Record(R::Browse),
                    "l" | "f" if step == Step::Records => {
                        focus(&desk.records.query, window, cx);
                        return;
                    }
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
                        if step == Step::Records =>
                    {
                        let Some(item) = desk
                            .records
                            .matches
                            .get(key.key.parse::<usize>().unwrap() - 1)
                        else {
                            return;
                        };
                        A::Record(R::Open(item.key))
                    }
                    "enter" if step == Step::Records => A::Record(R::Search),
                    "left" | "right" if step == Step::Records => {
                        A::Record(R::Page(key.key == "right"))
                    }
                    "1" if step == Step::Record => {
                        focus(&desk.records.conclusion, window, cx);
                        return;
                    }
                    "2" if step == Step::Record
                        && desk
                            .records
                            .opened
                            .as_ref()
                            .is_some_and(|s| s.info.has_dissent) =>
                    {
                        focus(&desk.records.dissent, window, cx);
                        return;
                    }
                    "r" if step == Step::Record => A::Record(R::Reset),
                    "enter" if step == Step::Record => A::Record(R::Attach),
                    "b" if step == Step::Draft => A::Task(T::Browse),
                    "s" if step == Step::Draft => A::Task(T::Save(key.modifiers.shift)),
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" if step == Step::Tasks => {
                        let i = key.key.parse::<usize>().unwrap() - 1;
                        let Some(t) = desk.tasks.entries.get(i) else {
                            return;
                        };
                        A::Task(T::Open(t.key))
                    }
                    "l" | "f" if step == Step::Tasks => {
                        focus(&desk.tasks.query, window, cx);
                        return;
                    }
                    "left" | "right" if step == Step::Tasks => A::Task(T::Page(key.key == "right")),
                    "enter" if step == Step::Tasks => A::Task(T::Refresh),
                    "enter" if step == Step::Task => A::Task(T::Resume),
                    "h" if step == Step::Task => A::Task(T::Replies),
                    "delete" if step == Step::Task => A::Task(T::Delete),
                    "delete" if step == Step::RemoveTask && key.modifiers.shift => {
                        A::Task(T::ConfirmDelete)
                    }
                    "k" if matches!(step, Step::Team | Step::Draft | Step::Tools) => A::Tools,
                    "v" if step == Step::Return => A::PasteTransfer,
                    "s" if step == Step::Return => A::RecordTransfer,
                    "r" if step == Step::Draft && desk.tools.transfer.is_some() => {
                        A::ResumeTransfer
                    }
                    "l" if step == Step::Tools => {
                        focus(&desk.tools.query, window, cx);
                        return;
                    }
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "enter"
                        if step == Step::Tools =>
                    {
                        let index = key.key.parse::<usize>().unwrap_or(1) - 1;
                        let Some(&r) = desk.tools.matches(cx).get(index) else {
                            return;
                        };
                        A::Recipient(r)
                    }
                    "m" if step == Step::Draft => {
                        A::Also(if desk.current(cx).provider == Recipient::Gemini {
                            Recipient::ClaudeCode
                        } else {
                            Recipient::Gemini
                        })
                    }
                    "p" if matches!(step, Step::Files | Step::Draft | Step::Answer) => {
                        A::Patch(P::Open)
                    }
                    "enter" if step == Step::Patch => A::Patch(P::Check),
                    "s" if step == Step::Patch => A::Patch(P::Save),
                    "b" if step == Step::Patch => A::Patch(P::Copy),
                    "j" if step == Step::Patch => A::Patch(P::Attach),
                    "l" if step == Step::Patch => A::Patch(P::Edit),
                    "u" if step == Step::Patch => A::Patch(P::Suggestion),
                    "o" => A::Files(B::Open),
                    "enter" if step == Step::Files => A::Files(if desk.browser.page.is_some() {
                        B::Use
                    } else {
                        B::Refresh
                    }),
                    "g" if step == Step::Files => A::Files(B::Changes),
                    "i" if step == Step::Files => A::Files(B::Diff),
                    "l" if step == Step::Files => A::Files(B::Focus),
                    "f" if step == Step::Files => A::Files(B::Search),
                    "j" if step == Step::Files => A::Files(B::Find),
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
                        if step == Step::Files && desk.browser.page.is_none() =>
                    {
                        A::Files(B::Select(key.key.parse::<usize>().unwrap() - 1))
                    }
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" if step == Step::Recent => {
                        let index =
                            desk.replies.page * PER_PAGE + key.key.parse::<usize>().unwrap() - 1;
                        let Some(entry) = desk.entries(false).get(index) else {
                            return;
                        };
                        A::SelectReply(entry.turn)
                    }
                    "left" | "right" if step == Step::Recent => A::FlipReplies(key.key == "right"),
                    "enter" if step == Step::Recent => A::PreviewReplies,
                    "e" if step == Step::Compare => A::AcceptInputs,
                    "i" if step == Step::Compare => A::ShowInputs,
                    "s" if step == Step::Compare => A::SaveReplies,
                    "enter" if step == Step::Draft => A::Preview,
                    "enter" if step == Step::Review && key.modifiers.shift => A::Send,
                    "s" if step == Step::Team => A::Save,
                    "n" => A::Reset,
                    "4" => A::Leave,
                    "t" => A::Team,
                    "g" if step == Step::Draft => A::PickFile,
                    "h" => A::Recent,
                    "e" if step == Step::Draft => A::Example,
                    "e" if step == Step::Review => A::Evidence,
                    "u" if step == Step::Review => A::Usage,
                    "y" if step == Step::Review => A::Approve,
                    "j" if step == Step::Answer => A::UseAnswer,
                    "b" if step == Step::Review => A::CopyPacket,
                    "l" if step == Step::Draft => {
                        focus(&desk.fields.goal, window, cx);
                        return;
                    }
                    "1" | "2" | "3" if matches!(step, Step::Draft | Step::Team) => {
                        A::Choose(key.key.parse::<usize>().unwrap() - 1)
                    }
                    _ => return,
                }
            } else if key.modifiers == Default::default() {
                match key.key.as_str() {
                    "escape" => match step {
                        Step::Draft => A::Leave,
                        Step::Goals => A::Goals(O::Back),
                        Step::Templates => A::Template(K::Cancel),
                        Step::Tools => A::CloseTools,
                        Step::Compare => A::BackToAnswers,
                        Step::Passages => A::Passages(G::Back),
                        Step::Record => A::Record(R::Search),
                        Step::Task => A::Task(T::Refresh),
                        Step::RemoveTask => A::Task(T::CancelDelete),
                        Step::Files => A::Files(B::Back),
                        Step::Patch => A::Patch(P::Back),
                        Step::Delete => A::Team,
                        _ => A::Brief,
                    },
                    "f7" if step == Step::Draft => A::Goals(O::Open),
                    "f6" => {
                        desk.read_focus.focus(window, cx);
                        return;
                    }
                    "pageup" | "pagedown" => {
                        let mut off = desk.scroll.offset();
                        let delta = (desk.scroll.bounds().size.height - px(56.)).max(px(44.));
                        off.y = (off.y + if key.key == "pageup" { delta } else { -delta })
                            .clamp(-desk.scroll.max_offset().y, px(0.));
                        desk.scroll.set_offset(off);
                        cx.notify();
                        return;
                    }
                    _ => return,
                }
            } else {
                return;
            };
            LocalAction::Develop(action)
        };
        window.prevent_default();
        cx.stop_propagation();
        self.act(Action::Chat(action), window, cx);
    }
}
