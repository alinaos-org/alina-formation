//! Edit live: talk with an agent while it edits a private copy of a project.
//! The conversation is on one side and its change on the other. Every request
//! goes to the headless worker, which keeps the conversation, so closing the
//! window ends nothing and the next one shows where it stands.
mod view;
#[cfg(test)]
mod window_tests;

use super::{bench as wb, *};
use runs::{
    Job, Then, UNAVAILABLE,
    change::{self, Mark, Reader, Review},
    request,
};
use std::{sync::mpsc, time::Instant};

#[derive(Clone, Copy, PartialEq)]
enum Tap {
    Project(usize),
    Open(usize),
    Back,
    Send,
    Stop,
    /// The other client answers from now on.
    Who,
    /// Put a message that was not sent back in the field.
    Again(i64),
    /// Go back to before this message, once the owner confirms.
    Rewind(i64),
    Forward,
    /// Show only what followed the last message, or the whole change.
    Since,
    /// Show the files as they are now. Comments not sent go.
    Newer,
    Check,
    Deliver,
    Undeliver,
    Remove,
    Confirm,
    Cancel,
    /// In a narrow window: the change, or the conversation.
    Side,
    Read,
    Refresh,
}

/// What the owner is asked about before it is done.
#[derive(Clone, Copy, PartialEq)]
enum Sure {
    Rewind(i64),
    Deliver,
    Undeliver,
    Remove,
}

#[derive(PartialEq)]
enum Kind {
    /// It was only looked at.
    Read,
    /// A message, as it was typed.
    Send(String),
    Do,
}

/// One request that is still open. A message keeps its own open while the
/// agent works, and others are sent beside it.
struct Work {
    job: Job,
    kind: Kind,
    /// The message reached the ledger.
    kept: bool,
}

pub(super) struct Panel {
    root: FocusHandle,
    status_at: FocusHandle,
    scroll: gpui::ScrollHandle,
    side: gpui::ScrollHandle,
    text: Entity<Editor>,
    branch: Entity<Editor>,
    projects: Vec<wb::Linked>,
    project: Option<i64>,
    talks: Vec<wb::TalkBrief>,
    loaded: bool,
    /// Who is signed in: Claude Code and Codex.
    ready: Option<(bool, bool)>,
    /// Who answers next, when it is not who did so far.
    advisor: Option<wb::Advisor>,
    /// The conversation on screen, or about to be.
    open: Option<String>,
    talk: Option<Box<wb::TalkView>>,
    /// Words of a reply that is still being written.
    typing: String,
    checking: Option<(String, u64)>,
    review: Review,
    /// The files the change on screen shows: their checkpoint, and the
    /// message it starts from.
    shown: Option<(String, Option<i64>)>,
    since: Option<i64>,
    sure: Option<Sure>,
    /// A narrow window shows the change instead of the conversation.
    change: bool,
    status: String,
    work: Vec<Work>,
    refreshed: Instant,
}

impl Reader for Panel {
    fn review(&mut self) -> &mut Review {
        &mut self.review
    }
}

fn read(action: &wb::Action) -> bool {
    matches!(
        action,
        wb::Action::Talk { .. }
            | wb::Action::Talks { .. }
            | wb::Action::TalkPatch { .. }
            | wb::Action::Projects
            | wb::Action::Ready
    )
}

impl Panel {
    pub(super) fn new(project: Option<i64>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| {
            let mut e = Editor::new("Say what you want changed…", 3, wb::MAX_SAID, cx);
            e.entry(3, "Message");
            e.sends = true;
            e
        });
        let branch = cx.new(|cx| {
            let mut e = Editor::new("Name of the new branch", 1, 200, cx);
            e.entry(1, "Branch");
            e
        });
        for field in [&text, &branch] {
            cx.observe(field, |_, _, cx| cx.notify()).detach();
        }
        cx.spawn_in(window, async move |view, cx| {
            let mut delay = 30;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let Ok(next) = view.update_in(cx, |this, _, cx| this.tick(cx)) else {
                    break;
                };
                delay = next;
            }
        })
        .detach();
        let mut panel = Self {
            root: cx.focus_handle(),
            status_at: cx.focus_handle(),
            scroll: gpui::ScrollHandle::default(),
            side: gpui::ScrollHandle::default(),
            text,
            branch,
            projects: vec![],
            project,
            talks: vec![],
            loaded: false,
            ready: None,
            advisor: None,
            open: None,
            talk: None,
            typing: String::new(),
            checking: None,
            review: Review::new(cx),
            shown: None,
            since: None,
            sure: None,
            change: false,
            status: "Reading your linked projects…".into(),
            work: vec![],
            refreshed: Instant::now(),
        };
        panel.send(wb::Action::Projects, Kind::Read);
        panel.send(wb::Action::Ready, Kind::Read);
        panel.focus(window, cx);
        panel
    }

    pub(super) fn focus(&self, window: &mut Window, cx: &mut App) {
        self.text.read(cx).focus.clone().focus(window, cx);
    }

    /// Read again what is on screen.
    pub(super) fn refresh(&mut self) {
        self.send(wb::Action::Projects, Kind::Read);
        self.send(wb::Action::Ready, Kind::Read);
        self.look();
    }

    /// What the page is about, for the bar above it.
    pub(super) fn title(&self) -> Option<&str> {
        self.talk.as_ref().map(|t| t.title.as_str())
    }

    fn send(&mut self, action: wb::Action, kind: Kind) -> bool {
        match request(action, Then::Hush) {
            Ok(job) => {
                let kept = false;
                self.work.push(Work { job, kind, kept });
                true
            }
            Err(_) => {
                self.status = UNAVAILABLE.into();
                false
            }
        }
    }

    fn look(&mut self) {
        self.refreshed = Instant::now();
        if let Some(talk) = self.open.clone() {
            self.send(wb::Action::Talk { talk }, Kind::Read);
        }
    }

    fn list(&mut self) {
        if let Some(project) = self.project {
            self.send(wb::Action::Talks { project }, Kind::Read);
        }
    }

    /// Whether an agent or a check works in the conversation on screen.
    fn active(&self) -> bool {
        self.talk.as_ref().is_some_and(|t| t.active)
            || self.work.iter().any(|w| matches!(w.kind, Kind::Send(_)))
    }

    /// Something other than a message is under way.
    fn busy(&self) -> bool {
        self.work.iter().any(|w| w.kind == Kind::Do)
    }

    /// Who answers the next message.
    fn who(&self) -> wb::Advisor {
        let plain = |client| wb::Advisor {
            client,
            model: String::new(),
        };
        match (&self.advisor, &self.talk) {
            (Some(a), _) => a.clone(),
            (None, Some(talk)) => talk.advisor.clone(),
            (None, None) if self.ready == Some((false, true)) => plain(wb::Client::Codex),
            (None, None) => plain(wb::Client::Claude),
        }
    }

    /// Nobody who can edit is signed in.
    fn nobody(&self) -> bool {
        self.ready == Some((false, false))
    }

    fn last_message(&self) -> Option<i64> {
        let items = &self.talk.as_ref()?.items;
        let mut asks = items
            .iter()
            .rev()
            .filter(|i| !i.undone && matches!(i.said, wb::Said::Ask { .. }));
        asks.next().map(|i| i.seq)
    }

    fn tick(&mut self, cx: &mut Context<Self>) -> u64 {
        let mut changed = false;
        for mut work in std::mem::take(&mut self.work) {
            let ended = loop {
                match work.job.events.try_recv() {
                    Ok(event) => {
                        self.heard(event, &mut work, cx);
                        changed = true;
                    }
                    Err(e) => break e == mpsc::TryRecvError::Disconnected,
                }
            };
            if !ended {
                self.work.push(work);
            } else if work.kind != Kind::Read {
                changed = true;
                self.checking = None;
                self.look();
            }
        }
        let reading = self.work.iter().any(|w| w.kind == Kind::Read);
        if !reading && self.active() && self.refreshed.elapsed() >= Duration::from_secs(1) {
            self.look();
        }
        if changed {
            cx.notify();
        }
        if self.work.is_empty() { 150 } else { 30 }
    }

    fn heard(&mut self, event: wb::Event, work: &mut Work, cx: &mut Context<Self>) {
        match event {
            wb::Event::Error { message } => {
                // Without a project, the page already says what to do.
                if !(work.kind == Kind::Read && self.loaded && self.projects.is_empty()) {
                    self.status = message;
                }
            }
            wb::Event::Progress { check, seconds, .. } => self.checking = Some((check, seconds)),
            wb::Event::Said { talk, item, .. } => self.said(talk, *item, work, cx),
            wb::Event::Typing { talk, text, .. } => {
                if self.open.as_ref() == Some(&talk) {
                    self.follow();
                    self.typing.push_str(&text);
                }
            }
            wb::Event::Stage { .. } => {}
            wb::Event::View { say, view, .. } => self.seen(say, *view, work, cx),
        }
    }

    fn said(&mut self, talk: String, item: wb::TalkItem, work: &mut Work, cx: &mut Context<Self>) {
        if let (Kind::Send(text), false, wb::Said::Ask { .. }) = (&work.kind, work.kept, &item.said)
        {
            // It is in the ledger. Until here a refusal loses nothing.
            work.kept = true;
            if self.text.read(cx).value() == text {
                self.text.update(cx, |e, cx| e.set("", cx));
            }
            self.review.sent();
            self.advisor = None;
            if self.open.is_none() {
                self.open = Some(talk.clone());
                self.look();
                self.list();
            }
        }
        if self.open.as_ref() != Some(&talk) {
            return;
        }
        self.follow();
        if matches!(item.said, wb::Said::Reply { .. }) {
            self.typing.clear();
        }
        self.checking = None;
        if let Some(view) = &mut self.talk {
            match view.items.iter_mut().find(|i| i.seq == item.seq) {
                Some(old) => *old = item,
                None => view.items.push(item),
            }
        }
    }

    /// Keep the newest words in view, unless the owner reads further up.
    fn follow(&self) {
        let below = self.scroll.max_offset().y + self.scroll.offset().y;
        if below < px(60.) {
            self.scroll.scroll_to_bottom();
        }
    }

    fn seen(&mut self, say: String, view: wb::View, work: &mut Work, cx: &mut Context<Self>) {
        match view {
            wb::View::Projects { projects, .. } => {
                self.loaded = true;
                self.projects = projects;
                let known = |p: &wb::Linked| Some(p.project) == self.project;
                if !self.projects.iter().any(known) {
                    self.project = self.projects.first().map(|p| p.project);
                }
                if self.talk.is_none() {
                    self.status = match self.projects.is_empty() {
                        true => "Link a project first.".into(),
                        false => "Say what you want changed, and watch it happen.".into(),
                    };
                }
                self.list();
            }
            wb::View::Ready { needs, .. } => {
                let on = |key: &str| needs.iter().any(|n| n.key == key && n.done);
                self.ready = Some((on("claude"), on("codex")));
            }
            wb::View::Talks { project, talks } if Some(project) == self.project => {
                if work.kind == Kind::Do && self.sure.is_none() {
                    // The one on screen was removed.
                    self.close();
                    self.status = "Removed. A branch you made stays.".into();
                }
                self.talks = talks;
            }
            wb::View::Talk { talk } if self.open.as_ref() == Some(&talk.id) => {
                if work.kind != Kind::Read || self.talk.is_none() || !talk.active {
                    self.status = say;
                }
                if !talk.active {
                    self.typing.clear();
                }
                let first = self.talk.is_none();
                self.follow();
                self.talk = Some(talk);
                if first {
                    self.scroll.scroll_to_bottom();
                }
                self.patch();
            }
            wb::View::Patch {
                space, head, patch, ..
            } if self.talk.as_ref().is_some_and(|t| t.space == space) => {
                if !self.review.held() {
                    self.review.set(&patch);
                    self.shown = Some((head, self.since));
                }
            }
            _ => {}
        }
        cx.notify();
    }

    /// Ask for the change on screen when it is not that of the files as they
    /// are. One with comments on it stays until they are sent.
    fn patch(&mut self) {
        let Some(talk) = &self.talk else { return };
        let now = (talk.head.clone(), self.since);
        if self.shown.as_ref() != Some(&now) && !self.review.held() {
            let (talk, item) = (talk.id.clone(), self.since);
            self.send(wb::Action::TalkPatch { talk, item }, Kind::Read);
        }
    }

    /// The change on screen is older than the files.
    fn behind(&self) -> bool {
        self.review.held()
            && self
                .talk
                .as_ref()
                .zip(self.shown.as_ref())
                .is_some_and(|(t, (head, _))| t.head != *head)
    }

    fn close(&mut self) {
        self.open = None;
        self.talk = None;
        self.typing.clear();
        self.checking = None;
        self.review.clear();
        self.shown = None;
        self.since = None;
        self.sure = None;
        self.change = false;
        self.advisor = None;
    }

    fn act(&mut self, tap: Tap, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.open.clone();
        match (tap, id) {
            (Tap::Project(i), _) => {
                if let Some(p) = self.projects.get(i) {
                    self.project = Some(p.project);
                    self.talks.clear();
                    self.close();
                    self.list();
                }
            }
            (Tap::Open(i), _) => {
                if let Some(t) = self.talks.get(i).map(|t| t.id.clone()) {
                    self.close();
                    self.open = Some(t);
                    self.look();
                }
            }
            (Tap::Back, _) => {
                self.close();
                self.status = "Say what you want changed, and watch it happen.".into();
                self.list();
                self.focus(window, cx);
            }
            (Tap::Send, _) => self.message(cx),
            (Tap::Stop, Some(talk)) if self.active() => {
                self.status = "Asking it to stop…".into();
                // The message that is open ends by itself.
                self.send(wb::Action::TalkStop { talk }, Kind::Read);
            }
            (Tap::Who, _) => {
                let client = match self.who().client {
                    wb::Client::Claude => wb::Client::Codex,
                    _ => wb::Client::Claude,
                };
                let model = String::new();
                self.advisor = Some(wb::Advisor { client, model });
            }
            (Tap::Again(seq), Some(_)) => {
                let items = self.talk.iter().flat_map(|t| &t.items);
                let said = items.filter(|i| i.seq == seq).find_map(|i| match &i.said {
                    wb::Said::Ask { text, .. } => Some(text.clone()),
                    _ => None,
                });
                if let Some(said) = said {
                    self.text.update(cx, |e, cx| e.set(&said, cx));
                    self.focus(window, cx);
                }
            }
            (Tap::Rewind(seq), Some(_)) => self.ask(Sure::Rewind(seq), window, cx),
            (Tap::Deliver, Some(_)) => {
                let name = self.talk.as_ref().map(|t| t.branch.clone());
                self.branch
                    .update(cx, |e, cx| e.set(&name.unwrap_or_default(), cx));
                self.ask(Sure::Deliver, window, cx)
            }
            (Tap::Undeliver, Some(_)) => self.ask(Sure::Undeliver, window, cx),
            (Tap::Remove, Some(_)) => self.ask(Sure::Remove, window, cx),
            (Tap::Cancel, _) => {
                self.sure = None;
                self.focus(window, cx);
            }
            (Tap::Confirm, Some(talk)) => self.confirmed(talk, window, cx),
            (Tap::Forward, Some(talk)) if !self.active() && !self.busy() => {
                self.send(wb::Action::TalkForward { talk }, Kind::Do);
            }
            (Tap::Since, Some(_)) => {
                self.since = match self.since {
                    Some(_) => None,
                    None => self.last_message(),
                };
                self.patch();
            }
            (Tap::Newer, Some(_)) => {
                self.review.clear();
                self.shown = None;
                self.patch();
            }
            (Tap::Check, Some(talk)) if !self.active() && !self.busy() => {
                self.status = "Running the checks on the files as they are…".into();
                let name = String::new();
                self.send(wb::Action::TalkCheck { talk, name }, Kind::Do);
            }
            (Tap::Side, _) => self.change = !self.change,
            (Tap::Read, _) => self.status_at.focus(window, cx),
            (Tap::Refresh, _) => self.refresh(),
            _ => {}
        }
        cx.notify();
    }

    /// Put one question to the owner, and the keys on it.
    fn ask(&mut self, what: Sure, window: &mut Window, cx: &mut Context<Self>) {
        if self.active() || self.busy() {
            self.status = "The agent is still working. Stop it first.".into();
            return;
        }
        self.sure = Some(what);
        self.change = matches!(what, Sure::Deliver | Sure::Undeliver);
        if what == Sure::Deliver {
            self.branch.read(cx).focus.clone().focus(window, cx);
        } else {
            self.root.focus(window, cx);
        }
    }

    fn confirmed(&mut self, talk: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.active() || self.busy() {
            return;
        }
        let action = match self.sure {
            Some(Sure::Rewind(item)) => wb::Action::TalkRewind { talk, item },
            Some(Sure::Deliver) => {
                let branch = self.branch.read(cx).value().trim().to_owned();
                if !wb::valid_branch(&branch) {
                    self.status =
                        "Name the branch with letters, digits, dots, dashes and slashes.".into();
                    return;
                }
                wb::Action::TalkDeliver {
                    talk,
                    branch,
                    confirmed: true,
                    // The question on screen said what has not passed.
                    unchecked: !self.talk.as_ref().is_some_and(|t| t.checked()),
                }
            }
            Some(Sure::Undeliver) => wb::Action::TalkUndeliver {
                talk,
                confirmed: true,
            },
            Some(Sure::Remove) => wb::Action::TalkDiscard {
                talk,
                confirmed: true,
            },
            None => return,
        };
        self.sure = None;
        if matches!(action, wb::Action::TalkRewind { .. }) {
            self.since = None;
        }
        self.send(action, Kind::Do);
        self.focus(window, cx);
    }

    fn message(&mut self, cx: &mut Context<Self>) {
        let typed = self.text.read(cx).value().to_owned();
        let text = typed.trim().to_owned();
        let remarks = self.review.remarks.clone();
        let unsent = |w: &Work| matches!(w.kind, Kind::Send(_)) && !w.kept;
        if text.is_empty() && remarks.is_empty() {
            self.status = "Write a message first.".into();
        } else if self.work.iter().any(unsent) {
            self.status = "One moment. Your last message is on its way.".into();
        } else if let Some(talk) = self.open.clone() {
            let (seen, since) = self.shown.clone().unwrap_or_default();
            let action = wb::Action::TalkSay {
                talk,
                text,
                remarks,
                seen,
                since,
                advisor: self.advisor.clone(),
            };
            self.send(action, Kind::Send(typed));
            self.scroll.scroll_to_bottom();
        } else if let Some(project) = self.project {
            let advisor = self.who();
            self.status = format!("Opening a private copy for {}…", advisor.label());
            let action = wb::Action::TalkStart {
                project,
                text,
                advisor,
            };
            self.send(action, Kind::Send(typed));
        }
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if e.is_held || k.modifiers.alt || e.prefer_character_input {
            return;
        }
        let writing = self.text.read(cx).focus.is_focused(window);
        let open = self.talk.is_some();
        if let Some(what) = self.review.key(e) {
            change::mark(self, what, window, cx);
            if what == Mark::Add && self.review.writing {
                // Something is still wrong with it.
            } else {
                self.focus(window, cx);
            }
        } else if k.modifiers.control || k.modifiers.platform {
            let tap = match k.key.as_str() {
                "enter" if self.sure.is_some() => Tap::Confirm,
                "enter" => Tap::Send,
                "." => Tap::Stop,
                "n" if open => Tap::Back,
                "m" => Tap::Who,
                "k" if open && k.modifiers.shift => Tap::Check,
                "p" if open && k.modifiers.shift => Tap::Undeliver,
                "p" if open => Tap::Deliver,
                "j" if open => Tap::Side,
                "l" if open => Tap::Since,
                "r" if open && k.modifiers.shift => Tap::Forward,
                "r" if open => match self.last_message() {
                    Some(seq) => Tap::Rewind(seq),
                    None => return,
                },
                "delete" if open => Tap::Remove,
                _ => return,
            };
            self.act(tap, window, cx);
        } else {
            let tap = match k.key.as_str() {
                "enter" if writing && !k.modifiers.shift => Tap::Send,
                "escape" if self.sure.is_some() => Tap::Cancel,
                "escape" if open => Tap::Back,
                "f5" => Tap::Refresh,
                "f6" => Tap::Read,
                "pageup" | "pagedown" => {
                    self.page(k.key == "pageup");
                    cx.notify();
                    window.prevent_default();
                    cx.stop_propagation();
                    return;
                }
                _ => return,
            };
            self.act(tap, window, cx);
        }
        window.prevent_default();
        cx.stop_propagation();
    }

    fn page(&self, up: bool) {
        let area = if self.change {
            &self.side
        } else {
            &self.scroll
        };
        let mut off = area.offset();
        let amount = (area.bounds().size.height - px(48.)).max(px(28.));
        off.y =
            if up { off.y + amount } else { off.y - amount }.clamp(-area.max_offset().y, px(0.));
        area.set_offset(off);
    }
}
