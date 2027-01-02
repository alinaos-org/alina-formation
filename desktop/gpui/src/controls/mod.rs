//! Native owner surface. The same broker also works without GPUI.
mod client;
mod messages;
pub(crate) mod speech;
mod view;
pub(crate) mod voice;
#[cfg(test)]
mod window_tests;
use super::{control::*, control_socket as wire, *};
use client::Client;
use std::io;

pub(super) fn open(parent: Option<gpui::WeakEntity<Desktop>>, cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(900.), px(780.)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Formation · Project controls".into()),
                ..Default::default()
            }),
            app_id: Some("dev.alina.formation.gpui".into()),
            window_min_size: Some(size(px(390.), px(520.))),
            ..Default::default()
        },
        |window, cx| cx.new(|cx| Panel::new(parent, window, cx)),
    )
    .detach_and_log_err(cx);
}

#[derive(Clone, Copy)]
enum Tap {
    Surface(Surface),
    Access(Access),
    Start,
    Ask(&'static str),
    Pick(usize),
    Edit(&'static str),
    Correct,
    Submit,
    Approve,
    Clear,
    Lock,
    Stop,
    Read,
    Help,
    Dictate,
    /// Read results aloud in this session, or stop.
    Aloud,
}

/// One result as words, for a screen reader and the local voice.
fn said(card: &Card) -> String {
    let mut said = card.title.clone();
    for item in &card.fields {
        said.push_str(&format!(". {}. {}.", item.label, item.text));
    }
    said.push_str(&format!(" {}", card.note));
    said
}

struct Panel {
    parent: Option<gpui::WeakEntity<Desktop>>,
    root: FocusHandle,
    result: FocusHandle,
    scroll: gpui::ScrollHandle,
    correcting: bool,
    editor: Entity<Editor>,
    surface: Surface,
    access: Access,
    connection: Option<Client>,
    state: Option<State>,
    view: Option<Card>,
    seal: Option<String>,
    reviewed: String,
    saving: bool,
    status: String,
    help: bool,
    voice: Option<voice::Job>,
    voice_prefix: &'static str,
    /// Off at first and again after every lock.
    aloud: bool,
    reader: Option<speech::Job>,
    generation: u64,
    deadline: u64,
}

impl Panel {
    fn new(
        parent: Option<gpui::WeakEntity<Desktop>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let root = cx.focus_handle();
        root.focus(window, cx);
        let editor = cx.new(|cx| {
            let mut e = Editor::new("Ask about a goal or give a short instruction…", 2, 960, cx);
            e.entry(2, "Project command");
            e
        });
        cx.observe(&editor, |_, _, cx| cx.notify()).detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() && this.connection.is_some() {
                this.end(Reason::Locked, Host::Lock, window, cx);
            }
        })
        .detach();
        cx.observe_window_visibility(window, |this, visibility, window, cx| {
            if !visibility.is_visible() && this.connection.is_some() {
                this.end(Reason::OutputLost, Host::OutputLost, window, cx);
            }
        })
        .detach();
        Self {
            parent,
            root,
            result: cx.focus_handle(),
            scroll: gpui::ScrollHandle::default(),
            correcting: false,
            editor,
            surface: Surface::Desktop,
            access: Access::Inspect,
            connection: None,
            state: None,
            view: None,
            seal: None,
            reviewed: String::new(),
            saving: false,
            status: String::new(),
            help: false,
            voice: None,
            voice_prefix: "",
            aloud: false,
            reader: None,
            generation: 0,
            deadline: 0,
        }
    }
    /// Read the result on screen, if the owner turned that on.
    fn read_aloud(&mut self) {
        self.reader = None;
        let Some(card) = self.view.as_ref().filter(|_| self.aloud) else {
            return;
        };
        let mut text = said(card);
        if self.seal.is_some() {
            text.push_str(" Confirm or cancel.");
        }
        match speech::Job::start(&text) {
            Ok(job) => self.reader = Some(job),
            Err(_) => self.silence("No sound output can be used. Reading aloud is off."),
        }
    }
    fn silence(&mut self, why: &str) {
        self.reader = None;
        self.aloud = false;
        self.status = why.into();
    }
    fn busy(&self) -> bool {
        self.connection.as_ref().is_some_and(Client::busy)
    }
    fn reset(&mut self, cx: &mut Context<Self>) {
        self.seal = None;
        self.correcting = false;
        self.scroll.set_offset(Default::default());
        self.view = None;
        self.reviewed.clear();
        self.voice = None;
        self.reader = None;
        self.voice_prefix = "";
        self.editor.update(cx, |e, cx| e.set("", cx));
        self.help = false;
        self.deadline = 0;
    }
    fn end(&mut self, reason: Reason, op: Host, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(mut c) = self.connection.take() {
            c.end(op);
        }
        self.generation += 1;
        self.aloud = false;
        self.state = None;
        self.reset(cx);
        self.status = if self.saving { Reason::Unknown } else { reason }
            .message()
            .into();
        self.saving = false;
        self.access = Access::Inspect;
        // The active editor or result is removed on lock. Keep a valid focus
        // target for keyboard re-entry even when locking due to a blur.
        self.root.focus(window, cx);
        cx.notify();
    }
    fn start(&mut self, window: &Window, cx: &mut Context<Self>) -> io::Result<()> {
        self.connection = Some(Client::start()?);
        self.status = "Opening private session…".into();
        self.generation += 1;
        let generation = self.generation;
        cx.spawn_in(window, async move |view, cx| {
            let mut delay = 15;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let active = view.update_in(cx, |this, window, cx| {
                    if this.connection.is_none() || this.generation != generation {
                        return None;
                    }
                    if !window.is_window_active() || !window.visibility().is_visible() {
                        this.end(Reason::Locked, Host::Lock, window, cx);
                        return None;
                    }
                    if this.poll(window, cx).is_err() {
                        this.end(Reason::Unavailable, Host::OutputLost, window, cx);
                        return None;
                    }
                    this.connection
                        .as_ref()
                        .map(|c| if c.busy() { 15 } else { 100 })
                });
                let Ok(Some(next)) = active else {
                    break;
                };
                delay = next;
            }
        })
        .detach();
        Ok(())
    }
    fn poll(&mut self, window: &mut Window, cx: &mut Context<Self>) -> io::Result<()> {
        let now = wire::millis()?;
        if self.deadline > 0 && now >= self.deadline {
            self.reset(cx);
            self.status = "Private result cleared.".into();
            self.editor.read(cx).focus.clone().focus(window, cx);
            cx.notify();
        }
        match self.reader.as_mut().map(speech::Job::check) {
            Some(Ok(true)) => self.reader = None,
            Some(Err(_)) => {
                self.silence("The sound output was lost or cannot be used. Reading aloud is off.");
                cx.notify();
            }
            _ => {}
        }
        let Some(c) = self.connection.as_mut() else {
            return Ok(());
        };
        let Some(event) = c.read()? else {
            if let Some(job) = self.voice.as_mut() {
                let recording = job.listening;
                match job.check() {
                    Ok(Some(text)) => {
                        self.voice = None;
                        let text = format!("{}{}", self.voice_prefix, text);
                        self.voice_prefix = "";
                        self.editor.update(cx, |e, cx| e.set(&text, cx));
                        self.editor.read(cx).focus.clone().focus(window, cx);
                        self.status =
                            "Microphone off. Check the transcript, then choose Review.".into();
                        self.deadline = now + PREVIEW_SECONDS * 1000;
                        cx.notify();
                    }
                    Ok(None) if recording && !job.listening => {
                        self.status = "Microphone off. Transcribing locally…".into();
                        cx.notify();
                    }
                    Err(_) => {
                        self.voice = None;
                        self.status =
                            "No usable speech. Recording discarded. Try again or use text.".into();
                        cx.notify();
                    }
                    _ => {}
                }
            }
            return Ok(());
        };
        match event {
            Reply::Hello => c.owner(Host::Open {
                surface: self.surface,
                access: self.access,
                private_output: true,
                house: House::Personal,
                idle_seconds: MAX_IDLE_SECONDS,
            })?,
            Reply::Opened { state } => {
                self.state = Some(state);
                self.status = "Private session open.".into();
                self.editor.read(cx).focus.clone().focus(window, cx);
            }
            Reply::Ready { ticket } => {
                // This local display is qualified only while the window is active.
                c.owner(Host::Present { ticket })?;
            }
            Reply::View {
                card,
                seal,
                expires_at_ms,
            } => {
                if expires_at_ms <= now {
                    self.reset(cx);
                    self.status = "Review expired. Start again.".into();
                    self.editor.read(cx).focus.clone().focus(window, cx);
                    cx.notify();
                    return Ok(());
                }
                if seal.is_none() {
                    self.reviewed.clear();
                }
                self.status = if seal.is_some() {
                    "Review the exact change before confirming."
                } else {
                    "Private result"
                }
                .into();
                self.seal = seal;
                self.view = Some(card);
                self.deadline = expires_at_ms;
                self.read_aloud();
                self.result.focus(window, cx);
            }
            Reply::Saved {
                state, operation, ..
            } => {
                self.saving = false;
                self.reset(cx);
                self.state = Some(state);
                // Invalidate the opener's cached review without discarding
                // an unsaved draft or sharing the new content between windows.
                if let Some(parent) = &self.parent {
                    let _ = parent.update(cx, |desktop, cx| {
                        desktop.local.project_controls_saved(&operation);
                        cx.notify();
                    });
                }
                self.status = match operation.as_str() {
                    "pause" => "Guidance paused. Running work was left alone.",
                    "open" => "Project opened.",
                    "create" => "Project created and selected.",
                    "rename" => "Project renamed.",
                    "choose" | "add" => "Goal selected for new handoffs.",
                    _ => "Saved locally. Use Last change to check the receipt.",
                }
                .into();
                self.editor.read(cx).focus.clone().focus(window, cx);
            }
            Reply::StopRequested
            | Reply::ResumeRequested
            | Reply::DeliverRequested
            | Reply::RefreshRequested
            | Reply::ApproveRequested
            | Reply::LeaveRequested
            | Reply::KeepRequested
            | Reply::RepeatRequested
            | Reply::WorkRequested
            | Reply::TalkRequested
            | Reply::QuestionRequested
            | Reply::NoRun => {
                self.saving = false;
                self.reset(cx);
                self.editor.read(cx).focus.clone().focus(window, cx);
                // The same answers serve a stream and a development run, and
                // none of them reports that work ended or continued.
                self.status = match event {
                    Reply::StopRequested => {
                        "Stop requested. What ended, remote shutdown and billing are unconfirmed."
                    }
                    Reply::ResumeRequested => {
                        "Resume requested. Ask for the run status to see how far it gets."
                    }
                    Reply::DeliverRequested => {
                        "Branch requested. Ask for the run status, or read the result again, to see its name."
                    }
                    Reply::RefreshRequested => {
                        "Asked to bring that up to date. Ask for the run status to see whether it passes on your newest commit."
                    }
                    Reply::LeaveRequested => {
                        "Asked to leave that out. Ask for the run status, or read the result again, to see whether the others pass without it."
                    }
                    Reply::KeepRequested => {
                        "Asked to keep that change instead. Ask for the run status, or read the result again, to see it."
                    }
                    Reply::ApproveRequested => {
                        "Parts approved. Ask for the run status to see the first one start."
                    }
                    Reply::WorkRequested => {
                        "New work requested. Ask for the run status to see how far it gets."
                    }
                    Reply::TalkRequested => {
                        "Requested. Ask for the agent status to see how far it gets."
                    }
                    Reply::QuestionRequested => {
                        "Asked. Say read the answer about the result to hear what it says."
                    }
                    Reply::RepeatRequested => {
                        "Repeated work requested. Ask for the run status to see how far it gets."
                    }
                    _ => "Nothing reachable to stop, resume or put on a branch. External work and billing are unconfirmed.",
                }
                .into();
            }
            Reply::Rejected { reason } => {
                self.saving = false;
                let retry = matches!(
                    reason,
                    Reason::Ambiguous
                        | Reason::Missing
                        | Reason::Duplicate
                        | Reason::Unchanged
                        | Reason::Busy
                )
                .then(|| std::mem::take(&mut self.reviewed));
                self.reset(cx);
                if let Some(text) = retry.filter(|t| !t.is_empty()) {
                    self.editor.update(cx, |e, cx| e.set(&text, cx));
                    self.deadline = now + PREVIEW_SECONDS * 1000;
                }
                self.status = reason.message().into();
                self.editor.read(cx).focus.clone().focus(window, cx);
            }
            Reply::Cleared => {
                // A delayed expiration for an older read must not wipe a new
                // recording, command or pending request.
                if !c.busy() {
                    if self.correcting {
                        let prior = std::mem::take(&mut self.reviewed);
                        self.reset(cx);
                        self.editor.update(cx, |e, cx| e.set(&prior, cx));
                        self.deadline = now + PREVIEW_SECONDS * 1000;
                        self.status = "Edit the command and review it again.".into();
                    } else if self.view.is_some() {
                        self.reset(cx);
                        self.status = "Private result cleared.".into();
                    }
                    if self.voice.is_none() {
                        self.editor.read(cx).focus.clone().focus(window, cx);
                    }
                }
            }
            Reply::Closed { reason } => {
                self.end(reason, Host::Revoke, window, cx);
            }
        }
        cx.notify();
        Ok(())
    }
    fn act(&mut self, tap: Tap, window: &mut Window, cx: &mut Context<Self>) {
        if !window.is_window_active() || !window.visibility().is_visible() {
            return;
        }
        if self.handle(tap, window, cx).is_err() {
            self.end(Reason::Unavailable, Host::OutputLost, window, cx);
        }
        // The input field is removed while a request or recorder is active.
        // Keep the window's command handler reachable (in particular Escape).
        if self.busy() || self.voice.is_some() || self.connection.is_none() {
            self.root.focus(window, cx);
        }
        cx.notify();
    }
    fn prefix(&self, cx: &Context<Self>) -> &'static str {
        let value = self.editor.read(cx).value();
        [
            "New project ",
            "Open project ",
            "Rename project ",
            "Set goal ",
            "Set verification ",
            "Set feedback ",
            "New goal ",
        ]
        .into_iter()
        .find(|prefix| *prefix == value)
        .unwrap_or("")
    }
    fn handle(&mut self, tap: Tap, window: &mut Window, cx: &mut Context<Self>) -> io::Result<()> {
        use Tap::*;
        if self.connection.is_none() {
            match tap {
                Surface(s) => self.surface = s,
                Access(a) => self.access = a,
                Start => self.start(window, cx)?,
                _ => {}
            }
            return Ok(());
        }
        if matches!(tap, Lock) || (matches!(tap, Clear) && self.busy()) {
            self.end(Reason::Revoked, Host::Revoke, window, cx);
            return Ok(());
        }
        if self.state.is_none() || self.busy() {
            return Ok(());
        }
        if self.deadline > 0 && wire::millis()? >= self.deadline {
            self.reset(cx);
            self.status = "Review expired. Start again.".into();
            return Ok(());
        }
        if self.voice.is_some() && !matches!(tap, Dictate | Clear | Stop) {
            return Ok(());
        }
        match tap {
            Dictate if voice::supported() && self.surface != control::Surface::Desktop => {
                if let Some(job) = self.voice.as_mut() {
                    if job.finish().is_err() {
                        self.voice = None;
                        self.status = "Recording discarded. Check the input or use text.".into();
                    } else {
                        self.status = "Microphone off. Transcribing locally…".into();
                    }
                } else {
                    if self.view.is_some() {
                        // Retiring a review is separate from starting new input.
                        self.connection.as_mut().unwrap().owner(Host::Cancel)?;
                    }
                    let prefix = self.prefix(cx);
                    self.reset(cx);
                    self.voice_prefix = prefix;
                    match voice::Job::start() {
                        Ok(job) => {
                            self.voice = Some(job);
                            self.status =
                                "Microphone on · Listening for up to 8 seconds. Esc discards."
                                    .into();
                        }
                        Err(_) => {
                            self.status =
                                "Microphone unavailable. Check the local input or use text.".into()
                        }
                    }
                }
            }
            Pick(index) if self.seal.is_none() => {
                let Some(intent) = self
                    .view
                    .as_ref()
                    .and_then(|v| v.fields.get(index))
                    .and_then(|p| p.pick.clone())
                else {
                    return Ok(());
                };
                let description = match &intent {
                    Intent::Choose { number } => format!("Choose goal {number}"),
                    Intent::Open { name } => format!("Open project {name}"),
                    Intent::ReadResult { number } => format!("Read result {number}"),
                    Intent::DeliverResult { number } => {
                        format!("Put result {number} on a branch")
                    }
                    Intent::RefreshResult { number } => {
                        format!("Bring result {number} up to date")
                    }
                    Intent::RefreshAll => "Bring the results up to date".into(),
                    Intent::LeaveOut {
                        improvement,
                        result: Some(number),
                    } => format!("Leave improvement {improvement} out of result {number}"),
                    Intent::KeepChange {
                        model,
                        result: Some(number),
                    } => format!("Keep the change by model {model} of result {number}"),
                    Intent::ReadAnswer { page } => format!("Answer page {page}"),
                    Intent::Projects { .. }
                    | Intent::Goals { .. }
                    | Intent::Results { .. }
                    | Intent::Find { .. } => String::new(),
                    _ => return Ok(()),
                };
                self.reset(cx);
                self.reviewed = description;
                self.status = "Checking current selection…".into();
                self.connection
                    .as_mut()
                    .unwrap()
                    .intent(self.state.as_ref().unwrap(), intent)?;
            }
            Submit | Ask(_) => {
                let text = if let Ask(t) = tap {
                    t.to_owned()
                } else {
                    self.editor.read(cx).value().to_owned()
                };
                if text.trim().is_empty() {
                    return Ok(());
                }
                self.reset(cx);
                self.reviewed = text.clone();
                self.status = "Checking current project…".into();
                self.connection
                    .as_mut()
                    .unwrap()
                    .intent(self.state.as_ref().unwrap(), Intent::Transcript { text })?;
            }
            Edit(prefix) => {
                self.reset(cx);
                self.status = "Finish the command, then choose Review.".into();
                self.editor.update(cx, |e, cx| e.set(prefix, cx));
                self.editor.read(cx).focus.clone().focus(window, cx);
            }
            Correct if self.seal.is_some() && !self.reviewed.is_empty() => {
                let prior = std::mem::take(&mut self.reviewed);
                self.reset(cx);
                self.correcting = true;
                self.reviewed = prior;
                self.status = "Discarding the previous review…".into();
                self.connection.as_mut().unwrap().owner(Host::Cancel)?;
            }
            Approve if self.seal.is_some() && self.editor.read(cx).value().is_empty() => {
                let seal = self.seal.take().unwrap();
                self.reset(cx);
                self.saving = true;
                self.status = "Checking the reviewed version…".into();
                self.connection
                    .as_mut()
                    .unwrap()
                    .owner(Host::Confirm { seal })?;
            }
            Clear => {
                self.reset(cx);
                self.status = "Discarded. No change.".into();
                self.connection.as_mut().unwrap().owner(Host::Cancel)?;
            }
            Stop if self.access != control::Access::Inspect => {
                self.reset(cx);
                self.connection.as_mut().unwrap().owner(Host::StopWork)?;
            }
            Aloud if speech::supported() => {
                if self.aloud {
                    self.silence("Reading aloud is off.");
                } else {
                    self.aloud = true;
                    self.status =
                        "Results are read aloud on this computer's sound output until you lock."
                            .into();
                    self.read_aloud();
                }
            }
            Read if self.view.is_some() => self.result.focus(window, cx),
            Help => self.help = !self.help,
            _ => {}
        }
        Ok(())
    }
    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if e.is_held || k.modifiers.alt || e.prefer_character_input {
            return;
        }
        let tap = if k.modifiers.control || k.modifiers.platform {
            match k.key.as_str() {
                "1" => Tap::Access(Access::Inspect),
                "2" => Tap::Access(Access::Goals),
                "3" => Tap::Access(Access::Projects),
                "enter" => {
                    if self.connection.is_some() {
                        Tap::Submit
                    } else {
                        Tap::Start
                    }
                }
                "y" => Tap::Approve,
                "m" => Tap::Dictate,
                "s" => Tap::Aloud,
                "e" => Tap::Correct,
                "l" => Tap::Lock,
                "." => Tap::Stop,
                "k" => {
                    if self.state.is_some() && self.seal.is_none() {
                        self.editor.read(cx).focus.clone().focus(window, cx);
                    }
                    return;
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
                "pageup" | "pagedown" | "home" | "end"
                    if matches!(k.key.as_str(), "pageup" | "pagedown")
                        || !self.editor.read(cx).focus.is_focused(window) =>
                {
                    let mut off = self.scroll.offset();
                    let amount = (self.scroll.bounds().size.height - px(48.)).max(px(28.));
                    let bottom = -self.scroll.max_offset().y;
                    off.y = match k.key.as_str() {
                        "pageup" => off.y + amount,
                        "pagedown" => off.y - amount,
                        "home" => px(0.),
                        _ => bottom,
                    }
                    .clamp(bottom, px(0.));
                    self.scroll.set_offset(off);
                    cx.notify();
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                "escape" => {
                    if self.state.is_some()
                        && (self.view.is_some()
                            || self.voice.is_some()
                            || !self.editor.read(cx).value().is_empty())
                    {
                        Tap::Clear
                    } else {
                        Tap::Lock
                    }
                }
                "f1" => Tap::Help,
                "f6" => Tap::Read,
                "f7" => Tap::Ask("read goal"),
                "f8" => Tap::Ask("read feedback"),
                "f9" => Tap::Ask("list goals"),
                "f10" => Tap::Ask("list projects"),
                "f2" => Tap::Surface(Surface::Desktop),
                "f3" => Tap::Surface(Surface::Voice),
                "f4" => Tap::Surface(Surface::AiGlasses),
                "f5" => Tap::Surface(Surface::ArGlasses),
                _ => return,
            }
        };
        self.act(tap, window, cx);
        window.prevent_default();
        cx.stop_propagation();
    }
}
