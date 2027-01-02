//! Runs waiting their turn, across projects. Adding one sends nothing. The
//! owner starts the queue with a second key after reading who it may ask, and
//! it keeps going when this window closes.
use super::{view::*, *};

#[derive(Default)]
pub(super) struct Queue {
    items: Vec<wb::QueueItem>,
    policy: Option<wb::QueuePolicy>,
    pub(super) working: bool,
    pub(super) repeats: Vec<wb::Repeated>,
    pub(super) allowed: Vec<wb::Allowed>,
    pub(super) watches: Vec<wb::Watch>,
    pub(super) background: wb::Background,
    pub(super) open: bool,
    /// The headless worker's own sentence about the queue.
    say: String,
    read: Option<Instant>,
    /// This window already started a worker for what waits by itself.
    pub(super) carried: bool,
}

impl Queue {
    pub(super) fn policy(&self) -> Option<wb::QueuePolicy> {
        self.policy
    }

    /// Something starts by itself, and nobody is there to do it yet.
    fn unattended(&self) -> bool {
        self.items.iter().any(|i| i.due.is_some())
            && !self.working
            && !self.background.on
            && self.policy.is_some_and(|p| !p.paused)
    }

    fn count(&self, state: wb::QueueState) -> usize {
        self.items.iter().filter(|i| i.state == state).count()
    }

    /// Whether it should be read again now.
    pub(super) fn stale(&self) -> bool {
        (self.open || self.working)
            && self
                .read
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(2))
    }

    /// A queued entry and the other computer it goes to, if any.
    pub(super) fn placed(&self, i: usize) -> Option<(i64, String)> {
        let item = self.items.get(i)?;
        (item.state == wb::QueueState::Queued).then(|| (item.id, item.place.clone()))
    }

    /// Everyone the entries that wait for the owner may ask, once each.
    fn asked(&self) -> Vec<wb::Advisor> {
        let mut all = Vec::<wb::Advisor>::new();
        for i in &self.items {
            if matches!(i.state, wb::QueueState::Queued | wb::QueueState::Running)
                && i.due.is_none()
            {
                let who = std::iter::once(&i.advisor).chain(&i.reviewer);
                for a in who.flat_map(|a| i.policy.reach(a)) {
                    if !all.contains(&a) {
                        all.push(a);
                    }
                }
            }
        }
        all
    }
}

/// One entry in a sentence.
fn entry(i: &wb::QueueItem) -> String {
    let state = match (i.state, i.outcome) {
        (wb::QueueState::Queued, _) => "Queued",
        (wb::QueueState::Running, _) => "Running",
        (wb::QueueState::Failed, _) => "Not started",
        (_, Some(wb::RunState::Verified)) => "Verified",
        (_, Some(wb::RunState::Unverified)) => "Not verified",
        (_, Some(wb::RunState::Stopped)) => "Stopped",
        (_, Some(_)) => "Needs you",
        (_, None) => "Removed",
    };
    let who = match &i.reviewer {
        Some(r) => format!(
            "{} answers and {} reviews.",
            i.policy.asks(&i.advisor),
            i.policy.asks(r)
        ),
        None => format!(
            "{} answers and you choose the review.",
            i.policy.asks(&i.advisor)
        ),
    };
    let mut line = format!("{state}. {}: {} {who}", i.name, closed(&i.goal));
    if !i.policy.race.is_empty() {
        line.push_str(&format!(" It races {}.", i.policy.racing()));
    }
    if i.revises.is_some() {
        line.push_str(" It changes a finished result.");
    }
    if let Some(origin) = &i.origin {
        line.push_str(&format!(" From {}.", origin.say()));
    }
    if !i.place.is_empty() {
        line.push_str(&format!(" On {}.", i.place));
    }
    if let Some(due) = &i.due {
        line.push_str(&format!(" It starts by itself at {}.", due.say));
    }
    if !i.note.is_empty() {
        line.push(' ');
        line.push_str(&i.note);
    }
    line
}

/// How many new goals a day the owner can allow private sessions.
const DAILY: [u32; 4] = [1, 3, 6, wb::MAX_DAILY];

/// Repeated work in a sentence or two.
fn repeated(r: &wb::Repeated) -> String {
    let mut line = format!(
        "Repeats {}. {}: {} {} answers{}.",
        r.every.say(),
        r.name,
        closed(&r.goal),
        r.policy.asks(&r.advisor),
        r.reviewer.as_ref().map_or_else(String::new, |a| format!(
            " and {} reviews",
            r.policy.asks(a)
        ))
    );
    if !r.note.is_empty() {
        line.push(' ');
        line.push_str(&r.note);
    }
    line
}

/// What GitHub may start, in a few sentences.
fn watched(w: &wb::Watch) -> String {
    let mut line = format!(
        "GitHub starts work in {} on {} in {}. {} answers and {} reviews. {} of {} goals used in the last day.",
        w.name,
        w.source.say(),
        w.repository,
        w.policy.asks(&w.advisor),
        w.policy.asks(&w.reviewer),
        w.used,
        w.daily
    );
    if !w.note.is_empty() {
        line.push(' ');
        line.push_str(&w.note);
    }
    line
}

/// The goal's first line, ended like a sentence.
fn closed(goal: &str) -> String {
    let line = goal.lines().next().unwrap_or_default().trim();
    let mut short: String = line.chars().take(120).collect();
    if short.len() < line.len() {
        short.push('…');
    } else if !short.ends_with(['.', '!', '?']) {
        short.push('.');
    }
    short
}

impl Panel {
    /// When queued work starts by itself. `Err` while what was typed is no
    /// time, so that it never waits for the owner unnoticed.
    pub(super) fn start_time(&self, cx: &App) -> Result<Option<wb::Start>, &'static str> {
        let text = self.begins.read(cx).value().trim();
        if !self.later || text.is_empty() {
            return Ok(None);
        }
        wb::Start::parse(text).map(Some).ok_or(
            "Write a time such as 22:30, tomorrow 06:00 or 3d 06:00, at most 30 days from now.",
        )
    }

    /// The field for that time, with who is asked when it comes.
    pub(super) fn later_row(&self, window: &Window, cx: &Context<Self>) -> Option<Div> {
        if !self.later {
            return None;
        }
        let team = self.setup.team;
        let names: Vec<String> = [Some(team.answers()), team.reviews()]
            .into_iter()
            .flatten()
            .map(|a| a.place())
            .collect();
        let (say, tone) = match self.start_time(cx) {
            Err(why) => (why.to_owned(), WARN),
            Ok(None) => (
                "Write when it starts. Without a time it waits in the queue for you.".into(),
                MUTED,
            ),
            Ok(Some(start)) => (
                format!(
                    "Added to the queue, it starts by itself {} and sends this project's text to {}, within its limit of requests. This computer has to be on.",
                    start.say(),
                    names.join(", ")
                ),
                WARN,
            ),
        };
        Some(
            col()
                .gap_2()
                .child(views::field(&self.begins, window, cx))
                .child(spoken(
                    div().child(label(&say, 13., tone)),
                    "later-note",
                    say.clone(),
                )),
        )
    }

    /// Handle a queue control. Anything else is ignored.
    pub(super) fn queueing(&mut self, tap: Tap, window: &mut Window, cx: &mut Context<Self>) {
        match tap {
            Tap::Enqueue => {
                let goal = self.plan.aim(self.goal.read(cx).value().trim());
                let Some(project) = self.project else {
                    self.status = "Link a project to a repository first.".into();
                    return;
                };
                if !wb::valid_goal(&goal) {
                    self.status = "Describe the improvement in a sentence or two first.".into();
                    return;
                }
                if let Some(why) = self.plan.refuses(self.setup.team.reviews().is_some()) {
                    self.status = why.into();
                    return;
                }
                let start = match self.start_time(cx) {
                    Ok(start) => start,
                    Err(why) => {
                        self.status = why.into();
                        return;
                    }
                };
                self.lines.open = true;
                if let Some(every) = self.plan.every() {
                    self.ask_for(
                        wb::Action::Repeat {
                            project,
                            goal,
                            policy: self.policy(),
                            advisor: self.setup.team.answers(),
                            reviewer: self.setup.team.reviews(),
                            every,
                        },
                        Then::Add,
                    );
                    return;
                }
                self.ask_for(
                    wb::Action::Enqueue {
                        project,
                        goal,
                        policy: self.policy(),
                        advisor: self.setup.team.answers(),
                        reviewer: self.setup.team.reviews(),
                        revises: None,
                        remarks: vec![],
                        start,
                        origin: self.issues.origin(project),
                    },
                    Then::Add,
                );
            }
            Tap::Lines => {
                self.lines.open = !self.lines.open;
                if self.lines.open {
                    self.ask(wb::Action::Queue, false);
                } else {
                    self.root.focus(window, cx);
                }
            }
            Tap::WorkQueue if self.lines.open && !self.lines.working => {
                let paused = self.lines.policy.filter(|p| p.paused);
                self.lines.carried = false;
                let timed = self.lines.items.iter().filter(|i| i.due.is_some());
                let empty = self.lines.count(wb::QueueState::Queued) == timed.count()
                    && self.lines.count(wb::QueueState::Running) == 0;
                // Ending a pause also lets repeats and spoken goals start.
                if empty && paused.is_none() {
                    self.status = "The queue is empty.".into();
                    return;
                }
                if let Some(p) = paused {
                    // The owner is starting it, which ends the pause first.
                    self.ask_for(
                        wb::Action::SetQueue {
                            previous: p.revision,
                            paused: false,
                            slots: p.slots,
                        },
                        if empty { Then::Say } else { Then::Start },
                    );
                } else {
                    self.start_queue();
                }
            }
            Tap::StopQueue if self.lines.working => {
                self.ask(wb::Action::StopQueue, false);
            }
            Tap::Slots => {
                if let Some(p) = self.lines.policy {
                    self.ask(
                        wb::Action::SetQueue {
                            previous: p.revision,
                            paused: p.paused,
                            slots: p.slots % 4 + 1,
                        },
                        false,
                    );
                }
            }
            Tap::EndRepeat(i) => {
                if let Some(repeat) = self.lines.repeats.get(i) {
                    self.ask(wb::Action::EndRepeat { repeat: repeat.id }, false);
                }
            }
            Tap::RepeatNow(i) if !self.lines.working => {
                if let Some(repeat) = self.lines.repeats.get(i) {
                    self.launch(wb::Action::RepeatNow {
                        repeat: repeat.id,
                        confirmed: true,
                    });
                }
            }
            Tap::Spoken if self.lines.open => {
                let Some(project) = self.project else {
                    self.status = "Link a project to a repository first.".into();
                    return;
                };
                if self.lines.allowed.iter().any(|a| a.project == project) {
                    self.ask(wb::Action::EndSpoken { project }, false);
                    return;
                }
                let Some(reviewer) = self.setup.team.reviews() else {
                    self.status =
                        "Choose who reviews first. Work that starts away from this screen needs a second opinion."
                            .into();
                    return;
                };
                self.ask(
                    wb::Action::AllowSpoken {
                        project,
                        policy: self.spoken_policy(),
                        advisor: self.setup.team.answers(),
                        reviewer,
                        daily: DAILY[1],
                    },
                    false,
                );
            }
            Tap::Daily => {
                if let Some(a) = self.spoken().cloned() {
                    self.ask(
                        wb::Action::AllowSpoken {
                            project: a.project,
                            policy: a.policy,
                            advisor: a.advisor,
                            reviewer: a.reviewer,
                            daily: *DAILY.iter().find(|n| **n > a.daily).unwrap_or(&DAILY[0]),
                        },
                        false,
                    );
                }
            }
            Tap::Asks if self.lines.open => self.allow_questions(),
            Tap::Labels if self.lines.open => self.watch(wb::Source::Issues {
                label: wb::LABEL.into(),
            }),
            Tap::Failures if self.lines.open => self.watch(wb::Source::Checks {
                branch: String::new(),
            }),
            Tap::WatchNow(i) if !self.lines.working => {
                if let Some(w) = self.lines.watches.get(i) {
                    self.launch(wb::Action::WatchNow {
                        watch: w.id,
                        confirmed: true,
                    });
                }
            }
            Tap::WatchDaily(i) => {
                if let Some(w) = self.lines.watches.get(i).cloned() {
                    self.ask(
                        wb::Action::Watch {
                            project: w.project,
                            source: w.source,
                            policy: w.policy,
                            advisor: w.advisor,
                            reviewer: w.reviewer,
                            daily: *DAILY.iter().find(|n| **n > w.daily).unwrap_or(&DAILY[0]),
                        },
                        false,
                    );
                }
            }
            Tap::EndWatch(i) => {
                if let Some(w) = self.lines.watches.get(i) {
                    self.ask(wb::Action::EndWatch { watch: w.id }, false);
                }
            }
            Tap::Background if self.lines.open => {
                self.ask(
                    wb::Action::SetBackground {
                        on: !self.lines.background.on,
                    },
                    false,
                );
            }
            Tap::Notice if self.lines.open => {
                if let Some(p) = self.lines.policy {
                    self.ask(wb::Action::SetNotice { on: !p.tell }, false);
                }
            }
            Tap::Awake if self.lines.open => {
                if let Some(p) = self.lines.policy {
                    self.ask(wb::Action::SetAwake { on: !p.awake }, false);
                }
            }
            Tap::News if self.lines.open => {
                if let Some(p) = self.lines.policy {
                    self.ask(wb::Action::SetNews { on: !p.news }, false);
                }
            }
            Tap::Later => {
                self.later = !self.later;
                if self.later {
                    cx.on_next_frame(window, |this, window, cx| {
                        this.begins.read(cx).focus.clone().focus(window, cx);
                    });
                } else {
                    self.root.focus(window, cx);
                }
            }
            Tap::StartAt(i) => {
                let start = match self.start_time(cx) {
                    Ok(start) => start,
                    Err(why) => {
                        self.status = why.into();
                        return;
                    }
                };
                if let Some(item) = self.lines.items.get(i) {
                    // One that has a time gives it back.
                    let start = start.filter(|_| item.due.is_none());
                    if start.is_none() && item.due.is_none() {
                        self.status = "Write the time first.".into();
                        return;
                    }
                    self.lines.carried = false;
                    let item = item.id;
                    self.ask(wb::Action::StartAt { item, start }, false);
                }
            }
            Tap::Dequeue(i) => {
                if let Some(item) = self.lines.items.get(i) {
                    self.ask(wb::Action::Dequeue { item: item.id }, false);
                }
            }
            _ => {}
        }
    }

    /// What of this kind may start work in the chosen project.
    fn watching(&self, source: &wb::Source) -> Option<&wb::Watch> {
        self.lines.watches.iter().find(|w| {
            Some(w.project) == self.project
                && std::mem::discriminant(&w.source) == std::mem::discriminant(source)
        })
    }

    /// Let GitHub start work in the chosen project, or end that.
    fn watch(&mut self, source: wb::Source) {
        let Some(project) = self.project else {
            self.status = "Link a project to a repository first.".into();
            return;
        };
        if let Some(watch) = self.watching(&source).map(|w| w.id) {
            self.ask(wb::Action::EndWatch { watch }, false);
            return;
        }
        let Some(reviewer) = self.setup.team.reviews() else {
            self.status =
                "Choose who reviews first. Work that GitHub starts needs a second opinion.".into();
            return;
        };
        self.status = "Asking GitHub…".into();
        self.ask(
            wb::Action::Watch {
                project,
                source,
                policy: self.spoken_policy(),
                advisor: self.setup.team.answers(),
                reviewer,
                daily: DAILY[1],
            },
            false,
        );
    }

    /// The two switches for GitHub, with what they mean.
    fn watch_rows(&self, cx: &Context<Self>) -> Div {
        let labels = self.watching(&wb::Source::Issues {
            label: String::new(),
        });
        let failures = self.watching(&wb::Source::Checks {
            branch: String::new(),
        });
        let policy = self.spoken_policy();
        let (answers, reviews) = (self.setup.team.answers(), self.setup.team.reviews());
        let mut say = format!(
            "GitHub can start work in this project by itself. An issue starts a goal once you put the label {} on it yourself, and failed checks of the repository's own branch start one that repairs them. The words of the issue, or the end of the records of the checks, go to the models. Nothing is posted on GitHub, and you decide what is delivered.",
            wb::LABEL
        );
        if labels.is_none() || failures.is_none() {
            say += &match &reviews {
                Some(r) => format!(
                    " When you turn one on, {} answers and {} reviews, with at most {} requests for each goal and {} goals a day.{}",
                    policy.asks(&answers),
                    policy.asks(r),
                    policy.consults,
                    DAILY[1],
                    self.accounts
                        .price(&[policy.reach(&answers), policy.reach(r)].concat())
                ),
                None => " Choose who reviews before you turn one on.".into(),
            };
        }
        if !self.lines.background.on {
            say += " It looks only when you press Look now, until Go on by itself is on.";
        }
        col()
            .gap_2()
            .child(
                row()
                    .flex_wrap()
                    .gap_2()
                    .child(button(
                        cx,
                        "queue-labels",
                        if labels.is_some() {
                            "Work on issues I label: on"
                        } else {
                            "Work on issues I label: off"
                        },
                        Tap::Labels,
                        labels.is_some(),
                    ))
                    .child(button(
                        cx,
                        "queue-failures",
                        if failures.is_some() {
                            "Repair failed checks: on"
                        } else {
                            "Repair failed checks: off"
                        },
                        Tap::Failures,
                        failures.is_some(),
                    )),
            )
            .child(spoken(
                div().child(label(&say, 13., MUTED)),
                "queue-watch-note",
                say.clone(),
            ))
    }

    /// What private sessions may start in the chosen project.
    fn spoken(&self) -> Option<&wb::Allowed> {
        self.lines
            .allowed
            .iter()
            .find(|a| Some(a.project) == self.project)
    }

    fn start_queue(&mut self) {
        self.launch(wb::Action::WorkQueue);
    }

    /// Keep a worker for a run that waits for its subscription. It ends at
    /// once when somebody works through the queue, or the service manager does.
    pub(super) fn carry_on(&mut self) {
        if self.lines.carried || self.lines.working || self.launched.is_some() {
            return;
        }
        self.lines.carried = true;
        if let Ok(job) = request(wb::Action::CarryOn, Then::Hush) {
            self.launched = Some(job);
        }
    }

    fn launch(&mut self, action: wb::Action) {
        // Its events are for whoever follows a run. The queue itself is read
        // from the ledger, so this window can close at any time.
        match request(action, Then::Hush) {
            Ok(job) => {
                self.launched = Some(job);
                self.unfocused = true;
                self.lines.working = true;
                self.status =
                    "Working through the queue. It continues if you close this window.".into();
            }
            Err(_) => self.status = UNAVAILABLE.into(),
        }
    }

    pub(super) fn queued(
        &mut self,
        say: String,
        items: Vec<wb::QueueItem>,
        policy: wb::QueuePolicy,
        working: bool,
        then: Then,
        cx: &mut Context<Self>,
    ) {
        let ended = self.lines.working && !working;
        self.lines.items = items;
        self.lines.policy = Some(policy);
        self.lines.working = working;
        self.lines.read = Some(Instant::now());
        // A worker that only waits for a time may not have begun yet.
        let ended = ended && !self.lines.unattended();
        match then {
            Then::Add => {
                self.attached.clear();
                self.goal.update(cx, |e, cx| e.set("", cx));
                self.status = if self.plan.every().is_some() {
                    format!("Saved. {say}")
                } else if matches!(self.start_time(cx), Ok(Some(_))) {
                    self.later = false;
                    self.begins.update(cx, |e, cx| e.set("", cx));
                    self.lines.carried = false;
                    let added = self.lines.items.iter().max_by_key(|i| i.id);
                    let due = added.and_then(|i| i.due.as_ref());
                    let when = due.map_or("its time", |d| d.say.as_str());
                    format!("Added. It starts by itself at {when}.")
                } else {
                    format!("Added. Nothing starts until you start the queue. {say}")
                };
            }
            Then::Change => {
                self.attached.clear();
                self.revising = false;
                self.note.update(cx, |e, cx| e.set("", cx));
                self.review.sent();
                self.status =
                    format!("Added to the queue. Nothing starts until you start it. {say}");
            }
            Then::Start => self.start_queue(),
            Then::Picture => {}
            Then::Hush | Then::Keep if !ended => {}
            Then::Say | Then::Hush | Then::Keep => self.status = say.clone(),
        }
        if ended {
            self.ask(wb::Action::Projects, true);
        }
        self.lines.say = say;
        if self.lines.unattended() {
            self.carry_on();
            // What was read came before that worker. It is read again soon.
            if self.launched.is_some() {
                self.lines.working = true;
                let next = (self.lines.items.iter())
                    .filter_map(|i| i.due.as_ref())
                    .min_by_key(|d| d.at);
                if let Some(next) = next {
                    self.lines.say = format!(
                        "The next one starts at {}. Until then this computer has to stay on, or let Formation go on by itself.",
                        next.say
                    );
                }
            }
        }
    }

    pub(super) fn queue_card(&self, cx: &Context<Self>) -> Div {
        let mut body = card().p_4().gap_3().child(heading("Queue", 17.));
        body = body.child(spoken(
            div().child(label(&self.lines.say, 14., INK)),
            "queue-say",
            self.lines.say.clone(),
        ));
        for (i, item) in self.lines.items.iter().take(20).enumerate() {
            let text = entry(item);
            // The text has the card's width to wrap in, with its button below.
            let mut line = div().w_full().flex().flex_col().gap_2().child(
                spoken(
                    div().w_full().child(label(&text, 14., INK)),
                    gpui::SharedString::from(format!("queue-{}", item.id)),
                    text.clone(),
                )
                .role(Role::ListItem),
            );
            if item.state != wb::QueueState::Running {
                let place = (item.state == wb::QueueState::Queued)
                    .then(|| self.place_row(i, item, cx))
                    .flatten();
                let (change, question) = place.unzip();
                let fresh = item.state == wb::QueueState::Queued && item.run.is_none();
                let time = match (&item.due, self.start_time(cx)) {
                    _ if !fresh => None,
                    (Some(_), _) => Some("Wait for me instead".to_owned()),
                    (None, Ok(Some(start))) => Some(format!("Start it {}", start.say())),
                    _ => None,
                };
                let time = time.map(|text| {
                    let said = format!("{text}: {}", closed(&item.goal));
                    button(
                        cx,
                        gpui::SharedString::from(format!("start-at-{}", item.id)),
                        text,
                        Tap::StartAt(i),
                        false,
                    )
                    .aria_label(said)
                });
                line = line
                    .child(
                        row()
                            .flex_wrap()
                            .gap_2()
                            .children(change)
                            .children(time)
                            .child(
                                button(
                                    cx,
                                    gpui::SharedString::from(format!("dequeue-{}", item.id)),
                                    "Remove",
                                    Tap::Dequeue(i),
                                    false,
                                )
                                .aria_label(format!(
                                    "Remove from the queue: {}",
                                    closed(&item.goal)
                                )),
                            ),
                    )
                    .children(question.flatten());
            }
            body = body.child(line);
        }
        for (i, r) in self.lines.repeats.iter().enumerate() {
            let text = repeated(r);
            body = body.child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        spoken(
                            div().w_full().child(label(&text, 14., INK)),
                            gpui::SharedString::from(format!("repeat-{}", r.id)),
                            text.clone(),
                        )
                        .role(Role::ListItem),
                    )
                    .child(
                        row()
                            .gap_2()
                            .children((!self.lines.working).then(|| {
                                button(
                                    cx,
                                    gpui::SharedString::from(format!("repeat-now-{}", r.id)),
                                    "Do it once now",
                                    Tap::RepeatNow(i),
                                    false,
                                )
                                .aria_label(format!(
                                    "Do this once now, sending the project's text to {}: {}",
                                    r.policy.asks(&r.advisor),
                                    closed(&r.goal)
                                ))
                            }))
                            .child(
                                button(
                                    cx,
                                    gpui::SharedString::from(format!("end-repeat-{}", r.id)),
                                    "End this repeat",
                                    Tap::EndRepeat(i),
                                    false,
                                )
                                .aria_label(format!("End the repeat: {}", closed(&r.goal))),
                            ),
                    ),
            );
        }
        for (i, w) in self.lines.watches.iter().enumerate() {
            let text = watched(w);
            let of = format!("{} in {}", w.source.say(), w.name);
            body = body.child(
                col()
                    .w_full()
                    .gap_2()
                    .child(
                        spoken(
                            div()
                                .w_full()
                                .child(label(&text, 14., if w.stuck { WARN } else { INK })),
                            gpui::SharedString::from(format!("watch-{}", w.id)),
                            text.clone(),
                        )
                        .role(Role::ListItem),
                    )
                    .child(
                        row()
                            .flex_wrap()
                            .gap_2()
                            .children((!self.lines.working).then(|| {
                                button(
                                    cx,
                                    gpui::SharedString::from(format!("watch-now-{}", w.id)),
                                    "Look now",
                                    Tap::WatchNow(i),
                                    false,
                                )
                                .aria_label(format!(
                                    "Look now and start what is found, sending the project's text to {} and {}: {of}",
                                    w.policy.asks(&w.advisor),
                                    w.policy.asks(&w.reviewer)
                                ))
                            }))
                            .child(
                                button(
                                    cx,
                                    gpui::SharedString::from(format!("watch-daily-{}", w.id)),
                                    format!("Up to {} a day", w.daily),
                                    Tap::WatchDaily(i),
                                    false,
                                )
                                .aria_label(format!("Up to {} a day: {of}", w.daily)),
                            )
                            .child(
                                button(
                                    cx,
                                    gpui::SharedString::from(format!("end-watch-{}", w.id)),
                                    "End this",
                                    Tap::EndWatch(i),
                                    false,
                                )
                                .aria_label(format!("End work on {of}")),
                            ),
                    ),
            );
        }
        let asked = self.lines.asked();
        if !asked.is_empty() && !self.lines.working {
            let names: Vec<String> = asked.iter().map(wb::Advisor::place).collect();
            let warning = format!(
                "Starting sends each project's text to {}, within each run's limit of requests.{} Runs start only while this computer has memory, processor and power to spare.",
                names.join(", "),
                self.accounts.price(&asked)
            );
            body = body.child(spoken(
                div().child(label(&warning, 13., WARN)),
                "queue-warning",
                warning.clone(),
            ));
        }
        let mut controls = row().flex_wrap().gap_2();
        if self.lines.working {
            controls = controls.child(
                button(
                    cx,
                    "queue-stop",
                    "Stop the queue   Ctrl .",
                    Tap::StopQueue,
                    false,
                )
                .aria_keyshortcuts("Control+."),
            );
        } else if !asked.is_empty() {
            controls = controls.child(
                primary(
                    cx,
                    "queue-start",
                    "Start the queue   Ctrl Shift J",
                    Tap::WorkQueue,
                )
                .aria_keyshortcuts("Control+Shift+J"),
            );
        }
        if !self.lines.working && asked.is_empty() && self.lines.policy.is_some_and(|p| p.paused) {
            controls = controls.child(
                primary(
                    cx,
                    "queue-lift",
                    "End the stop   Ctrl Shift J",
                    Tap::WorkQueue,
                )
                .aria_label("End the stop, so that what repeats can start again")
                .aria_keyshortcuts("Control+Shift+J"),
            );
        }
        if let Some(p) = self.lines.policy {
            controls = controls.child(button(
                cx,
                "queue-slots",
                format!("At most {} at once", p.slots),
                Tap::Slots,
                false,
            ));
        }
        let on = self.lines.background.on;
        controls = controls.child(
            button(
                cx,
                "queue-background",
                if on {
                    "Go on by itself: on   Ctrl Shift H"
                } else {
                    "Go on by itself: off   Ctrl Shift H"
                },
                Tap::Background,
                on,
            )
            .aria_keyshortcuts("Control+Shift+H"),
        );
        if let Some(p) = self.lines.policy {
            controls = controls.child(
                button(
                    cx,
                    "queue-notice",
                    if p.tell {
                        "Tell me when it is done: on   Ctrl Shift T"
                    } else {
                        "Tell me when it is done: off   Ctrl Shift T"
                    },
                    Tap::Notice,
                    p.tell,
                )
                .aria_label(if p.tell {
                    "Tell me when it is done: on. One notice on this desktop, with counts only"
                } else {
                    "Tell me when it is done: off. One notice on this desktop, with counts only"
                })
                .aria_keyshortcuts("Control+Shift+T"),
            );
            let on = |on: bool| if on { "on" } else { "off" };
            let awake = format!("Stay awake while a run works: {}", on(p.awake));
            let news = format!("Look for new versions: {}", on(p.news));
            controls = controls
                .child(
                    button(cx, "queue-awake", awake.clone(), Tap::Awake, p.awake).aria_label(
                        format!("{awake}. Only on mains power, and only for work on this computer"),
                    ),
                )
                .child(
                    button(cx, "queue-news", news.clone(), Tap::News, p.news).aria_label(format!(
                        "{news}. Asks GitHub once a day for the newest version number. Nothing is installed"
                    )),
                );
        }
        let mut why = if on {
            "This computer looks every quarter of an hour, also with no window open and after a restart, while you are logged in. It goes on with the queue you started, with what repeats and with what you let GitHub start, and starts nothing else.".to_owned()
        } else {
            "Turn this on to let this computer go on with a queue you started after a restart, and start what repeats or what you let GitHub start, with no window open. It adds a timer to your account's service manager.".to_owned()
        };
        let mut who = Vec::<wb::Advisor>::new();
        let repeats = self.lines.repeats.iter();
        let repeats = repeats.map(|r| (&r.policy, &r.advisor, r.reviewer.as_ref()));
        let watches = self.lines.watches.iter();
        let watches = watches.map(|w| (&w.policy, &w.advisor, Some(&w.reviewer)));
        for (policy, advisor, reviewer) in repeats.chain(watches) {
            let all = std::iter::once(advisor).chain(reviewer);
            for a in all.flat_map(|a| policy.reach(a)) {
                if !who.contains(&a) {
                    who.push(a);
                }
            }
        }
        if !who.is_empty() {
            let names: Vec<String> = who.iter().map(wb::Advisor::place).collect();
            why += &format!(
                " That work {} each project's text to {}, within each run's limit of requests.{}",
                if on { "sends" } else { "would send" },
                names.join(", "),
                self.accounts.price(&who)
            );
        }
        if !self.lines.background.note.is_empty() {
            why += &format!(" {}", self.lines.background.note);
        }
        let mut body = body.child(controls).child(spoken(
            div().child(label(&why, 13., MUTED)),
            "queue-background-note",
            why.clone(),
        ));
        if self.project.is_some() {
            body = body.child(self.watch_rows(cx));
            let on = self.spoken();
            let say = match on {
                Some(a) => format!(
                    "In a private session you can say Start work on, then the goal. It starts after you heard it back and confirmed. In {}, {} answers and {} reviews, with at most {} requests for each goal.{}",
                    a.name,
                    a.policy.asks(&a.advisor),
                    a.policy.asks(&a.reviewer),
                    a.policy.consults,
                    self.accounts.price(&[a.policy.reach(&a.advisor), a.policy.reach(&a.reviewer)].concat())
                ) + &match a.questions {
                    0 => String::new(),
                    _ => format!(
                        " You can also say Ask about the result, then a question. {} answers from the recorded change and results, which are sent to them.",
                        a.policy.asks(&a.reviewer)
                    ),
                },
                None => "Turn this on to start new goals in this project from a private voice or glasses session, with the models chosen here.".to_owned(),
            };
            body = body
                .child(
                    row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            button(
                                cx,
                                "queue-spoken",
                                if on.is_some() {
                                    "New goals by voice and glasses: on   Ctrl Shift N"
                                } else {
                                    "New goals by voice and glasses: off   Ctrl Shift N"
                                },
                                Tap::Spoken,
                                on.is_some(),
                            )
                            .aria_keyshortcuts("Control+Shift+N"),
                        )
                        .children(on.map(|a| {
                            button(
                                cx,
                                "queue-daily",
                                format!("Up to {} a day", a.daily),
                                Tap::Daily,
                                false,
                            )
                        }))
                        .children(on.map(|a| {
                            button(
                                cx,
                                "queue-questions",
                                match a.questions {
                                    0 => "Questions about results: off".to_owned(),
                                    n => format!("Questions about results: up to {n} a day"),
                                },
                                Tap::Asks,
                                a.questions > 0,
                            )
                        })),
                )
                .child(spoken(
                    div().child(label(&say, 13., MUTED)),
                    "queue-spoken-note",
                    say.clone(),
                ));
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_says_where_it_stands_and_who_it_asks() {
        let mut i = wb::QueueItem {
            id: 1,
            project: 1,
            name: "Calculator".into(),
            goal: "Add triple".into(),
            policy: wb::Policy::default(),
            advisor: wb::Advisor::parse("Claude Code").unwrap(),
            reviewer: None,
            revises: None,
            state: wb::QueueState::Queued,
            run: None,
            outcome: None,
            note: "Waiting for power.".into(),
            place: String::new(),
            due: None,
            origin: None,
        };
        assert_eq!(
            entry(&i),
            "Queued. Calculator: Add triple. Claude Code answers and you choose the review. Waiting for power."
        );
        i.due = Some(wb::Due {
            at: 1,
            say: "22:30".into(),
        });
        assert!(entry(&i).contains("It starts by itself at 22:30."));
        i.due = None;
        i.state = wb::QueueState::Done;
        i.outcome = Some(wb::RunState::Waiting);
        i.note.clear();
        i.reviewer = wb::Advisor::parse("Codex");
        assert_eq!(
            entry(&i),
            "Needs you. Calculator: Add triple. Claude Code answers and Codex reviews."
        );
    }
}
