//! Project decision editor and the explicit external answer handoff.
use super::*;
use crate::protocol::{Citation, Format, Import, Record};
use Action::Chat;
#[path = "library.rs"]
mod library;
#[path = "limits.rs"]
mod limits;
use limits::Limits;
#[path = "three.rs"]
mod three;
use three::Selection;
#[path = "ask.rs"]
mod ask;
pub(super) use ask::{MODES as ROLE_MODES, role_priority};
#[path = "cleanup.rs"]
mod cleanup;
#[path = "decision_details.rs"]
mod decision_details;
#[path = "export.rs"]
mod export;
#[path = "review_focus.rs"]
mod review_focus;
pub(super) use review_focus::reveal;
#[path = "scorecard.rs"]
mod scorecard;
use ask::Ask;
#[path = "consensus.rs"]
mod consensus;
use consensus::{Board, BoardAction};
use protocol::Deliberation;
#[path = "synthesis.rs"]
mod synthesis;
pub use synthesis::Step as SynthesisStep;
use synthesis::{Picker, Step};

#[derive(Clone, Copy, PartialEq)]
pub enum Provider {
    ChatGpt,
    Claude,
    ClaudeCode,
    Codex,
}

#[derive(Clone, Copy)]
pub enum ReviewAction {
    Synthesis(Step),
    Approve,
    Consensus,
    Board(BoardAction),
    Attach(bool),
    Live,
    Subscriptions,
    SaveSubscriptions,
    Parallel(u8),
    ClearBlock(usize),
    Native(usize),
    LocalModel(usize),
    CompareLocalHistory(usize),
    GeminiModel(usize),
    RefreshLocal,
    ToggleOllama,
    Included,
    RunLive,
    Recommend(Option<protocol::TaskKind>),
    Recheck(Option<protocol::TaskKind>),
    Mode(protocol::RouteMode),
    Priorities,
    RuleTask(protocol::TaskKind),
    SetRule(Option<protocol::RouteMode>),
    Scores(Option<protocol::TaskKind>, protocol::ScorePeriod),
    ScoreDetail(Option<usize>),
    ScoreByTask(scorecard::Measure),
    RouteLog(usize),
    ReplayHistory,
    ReplayView(scorecard::ViewChange),
    PreviewCleanup(protocol::CleanupScope),
    ApplyCleanup,
    Manual,
    ChooseThree,
    Change(usize),
    Filter(protocol::Origin),
    Select(usize),
    Overview,
    CreateThree,
    Limits,
    PreviewCost,
    CheckClaude,
    CheckCodex,
    Index,
    Open(i64),
    Edit,
    Details,
    Toggle(i64),
    Source(i64),
    Save,
    Delete,
    Confirm,
    PreviewReport(Format, bool, bool),
    SaveReport,
    Export(Format),
    Compare(usize),
    Provider(Provider),
    CopyPrompt,
    Import,
}

#[derive(Default)]
pub(super) struct Review {
    controls: review_focus::Controls,
    editor_viewport: std::cell::Cell<Option<gpui::Size<gpui::Pixels>>>,
    pub(super) progress: Option<String>,
    pub(super) synthesis: Option<Box<protocol::Synthesis>>,
    saved: Option<Record>,
    pub(super) notes: Option<Box<Deliberation>>,
    screen: Screen,
    pub(super) pending: Option<Next>,
    selected: Vec<i64>,
    confirm: bool,
    original: Option<i64>,
}
pub(super) enum Next {
    Synthesis,
    Discarded,
    Notes,
    Index,
    Read,
    Chat,
}
#[derive(Default)]
enum Screen {
    #[default]
    Chat,
    Index,
    Read,
    Edit(Draft),
    Consensus(Box<Board>),
    Synthesis(Picker),
    Choose(Box<Selection>),
    Ask(Box<Ask>),
    Scores(Box<scorecard::Dashboard>),
    Cleanup(Box<cleanup::Cleanup>),
    Report(Box<export::Export>),
    Limits(Box<Limits>),
    Import {
        index: usize,
        provider: Provider,
        name: Entity<Editor>,
        answer: Entity<Editor>,
    },
}

struct Draft {
    approval: Option<i64>,
    attached: Option<Box<Deliberation>>,
    title: Entity<Editor>,
    conclusion: Entity<Editor>,
    dissent: Entity<Editor>,
    details: Box<decision_details::Fields>,
    quotes: Vec<(i64, Entity<Editor>)>,
}

fn editor(
    cx: &mut Context<Desktop>,
    hint: &'static str,
    rows: usize,
    limit: usize,
    text: &str,
) -> Entity<Editor> {
    let e = cx.new(|cx| Editor::new(hint, rows, limit, cx));
    e.update(cx, |e, cx| e.set_excerpt(text, cx));
    cx.observe(&e, |_, _, cx| cx.notify()).detach();
    e
}

impl Review {
    pub(super) fn visible(&self) -> bool {
        !matches!(self.screen, Screen::Chat)
    }
    pub(super) fn editing(&self) -> bool {
        matches!(
            self.screen,
            Screen::Ask(_)
                | Screen::Cleanup(_)
                | Screen::Report(_)
                | Screen::Synthesis(_)
                | Screen::Choose(_)
                | Screen::Consensus(_)
                | Screen::Edit(_)
                | Screen::Import { .. }
                | Screen::Limits(_)
        )
    }
    pub(super) fn loaded(&mut self, saved: Option<Record>, defaults: &[Turn]) {
        self.progress = None;
        self.original = None;
        let keep_selection = matches!(
            self.pending,
            Some(Next::Notes | Next::Synthesis | Next::Discarded)
        );
        self.screen = match self.pending.take() {
            Some(Next::Synthesis) => Screen::Synthesis(Picker::default()),
            Some(Next::Index) => Screen::Index,
            Some(Next::Read) if saved.is_some() => Screen::Read,
            _ => Screen::Chat,
        };
        self.confirm = false;
        if !keep_selection {
            self.selected = saved
                .as_ref()
                .map(|d| d.citations.iter().map(|c| c.turn).collect())
                .unwrap_or_else(|| {
                    defaults
                        .iter()
                        .filter(|t| t.state == "complete")
                        .map(|t| t.id)
                        .collect()
                });
        }
        self.saved = saved;
    }
    pub(super) fn choose(&mut self, choices: Vec<protocol::Choice>, previous: &[protocol::Source]) {
        self.screen = Screen::Choose(Box::new(Selection::new(choices, previous)));
    }
    pub(super) fn hide(&mut self) {
        self.confirm = false;
        self.screen = Screen::Chat;
    }
    pub(super) fn close(&mut self) {
        if matches!(self.screen, Screen::Report(_)) {
            self.screen = Screen::Read;
            return;
        }
        if let Screen::Scores(s) = &mut self.screen
            && s.details_open()
        {
            s.select(None);
            return;
        }
        if let Screen::Choose(s) = &mut self.screen
            && s.active.take().is_some()
        {
            return;
        }
        if let Screen::Consensus(b) = &mut self.screen
            && b.active.take().is_some()
        {
            return;
        }
        if let Screen::Synthesis(p) = &mut self.screen
            && p.cancel_step()
        {
            return;
        }
        if let Screen::Edit(d) = &self.screen
            && d.approval.is_some()
        {
            self.screen = Screen::Synthesis(Picker::default());
            return;
        }
        if self.confirm {
            self.confirm = false;
            return;
        }
        self.screen = Screen::Chat;
    }
    pub(super) fn selected(&self, id: i64) -> bool {
        self.selected.contains(&id)
    }
    pub(super) fn count(&self) -> usize {
        self.selected.len()
    }
}

impl Local {
    pub(crate) fn decision_action(&self) -> Option<DevAction> {
        if self.busy() || self.review.confirm || !matches!(self.review.screen, Screen::Read) {
            return None;
        }
        let key = protocol::develop::DecisionKey {
            thread: self.id?,
            revision: self.review.saved.as_ref()?.revision,
        };
        Some(DevAction::from_record(key))
    }

    /// Keep a line or two in view as a landmark. Leave editor navigation,
    /// comparison splitters and chat scrolling to their own handlers.
    pub(crate) fn page_review(&self, key: &str) -> bool {
        let read_only = match &self.review.screen {
            Screen::Read | Screen::Index | Screen::Scores(_) => true,
            Screen::Chat if self.in_library() => true,
            Screen::Report(_) | Screen::Ask(_) | Screen::Cleanup(_) => false,
            _ => return false,
        };
        let mut offset = self.scroll.offset();
        let step = (self.scroll.bounds().size.height - px(52.)).max(px(32.));
        let bottom = -self.scroll.max_offset().y;
        offset.y = match key {
            "pageup" => offset.y + step,
            "pagedown" => offset.y - step,
            "home" if read_only => px(0.),
            "end" if read_only => bottom,
            _ => return false,
        }
        .clamp(bottom, px(0.));
        self.scroll.set_offset(offset);
        true
    }

    pub(crate) fn leave_for_assistants(&mut self) {
        if let Screen::Ask(a) = &mut self.review.screen {
            a.revoke_confirmation();
        }
    }

    pub(super) fn usage_targets(&mut self) -> Option<[bool; 3]> {
        let live = self.live();
        match &mut self.review.screen {
            Screen::Ask(a) => Some(a.usage_targets()),
            Screen::Chat if live => {
                let mut targets = [false; 3];
                for (lane, source) in self.thread()?.sources.iter().enumerate() {
                    if self.following.is_some_and(|selected| selected != lane) {
                        continue;
                    }
                    if let Some(i) = Self::plan_index(source.origin) {
                        targets[i] = true;
                    }
                }
                Some(targets)
            }
            _ => None,
        }
    }
    pub(super) fn import_origin(&self) -> &'static str {
        match self.thread().and_then(|t| t.imported.as_deref()) {
            Some("codex") => "Codex session",
            Some("claude_code") => "Claude Code session",
            _ => "Manual import",
        }
    }
    pub(super) fn imported(&self) -> bool {
        self.thread().is_some_and(|t| t.imported.is_some())
    }
    pub(super) fn review_action(
        &mut self,
        action: ReviewAction,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) -> Option<Command> {
        use ReviewAction as A;
        if let A::Synthesis(step) = action {
            return self.synthesis_action(step, window, cx);
        }
        let unified = self.unified();
        let review = &mut self.review;
        let mut command = None;
        if review.editing()
            && matches!(
                action,
                A::Live
                    | A::Scores(..)
                    | A::ChooseThree
                    | A::Limits
                    | A::Index
                    | A::Open(_)
                    | A::Consensus
                    | A::Edit
                    | A::Compare(_)
            )
        {
            self.notice = Some("Close the editor first.".into());
            return None;
        }
        review.confirm = review.confirm && matches!(action, A::Confirm);
        match action {
            A::Consensus => {
                if !unified || !self.turns.iter().any(|t| t.state == "complete") {
                    self.notice =
                        Some("Open a saved comparison with a completed answer first.".into());
                    return None;
                }
                review.screen = Screen::Consensus(Box::new(Board::new(
                    review.notes.as_deref(),
                    &self.turns,
                    cx,
                )));
                self.scroll.set_offset(Default::default());
            }
            A::Board(a) => {
                if let Screen::Consensus(b) = &mut review.screen {
                    match b.apply(a, &self.turns, window, cx) {
                        Ok(true) => self.scroll.set_offset(Default::default()),
                        Ok(false) => {}
                        Err(msg) => self.notice = Some(msg.into()),
                    }
                }
            }
            A::Attach(include) => {
                if let Screen::Edit(d) = &mut review.screen {
                    d.attached = if include { review.notes.clone() } else { None };
                }
            }
            A::Save if let Screen::Consensus(b) = &review.screen => {
                match b.snapshot(&self.turns, cx) {
                    Ok(notes) => {
                        command = Some(Command::SaveDeliberation {
                            project: self.project,
                            id: self.id?,
                            notes,
                        });
                        review.pending = Some(Next::Notes);
                    }
                    Err(msg) => self.notice = Some(msg.into()),
                }
            }
            A::PreviewCleanup(scope) => {
                let linked = matches!(scope,protocol::CleanupScope::Source{reference} if self.files.iter().any(|f|f.id==reference));
                if matches!(review.screen, Screen::Scores(_) | Screen::Cleanup(_))
                    || (linked && matches!(review.screen, Screen::Chat))
                {
                    command = Some(Command::PreviewCleanup {
                        project: self.project,
                        scope,
                    });
                }
            }
            A::ApplyCleanup => command = review.cleanup_request(cx),
            A::Scores(task, period) => {
                command = Some(Command::Scores {
                    project: self.project,
                    task,
                    period,
                });
            }
            A::ScoreDetail(index) => {
                if let Screen::Scores(dashboard) = &mut review.screen {
                    dashboard.select(index);
                    self.scroll.set_offset(Default::default());
                }
            }
            A::ReplayHistory => {
                if matches!(&review.screen, Screen::Scores(d) if !d.details_open() || d.replaying())
                {
                    command = Some(Command::ReplayHistory {
                        project: self.project,
                    });
                }
            }
            A::ReplayView(view) => {
                if let Screen::Scores(d) = &mut review.screen {
                    d.change_view(view);
                    self.scroll.set_offset(Default::default());
                }
            }
            A::RouteLog(page) => {
                if let Screen::Scores(d) = &mut review.screen {
                    d.open_routes(page);
                    self.scroll.set_offset(Default::default());
                }
            }
            A::ScoreByTask(metric) => {
                if let Screen::Scores(dashboard) = &mut review.screen {
                    dashboard.compare(metric);
                    self.scroll.set_offset(Default::default());
                }
            }
            A::Live => {
                let draft = self.start_draft.take();
                if draft.as_ref().is_some_and(|d| d.project != self.project) {
                    self.notice=Some("Draft belongs to another project. Select that project and reopen the draft.".into());
                    return None;
                }
                let ask = Ask::new(draft, self.prefer_subscriptions, cx);
                if ask.preference_error {
                    self.notice = Some(
                        "Could not read the routing preference. Auto route will use only Ollama."
                            .into(),
                    );
                }
                ask.prompt.read(cx).focus.clone().focus(window, cx);
                if ask.include_local {
                    command = Some(Command::Models);
                }
                review.screen = Screen::Ask(Box::new(ask));
                self.models.clear();
                self.scroll.set_offset(Default::default());
            }
            A::Subscriptions | A::SaveSubscriptions | A::Parallel(_) | A::ClearBlock(_) => {
                if let Screen::Ask(ask) = &mut review.screen {
                    match ask.manage(action, cx) {
                        Ok(cmd) => command = cmd,
                        Err(msg) => self.notice = Some(msg.into()),
                    }
                }
            }
            A::Priorities | A::RuleTask(_) | A::SetRule(_) => {
                if let Screen::Ask(ask) = &mut review.screen {
                    self.notice = ask.priority_action(action, window, cx).map(str::to_owned);
                    if matches!(action, A::Priorities) {
                        self.scroll.set_offset(Default::default());
                    }
                }
            }
            A::Mode(mode) => {
                if let Screen::Ask(ask) = &mut review.screen {
                    ask.change_mode(mode);
                    self.notice = Some(if ask.preference_error {
                        "Preference applies to this draft only. Could not save it."
                    } else {
                        "Routing preference saved for this profile. Run Auto route to check again."
                    }.into());
                }
            }
            A::RunLive
            | A::Recommend(_)
            | A::Recheck(_)
            | A::Manual
            | A::Native(_)
            | A::LocalModel(_)
            | A::CompareLocalHistory(_)
            | A::GeminiModel(_)
            | A::Included
            | A::ToggleOllama
            | A::RefreshLocal => {
                if let Screen::Ask(ask) = &mut review.screen {
                    if matches!(action, A::RefreshLocal) {
                        self.models.clear();
                    }
                    if let A::Recommend(task) | A::Recheck(task) = action
                        && (self.models.is_empty()
                            || !ask.has_candidates(task, cx)
                            || ask.prompt.read(cx).value().trim().is_empty())
                    {
                        self.notice=Some("Enter a question and select Ollama. Remote modes also need a subscription candidate.".into());
                        return None;
                    }
                    if matches!(action, A::Manual) {
                        ask.prompt.read(cx).focus.clone().focus(window, cx);
                    }
                    command = ask.apply(action, self.project, &self.models, cx);
                    if let Some(Command::Send { model, .. }) = &command {
                        self.model = Some(model.clone());
                        self.edit = None;
                        self.target = None;
                        self.second = None;
                        self.id = None;
                        self.turns.clear();
                        review.close();
                    }
                }
            }
            A::ChooseThree => {
                command = Some(Command::ComparisonChoices {
                    project: self.project,
                })
            }
            A::Change(_) | A::Filter(_) | A::Select(_) | A::CreateThree | A::Overview => {
                if let Screen::Choose(s) = &mut review.screen {
                    command = s.apply(action, self.project);
                    self.scroll.set_offset(Default::default());
                }
            }
            A::Limits => {
                command = Some(Command::Limits {
                    project: self.project,
                })
            }
            A::CheckClaude => command = Some(Command::CheckClaude),
            A::CheckCodex => command = Some(Command::CheckCodex),
            A::PreviewCost => {
                if let Screen::Limits(d) = &review.screen {
                    command = Some(d.preview(self.project, cx))
                }
            }
            A::Index => {
                review.pending = Some(Next::Index);
                command = Some(Command::History { id: None });
            }
            A::Open(id) => {
                review.pending = Some(Next::Read);
                command = Some(Command::History { id: Some(id) });
            }
            A::Toggle(turn) => {
                if let Some(i) = review.selected.iter().position(|&t| t == turn) {
                    review.selected.remove(i);
                } else if review.count() >= 8 {
                    self.notice = Some("Choose up to eight answers.".into());
                } else {
                    review.selected.push(turn);
                }
            }
            A::Details => {
                if let Screen::Edit(d) = &mut review.screen {
                    d.details.open = !d.details.open;
                    if d.details.open {
                        d.details.inputs[0].read(cx).focus.clone().focus(window, cx);
                    }
                }
            }
            A::Edit => {
                let Some(t) = self.threads.iter().find(|t| Some(t.id) == self.id) else {
                    self.notice = Some("Open a saved conversation first.".into());
                    return None;
                };
                let saved = review.saved.as_ref();
                let quotes = self
                    .turns
                    .iter()
                    .filter(|t| t.state == "complete" && review.selected(t.id))
                    .map(|t| {
                        let quote = saved
                            .and_then(|d| d.citations.iter().find(|c| c.turn == t.id))
                            .map_or(t.answer.as_str(), |c| c.quote.as_str());
                        (t.id, editor(cx, "Exact excerpt", 3, 65536, quote))
                    })
                    .collect::<Vec<_>>();
                if quotes.is_empty() {
                    self.notice =
                        Some("Choose Use in decision on a completed answer first.".into());
                    return None;
                }
                let title = editor(
                    cx,
                    "Decision title",
                    1,
                    80,
                    saved.map_or(&t.title, |d| &d.title),
                );
                let conclusion = editor(
                    cx,
                    "What did you choose, and why?",
                    4,
                    8000,
                    saved.map_or("", |d| &d.conclusion),
                );
                let dissent = editor(
                    cx,
                    "What remains disputed? (optional)",
                    3,
                    4000,
                    saved.map_or("", |d| &d.dissent),
                );
                conclusion.read(cx).focus.clone().focus(window, cx);
                review.screen = Screen::Edit(Draft {
                    approval: None,
                    attached: saved.and_then(|d| d.deliberation.clone()),
                    title,
                    conclusion,
                    dissent,
                    details: decision_details::Fields::new(saved, cx),
                    quotes,
                });
                self.scroll.set_offset(Default::default());
            }
            A::Source(turn) => {
                review.original = if review.original == Some(turn) {
                    None
                } else {
                    Some(turn)
                };
            }
            A::Save if let Screen::Limits(d) = &review.screen => {
                command = Some(d.save(self.project, cx))
            }
            A::Save | A::Approve => {
                if let Screen::Edit(d) = &review.screen {
                    if d.approval.is_some() != matches!(action, A::Approve) {
                        self.notice = Some(
                            "Review the draft and click Approve to save this decision.".into(),
                        );
                        return None;
                    }
                    let text = |e: &Entity<Editor>| e.read(cx).value().to_owned();
                    let decision = Record {
                        blind: None,
                        reviewer: if d.approval.is_some() {
                            Some(review.synthesis.as_ref()?.reviewer)
                        } else {
                            review.saved.as_ref().and_then(|d| d.reviewer)
                        },
                        deliberation: d.attached.clone(),
                        revision: review.saved.as_ref().map_or(0, |s| s.revision),
                        title: text(&d.title),
                        conclusion: text(&d.conclusion),
                        dissent: text(&d.dissent),
                        details: Some(d.details.values(cx)),
                        citations: d
                            .quotes
                            .iter()
                            .map(|(turn, e)| Citation {
                                turn: *turn,
                                quote: text(e),
                            })
                            .collect(),
                    };
                    if let Some(synthesis) = d.approval {
                        review.pending = Some(Next::Read);
                        return Some(Command::ApproveSynthesis {
                            project: self.project,
                            id: self.id?,
                            synthesis,
                            decision,
                        });
                    }
                    command = Some(Command::SaveDecision {
                        id: self.id?,
                        decision,
                    });
                    review.pending = Some(
                        if self
                            .threads
                            .iter()
                            .any(|t| Some(t.id) == self.id && t.unified())
                        {
                            Next::Chat
                        } else {
                            Next::Read
                        },
                    );
                }
            }
            A::Delete => review.confirm = true,
            A::Confirm if review.confirm => {
                command = Some(Command::DeleteDecision {
                    id: self.id?,
                    revision: review.saved.as_ref()?.revision,
                });
                review.pending = Some(Next::Chat);
            }
            A::PreviewReport(format, questions, include_details) => {
                if matches!(review.screen, Screen::Read | Screen::Report(_)) {
                    command = Some(Command::PreviewReport {
                        options: protocol::ReportOptions {
                            format,
                            questions,
                            include_details,
                            id: self.id?,
                            project: self.project,
                            revision: review.saved.as_ref()?.revision,
                        },
                    });
                }
            }
            A::SaveReport => {
                if let Screen::Report(report) = &review.screen {
                    command = Some(Command::SaveReport {
                        ticket: report.preview.ticket.clone(),
                        filename: report.filename.read(cx).value().into(),
                    });
                }
            }
            A::Export(format) => {
                command = Some(Command::ExportDecision {
                    id: self.id?,
                    revision: review.saved.as_ref()?.revision,
                    format,
                })
            }
            A::Compare(index) => {
                let name = editor(cx, "Model shown in the provider client", 1, 80, "");
                let answer = editor(cx, "Paste the final answer here", 8, 65537, "");
                review.screen = Screen::Import {
                    index,
                    provider: Provider::ChatGpt,
                    name,
                    answer,
                };
                self.scroll.set_offset(Default::default());
            }
            A::Provider(next) => {
                if let Screen::Import {
                    provider,
                    name,
                    answer,
                    ..
                } = &mut review.screen
                    && *provider != next
                {
                    *provider = next;
                    let hint = match next {
                        Provider::Codex => "Thread UUID from /status",
                        Provider::ClaudeCode => "Session UUID printed after exit",
                        _ => "Model shown in the provider client",
                    };
                    *name = editor(cx, hint, 1, 80, "");
                    answer.update(cx, |e, cx| e.set("", cx));
                }
            }
            A::CopyPrompt => {
                if let Screen::Import { index, .. } = review.screen {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        self.turns.get(index)?.prompt.clone(),
                    ));
                    self.notice = Some("Copied only the question.".into());
                }
            }
            A::Import => {
                if let Screen::Import {
                    index,
                    provider,
                    name,
                    answer,
                } = &review.screen
                {
                    let model = name.read(cx).value().trim().to_owned();
                    let answer = answer.read(cx).value().to_owned();
                    let source = match provider {
                        Provider::ChatGpt => Import::Chatgpt { model, answer },
                        Provider::Claude => Import::Claude { model, answer },
                        Provider::ClaudeCode => Import::ClaudeCode { session_id: model },
                        Provider::Codex => Import::Codex { thread_id: model },
                    };
                    command = Some(Command::ImportAnswer {
                        id: self.id?,
                        turn: self.turns.get(*index)?.id,
                        source,
                    });
                }
            }
            _ => {}
        }
        command
    }
}

impl Desktop {
    pub(super) fn review_body(&self, window: &Window, cx: &Context<Self>) -> Div {
        use ReviewAction as A;
        let l = &self.local;
        let review = &l.review;
        let action = |a| Chat(LocalAction::Review(a));
        let button = |id: &str, name: &str, a| self.button(cx, id, name, false, action(a));
        let mut bar = row().flex_wrap().p_3().child(self.button(
            cx,
            "close-review",
            if matches!(&review.screen,Screen::Scores(s) if s.details_open()) {
                "‹  All models"
            } else if matches!(&review.screen,Screen::Ask(a) if a.managing() || a.editing_priority()) {
                "‹  Back to question"
            } else if matches!(&review.screen,Screen::Consensus(b) if b.active.is_some()) {
                "‹  Discard point edits"
            } else if matches!(&review.screen, Screen::Synthesis(p) if p.replying()) {
                "‹   Cancel reply"
            } else if matches!(review.screen, Screen::Synthesis(_)) && !review.confirm {
                "‹   Back"
            } else if review.editing() || review.confirm {
                "Cancel"
            } else if l.id.is_some() {
                "‹   Conversation"
            } else {
                "‹   Saved chats"
            },
            false,
            Chat(LocalAction::Cancel),
        ));
        let mut body = col()
            .max_w(px(
                if l.unified()
                    || matches!(
                        review.screen,
                        Screen::Choose(_) | Screen::Ask(_) | Screen::Scores(_)
                    )
                {
                    1360.
                } else {
                    850.
                },
            ))
            .w_full()
            .gap_3()
            .flex_shrink_0();
        match &review.screen {
            Screen::Chat => unreachable!(),
            Screen::Report(export) => {
                bar = bar
                    .child(heading("Evidence report", 15.))
                    .child(spacer())
                    .child(tag(l.project_name(), MUTED));
                body = body.child(self.report_body(export, window, cx));
            }
            Screen::Cleanup(cleanup) => {
                bar = bar
                    .child(heading("Manage history", 15.))
                    .child(spacer())
                    .child(tag(l.project_name(), MUTED));
                body = self.cleanup_body(cleanup, body, window, cx);
            }
            Screen::Scores(dashboard) => {
                bar = bar
                    .when(window.viewport_size().width >= px(810.), |bar| {
                        bar.child(heading("Performance", 15.))
                    })
                    .child(spacer())
                    .when(!dashboard.details_open(), |b| {
                        b.child(button("replay-history", "Replay history", A::ReplayHistory)
                        .aria_label("Replay history. Check suggestions against later questions without calling models."))
                    })
                    .when(
                        !dashboard.details_open()
                            && dashboard.report.task.is_none()
                            && !dashboard.report.rows.is_empty(),
                        |b| {
                            b.child(button(
                                "compare-tasks",
                                "By task",
                                A::ScoreByTask(scorecard::Measure::Useful),
                            ))
                        },
                    )
                    .child(button(
                        "manage-history",
                        "Manage history",
                        A::PreviewCleanup(protocol::CleanupScope::Ratings),
                    ))
                    .child(button(
                        "refresh-scores",
                        "Refresh",
                        if dashboard.replaying() { A::ReplayHistory } else {
                            A::Scores(dashboard.report.task, dashboard.report.period)
                        },
                    ))
                    .when(window.viewport_size().width >= px(730.), |b| {
                        b.child(tag(l.project_name(), MUTED))
                    });
                body = self.score_body(dashboard, body, window, cx);
            }
            Screen::Synthesis(picker) => {
                bar = bar
                    .child(heading(
                        if picker.blind
                            || review.synthesis.as_ref().is_some_and(|s| s.blind.is_some())
                        {
                            "Blind review"
                        } else {
                            "Automatic synthesis"
                        },
                        15.,
                    ))
                    .when(review.synthesis.is_none() && !l.busy(), |bar| {
                        bar.child(button(
                            "mode",
                            if picker.blind {
                                "Single reviewer"
                            } else {
                                "Blind review"
                            },
                            A::Synthesis(Step::Mode),
                        ))
                    })
                    .child(spacer())
                    .child(tag(
                        if picker.replying() {
                            "Subscription only"
                        } else if review.synthesis.is_some() {
                            "Saved locally"
                        } else {
                            "Subscription only"
                        },
                        ACCENT,
                    ));
                body = self.synthesis_body(picker, body, window, cx);
            }
            Screen::Consensus(b) => {
                bar = bar
                    .child(heading("Review workspace", 15.))
                    .child(spacer())
                    .when(l.quartet() && b.active.is_none(), |bar| {
                        bar.child(button(
                            "open-synthesis",
                            review.synthesis_label(),
                            A::Synthesis(Step::Open),
                        ))
                    })
                    .child(tag("Local only", MUTED))
                    .child(self.primary(
                        cx,
                        "save-notes",
                        "Save workspace   Ctrl S",
                        action(A::Save),
                    ));
                body = self.board_body(b, body, window, cx);
            }
            Screen::Ask(a) => {
                bar = bar
                    .child(heading("Live comparison", 15.))
                    .when(!a.managing() && !a.editing_priority(), |r| {
                        r.child(button("subscriptions", "Subscriptions", A::Subscriptions))
                         .when(a.include_local, |r| r.child(button("task-priorities", "Task priorities", A::Priorities))
                         .child(button("auto-route", if a.routing() {"Detect task"} else {"Auto route"}, A::Recommend(None)).aria_label(if a.routing() {
                             "Detect task again and check selected candidates without sending the question."
                         } else {
                             "Auto route. Check selected candidates without sending the question."
                         })))
                    })
                    .child(spacer())
                    .child(tag(l.project_name(), MUTED));
                body = self.ask_body(a, body, window, cx);
            }
            Screen::Choose(s) => {
                bar = bar
                    .child(heading("Compare three", 15.))
                    .child(spacer())
                    .child(tag(l.project_name(), MUTED));
                body = self.choose_three(s, body, window, cx);
            }
            Screen::Limits(d) => {
                bar = bar
                    .child(heading("Spending limits", 15.))
                    .child(spacer())
                    .child(self.primary(
                        cx,
                        "save-limits",
                        "Save limits   Ctrl S",
                        action(A::Save),
                    ));
                body = self.limits_body(d, body, window, cx);
            }
            Screen::Index => {
                bar = bar.child(heading("Project decisions", 15.));
                body = body.child(heading(l.project_name(), 24.));
                body = self.saved_decisions(cx, body);
            }
            Screen::Edit(d) => {
                if d.approval.is_some() {
                    let replace = review.saved.is_some();
                    bar = bar
                        .child(heading("Review proposed decision", 15.))
                        .child(spacer())
                        .child(self.primary(
                            cx,
                            "approve",
                            if replace {
                                "Approve & replace decision"
                            } else {
                                "Approve decision"
                            },
                            action(A::Approve),
                        ));
                    body=body.child(label(if replace{"Approval replaces the saved decision and its attached snapshot. Your workspace stays unchanged."}else{"Edit the recommendation, disagreement and four quotes. Approval saves a local decision only."},14.,three::COLORS[2]));
                    if let Some(report) = review
                        .synthesis
                        .as_ref()
                        .and_then(|s| s.blind.as_ref())
                        .and_then(|panel| panel.current())
                    {
                        body = body.child(synthesis::flags(report));
                    }
                } else {
                    bar = bar
                        .child(heading("Edit decision", 15.))
                        .child(spacer())
                        .child(self.primary(
                            cx,
                            "save-review",
                            "Save decision   Ctrl S",
                            action(A::Save),
                        ));
                }
                if l.unified() {
                    body = body.child(self.three_cards(window, cx, true));
                }
                body = body
                    .child(heading("Title", 14.))
                    .child(self.decision_field(&d.title, window, cx))
                    .child(heading("Conclusion", 14.))
                    .child(self.decision_field(&d.conclusion, window, cx))
                    .child(heading("Disagreement", 14.))
                    .child(self.decision_field(&d.dissent, window, cx))
                    .child(d.details.form(self, window, cx));
                if review.notes.is_some() || d.attached.is_some() {
                    let mut controls = row()
                        .flex_wrap()
                        .child(heading("Consensus & disagreement", 16.))
                        .child(spacer());
                    if d.attached.is_some() {
                        controls =
                            controls.child(button("detach", "Detach notes", A::Attach(false)));
                    }
                    if review.notes.is_some() && d.attached != review.notes {
                        controls = controls.child(button(
                            "attach",
                            if d.attached.is_none() {
                                "Attach saved notes"
                            } else {
                                "Update from workspace"
                            },
                            A::Attach(true),
                        ));
                    }
                    body = body.child(controls);
                    if let Some(n) = &d.attached {
                        body=body.child(label("These notes will be exported. Keep the marked passages in your citations.",13.,three::COLORS[2])).child(self.notes_summary(n));
                    } else {
                        body=body.child(label("Your workspace stays private unless you attach a copy to this decision.",13.,MUTED));
                    }
                }
                body=body.child(heading("Evidence",18.)).child(label("Keep each answer or trim it to one exact excerpt. Save replaces this conversation’s decision.",13.,MUTED));
                for (turn, e) in &d.quotes {
                    if let Some(t) = l.turns.iter().find(|t| t.id == *turn) {
                        let expanded = review.original == Some(*turn);
                        body = body.child(
                            card()
                                .p_3()
                                .gap_2()
                                .child(
                                    row()
                                        .flex_wrap()
                                        .child(label(
                                            format!(
                                                "{}  ·  turn {turn}",
                                                l.route(t.lane).unwrap().name
                                            ),
                                            14.,
                                            ACCENT,
                                        ))
                                        .child(spacer())
                                        .child(button(
                                            &format!("original-{turn}"),
                                            if expanded {
                                                "Hide source"
                                            } else {
                                                "Show source"
                                            },
                                            A::Source(*turn),
                                        )),
                                )
                                .when(expanded, |b| {
                                    b.child(label(&t.prompt, 13., MUTED))
                                        .child(label(&t.answer, 14., INK))
                                })
                                .child(self.decision_field(e, window, cx)),
                        );
                    }
                }
            }
            Screen::Read => {
                let d = review.saved.as_ref().unwrap();
                bar = bar.child(tag("Saved decision", MUTED)).child(spacer());
                if review.confirm {
                    bar = bar.child(
                        button("delete-record", "Confirm deletion", A::Confirm)
                            .text_color(rgb(Tone::Bad)),
                    );
                } else {
                    bar = bar
                        .child(button("change", "Edit", A::Edit))
                        .child(button("md", "Export Markdown", A::Export(Format::Markdown)))
                        .child(button("json", "Export JSON", A::Export(Format::Json)))
                        .child(button("remove", "Delete decision", A::Delete));
                }
                if let Some(turn) = d.reviewer
                    && let Some(t) = l.turns.iter().find(|t| t.id == turn)
                    && let Some(model) = l.route(t.lane)
                {
                    body = body.child(label(
                        format!("Approved synthesis  ·  {}", model.name),
                        14.,
                        ACCENT,
                    ));
                }
                body = body
                    .child(
                        row()
                            .flex_wrap()
                            .child(heading(&d.title, 23.))
                            .child(spacer())
                            .when_some(l.decision_action(), |r, a| {
                                r.child(
                                    self.button(
                                        cx,
                                        "review-in-develop",
                                        "Use in Develop   F9",
                                        false,
                                        Chat(LocalAction::Develop(a)),
                                    )
                                    .aria_keyshortcuts("F9")
                                    .border_1()
                                    .border_color(rgb(EDGE)),
                                )
                            }),
                    )
                    .child(heading("Conclusion", 15.))
                    .child(label(&d.conclusion, 15., INK));
                if !d.dissent.is_empty() {
                    body = body
                        .child(heading("Disagreement", 15.))
                        .child(label(&d.dissent, 15., INK))
                }
                if let Some(details) = d.details.as_deref() {
                    body = body.child(decision_details::read(details));
                }
                if let Some(panel) = d.blind.as_deref() {
                    body = body.child(self.panel_reports(panel, window, true));
                }
                if let Some(n) = &d.deliberation {
                    body = body
                        .child(heading("Consensus & disagreement", 18.))
                        .child(self.notes_summary(n));
                }
                body=body.child(heading("Evidence",18.)).child(label("Export includes the decision, quoted text and attribution. Full source text stays in this chat.",13.,MUTED));
                body = body.child(
                    row()
                        .flex_wrap()
                        .child(button(
                            "report-preview",
                            "Preview detailed export",
                            A::PreviewReport(Format::Json, false, false),
                        ))
                        .child(label(
                            "Include timing, file ranges and hashes in a separate copy.",
                            13.,
                            MUTED,
                        )),
                );
                for c in &d.citations {
                    if let Some(t) = l.turns.iter().find(|t| t.id == c.turn) {
                        let origin = if l.unified() {
                            l.thread().unwrap().origin(t.lane).label()
                        } else if l.imported() && t.lane == 1 {
                            l.import_origin()
                        } else {
                            "Local"
                        };
                        let expanded = review.original == Some(c.turn);
                        let model = l.route(t.lane).unwrap();
                        let source = format!("{origin}   ·   {}   ·   turn {}", model.name, c.turn);
                        body = body.child(
                            card()
                                .p_4()
                                .gap_2()
                                .child(
                                    row()
                                        .flex_wrap()
                                        .child(label(source, 14., ACCENT))
                                        .child(spacer())
                                        .child(button(
                                            &format!("read-source-{}", c.turn),
                                            if expanded {
                                                "Hide source"
                                            } else {
                                                "Show source"
                                            },
                                            A::Source(c.turn),
                                        )),
                                )
                                .child(label(&c.quote, 15., INK))
                                .when(expanded, |card| {
                                    card.child(separator())
                                        .child(label(&t.prompt, 14., MUTED))
                                        .child(label(&t.answer, 15., INK))
                                        .when(!model.digest.is_empty(), |card| {
                                            card.child(label(&model.digest, 12., MUTED))
                                        })
                                }),
                        );
                    }
                }
            }
            Screen::Import {
                index,
                provider,
                name,
                answer,
            } => {
                let codex = *provider == Provider::Codex;
                bar = bar
                    .child(heading("Compare with a subscription", 15.))
                    .child(spacer())
                    .child(self.primary(cx, "import", "Create comparison", action(A::Import)));
                body=body.child(heading("Same question, separate client",22.))
                    .child(label("Only you submit the question. Check your account, limits and possible extra charges in the provider’s client first.",14.,MUTED))
                    .child(card().gap_2().p_3().child(label(&l.turns[*index].prompt,15.,INK))
                        .child(button("copy-question","Copy question",A::CopyPrompt)));
                let mut options = row().flex_wrap();
                for (title, p) in [
                    ("ChatGPT · paste", Provider::ChatGpt),
                    ("Claude · paste", Provider::Claude),
                    ("Codex · read thread", Provider::Codex),
                    ("Claude Code · read session", Provider::ClaudeCode),
                ] {
                    options = options.child(self.button(
                        cx,
                        format!("provider-{title}"),
                        title,
                        *provider == p,
                        action(A::Provider(p)),
                    ));
                }
                body = body.child(options);
                if *provider == Provider::ClaudeCode {
                    body=body.child(button("check-claude-import","Check Claude Code login",A::CheckClaude))
                        .child(label("Run formation-claude open. Ask once in Claude Code and exit. Enter the session ID shown in the terminal. Formation reads the matching question and answer offline.",14.,MUTED))
                        .child(heading("Claude Code session UUID",14.))
                        .child(views::field(name,window,cx));
                } else if codex {
                    body=body.child(button("check-import","Check Codex online",A::CheckCodex)).child(label("Run scripts/codex_profile.sh login, then scripts/codex_profile.sh open in a terminal. Ask once. Use /status for the chat ID. Formation reads that session offline and checks the prompt and sign-in type.",14.,MUTED))
                        .child(heading("Codex thread UUID",14.)).child(views::field(name,window,cx));
                } else {
                    body=body.child(label("Ask in a new chat. Paste the model name and final answer. The source is self-reported. Switching providers clears these fields.",14.,MUTED))
                        .child(heading("Model",14.)).child(views::field(name,window,cx))
                        .child(heading("Answer",14.)).child(views::field(answer,window,cx));
                }
                body=body.child(label("This creates a saved comparison with a copy of the selected local exchange. Provider context and billing are unverified.",13.,MUTED));
            }
        }
        review.controls.finish_frame();
        let mut panel = col()
            .h_full()
            .flex_1()
            .min_w_0()
            .child(bar)
            .child(separator())
            .child(
                col()
                    .id("review-scroll")
                    .track_scroll(&l.scroll)
                    .overflow_y_scroll()
                    .items_center()
                    .min_h_0()
                    .flex_1()
                    .p_5()
                    .child(body),
            );
        if let Some(text) = &l.notice {
            panel = panel.child(label(text, 14., INK).bg(rgb(PANEL)).p_3())
        }
        if l.busy() {
            panel = panel.child(
                row()
                    .p_3()
                    .child(label(
                        if matches!(review.pending, Some(Next::Synthesis)) {
                            review
                                .progress
                                .as_deref()
                                .unwrap_or("Reviewing four answers…")
                        } else {
                            "Checking…"
                        },
                        14.,
                        MUTED,
                    ))
                    .child(spacer())
                    .child(self.button(cx, "stop-check", "Stop", false, Chat(LocalAction::Stop))),
            )
        }
        panel
    }
}
