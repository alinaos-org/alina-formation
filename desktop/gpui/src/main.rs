mod assistants;
// The whole contract is shared with the worker. This window uses part of it.
#[allow(dead_code)]
#[path = "../../../local/workbench.rs"]
mod bench;
mod checklist;
#[path = "../../../local/interaction.rs"]
mod control;
#[path = "../../../local/control_socket.rs"]
mod control_socket;
mod controls;
mod decision;
mod diagram;
mod editor;
#[path = "../../../local/cloud.rs"]
mod environment;
mod local;
mod look;
mod palette;
#[path = "../../../local/protocol.rs"]
mod protocol;
mod runs;
mod shell;
mod start;
mod talk;
mod theme;
mod ui;
use local::LocalAction;
mod views;
#[cfg(test)]
mod window_tests;
use decision::Decision;
use editor::Editor;
use gpui::{Entity, Role};
mod workspace;
use theme::{Tone, rgb};
use ui::*;

use checklist::Checklist;
use gpui::{
    App, Bounds, ClipboardItem, Context, Div, FocusHandle, FontWeight, KeyDownEvent, Stateful,
    TitlebarOptions, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use std::time::Duration;
use workspace::{Status, Workspace};

const BG: Tone = Tone::Bg;
const PANEL: Tone = Tone::Panel;
const EDGE: Tone = Tone::Edge;
const INK: Tone = Tone::Ink;
const MUTED: Tone = Tone::Muted;
const ACCENT: Tone = Tone::Accent;
const ACCENT_SOFT: Tone = Tone::AccentSoft;
const GOOD: Tone = Tone::Good;
const NAMES: [&str; 3] = [
    "Workspace isolation",
    "Shared spending limits",
    "Release safeguards",
];

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Start,
    Runs,
    /// Talk with an agent while it edits a private copy.
    Talk,
    Look,
    Local,
    Home,
    Workspace,
    Apps,
    Assistants,
    Search,
    Models(usize),
    Decisions,
    About,
}
#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Context,
    Draft,
}
#[derive(Clone, Copy)]
enum Action {
    Chat(LocalAction),
    ProjectControls,
    DevelopmentRuns,
    Visit(runs::Visit),
    /// Take the words on Home to the runs page.
    Idea,
    Jump,
    Restyle(look::Change),
    ReloadLook,
    ReadStart,
    ShowNeeds,
    /// Home, with how Formation itself is doing.
    ShowHealth,
    /// Offer to go back to the last copy of the saved work, or not.
    OfferMend(bool),
    /// The owner read what is lost and still wants the copy.
    Mend,
    /// The terminal command of one need on the first page.
    CopySetup(usize),
    Example,
    Assistant(assistants::Command),
    Go(Page),
    Open(usize),
    New,
    Mode(usize),
    Choose(usize, usize),
    Sidebar,
    Project,
    Show(Option<Panel>),
    Direct,
    Source(usize),
    Preview(usize),
    Packet,
    Run,
    Retry(usize),
    Stop(usize),
    StopAll,
    CopyAnswer(usize),
    Check(usize),
    AddTests,
    Description,
    Quote(usize),
    Remove(usize),
    Clear,
    Save,
    Copy,
    Export(Option<usize>),
}

struct Desktop {
    focus: FocusHandle,
    work: Workspace,
    local: local::Local,
    assistants: assistants::Desk,
    page: Page,
    start: start::Start,
    /// What Home is asked to work on.
    idea: Entity<Editor>,
    runs: Option<Entity<runs::Panel>>,
    talk: Option<Entity<talk::Panel>>,
    palette: palette::Palette,
    /// Every font this computer has.
    fonts: Vec<String>,
    /// The scripted example is open, with its own pages in the sidebar.
    example: bool,
    panel: Option<Panel>,
    sidebar: Option<bool>,
    folded: bool,
    preview: Option<usize>,
    packet: bool,
    description: bool,
    checks: Option<Checklist>,
    selection: Option<(usize, usize, usize)>,
    selecting: bool,
    prompt: Entity<Editor>,
    note: Entity<Editor>,
    query: Entity<Editor>,
    decisions: Vec<Decision>,
    playback: Option<gpui::Task<()>>,
    message: Option<String>,
    dismiss: Option<gpui::Task<()>>,
    smoke: bool,
}

impl Desktop {
    fn new(
        page: Page,
        example: bool,
        smoke: bool,
        draft: Option<local::SubscriptionDraft>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut work = Workspace::default();
        work.preview();
        let focus = cx.focus_handle();
        let prompt = cx.new(|cx| Editor::new("Type a prompt here…", 2, 1800, cx));
        let note = cx.new(|cx| Editor::new("What did you decide, and why?", 6, 32000, cx));
        let query = cx.new(|cx| Editor::new("Find a thread…", 1, 200, cx));
        let idea = cx.new(|cx| {
            let mut e = Editor::new("Describe one improvement to a project…", 2, 2000, cx);
            e.entry(2, "What should Formation work on");
            e
        });
        for input in [&prompt, &note, &query, &idea] {
            cx.observe(input, |_, _, cx| cx.notify()).detach();
        }
        if page == Page::Workspace {
            prompt.read(cx).focus.clone().focus(window, cx)
        } else {
            focus.focus(window, cx)
        }
        window.set_rem_size(theme::rem());
        cx.observe_window_appearance(window, |_, window, cx| {
            theme::system(window.appearance(), cx)
        })
        .detach();
        // The file may have been edited while another window was in front.
        cx.observe_window_activation(window, |_, window, cx| {
            if window.is_window_active() {
                theme::reload(cx)
            }
        })
        .detach();
        let mut desktop = Self {
            focus,
            work,
            local: local::Local::new(draft, cx),
            assistants: assistants::Desk::new(
                if example {
                    Page::Workspace
                } else {
                    Page::Start
                },
                cx,
            ),
            page,
            start: start::Start::default(),
            idea,
            runs: None,
            talk: None,
            palette: palette::Palette::new(cx),
            fonts: cx.text_system().all_font_names(),
            example,
            panel: None,
            sidebar: None,
            folded: false,
            preview: None,
            packet: false,
            description: false,
            checks: Checklist::parse(checklist::SAMPLE),
            selection: None,
            selecting: false,
            prompt,
            note,
            query,
            decisions: vec![],
            playback: None,
            message: None,
            dismiss: None,
            smoke,
        };
        if page == Page::Start {
            desktop.idea.read(cx).focus.clone().focus(window, cx);
            desktop.read_start(window, cx);
        } else if page == Page::Runs {
            let panel = desktop.runs_panel(window, cx);
            panel.update(cx, |panel, cx| panel.focus(window, cx));
        } else if page == Page::Talk {
            let panel = desktop.talk_panel(window, cx);
            panel.update(cx, |panel, cx| panel.focus(window, cx));
        } else if page == Page::Local {
            let start = if std::env::args().any(|arg| arg == "--goals") {
                LocalAction::Develop(local::DevAction::GoalsHome)
            } else if std::env::args().any(|arg| arg == "--develop") {
                LocalAction::Develop(local::DevAction::Open)
            } else {
                LocalAction::List
            };
            desktop.local_action(start, window, cx);
        } else if page == Page::Assistants {
            desktop.assistants.directory.focus(window, cx);
            if std::env::args().any(|arg| arg == "--mac-lab") {
                desktop.open_mac(window, cx);
            }
        }
        desktop
    }
    /// The runs page, made when it is first needed.
    fn runs_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<runs::Panel> {
        if let Some(panel) = &self.runs {
            return panel.clone();
        }
        let project = (self.page == Page::Local).then(|| self.local.current_project());
        // The panel takes the keys when it is made. Home keeps them.
        let keep = window.focused(cx);
        let panel = cx.new(|cx| runs::Panel::new(project, window, cx));
        if let Some(keep) = keep {
            keep.focus(window, cx);
        }
        cx.observe(&panel, |_, _, cx| cx.notify()).detach();
        self.runs = Some(panel.clone());
        panel
    }
    /// The page where an agent edits live, made when it is first needed.
    fn talk_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<talk::Panel> {
        if let Some(panel) = &self.talk {
            return panel.clone();
        }
        let project = (self.page == Page::Local).then(|| self.local.current_project());
        let panel = cx.new(|cx| talk::Panel::new(project, window, cx));
        cx.observe(&panel, |_, _, cx| cx.notify()).detach();
        self.talk = Some(panel.clone());
        panel
    }
    /// Where Back and Escape lead from a page that has no closer answer.
    fn back_page(&self) -> Page {
        if self.example {
            Page::Workspace
        } else {
            Page::Start
        }
    }
    fn title(&self) -> &str {
        if self.work.question.is_empty() {
            "New thread"
        } else if self.work.question == self.work.skill().question {
            NAMES[self.work.skill]
        } else {
            self.work.question.lines().next().unwrap_or("New thread")
        }
    }
    fn can_split(&self, window: &Window) -> bool {
        window.viewport_size().width - self.side(window) >= px(978.)
    }
    fn decision(&self, cx: &App) -> Decision {
        self.work.decision(
            self.title().to_owned(),
            self.note.read(cx).value().to_owned(),
        )
    }
    fn clear_draft(&mut self, cx: &mut Context<Self>) {
        self.work.draft.clear();
        self.note.update(cx, |note, cx| note.set("", cx));
    }
    fn status(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.message = Some(text.into());
        self.dismiss = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(Duration::from_secs(4)).await;
            let _ = view.update(cx, |this, cx| {
                this.message = None;
                cx.notify()
            });
        }));
    }
    fn play(&mut self, cx: &mut Context<Self>) {
        if !self.work.busy() {
            return;
        }
        let delay = if self.work.team_running { 1200 } else { 85 };
        self.playback = Some(cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let keep = view.update(cx, |this, cx| {
                    this.work.tick();
                    cx.notify();
                    this.work.busy()
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        }));
    }
    fn act(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        use Action::*;
        let action = match action {
            DevelopmentRuns => Go(Page::Runs),
            // Back to the team that is still answering.
            Chat(LocalAction::Develop(local::DevAction::Open))
                if self.local.busy() && self.page != Page::Local =>
            {
                Go(Page::Local)
            }
            other => other,
        };
        let away = self.page != Page::Local;
        if self.local.busy()
            && !matches!(
                action,
                Chat(
                    LocalAction::Stop
                        | LocalAction::StopLane(_)
                        | LocalAction::EqualWidths
                        | LocalAction::ShowQuestion
                ) | Sidebar
                    | ProjectControls
                    | Jump
                    | Restyle(_)
                    | ReloadLook
                    // Looking elsewhere leaves an answer running.
                    | Go(Page::Runs | Page::Talk | Page::Start | Page::Look)
                    | Visit(_)
                    | Idea
            )
            && !(away && !matches!(action, Chat(_)))
        {
            return;
        }
        self.message = None;
        self.local.clear_passage();
        self.selection = None;
        self.selecting = false;
        let previous = self.page;
        let old_panel = self.panel;
        if previous == Page::Assistants && !matches!(action, Assistant(_) | Sidebar) {
            self.assistants.leave_lab(cx);
        }
        match action {
            ProjectControls => {
                controls::open(Some(cx.weak_entity()), cx);
                return;
            }
            Jump => {
                self.jump(true, window, cx);
                return;
            }
            Restyle(change) => {
                self.change_look(change, cx);
                cx.notify();
                return;
            }
            ReloadLook => {
                theme::reload(cx);
                self.fonts = cx.text_system().all_font_names();
                self.status("The files were read again.", cx);
                cx.notify();
                return;
            }
            ShowNeeds => {
                self.show_needs();
                cx.notify();
                return;
            }
            ShowHealth => {
                self.page = Page::Start;
                self.example = false;
                self.panel = None;
                self.start.all = true;
                self.read_start(window, cx);
                cx.notify();
                return;
            }
            OfferMend(on) => {
                self.offer_mend(on, window, cx);
                return;
            }
            Mend => {
                self.mend(window, cx);
                return;
            }
            Visit(_) | Idea => {
                let panel = self.runs_panel(window, cx);
                self.page = Page::Runs;
                self.example = false;
                self.panel = None;
                if let Visit(to) = action {
                    panel.update(cx, |panel, cx| panel.visit(to, window, cx));
                } else {
                    let idea = self.idea.read(cx).value().trim().to_owned();
                    panel.update(cx, |panel, cx| panel.describe(&idea, window, cx));
                    self.idea.update(cx, |e, cx| e.set("", cx));
                }
                if window.viewport_size().width <= px(shell::NARROW) {
                    self.sidebar = None;
                }
                cx.notify();
                return;
            }
            DevelopmentRuns => return,
            ReadStart => {
                self.read_start(window, cx);
                return;
            }
            CopySetup(i) => {
                if let Some(command) = self.setup_command(i) {
                    cx.write_to_clipboard(ClipboardItem::new_string(command));
                    self.message =
                        Some("Copied. Paste it into a terminal, then check again.".into());
                }
                cx.notify();
                return;
            }
            Example => {
                self.example = true;
                self.page = Page::Workspace;
            }
            Assistant(cmd) => {
                if self.page == Page::Assistants {
                    self.assistant_action(cmd, window, cx);
                    cx.notify();
                }
                return;
            }
            Chat(cmd) => {
                if matches!(cmd, LocalAction::Develop(_)) {
                    self.page = Page::Local;
                }
                self.local_action(cmd, window, cx);
                return;
            }
            Sidebar => self.sidebar = Some(!self.show_sidebar(window)),
            Project => self.folded = !self.folded,
            Go(page) => {
                if page == Page::Assistants && previous != Page::Assistants {
                    self.assistants.enter(previous);
                    if previous == Page::Local {
                        self.local.leave_for_assistants();
                    }
                }
                if page == Page::Talk {
                    self.example = false;
                    let made = self.talk.is_some();
                    let panel = self.talk_panel(window, cx);
                    if made {
                        panel.update(cx, |panel, _| panel.refresh());
                    }
                }
                self.page = page;
                if page == Page::Start {
                    self.example = false;
                    self.work.stop_all();
                    self.read_start(window, cx);
                }
                if page == Page::Runs {
                    self.example = false;
                    let made = self.runs.is_some();
                    let panel = self.runs_panel(window, cx);
                    let project = self.local.current_project();
                    if made && previous == Page::Local {
                        panel.update(cx, |panel, cx| {
                            panel.visit(runs::Visit::Project(project), window, cx)
                        });
                    }
                }
                if page == Page::Local {
                    self.work.stop_all();
                    if (previous != Page::Assistants || self.assistants.back != Page::Local)
                        && !self.local.busy()
                    {
                        self.local_action(LocalAction::List, window, cx);
                    }
                }
                if page == Page::Search {
                    self.query.update(cx, |q, cx| q.set("", cx));
                }
                if page != Page::Workspace {
                    self.panel = None;
                }
            }
            Show(panel) => {
                self.page = Page::Workspace;
                self.panel = if panel == self.panel { None } else { panel };
            }
            New | Open(_) => {
                self.work.select(if let Open(i) = action {
                    i
                } else {
                    self.work.skill
                });
                if matches!(action, New) {
                    self.work.direct = true;
                    self.work.question.clear();
                    self.work.sources.clear();
                    self.work.mode(1);
                } else {
                    self.work.preview()
                }
                self.clear_draft(cx);
                self.prompt.update(cx, |input, cx| input.set("", cx));
                self.panel = None;
                self.preview = None;
                self.packet = false;
                self.description = false;
                self.checks = Checklist::parse(checklist::SAMPLE);
                self.page = Page::Workspace;
            }
            Mode(n) => {
                if n != self.work.count {
                    self.work.mode(n);
                    self.work.preview();
                    self.panel = None;
                }
            }
            Choose(i, model) => {
                self.work.choose(i, model);
                self.work.preview();
                self.page = Page::Workspace;
            }
            Direct if !self.work.busy() => {
                self.work.direct = !self.work.direct;
                self.page = Page::Workspace;
            }
            Source(i) if !self.work.busy() => {
                let w = &mut self.work;
                let id = &w.catalog.sources[i].id;
                if w.sources.contains(id) {
                    w.sources.retain(|s| s != id)
                } else {
                    w.sources.push(id.clone())
                }
                w.draft.clear();
            }
            Packet => self.packet = !self.packet,
            Preview(i) => {
                self.preview = if self.preview == Some(i) {
                    None
                } else {
                    Some(i)
                }
            }
            Run if !self.work.busy() => {
                let prompt = self.prompt.read(cx).value().trim().to_string();
                if !prompt.is_empty() && self.work.question != prompt {
                    self.clear_draft(cx);
                    self.work.question = prompt;
                }
                self.prompt.update(cx, |p, cx| p.set("", cx));
                self.work.start();
                self.play(cx);
            }
            Retry(i) => {
                self.work.retry(i);
                self.play(cx);
            }
            Stop(i) => self.work.stop(i),
            StopAll => self.work.stop_all(),
            CopyAnswer(i) => {
                let answer = &self.work.skill().answers[i];
                let text = format!(
                    "{}\n\n{}\n\n{}",
                    answer.title, self.work.lanes[i].text, answer.note
                );
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.status("Response copied", cx);
            }
            Check(i) => {
                if let Some(c) = &mut self.checks {
                    c.items[i].1 = !c.items[i].1
                }
            }
            Description => self.description = !self.description,
            AddTests => {
                if let Some(c) = &self.checks {
                    let mut note = self.note.read(cx).value().to_owned();
                    for (item, selected) in &c.items {
                        let line = format!("- {item}");
                        if *selected && !note.lines().any(|s| s == line) {
                            if !note.is_empty() {
                                note.push('\n')
                            }
                            note.push_str(&line)
                        }
                    }
                    self.note.update(cx, |editor, cx| editor.set(&note, cx));
                    self.panel = Some(Panel::Draft);
                }
            }
            Quote(i) => {
                if let Some(excerpt) = self.work.excerpt(i) {
                    if !self.work.draft.contains(&excerpt) {
                        self.work.draft.push(excerpt)
                    }
                    self.panel = Some(Panel::Draft);
                }
            }
            Remove(i) => {
                self.work.draft.remove(i);
            }
            Clear => self.clear_draft(cx),
            Copy => {
                cx.write_to_clipboard(ClipboardItem::new_string(self.decision(cx).markdown()));
                self.status("Markdown copied", cx);
            }
            Save => {
                let decision = self.decision(cx);
                if !decision.excerpts.is_empty() || !decision.note.trim().is_empty() {
                    self.decisions.insert(0, decision);
                    self.clear_draft(cx);
                    self.panel = None;
                    self.status("Saved in Decisions for this session", cx);
                }
            }
            Export(index) => {
                let current = self.decision(cx);
                let decision = index.map_or(&current, |i| &self.decisions[i]);
                let result = std::env::home_dir()
                    .ok_or_else(|| std::io::Error::other("No home directory"))
                    .and_then(|home| decision.export(&home.join("Downloads")));
                self.status(
                    match result {
                        Ok(path) => format!("Saved {}", path.display()),
                        Err(err) => format!("Export failed · {err}"),
                    },
                    cx,
                );
            }
            Source(_) | Direct | Run => {}
        }
        if !self.work.busy() {
            self.playback = None;
        }
        if self.page != previous
            || self.panel != old_panel
            || matches!(
                action,
                Open(_) | New | Run | Mode(_) | StopAll | Quote(_) | AddTests
            )
        {
            if window.viewport_size().width <= px(shell::NARROW) {
                self.sidebar = None;
            }
            if self.page == Page::Runs {
                self.runs_panel(window, cx)
                    .update(cx, |panel, cx| panel.focus(window, cx));
                cx.notify();
                return;
            }
            if self.page == Page::Talk {
                self.talk_panel(window, cx)
                    .update(cx, |panel, cx| panel.focus(window, cx));
                cx.notify();
                return;
            }
            let focus = match self.page {
                Page::Start => &self.idea.read(cx).focus,
                Page::Search => &self.query.read(cx).focus,
                Page::Assistants => &self.assistants.directory,
                Page::Workspace if self.panel == Some(Panel::Draft) => &self.note.read(cx).focus,
                Page::Workspace
                    if self.panel == Some(Panel::Context) && !self.can_split(window) =>
                {
                    &self.focus
                }
                Page::Workspace => &self.prompt.read(cx).focus,
                _ => &self.focus,
            };
            focus.clone().focus(window, cx);
        }
        cx.notify();
    }
    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        use Action::*;
        let k = &e.keystroke;
        if self.jumping() || (k.key == "f1" && k.modifiers == Default::default()) {
            let used = if self.jumping() {
                self.jump_key(e, window, cx)
            } else {
                self.jump(true, window, cx);
                true
            };
            if used {
                window.prevent_default();
                cx.stop_propagation();
            }
            return;
        }
        if self.page == Page::Local && self.local.developing() {
            if k.key == "g" && k.modifiers.control && k.modifiers.shift && !e.is_held {
                controls::open(Some(cx.weak_entity()), cx);
                window.prevent_default();
                cx.stop_propagation();
                return;
            }
            if k.key == "u" && k.modifiers.control && k.modifiers.shift && !e.is_held {
                self.act(DevelopmentRuns, window, cx);
                window.prevent_default();
                cx.stop_propagation();
                return;
            }
            self.development_key(e, window, cx);
            return;
        }
        if self.page == Page::Local
            && k.modifiers == Default::default()
            && k.key == "f9"
            && let Some(action) = self.local.decision_action()
        {
            self.local_action(LocalAction::Develop(action), window, cx);
            window.prevent_default();
            cx.stop_propagation();
            return;
        }
        let workspace = self.page == Page::Workspace;
        if self.page == Page::Assistants
            && k.modifiers == Default::default()
            && self.assistants.page_key(&k.key, window, cx)
        {
            window.prevent_default();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.page == Page::Local && self.passage_shortcut(e, window, cx) {
            window.prevent_default();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.page == Page::Local
            && k.modifiers == Default::default()
            && self.local.page_review(&k.key)
        {
            window.prevent_default();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.page == Page::Local && self.comparison_shortcut(e, window, cx) {
            window.prevent_default();
            cx.stop_propagation();
            return;
        }
        let action = if k.modifiers.control || k.modifiers.platform {
            match k.key.as_str() {
                "w" | "q" => {
                    window.remove_window();
                    return;
                }
                "0" => Go(Page::Start),
                "1" if !self.example => Go(Page::Start),
                "2" if !self.example => DevelopmentRuns,
                "3" if !self.example => ProjectControls,
                "1" => Go(Page::Home),
                "2" => Go(Page::Workspace),
                "3" => Go(Page::Apps),
                "c" if self.focus.is_focused(window) && self.selection.is_some() => {
                    if let Some((i, a, b)) = self.selection
                        && a != b
                        && let Some(text) = self.work.lanes[i].text.get(a.min(b)..a.max(b))
                    {
                        cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
                    }
                    return;
                }
                "4" => Go(Page::Local),
                "6" => Chat(LocalAction::Develop(local::DevAction::Open)),
                "5" => Go(Page::Assistants),
                "7" => Go(Page::Talk),
                "enter" if self.page == Page::Assistants => Assistant(assistants::Command::Review),
                "enter" if self.page == Page::Local && self.local.previewing() => {
                    Chat(LocalAction::SendSnapshot)
                }
                "e" if self.page == Page::Local && !self.local.dismissible() => {
                    Chat(LocalAction::ToggleSerial)
                }
                "u" if self.page == Page::Local => Chat(LocalAction::Form(local::Form::Source)),
                "r" if self.page == Page::Local && !self.local.composing() => {
                    Chat(LocalAction::Refresh)
                }
                "n" if self.page == Page::Local => Chat(LocalAction::List),
                // The rest of these belong to the example.
                "n" | "k" if !self.example && self.page != Page::Local => Go(Page::Local),
                "h" | "d" | "i" if !self.example && self.page != Page::Local => return,
                "n" => New,
                "k" if self.page == Page::Local => Chat(LocalAction::Form(local::Form::Search)),
                "k" => Go(Page::Search),
                "l" if self.page == Page::Local => {
                    Chat(LocalAction::Review(local::ReviewAction::Live))
                }
                "home" | "end" | "pageup" | "pagedown"
                    if self.page == Page::Local && self.local.browsing_lists() =>
                {
                    use local::LibraryMove;
                    Chat(LocalAction::MoveList(match k.key.as_str() {
                        "home" => LibraryMove::First,
                        "end" => LibraryMove::Last,
                        "pageup" => LibraryMove::Previous,
                        _ => LibraryMove::Next,
                    }))
                }
                "p" if self.page == Page::Local => Chat(LocalAction::Review(
                    local::ReviewAction::Scores(None, protocol::ScorePeriod::All),
                )),
                "j" if self.page == Page::Local => {
                    Chat(LocalAction::Review(local::ReviewAction::ChooseThree))
                }
                "h" if self.page == Page::Local => {
                    Chat(LocalAction::Review(local::ReviewAction::Index))
                }
                "g" if self.page == Page::Local => Chat(LocalAction::Review(
                    local::ReviewAction::Synthesis(local::SynthesisStep::Open),
                )),
                "i" if self.page == Page::Local => {
                    Chat(LocalAction::Review(local::ReviewAction::Consensus))
                }
                "d" if self.page == Page::Local => {
                    Chat(LocalAction::Review(local::ReviewAction::Edit))
                }
                "s" if self.page == Page::Local => {
                    Chat(LocalAction::Review(local::ReviewAction::Save))
                }
                "h" => Go(Page::Decisions),
                "d" => Show(Some(Panel::Draft)),
                "i" => Show(Some(Panel::Context)),
                "b" => Sidebar,
                "s" if self.panel == Some(Panel::Draft) => Save,
                "e" if self.page == Page::Decisions && !self.decisions.is_empty() => {
                    Export(Some(0))
                }
                "enter" if workspace => Run,
                _ => return,
            }
        } else if k.modifiers.alt && !workspace {
            // On the runs page Control and a digit open a run.
            match k.key.as_str() {
                "1" => Go(Page::Start),
                "2" => DevelopmentRuns,
                "3" => ProjectControls,
                "4" => Go(Page::Local),
                "5" => Go(Page::Assistants),
                "6" => Chat(LocalAction::Develop(local::DevAction::Open)),
                "7" => Go(Page::Talk),
                _ => return,
            }
        } else if k.modifiers.alt {
            match k.key.as_str() {
                "1" => Mode(1),
                "2" => Mode(2),
                "3" => Mode(3),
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
                "escape" if self.page == Page::Local && self.local.busy() => {
                    Chat(LocalAction::Stop)
                }
                "escape" if self.page == Page::Local && self.local.dismissible() => {
                    Chat(LocalAction::Cancel)
                }
                "enter"
                    if self.page == Page::Local
                        && self.local.field.read(cx).focus.is_focused(window) =>
                {
                    Chat(LocalAction::Apply)
                }
                "escape" if self.page == Page::Local && self.local.composing() => {
                    Chat(LocalAction::List)
                }
                "enter"
                    if self.page == Page::Local
                        && self.local.input.read(cx).focus.is_focused(window) =>
                {
                    Chat(LocalAction::Send)
                }
                "escape" if self.page == Page::Assistants => self.assistants.escape(),
                "f5" if self.page == Page::Start => ReadStart,
                "escape" if self.page == Page::Start && self.start.mending => OfferMend(false),
                "escape" if self.page == Page::Start => return,
                "enter"
                    if self.page == Page::Start && self.idea.read(cx).focus.is_focused(window) =>
                {
                    Idea
                }
                "escape" if !workspace => Go(self.back_page()),
                "escape" if self.panel.is_some() => Show(None),
                "escape" => StopAll,
                "enter"
                    if self.page == Page::Search
                        && self.query.read(cx).focus.is_focused(window) =>
                {
                    let Some(i) = self.matches(cx).next() else {
                        return;
                    };
                    Open(i)
                }
                "enter" if workspace && self.prompt.read(cx).focus.is_focused(window) => Run,
                _ => return,
            }
        };
        window.prevent_default();
        cx.stop_propagation();
        self.act(action, window, cx);
    }
    fn matches(&self, cx: &App) -> impl Iterator<Item = usize> + use<> {
        let q = self.query.read(cx).value().trim().to_lowercase();
        (0..NAMES.len()).filter(move |&i| NAMES[i].to_lowercase().contains(&q))
    }
}
const HELP: &str = "\
Formation by Alina

Use: formation-desktop [option]

With no option the window opens on Home, which shows what is ready.

  --runs           Take an improvement to a tested branch
  --edit           Talk with an agent while it edits a private copy
  --local          Saved conversations and decisions
  --develop        Develop with a team
  --goals          Project goals
  --controls       Private project controls for voice and glasses
  --subscriptions  Compare your subscriptions
  --assistants     Personal assistants
  --grok-build     Grok Build
  --mac-lab        Mac lab
  --appearance     Themes, text size and other choices of look
  --demo           The scripted example. It never touches your work
  --help           Show this list
  --version        Show the version

For use without a display, see formation-local --help.
To connect Claude Code, run formation-claude connect.";

/// Options a person can type, and those only a launcher or a test uses.
const OPTIONS: [&str; 19] = [
    "--runs",
    "--edit",
    "--local",
    "--live",
    "--develop",
    "--goals",
    "--controls",
    "--subscriptions",
    "--subscription-draft",
    "--assistants",
    "--grok-build",
    "--mac-lab",
    "--appearance",
    "--demo",
    "--home",
    "--apps",
    "--smoke",
    "--transcribe-pcm",
    "--speak",
];

fn main() {
    // Before anything that needs a display.
    if let [only] = &std::env::args_os().skip(1).collect::<Vec<_>>()[..] {
        if only == "--help" || only == "-h" {
            println!("{HELP}");
            return;
        }
        if only == "--version" || only == "-V" {
            println!("formation-desktop {}", env!("CARGO_PKG_VERSION"));
            return;
        }
    }
    if std::env::args_os()
        .skip(1)
        .any(|arg| !OPTIONS.iter().any(|known| arg == *known))
    {
        eprintln!("Formation does not know that option. See formation-desktop --help.");
        std::process::exit(2);
    }
    if std::env::args_os().any(|arg| arg == "--transcribe-pcm") {
        if std::env::args_os().len() != 2 || controls::voice::transcribe().is_err() {
            eprintln!(
                "Use the voice build with a short 16 kHz mono PCM input and a private output pipe."
            );
            std::process::exit(2);
        }
        return;
    }
    if std::env::args_os().any(|arg| arg == "--speak") {
        if std::env::args_os().len() != 2 || !controls::speech::supported() {
            eprintln!("This Formation has no local voice. Its voice package has one.");
            std::process::exit(2);
        }
        if controls::speech::speak().is_err() {
            eprintln!("Nothing more was read. Pipe in a short text and check the sound output.");
            std::process::exit(1);
        }
        return;
    }
    // The Linux package enables only the Wayland backend. Without a display,
    // GPUI can enter a headless event loop which never renders the smoke frame.
    if cfg!(target_os = "linux")
        && ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"]
            .iter()
            .all(|key| std::env::var_os(key).is_none_or(|v| v.is_empty()))
    {
        eprintln!(
            "Formation Desktop requires a Wayland session. Use formation-local for headless operations."
        );
        std::process::exit(1);
    }
    let args: Vec<_> = std::env::args().collect();
    let controls = args.iter().any(|s| s == "--controls");
    if controls && args.len() != 2 {
        eprintln!("Use --controls alone to open locked project controls.");
        std::process::exit(2);
    }
    let runs = args.iter().any(|s| s == "--runs");
    if runs && args.len() != 2 {
        eprintln!("Use --runs alone to open development runs.");
        std::process::exit(2);
    }
    let edit = args.iter().any(|s| s == "--edit");
    if edit && args.len() != 2 {
        eprintln!("Use --edit alone to edit live with an agent.");
        std::process::exit(2);
    }
    let smoke = args.iter().any(|s| s == "--smoke");
    // The scripted example, with fixed responses and no worker.
    let example = smoke
        || args
            .iter()
            .any(|s| s == "--demo" || s == "--home" || s == "--apps");
    // A menu action has no input file, prompt, permission or account selection.
    let subscriptions = args.iter().any(|s| s == "--subscriptions");
    let develop = args.iter().any(|s| s == "--develop" || s == "--goals");
    if develop && args.len() != 2 {
        eprintln!("Use --develop or --goals alone to open your development workspace.");
        std::process::exit(2);
    }
    if subscriptions && args.len() != 2 {
        eprintln!("Use --subscriptions alone to open a blank comparison.");
        std::process::exit(2);
    }
    let draft = if args.iter().any(|s| s == "--subscription-draft") {
        use std::io::IsTerminal;
        if args.len() != 2 || std::io::stdin().is_terminal() {
            eprintln!("Use --subscription-draft alone with a JSON draft on standard input.");
            std::process::exit(2);
        }
        Some(
            local::SubscriptionDraft::read(std::io::stdin().lock()).unwrap_or_else(|reason| {
                eprintln!("{reason}");
                std::process::exit(2);
            }),
        )
    } else {
        None
    };
    let page = if develop
        || subscriptions
        || draft.is_some()
        || args.iter().any(|s| s == "--local" || s == "--live")
    {
        Page::Local
    } else if args
        .iter()
        .any(|s| s == "--assistants" || s == "--grok-build" || s == "--mac-lab")
    {
        Page::Assistants
    } else if args.iter().any(|s| s == "--home") {
        Page::Home
    } else if args.iter().any(|s| s == "--apps") {
        Page::Apps
    } else if runs {
        Page::Runs
    } else if edit {
        Page::Talk
    } else if args.iter().any(|s| s == "--appearance") {
        Page::Look
    } else if example {
        Page::Workspace
    } else {
        Page::Start
    };
    gpui_platform::application()
        .with_assets(ui::Assets)
        .run(move |cx: &mut App| {
            theme::start(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            if controls {
                controls::open(None, cx);
                cx.activate(true);
                return;
            }
            let bounds = Bounds::centered(None, size(px(1440.), px(940.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Formation by Alina".into()),
                        ..Default::default()
                    }),
                    app_id: Some("dev.alina.formation.gpui".into()),
                    window_min_size: Some(size(px(390.), px(520.))),
                    ..Default::default()
                },
                move |window, cx| {
                    cx.new(|cx| Desktop::new(page, example, smoke, draft, window, cx))
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
