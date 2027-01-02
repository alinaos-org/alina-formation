//! Home: say what you want done, see what is under way, and what a first run
//! still needs. It reads this computer and the local ledger. It contacts no
//! provider.
use super::{bench as wb, *};
use runs::Visit;

#[derive(Default)]
pub(super) struct Start {
    pub(super) needs: Vec<wb::Need>,
    /// The worker's own sentence about what is missing, or that nothing is.
    said: String,
    queue: String,
    failed: bool,
    reading: bool,
    /// The owner asked to see what is set up although nothing is missing.
    pub(super) all: bool,
    /// How Formation itself is doing. A line that is not done needs the owner.
    pub(super) health: Vec<wb::Need>,
    /// The owner is reading what a repair loses.
    pub(super) mending: bool,
    /// Where the keys go meanwhile, so the next Tab reaches the answer.
    reads: Option<gpui::FocusHandle>,
}

const MENDS: &str = "Work since that copy is not in it. The queue is paused and open runs stop. The damaged file is kept for two weeks, and your projects are not touched.";

/// How the health report calls a version that is newer than this one.
const NEWER: &str = "New version";

const CHOICES: [(&str, Icon, &str, &str, &str, Action); 3] = [
    (
        "start-ask",
        Icon::Chat,
        "Ask and compare models",
        "Ask one model or several side by side, then keep the decision with its sources.",
        "4",
        Action::Go(Page::Local),
    ),
    (
        "start-team",
        Icon::Team,
        "Plan with a team",
        "Split a task into roles, hand each one a reviewed brief and bring the replies together.",
        "6",
        Action::Chat(LocalAction::Develop(local::DevAction::Open)),
    ),
    (
        "start-controls",
        Icon::Voice,
        "Use voice or glasses",
        "Open a private session to follow, correct or stop a project without this screen.",
        "3",
        Action::ProjectControls,
    ),
];

impl Desktop {
    /// Read what is ready, off the interface thread.
    pub(super) fn read_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.start.reading {
            return;
        }
        self.ask_start(
            vec![wb::Action::Ready, wb::Action::Queue, wb::Action::Health],
            window,
            cx,
        );
    }

    /// Say what a repair loses, or take the offer back.
    pub(super) fn offer_mend(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.start.mending = on;
        if on {
            let reads = self
                .start
                .reads
                .get_or_insert_with(|| cx.focus_handle().tab_stop(true));
            reads.focus(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// Bring back the last copy of the saved work, then read the page again.
    pub(super) fn mend(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.start.reading || !std::mem::take(&mut self.start.mending) {
            return;
        }
        self.focus.focus(window, cx);
        self.message = Some("Bringing back the last copy…".into());
        self.ask_start(
            vec![
                wb::Action::Mend { confirmed: true },
                wb::Action::Ready,
                wb::Action::Queue,
                wb::Action::Health,
            ],
            window,
            cx,
        );
    }

    fn ask_start(&mut self, asked: Vec<wb::Action>, window: &mut Window, cx: &mut Context<Self>) {
        let mending = matches!(asked[0], wb::Action::Mend { .. });
        self.start.reading = true;
        cx.spawn_in(window, async move |view, cx| {
            let mut answers = cx
                .background_executor()
                .spawn(async { asked.into_iter().map(runs::once).collect::<Vec<_>>() })
                .await;
            let _ = view.update_in(cx, |this, window, cx| {
                this.start.reading = false;
                this.start.failed = false;
                if mending {
                    this.message = Some(match answers.remove(0) {
                        Ok(_) => "The last copy is back. The queue is paused, and open runs are stopped. The damaged file is kept for two weeks.".into(),
                        Err(said) => said,
                    });
                }
                for answer in answers {
                    match answer {
                        Ok((said, wb::View::Ready { needs, .. })) => {
                            this.start.needs = needs;
                            this.start.said = said;
                        }
                        Ok((said, wb::View::Queue { items, repeats, .. })) => {
                            this.start.queue = if items.is_empty() && repeats.is_empty() {
                                String::new()
                            } else {
                                said
                            }
                        }
                        Ok((_, wb::View::Health { needs, .. })) => {
                            this.start.mending &= needs.iter().any(|n| !n.command.is_empty());
                            this.start.health = needs;
                        }
                        Ok(_) => {}
                        Err(said) => {
                            this.start.said = said;
                            this.start.failed = true;
                        }
                    }
                }
                if this.start.failed
                    && let Some(why) = this.start.health.iter().find(|n| n.key == "ledger" && !n.done)
                {
                    this.start.said = format!("{} needs you before anything can start.", why.title);
                }
                // The first read may create the ledger, so projects wait for it.
                match &this.runs {
                    Some(panel) => panel.update(cx, |panel, _| panel.refresh()),
                    None if !this.example => {
                        this.runs_panel(window, cx);
                    }
                    None => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn show_needs(&mut self) {
        self.start.all = !self.start.all;
    }

    fn missing(&self) -> bool {
        // The routes to a model come after the first four. One is enough.
        self.start.failed || self.start.needs.iter().take(4).any(|n| !n.done)
    }

    pub(super) fn start_page(&self, window: &Window, cx: &Context<Self>) -> Div {
        let mut page = col()
            .w_full()
            .max_w(px(720.) * theme::scale().sqrt())
            .gap_6()
            .pt(px(40.))
            .pb_8()
            .child(self.ask_card(window, cx));
        let missing = self.missing();
        if missing || self.start.needs.is_empty() {
            page = page.child(self.setup_list(cx));
        }
        let unwell = self.start.health.iter().any(|n| !n.done);
        if unwell {
            page = page.child(self.health_list(cx));
        }
        if let Some(news) = self.start.health.iter().find(|n| n.title == NEWER) {
            page = page.child(
                label(&news.detail, 13., Tone::Info)
                    .id("start-news")
                    .role(Role::Status)
                    .aria_label(news.detail.clone()),
            );
        }
        if let Some(open) = self.under_way(cx) {
            page = page.child(open);
        }
        let mut more = col().child(caption("Other ways to work").pb_2());
        for (id, kind, title, about, key, action) in CHOICES {
            more = more.child(separator()).child(
                self.line(cx, id, false, action)
                    .aria_label(format!("{title}. {about}"))
                    .aria_keyshortcuts(format!("Control+{key}"))
                    .py_3()
                    .gap_3()
                    .child(icon(kind, MUTED))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(heading(title, 14.))
                            .child(label(about, 13., MUTED)),
                    )
                    .when(theme::keys(), |b| b.child(keycap(&format!("Ctrl {key}")))),
            );
        }
        page = page.child(more);
        if !missing && !self.start.needs.is_empty() {
            page = page.child(self.setup_list(cx));
        }
        if self.start.all && !unwell && !self.start.health.is_empty() {
            page = page.child(self.health_list(cx));
        }
        page
    }

    /// Whether Formation can be left alone. What needs the owner has the
    /// control that settles it. The rest shows when it is asked for.
    fn health_list(&self, cx: &Context<Self>) -> Div {
        let s = &self.start;
        let mut list = col().child(caption("Health").pb_2());
        for need in s.health.iter().filter(|n| s.all || !n.done) {
            let mut said = col()
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(label(&need.detail, 13., MUTED));
            if !need.command.is_empty() && !s.mending {
                said = said.child(row().child(self.button(
                    cx,
                    "mend",
                    "Go back to the last copy…",
                    false,
                    Action::OfferMend(true),
                )));
            } else if !need.command.is_empty() {
                said = said
                    .child(
                        label(MENDS, 13., Tone::Warn)
                            .id("mend-about")
                            .when_some(s.reads.as_ref(), |d, reads| d.track_focus(reads))
                            .role(Role::Status)
                            .aria_label(MENDS),
                    )
                    .child(
                        row()
                            .flex_wrap()
                            .child(self.primary(cx, "mend-now", "Go back to it", Action::Mend))
                            .child(self.quiet(cx, "mend-not", "Not now", Action::OfferMend(false))),
                    );
            } else if !need.done && ["background", "queue", "repeats"].contains(&need.key.as_str())
            {
                said = said.child(row().ml(px(-11.)).child(self.quiet(
                    cx,
                    format!("health-{}-queue", need.key),
                    "Open the queue",
                    Action::Visit(Visit::Queue),
                )));
            }
            let standing = if need.done { "Well" } else { "Needs you" };
            list = list
                .child(separator())
                .child(need_row("health", need, standing).child(said));
        }
        list
    }

    fn ask_card(&self, window: &Window, cx: &Context<Self>) -> Div {
        const ABOUT: &str = "Describe a change. Formation builds and tests it in a private copy, and puts it on a branch when you say so.";
        let focus = self.idea.read(cx).focus.clone();
        let typing = focus.is_focused(window);
        let on = self.runs.as_ref().and_then(|panel| {
            let panel = panel.read(cx);
            panel
                .projects()
                .iter()
                .find(|p| Some(p.project) == panel.project())
                .map(|p| p.name.clone())
        });
        col()
            .gap_3()
            .child(heading("What should Formation work on?", 26.))
            .child(
                card()
                    .id("start-runs")
                    .role(Role::Group)
                    .aria_label(format!("Improve a project. {ABOUT}"))
                    .bg(rgb(Tone::Field))
                    .border_color(rgb(if typing {
                        Tone::Focus
                    } else {
                        Tone::EdgeStrong
                    }))
                    .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                        window.prevent_default();
                        focus.focus(window, cx)
                    })
                    .p_3()
                    .gap_3()
                    .child(self.idea.clone())
                    .child(
                        row()
                            .flex_wrap()
                            .ml(gpui::rems(-0.625))
                            .when_some(on, |r, name| {
                                r.child(
                                    self.quiet(cx, "idea-project", "", Action::DevelopmentRuns)
                                        .aria_label(format!("Project {name}. Choose another"))
                                        .child(icon(Icon::Folder, MUTED))
                                        .child(name)
                                        .child(icon(Icon::Down, MUTED)),
                                )
                            })
                            .child(spacer())
                            .child(
                                self.primary(cx, "idea-next", "Continue  ↵", Action::Idea)
                                    .aria_label("Continue to the run's settings"),
                            ),
                    ),
            )
            .child(label(ABOUT, 13., MUTED))
    }

    /// Runs and queued work that are not finished.
    fn under_way(&self, cx: &Context<Self>) -> Option<Div> {
        let mut list = col();
        let mut any = false;
        if let Some(panel) = &self.runs {
            let panel = panel.read(cx);
            let many = panel.projects().len() > 1;
            for (i, r) in panel
                .runs()
                .iter()
                .enumerate()
                .filter(|(_, r)| r.open())
                .take(5)
            {
                let (state, tone) = runs::state_name(r.state);
                any = true;
                list = list.child(separator()).child(
                    self.line(
                        cx,
                        format!("open-run-{i}"),
                        false,
                        Action::Visit(Visit::Run(i)),
                    )
                    .aria_label(format!(
                        "Open run. {}. {state}.",
                        r.goal.trim_end_matches('.')
                    ))
                    .py_2()
                    .gap_3()
                    .child(dot(tone))
                    .child(div().flex_1().min_w_0().truncate().child(r.goal.clone()))
                    .child(label(state, 12., MUTED)),
                );
            }
            for p in panel
                .projects()
                .iter()
                .filter(|p| many && p.open > 0 && Some(p.project) != panel.project())
            {
                any = true;
                list = list.child(separator()).child(
                    self.line(
                        cx,
                        format!("open-project-{}", p.project),
                        false,
                        Action::Visit(Visit::Project(p.project)),
                    )
                    .aria_label(format!("{}. {} open runs.", p.name, p.open))
                    .py_2()
                    .gap_3()
                    .child(icon(Icon::Folder, MUTED))
                    .child(div().flex_1().min_w_0().truncate().child(p.name.clone()))
                    .child(label(format!("{} open", p.open), 12., MUTED)),
                );
            }
        }
        if !self.start.queue.is_empty() {
            any = true;
            list = list
                .child(separator())
                .child(label(&self.start.queue, 13., Tone::Body).py_2().px_2());
        }
        any.then(|| col().child(caption("Under way").pb_2()).child(list))
    }

    fn setup_list(&self, cx: &Context<Self>) -> Div {
        let s = &self.start;
        let missing = self.missing();
        let said = if s.said.is_empty() {
            "Checking what is set up…"
        } else {
            &s.said
        };
        let full = missing || s.all;
        let again = self
            .quiet(cx, "start-refresh", "Check again   F5", Action::ReadStart)
            .aria_keyshortcuts("F5");
        let mut ready = col().gap_3().child(
            row()
                .items_start()
                .child(
                    dot(match (s.needs.is_empty(), missing) {
                        (true, false) => Tone::Faint,
                        (_, true) => Tone::Warn,
                        _ => GOOD,
                    })
                    .mt(px(7.) * theme::scale()),
                )
                .child(
                    label(said, 14., if missing { INK } else { MUTED })
                        .flex_1()
                        .min_w_0()
                        .id("start-status")
                        .role(Role::Status)
                        .aria_label(said.to_owned()),
                )
                .when(!missing && !s.needs.is_empty(), |r| {
                    r.child(self.quiet(
                        cx,
                        "start-all",
                        if s.all { "Hide setup" } else { "Show setup" },
                        Action::ShowNeeds,
                    ))
                })
                .child(again),
        );
        if !full {
            return ready;
        }
        let mut list = col();
        for (i, need) in s.needs.iter().enumerate() {
            // The routes to a model are shown until one of them works.
            if i >= 4 && s.needs[3].done && !need.done {
                continue;
            }
            let standing = if need.done { "Ready" } else { "Not set up" };
            list = list.child(separator()).child(
                need_row("need", need, standing)
                    .when(i >= 4, |d| d.pl_5())
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(label(&need.detail, 13., MUTED))
                            // The routes to a model say how to connect each one.
                            .when((i == 0 || i >= 4) && !need.command.is_empty(), |d| {
                                d.child(
                                    row()
                                        .flex_wrap()
                                        .child(label("In a terminal, run", 13., MUTED))
                                        .child(
                                            tag(need.command.clone(), INK)
                                                .font_family(theme::mono()),
                                        )
                                        .child(
                                            self.quiet(
                                                cx,
                                                format!("copy-{}", need.key),
                                                "Copy",
                                                Action::CopySetup(i),
                                            )
                                            .aria_label(format!("Copy {}", need.command)),
                                        ),
                                )
                            })
                            .when(need.key == "api" && !need.done, |d| {
                                d.child(row().ml(px(-11.)).child(self.quiet(
                                    cx,
                                    "start-accounts",
                                    "API accounts…",
                                    Action::Visit(runs::Visit::Accounts),
                                )))
                            }),
                    ),
            );
        }
        // The step that comes next has the control that settles it.
        let next = s.needs.iter().take(4).find(|n| !n.done);
        let settle = match next.map(|n| n.key.as_str()) {
            Some("repository") => Some(("Link a folder…", runs::Visit::Describe)),
            Some("checks") => Some(("Choose the checks…", runs::Visit::Checks)),
            _ => None,
        };
        if let Some((words, to)) = settle {
            ready = ready.child(row().child(self.button(
                cx,
                "start-next",
                words,
                false,
                Action::Visit(to),
            )));
        }
        ready.child(list)
    }

    pub(super) fn setup_command(&self, i: usize) -> Option<String> {
        let need = self.start.needs.get(i)?;
        (!need.command.is_empty()).then(|| need.command.clone())
    }
}

/// The mark and the name of one thing that was looked at.
fn need_row(list: &str, need: &wb::Need, standing: &str) -> gpui::Stateful<Div> {
    let mark = if need.done {
        icon(Icon::Check, GOOD).into_any_element()
    } else {
        div()
            .size(px(15.) * theme::scale())
            .flex_shrink_0()
            .p(px(2.))
            .child(
                div()
                    .size_full()
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(if list == "health" {
                        Tone::Warn
                    } else {
                        Tone::Faint
                    })),
            )
            .into_any_element()
    };
    row()
        .id(format!("{list}-{}", need.key))
        .role(Role::ListItem)
        .aria_label(format!("{}. {standing}. {}", need.title, need.detail))
        .items_start()
        .gap_3()
        .py_2()
        .child(div().pt(px(2.)).child(mark))
        .child(
            label(&need.title, 13., if need.done { MUTED } else { INK })
                .w(px(150.) * theme::scale())
                .flex_shrink_0(),
        )
}
