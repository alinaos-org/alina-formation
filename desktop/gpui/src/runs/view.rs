use super::*;

pub(super) const WARN: Tone = Tone::Warn;
const BAD: Tone = Tone::Bad;
const BLUE: Tone = Tone::Info;

pub(super) fn button(
    cx: &Context<Panel>,
    id: impl Into<gpui::ElementId>,
    text: impl Into<String>,
    tap: Tap,
    active: bool,
) -> Stateful<Div> {
    let text = text.into();
    let look = Look::usual(&text, active);
    control(row().id(id), text, look)
        .on_click(cx.listener(move |this, _, w, cx| this.act(tap, w, cx)))
}

/// Words alone, for a row that holds many.
pub(super) fn quiet(
    cx: &Context<Panel>,
    id: impl Into<gpui::ElementId>,
    text: impl Into<String>,
    tap: Tap,
) -> Stateful<Div> {
    control(row().id(id), text, Look::Quiet)
        .on_click(cx.listener(move |this, _, w, cx| this.act(tap, w, cx)))
}

/// The one control a page wants pressed.
pub(super) fn primary(
    cx: &Context<Panel>,
    id: impl Into<gpui::ElementId>,
    text: impl Into<String>,
    tap: Tap,
) -> Stateful<Div> {
    control(row().id(id), text, Look::Primary)
        .on_click(cx.listener(move |this, _, w, cx| this.act(tap, w, cx)))
}

/// Plain text is not announced. A block that matters gets one spoken label.
pub(super) fn spoken(block: Div, id: impl Into<gpui::ElementId>, text: String) -> Stateful<Div> {
    block.id(id).role(Role::Group).aria_label(text)
}

pub(super) fn hint(text: impl Into<String>) -> Div {
    label(text, 13., MUTED)
}

pub(crate) fn state_name(state: wb::RunState) -> (&'static str, Tone) {
    match state {
        wb::RunState::Working => ("Working", BLUE),
        wb::RunState::Waiting => ("Waiting for a reply", WARN),
        wb::RunState::Stopped => ("Stopped", WARN),
        wb::RunState::Verified => ("Verified", GOOD),
        wb::RunState::Unverified => ("Not verified", BAD),
    }
}

/// A split run names who it waits for, and a part at work is not a wait.
fn standing(run: &wb::RunView) -> (&'static str, Tone) {
    match run.ask.as_deref() {
        Some(wb::Ask::Approve { .. }) => ("Waiting for you", WARN),
        Some(wb::Ask::Part { .. }) if run.active && run.state == wb::RunState::Waiting => {
            ("Working", BLUE)
        }
        Some(wb::Ask::Race { .. })
            if (run.active || !run.asking.is_empty()) && run.state == wb::RunState::Waiting =>
        {
            ("Racing", BLUE)
        }
        _ if run.resumes.is_some() => ("Waiting for its subscription", BLUE),
        _ => state_name(run.state),
    }
}

/// Why each improvement that waits for the owner was proposed.
fn reasons(run: &wb::RunView) -> Option<Stateful<Div>> {
    let whys: Vec<String> = run
        .parts
        .iter()
        .filter(|p| !settled(p) && !p.why.is_empty())
        .map(|p| p.why.clone())
        .collect();
    if whys.is_empty() {
        return None;
    }
    let mut list = col().gap_1().child(hint("Why, in the same order"));
    for (i, why) in whys.iter().enumerate() {
        list = list.child(label(format!("{}. {why}", i + 1), 13., MUTED));
    }
    Some(spoken(
        list,
        "runs-reasons",
        format!("Why, in the same order. {}", whys.join(" ")),
    ))
}

/// The parts of a split goal, each with where it stands.
fn portions(
    run: &wb::RunView,
    mut also: impl FnMut(usize, &wb::Portion) -> Option<gpui::AnyElement>,
) -> Div {
    let shift = run.policy.shift.is_some();
    let (title, one, about) = if shift {
        (
            "Improvements",
            "Improvement",
            "Each one is a run of its own, on top of those before it. What does not stand is left out, and at the end every check runs on all of them at once.",
        )
    } else {
        (
            "Parts",
            "Part",
            "Each part is a run of its own, on top of the parts before it. At the end the whole change is checked and reviewed once more.",
        )
    };
    let mut list = col().gap_1().child(heading(title, 17.)).child(hint(about));
    for (i, p) in run.parts.iter().enumerate() {
        let (name, color) = match p.state {
            _ if p.done => ("Done", GOOD),
            _ if !p.left.is_empty() => ("Left out", WARN),
            Some(state) if run.state != wb::RunState::Unverified => match state {
                wb::RunState::Waiting | wb::RunState::Working => ("In progress", BLUE),
                other => state_name(other),
            },
            _ => ("Not started", MUTED),
        };
        let tries = match p.failed.len() {
            _ if !p.left.is_empty() => format!(" {}", p.left),
            0 => String::new(),
            1 => " One earlier run did not stand.".into(),
            n => format!(" {n} earlier runs did not stand."),
        };
        let what = if p.summary.is_empty() {
            tries
        } else {
            format!("{}.{tries}", p.summary.trim_end_matches('.'))
        };
        let what = if p.why.is_empty() {
            what
        } else {
            format!(
                "Why: {}. {}",
                p.why.trim_end_matches('.'),
                what.trim_start()
            )
        };
        list = list.child(
            spoken(
                row()
                    .gap_3()
                    .py_1()
                    .items_start()
                    .child(tag(format!("{}", i + 1), color))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(label(&p.goal, 14., INK))
                            .when(!what.is_empty(), |c| c.child(hint(what.trim()))),
                    )
                    .child(label(name, 13., color)),
                gpui::SharedString::from(format!("part-{i}")),
                format!(
                    "{one} {}. {}. {name}. {}",
                    i + 1,
                    p.goal.trim_end_matches('.'),
                    what.trim()
                ),
            )
            .role(Role::ListItem),
        );
        if let Some(more) = also(i, p) {
            list = list.child(more);
        }
    }
    list
}

/// The models in a race, how far each one got and which change is kept.
fn racers(
    run: &wb::RunView,
    mut also: impl FnMut(usize, &wb::Racer) -> Option<gpui::AnyElement>,
) -> Div {
    let over = run.racers.iter().any(|r| r.kept);
    let about = if over {
        "Each model worked in a copy of its own, against the same checks. The kept change is the result below. You can keep another one that passed, and change your mind until it is on a branch."
    } else {
        "Each model works in a copy of its own, against the same checks. Their checks take turns. Formation keeps the best change that passes."
    };
    let mut list = col()
        .gap_1()
        .child(heading("Models in this race", 17.))
        .child(hint(about));
    for (i, r) in run.racers.iter().enumerate() {
        let (name, color) = match r.state {
            _ if r.kept => ("Kept", GOOD),
            Some(wb::RunState::Verified) => ("Passed", GOOD),
            Some(wb::RunState::Unverified) => ("Out", MUTED),
            Some(wb::RunState::Stopped) => ("Stopped", WARN),
            Some(_) => ("In progress", BLUE),
            None => ("Not started", MUTED),
        };
        let mut what = format!("It {}.", r.doing.trim_end_matches('.'));
        if r.stands() {
            what.push_str(&format!(
                " {} changed {} in {} {}.",
                r.lines,
                if r.lines == 1 { "line" } else { "lines" },
                r.files,
                if r.files == 1 { "file" } else { "files" }
            ));
            if !r.accepted.is_empty() {
                what.push_str(&format!(" Accepted by {}.", r.accepted));
            }
        }
        if !r.summary.is_empty() {
            what.push_str(&format!(" {}.", r.summary.trim_end_matches('.')));
        }
        if r.worse > 0 {
            what.push_str(&format!(
                " {} outside the criteria may be worse.",
                if r.worse == 1 {
                    "1 check".into()
                } else {
                    format!("{} checks", r.worse)
                }
            ));
        }
        if r.altered > 0 {
            what.push_str(" It rewrites tests you already had.");
        }
        let why = if r.kept {
            format!("Why it was kept: {}", r.why)
        } else {
            String::new()
        };
        list = list.child(
            spoken(
                row()
                    .gap_3()
                    .py_1()
                    .items_start()
                    .child(tag(format!("{}", i + 1), color))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(label(&r.by, 14., INK))
                            .child(hint(&what))
                            .when(!why.is_empty(), |c| c.child(label(&why, 13., GOOD))),
                    )
                    .child(label(name, 13., color)),
                gpui::SharedString::from(format!("racer-{i}")),
                format!("Model {}. {}. {name}. {what} {why}", i + 1, r.by),
            )
            .role(Role::ListItem),
        );
        if let Some(more) = also(i, r) {
            list = list.child(more);
        }
    }
    list
}

fn outcome(result: Option<wb::Outcome>, millis: Option<u64>) -> (String, Tone) {
    match result {
        None => ("not measured".into(), MUTED),
        Some(wb::Outcome::Passed) => (format!("passed{}", took(millis)), GOOD),
        Some(wb::Outcome::Failed) => (format!("failed{}", took(millis)), BAD),
        Some(other) => (other.code().replace('_', " "), WARN),
    }
}

fn expected(before: wb::Before) -> &'static str {
    match before {
        wb::Before::Passes => "must already pass",
        wb::Before::Fails => "must fail first",
        wb::Before::Any => "either",
    }
}

fn checks(table: &[wb::Row]) -> Div {
    let mut list = col().gap_1();
    for r in table {
        let (before, mut before_color) = outcome(r.before, r.before_millis);
        if r.expected_before == wb::Before::Fails && r.before == Some(wb::Outcome::Failed) {
            // It had to fail first, so this is nothing to worry about.
            before_color = MUTED;
        }
        let (after, after_color) = outcome(r.after, r.after_millis);
        list = list.child(
            row()
                .id(gpui::SharedString::from(format!("check-{}", r.check)))
                .role(Role::ListItem)
                .aria_label(format!(
                    "Check {}. Before the change: {before}. After the change: {after}.",
                    r.check
                ))
                .flex_wrap()
                .gap_3()
                .py_1()
                .child(label(&r.check, 14., INK).w(px(170.)).truncate())
                .child(label(format!("Before: {before}"), 14., before_color).w(px(230.)))
                .child(label(format!("After: {after}"), 14., after_color).w(px(230.)))
                .child(hint(expected(r.expected_before))),
        );
    }
    list
}

/// Granted checks the criteria left out, with what they printed only after
/// the change. A reader hears the same lines.
fn beside(asides: &[wb::Aside]) -> Div {
    let mut list = col().gap_2();
    for a in asides {
        let (before, before_color) = outcome(Some(a.before), None);
        let (after, after_color) = outcome(Some(a.after), None);
        let new = a.added.len() + a.more as usize;
        let mut said = match (a.worse(), new) {
            (false, _) => "No worse than before.".to_owned(),
            (true, 0) => "Worse than before.".to_owned(),
            (true, 1) => "It printed 1 line it did not print before.".to_owned(),
            (true, n) => format!("It printed {n} lines it did not print before."),
        };
        if a.partial {
            said.push_str(" Only the end of its output was compared.");
        }
        let mut item = col()
            .id(gpui::SharedString::from(format!("beside-{}", a.check)))
            .role(Role::ListItem)
            .aria_label(format!(
                "Check {}. Before the change: {before}. After the change: {after}. {said} {}",
                a.check,
                a.added.join(". ")
            ))
            .gap_1()
            .child(
                row()
                    .flex_wrap()
                    .gap_3()
                    .child(label(&a.check, 14., INK).w(px(170.)).truncate())
                    .child(label(format!("Before: {before}"), 14., before_color).w(px(230.)))
                    .child(label(format!("After: {after}"), 14., after_color).w(px(230.))),
            )
            .child(label(&said, 14., if a.worse() { WARN } else { MUTED }));
        for line in &a.added {
            item = item.child(label(line, 13., MUTED));
        }
        if a.more > 0 {
            item = item.child(hint(format!("And {} more.", a.more)));
        }
        list = list.child(item);
    }
    list
}

impl Panel {
    fn status_line(&self) -> Stateful<Div> {
        label(&self.status, 15., INK)
            .id("runs-status")
            .track_focus(&self.result)
            .role(Role::Status)
            .aria_label(self.summary())
    }

    /// The status and what it means on this screen, for a reader.
    fn summary(&self) -> String {
        let mut said = self.status.clone();
        match &self.run {
            None if self.projects.is_empty() => {}
            None if self.runs.is_empty() => {
                said.push_str(" This project has no development runs yet.");
            }
            None => said.push_str(&format!(
                " {} listed. Control 1 to 9 opens one.",
                if self.runs.len() == 1 {
                    "1 run is".into()
                } else {
                    format!("{} runs are", self.runs.len())
                }
            )),
            Some(run) => {
                if run.state == wb::RunState::Working
                    && !run.active
                    && run.away.is_none()
                    && !self.driving(run)
                {
                    said.push_str(" No worker is advancing this run. Resume continues it.");
                }
                if run.halting {
                    said.push_str(" A stop was asked for and is not yet confirmed.");
                }
            }
        }
        said
    }

    fn home(&self, window: &Window, cx: &Context<Self>) -> Div {
        let mut body = col().gap_4().child(self.status_line());
        if self.projects.is_empty() {
            return if self.loaded {
                body.child(self.link_card(window, cx))
            } else {
                body.child(card().p_4().child(hint("Reading your linked projects…")))
            };
        }
        let mut picker = row().flex_wrap().gap_2();
        for (i, p) in self.projects.iter().enumerate() {
            let chosen = Some(p.project) == self.project;
            picker = picker.child(
                button(
                    cx,
                    gpui::SharedString::from(format!("project-{i}")),
                    p.name.clone(),
                    Tap::Project(i),
                    chosen,
                )
                .aria_label(format!(
                    "Project {}{}. {} open of {} development runs.",
                    p.name,
                    if chosen { ", selected" } else { "" },
                    p.open,
                    p.runs
                )),
            );
        }
        picker = picker.child(spacer()).child(
            quiet(
                cx,
                "linking",
                if self.setup.linking {
                    "Not now   Ctrl L"
                } else {
                    "Link a repository…   Ctrl L"
                },
                Tap::Linking,
            )
            .aria_keyshortcuts("Control+L"),
        );
        picker = picker.child(
            quiet(
                cx,
                "accounts",
                if self.accounts.open {
                    "Close API accounts   Ctrl B"
                } else {
                    "API accounts…   Ctrl B"
                },
                Tap::Accounts,
            )
            .aria_keyshortcuts("Control+B"),
        );
        picker = picker.child(
            quiet(
                cx,
                "machines",
                if self.machines.open {
                    "Close other computers   Ctrl T"
                } else {
                    "Other computers…   Ctrl T"
                },
                Tap::Machines,
            )
            .aria_keyshortcuts("Control+T"),
        );
        picker = picker.child(
            quiet(
                cx,
                "past",
                if self.past.open {
                    "Close past work   Ctrl Shift S"
                } else {
                    "Past work…   Ctrl Shift S"
                },
                Tap::Past,
            )
            .aria_label("Past work. Find an earlier run, see use over time and remove old results")
            .aria_keyshortcuts("Control+Shift+S"),
        );
        body = body.child(picker);
        if self.past.open {
            body = body.child(self.past_card(window, cx));
        }
        if self.machines.open {
            body = body.child(self.machines_card(window, cx));
        }
        if self.accounts.open {
            body = body.child(self.accounts_card(window, cx));
        }
        if self.lines.open {
            body = body.child(self.queue_card(cx));
        }
        if self.setup.linking {
            body = body.child(self.link_card(window, cx));
        }
        let granted = self
            .projects
            .iter()
            .find(|p| Some(p.project) == self.project)
            .map_or(0, |p| p.checks);
        if let Some(card) = self.grant_card(window, cx) {
            body = body.child(card);
        } else {
            let standing = match granted {
                0 => "No checks are granted for this project. A run can prove nothing without one."
                    .to_owned(),
                1 => "1 check is granted for this project.".into(),
                n => format!("{n} checks are granted for this project."),
            } + &self.checked_on();
            body = body.child(
                row()
                    .flex_wrap()
                    .gap_3()
                    .child(spoken(
                        div().child(label(
                            &standing,
                            14.,
                            if granted == 0 { WARN } else { MUTED },
                        )),
                        "runs-granted",
                        standing.clone(),
                    ))
                    .child(
                        button(
                            cx,
                            "suggest",
                            if granted == 0 {
                                "Suggest checks   Ctrl U"
                            } else {
                                "Change checks…   Ctrl U"
                            },
                            Tap::Suggest,
                            granted == 0,
                        )
                        .aria_keyshortcuts("Control+U"),
                    ),
            );
        }
        body = match self.rules_card(window, cx) {
            Some(card) => body.child(card),
            None => body.children(self.rules_row(cx)),
        };
        let focus = self.goal.read(cx).focus.clone();
        let typing = focus.is_focused(window);
        body = body
            .child(
                col()
                    .gap_3()
                    .child(heading("Describe an improvement", 20.))
                    .child(
                        card()
                            .bg(rgb(Tone::Field))
                            .border_color(rgb(if typing { Tone::Focus } else { Tone::EdgeStrong }))
                            .on_drop(cx.listener(|this, dropped: &gpui::ExternalPaths, _, cx| {
                                this.hand_over(dropped.paths(), cx)
                            }))
                            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                                window.prevent_default();
                                focus.focus(window, cx)
                            })
                            .p_3()
                            .gap_3()
                            .child(self.goal.clone())
                            .child(self.attached_row(&[], cx))
                            .children(self.origin_row(cx))
                            .child(
                                self.team_row(cx).child(spacer()).child(
                                    primary(cx, "begin", "Start   Ctrl Enter", Tap::Begin)
                                        .aria_keyshortcuts("Control+Enter"),
                                ),
                            ),
                    )
                    .children(self.later_row(window, cx))
                    .child(hint(
                        "Formation inspects the repository, freezes how success is measured, then builds and tests each proposal in a private copy. Your files are only read.",
                    ))
                    .children(self.choosing_card(window, cx))
                    .children(self.advice_row(cx))
                    .child(self.plan_card(cx))
                    .child(
                        row()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                quiet(
                                    cx,
                                    "enqueue",
                                    match self.start_time(cx) {
                                        _ if self.plan.every().is_some() => {
                                            "Repeat it   Ctrl Shift Enter".into()
                                        }
                                        Ok(Some(start)) => {
                                            format!("Start it {}   Ctrl Shift Enter", start.say())
                                        }
                                        _ => "Add to queue   Ctrl Shift Enter".to_owned(),
                                    },
                                    Tap::Enqueue,
                                )
                                .aria_keyshortcuts("Control+Shift+Enter"),
                            )
                            .children(self.plan.every().is_none().then(|| {
                                quiet(
                                    cx,
                                    "later",
                                    if self.later {
                                        "No set time   Ctrl Shift E"
                                    } else {
                                        "Start at a set time…   Ctrl Shift E"
                                    },
                                    Tap::Later,
                                )
                                .aria_keyshortcuts("Control+Shift+E")
                            }))
                            .child(
                                quiet(
                                    cx,
                                    "queue",
                                    if self.lines.open {
                                        "Hide queue   Ctrl J"
                                    } else {
                                        "Queue   Ctrl J"
                                    },
                                    Tap::Lines,
                                )
                                .aria_keyshortcuts("Control+J"),
                            )
                            .child(
                                quiet(
                                    cx,
                                    "issues",
                                    if self.issues.open {
                                        "Hide issues   Ctrl G"
                                    } else {
                                        "From an issue   Ctrl G"
                                    },
                                    Tap::Issues,
                                )
                                .aria_keyshortcuts("Control+G"),
                            )
                            .child(quiet(
                                cx,
                                "advanced",
                                if self.advanced {
                                    "Hide recorded replies   Ctrl E"
                                } else {
                                    "Recorded replies   Ctrl E"
                                },
                                Tap::Advanced,
                            )),
                    ),
            );
        body = body.children(self.issues_card(cx));
        if self.advanced {
            body = body.child(
                card()
                    .p_4()
                    .gap_2()
                    .child(hint(
                        "A recorded script supplies every reply, and the run is labelled simulated. Without one, the run waits until you ask a client or a trusted host replies.",
                    ))
                    .child(views::field(&self.file, window, cx)),
            );
        }
        body = body.children(self.late_card(cx));
        let mut list = col().child(
            row()
                .pb_2()
                .child(caption("Runs"))
                .child(spacer())
                // The open list of issues has these keys.
                .when(!self.issues.open, |r| r.child(hint("Ctrl 1–9 to open"))),
        );
        if self.runs.is_empty() {
            list = list.child(hint("This project has no development runs yet."));
        }
        for (i, r) in self.runs.iter().enumerate().take(9) {
            let (name, color) = state_name(r.state);
            let late = self.late.contains(&r.id);
            let at = format!(
                "Stage {} of {}, {}",
                r.stage.number(),
                wb::Stage::ALL.len(),
                r.stage.doing()
            );
            list = list.child(separator()).child(
                quiet(
                    cx,
                    gpui::SharedString::from(format!("run-{i}")),
                    "",
                    Tap::Open(i),
                )
                .aria_label(format!(
                    "Open run {}. {}. {name}. {at}.{}{}",
                    i + 1,
                    r.goal.trim_end_matches('.'),
                    if r.simulated {
                        " Its replies are simulated."
                    } else {
                        ""
                    },
                    if late {
                        " Your project has moved on since."
                    } else {
                        ""
                    }
                ))
                .aria_keyshortcuts(format!("Control+{}", i + 1))
                .gap_3()
                .py_2()
                .w_full()
                .font_weight(FontWeight::NORMAL)
                .child(dot(color))
                .child(
                    col()
                        .min_w_0()
                        .flex_1()
                        .child(heading(&r.goal, 14.).truncate())
                        .child(hint(at).truncate()),
                )
                .when(late, |b| b.child(tag("Older commit", MUTED)))
                .when(r.simulated, |b| b.child(tag("Simulated", MUTED)))
                .child(label(name, 13., MUTED)),
            );
        }
        body.child(list)
    }

    fn opened(&self, run: &wb::RunView, window: &Window, cx: &Context<Self>) -> Div {
        let driving = self.driving(run);
        let offer = offer(run, driving, self.setup.team);
        let (name, color) = standing(run);
        let at = run.stage.number();
        let mut bar = row()
            .id("runs-progress")
            .role(Role::ProgressIndicator)
            .aria_label(format!(
                "Stage {at} of {}, {}",
                wb::Stage::ALL.len(),
                run.stage.doing()
            ))
            .gap_1();
        for i in 1..=wb::Stage::ALL.len() {
            bar = bar.child(div().h(px(4.)).flex_1().rounded(theme::corner(0.6)).bg(rgb(
                if i < at || (i == at && run.state == wb::RunState::Verified) {
                    ACCENT
                } else if i == at {
                    color
                } else {
                    EDGE
                },
            )));
        }
        let mut body = col()
            .gap_4()
            .child(
                row()
                    .flex_wrap()
                    .gap_2()
                    .child(tag(name, color))
                    .child(tag(format!("Stage {at} of {}", wb::Stage::ALL.len()), INK))
                    .when(!run.parts.is_empty(), |r| {
                        let done = run.parts.iter().filter(|p| p.done).count();
                        let left = run.parts.iter().filter(|p| !p.left.is_empty()).count();
                        r.child(tag(
                            if run.policy.shift.is_some() {
                                format!("{done} done, {left} left out")
                            } else {
                                format!("{done} of {} parts done", run.parts.len())
                            },
                            INK,
                        ))
                    })
                    .when(run.attempt > 0, |r| {
                        r.child(tag(
                            format!("Attempt {} of {}", run.attempt, run.policy.attempts),
                            INK,
                        ))
                    })
                    .when(run.simulated, |r| r.child(tag("Simulated replies", MUTED))),
            )
            .child(heading(&run.goal, 20.))
            .children(attached::line(&run.policy))
            .when_some(run.origin.as_ref(), |b, origin| {
                let said = format!("From {}.", origin.say());
                b.child(spoken(
                    div().child(hint(&said)),
                    "runs-origin",
                    said.clone(),
                ))
            })
            .when_some(run.revises.as_ref(), |b, earlier| {
                let said = match earlier.how {
                    wb::From::Change => format!(
                        "This changes a finished result and holds both. Asked for before: {}",
                        earlier.goals.join(" Then: ")
                    ),
                    wb::From::Move => {
                        "This makes a finished change again on a newer commit of your project."
                            .into()
                    }
                    wb::From::Redo => {
                        "This does a finished goal again on a newer commit of your project.".into()
                    }
                };
                b.child(spoken(
                    div().child(hint(&said)),
                    "runs-revises",
                    said.clone(),
                ))
            })
            .child(bar)
            .child(self.status_line());
        body = body.children(self.place_card(run, cx));
        if run.state == wb::RunState::Working && !run.active && !driving && run.away.is_none() {
            body = body.child(label(
                "No worker is advancing this run. Resume continues from the last recorded step.",
                14.,
                WARN,
            ));
        }
        if run.halting {
            body = body.child(label(
                "A stop was asked for. Formation ends the check in progress and confirms it before it reports stopped.",
                14.,
                WARN,
            ));
        }
        if driving || run.active && run.away.is_none() {
            let lines = progress(driving, &self.doing, self.checking.as_ref(), run.stage);
            let mut now = card().p_3().gap_1().child(hint("What Formation is doing"));
            for line in &lines {
                now = now.child(label(line, 14., INK));
            }
            body = body.child(spoken(
                now,
                "runs-now",
                format!("What Formation is doing. {}", lines.join(" ")),
            ));
        }
        if !run.parts.is_empty() && !offer.parts {
            body = body.child(portions(run, |i, p| {
                (offer.leave && p.done).then(|| {
                    let out = self.leaving.contains(&(i as u32 + 1));
                    let key = if i < 9 {
                        format!("   Ctrl {}", i + 1)
                    } else {
                        String::new()
                    };
                    row()
                        .pb_1()
                        .pl(px(35.))
                        .child(
                            button(
                                cx,
                                gpui::SharedString::from(format!("leave-{i}")),
                                if out {
                                    format!("Keep it after all{key}")
                                } else {
                                    format!("Leave it out{key}")
                                },
                                Tap::Leave(i),
                                false,
                            )
                            .aria_label(if out {
                                format!("Keep improvement {} after all", i + 1)
                            } else {
                                format!("Leave out improvement {}", i + 1)
                            }),
                        )
                        .into_any_element()
                })
            }));
            if offer.leave && !self.leaving.is_empty() {
                let which: Vec<String> = self.leaving.iter().map(u32::to_string).collect();
                let which = which.join(" and ");
                let said = format!(
                    "Leave out improvement {which}? Formation puts the others together again and runs every check on them. It asks no model. If they do not pass, everything stays as it is. If they do, this cannot be taken back. Esc keeps them all."
                );
                body = body
                    .child(spoken(
                        div().child(label(&said, 14., WARN)),
                        "runs-leave-warning",
                        said.clone(),
                    ))
                    .child(
                        row().child(
                            primary(
                                cx,
                                "confirm-leave",
                                format!("Leave out {which}   Ctrl Shift X"),
                                Tap::ConfirmLeave,
                            )
                            .aria_keyshortcuts("Control+Shift+X"),
                        ),
                    );
            }
        }
        if offer.parts {
            body = body.child(self.parts_card(run, window, cx));
        }
        if !run.racers.is_empty() {
            body = body.child(racers(run, |i, r| {
                let one = if offer.keep && r.stands() && !r.kept {
                    button(
                        cx,
                        gpui::SharedString::from(format!("keep-{i}")),
                        format!("Keep this one instead   Ctrl {}", i + 1),
                        Tap::Keep(i),
                        false,
                    )
                    .aria_label(format!("Keep the change by {} instead", r.by))
                    .aria_keyshortcuts(format!("Control+{}", i + 1))
                } else if offer.stop && running(r) {
                    quiet(
                        cx,
                        gpui::SharedString::from(format!("withdraw-{i}")),
                        "Take it out of the race",
                        Tap::Withdraw(i),
                    )
                    .aria_label(format!("Take {} out of the race for good", r.by))
                } else {
                    return None;
                };
                Some(row().pb_1().pl(px(35.)).child(one).into_any_element())
            }));
        }
        if let Some(ask) = front(run).ask.as_deref().filter(|_| offer.reply) {
            const NO_MODEL: &str = "No model answers by itself. Nothing is sent until you ask one.";
            let mut lines = vec![needs(ask)];
            if let wb::Ask::Change { feedback, .. } = ask {
                lines.extend(
                    feedback
                        .iter()
                        // Only what the last attempt lacked. The rest is for
                        // whoever writes the next one.
                        .filter(|f| !matches!(f.kind.as_str(), "tried" | "earlier"))
                        .take(6)
                        .map(|f| format!("{}: {}", f.name, f.detail)),
                );
            }
            let mut wait = card().p_3().gap_2().child(label(&lines[0], 14., WARN));
            for line in &lines[1..] {
                wait = wait.child(hint(line));
            }
            wait = wait.child(hint(NO_MODEL));
            lines.push(NO_MODEL.into());
            let mut wait = spoken(wait, "runs-needs", lines.join(" "));
            if let Some(more) = offer.allow {
                let said = format!(
                    "This run has made {} model requests and may make no more here. You can raise its ceiling to {more}. That asks nobody by itself.",
                    run.consults
                );
                wait = wait
                    .child(spoken(
                        div().child(label(&said, 13., WARN)),
                        "runs-spent",
                        said.clone(),
                    ))
                    .child(row().child(button(
                        cx,
                        "allow",
                        format!("Allow up to {more} requests"),
                        Tap::Allow,
                        false,
                    )));
            }
            if !run.simulated && offer.allow.is_none() && run.consults < run.policy.consults {
                wait = wait.child(self.team_row(cx));
                if offer.consult.is_none() {
                    const CHOOSE: &str = "Choose who reviews this change. Its author cannot.";
                    wait = wait.child(spoken(
                        div().child(hint(CHOOSE)),
                        "runs-choose-reviewer",
                        CHOOSE.into(),
                    ));
                }
            }
            if let Some((asked, left)) = offer.consult {
                let policy = &run.policy;
                let itself = asked.client == wb::Client::Auto;
                let who = choosing::who(policy, &asked);
                let mut advisors = policy.reach(&asked);
                let review = matches!(ask, wb::Ask::Review { .. });
                let then = if review {
                    let next = self.setup.team.answers();
                    advisors.extend(policy.reach(&next));
                    format!(
                        "If it rejects the change, {} may be asked for another",
                        choosing::who(policy, &next)
                    )
                } else if let Some(reviewer) = self.setup.team.reviews() {
                    advisors.extend(policy.reach(&reviewer));
                    format!("{} reviews the change", choosing::whom(policy, &reviewer))
                } else {
                    "The run waits at the review of the change".into()
                };
                let then = if run.policy.race.is_empty() {
                    then
                } else {
                    format!(
                        "{} each make the change, and another model reviews each one",
                        run.policy.racing()
                    )
                };
                let clients = choosing::clients(&advisors);
                let price = self.accounts.price(&advisors);
                let counts = if !advisors.iter().any(|a| a.client.subscribed()) {
                    ""
                } else if advisors.iter().all(|a| a.client.subscribed()) {
                    " and counts toward that subscription"
                } else {
                    ", and counts toward a subscription where one is used"
                };
                wait = wait.child(if self.consulting {
                    let asks = if itself {
                        format!("{} answers", choosing::whom(policy, &asked))
                    } else {
                        format!("Ask {who}? It answers")
                    };
                    let files = match policy.files() {
                        none if none.is_empty() => none,
                        all => format!(" These files go along each time: {all}."),
                    };
                    let warning = format!(
                        "{asks} this request and the ones that follow, up to {left} more model {}. {then}. Each request sends this project's text to your {clients}{counts}.{files}{price} Esc cancels.",
                        if left == 1 { "request" } else { "requests" }
                    );
                    col()
                        .gap_2()
                        .child(spoken(
                            div().child(label(&warning, 13., WARN)),
                            "runs-consult-warning",
                            warning.clone(),
                        ))
                        .child(row().child(
                            primary(
                                cx,
                                "confirm-consult",
                                if itself {
                                    "Let Formation choose and send   Ctrl Shift G".into()
                                } else {
                                    format!("Send to {who}   Ctrl Shift G")
                                },
                                Tap::ConfirmConsult,
                            )
                            .aria_keyshortcuts("Control+Shift+G"),
                        ))
                } else {
                    col().child(row().child(
                        primary(
                            cx,
                            "consult",
                            if itself {
                                "Let Formation choose who to ask…   Ctrl G".into()
                            } else {
                                format!("Ask {who}…   Ctrl G")
                            },
                            Tap::Consult,
                        )
                        .aria_keyshortcuts("Control+G"),
                    ))
                });
            }
            if self.advanced {
                wait = wait
                    .child(views::field(&self.file, window, cx))
                    .child(row().child(button(
                        cx,
                        "reply",
                        "Send recorded reply",
                        Tap::Reply,
                        false,
                    )));
            }
            body = body.child(wait);
        }
        if !run.table.is_empty() {
            body = body.child(
                col()
                    .gap_2()
                    .child(heading("Checks", 17.))
                    .child(hint(
                        "Formation ran these itself with no network. Only they can verify a run.",
                    ))
                    .child(checks(&run.table)),
            );
        }
        if !run.sights.is_empty() {
            body = body.child(self.pictures.card(&run.sights));
        }
        if !run.altered.is_empty() {
            let said = format!(
                "This change removes or rewrites lines in tests you already had: {}. The checks pass with the new versions. Read what the old ones expected before you keep it.",
                run.altered.join(", ")
            );
            body = body.child(spoken(
                card().p_3().child(label(&said, 14., WARN)),
                "runs-altered",
                said.clone(),
            ));
        }
        if !run.searching.is_empty() {
            let said = format!(
                "These new tests search the code and do not run it: {}. They can pass while the change does not work. Try the change yourself before you keep it.",
                run.searching.join(", ")
            );
            body = body.child(spoken(
                card().p_3().child(label(&said, 14., WARN)),
                "runs-searching",
                said.clone(),
            ));
        }
        if !run.beside.is_empty() {
            body = body.child(
                col()
                    .gap_2()
                    .child(heading("Outside the criteria", 17.))
                    .child(hint(
                        "These checks do not decide the result. Look at any that may be worse. Numbers in their output are ignored.",
                    ))
                    .child(beside(&run.beside)),
            );
        }
        if let Some(there) = &run.delivered {
            let said = if there.places.len() > 1 {
                format!(
                    "The change is on branch {} in {}, in each on top of the commit this run started from. Your files and current branches are as they were.",
                    there.branch,
                    there.whereabouts()
                )
            } else {
                format!(
                    "The change is on branch {} in {}, on top of the commit this run started from. Your files and current branch are as they were.",
                    there.branch,
                    there.whereabouts()
                )
            };
            body = body.child(spoken(
                card()
                    .p_4()
                    .gap_2()
                    .child(heading("Ready to merge", 17.))
                    .child(label(&said, 14., INK))
                    .child(
                        row()
                            .flex_wrap()
                            .child(tag(format!("git merge {}", there.branch), INK))
                            .child(button(cx, "copy-merge", "Copy", Tap::CopyMerge, false))
                            .when(offer.undeliver && !self.delivering, |r| {
                                r.child(
                                    quiet(cx, "undeliver", "Take it back…   Ctrl P", Tap::Deliver)
                                        .aria_keyshortcuts("Control+P"),
                                )
                            }),
                    ),
                "runs-delivered",
                said.clone(),
            ));
            if offer.undeliver && self.delivering {
                let said = format!(
                    "Remove branch {}? This works only while it is exactly as Formation made it and no worktree is on it. The verified change stays here, so you can add it again. Esc cancels.",
                    there.branch
                );
                body = body.child(
                    col()
                        .gap_2()
                        .child(spoken(
                            div().child(label(&said, 14., WARN)),
                            "runs-undeliver-warning",
                            said.clone(),
                        ))
                        .child(
                            row().child(
                                button(
                                    cx,
                                    "confirm-undeliver",
                                    "Remove the branch   Ctrl Shift P",
                                    Tap::ConfirmDeliver,
                                    false,
                                )
                                .aria_keyshortcuts("Control+Shift+P"),
                            ),
                        ),
                );
            }
        } else if offer.deliver {
            if let Some(cut) = &run.unfinished {
                let said = cut.said();
                body = body.child(
                    card()
                        .p_4()
                        .gap_2()
                        .child(heading("The branch is not everywhere yet", 17.))
                        .child(spoken(
                            div().child(label(&said, 14., WARN)),
                            "runs-unfinished",
                            said.clone(),
                        ))
                        .child(row().child(button(
                            cx,
                            "takeback",
                            "Take the branch back",
                            Tap::TakeBack,
                            false,
                        ))),
                );
            }
            let ask = if self.delivering {
                let said = format!(
                    "Add branch {} to {}?{} It adds {} on top of the commit this run started from. Your files, current branch and other branches stay as they are. Esc cancels.",
                    run.branch,
                    run.target(),
                    wb::all_or_none(run.lands.len()),
                    if run.policy.shift.is_some() {
                        "one commit for each improvement,"
                    } else if run.parts.len() > 1 {
                        "one commit for each part,"
                    } else if run.revises.as_ref().is_some_and(|r| !r.goals.is_empty()) {
                        "the earlier result and this change, each with its own commit,"
                    } else {
                        "one commit"
                    }
                );
                col()
                    .gap_2()
                    .child(spoken(
                        div().child(label(&said, 14., WARN)),
                        "runs-deliver-warning",
                        said.clone(),
                    ))
                    .child(
                        row().child(
                            primary(
                                cx,
                                "confirm-deliver",
                                "Add the branch   Ctrl Shift P",
                                Tap::ConfirmDeliver,
                            )
                            .aria_keyshortcuts("Control+Shift+P"),
                        ),
                    )
            } else {
                col().child(
                    row().child(
                        primary(cx, "deliver", "Put it on a branch…   Ctrl P", Tap::Deliver)
                            .aria_keyshortcuts("Control+P"),
                    ),
                )
            };
            body = body.child(ask);
        }
        if offer.pull {
            body = body.child(self.pull_card(run, cx));
        }
        if offer.revise && self.behind() {
            body = body.child(self.behind_card(cx));
        }
        if offer.revise {
            body = body.child(self.revise_card(window, cx));
        }
        body = body.children(self.questions_card(run, window, cx));
        let mut controls = row().flex_wrap().gap_2();
        if offer.stop {
            controls = controls.child(
                button(cx, "stop", "Stop   Ctrl .", Tap::Stop, false)
                    .text_color(rgb(BAD))
                    .aria_keyshortcuts("Control+."),
            );
        }
        if offer.resume {
            controls = controls.child(
                primary(cx, "resume", "Resume   Ctrl R", Tap::Resume)
                    .aria_keyshortcuts("Control+R"),
            );
        }
        controls = controls.child(
            button(
                cx,
                "details",
                if self.details {
                    "Hide details   Ctrl D"
                } else {
                    "Review details   Ctrl D"
                },
                Tap::Details,
                false,
            )
            .aria_keyshortcuts("Control+D"),
        );
        if offer.reply {
            controls = controls.child(button(
                cx,
                "advanced",
                if self.advanced {
                    "Hide recorded reply   Ctrl E"
                } else {
                    "Recorded reply   Ctrl E"
                },
                Tap::Advanced,
                false,
            ));
        }
        if offer.remove {
            controls = controls.child(spacer()).child(if self.removing {
                button(
                    cx,
                    "confirm-remove",
                    "Remove this run and its private copy   Ctrl Shift Delete",
                    Tap::ConfirmRemove,
                    false,
                )
                .text_color(rgb(BAD))
                .aria_keyshortcuts("Control+Shift+Delete")
            } else {
                button(cx, "remove", "Remove…   Ctrl Delete", Tap::Remove, false)
                    .aria_keyshortcuts("Control+Delete")
            });
        }
        body = body.child(controls);
        let finished = matches!(run.state, wb::RunState::Verified | wb::RunState::Unverified);
        if let Some(bundle) = self.bundle.as_ref().filter(|_| finished || self.details) {
            body = body.child(self.change(bundle, offer.revise, window, cx));
        }
        if self.details {
            body = body.child(self.detail(run));
        }
        body
    }

    /// The finished results the project has moved on since: how many, how far
    /// the work is, or what became of each.
    fn late_card(&self, cx: &Context<Self>) -> Option<Div> {
        let mut body = card().p_4().gap_3();
        if self.following {
            let done = self.doing.join(" ");
            return Some(
                body.child(heading("Bringing finished results up to date", 17.))
                    .child(spoken(
                        col()
                            .gap_1()
                            .children(self.doing.iter().map(|line| label(line, 13., MUTED))),
                        "runs-following",
                        format!("What Formation is doing. {done}"),
                    ))
                    .child(
                        row().child(
                            button(cx, "stop-all", "Stop   Ctrl .", Tap::Stop, false)
                                .aria_keyshortcuts("Control+."),
                        ),
                    ),
            );
        }
        if !self.followed.is_empty() {
            let mut lines = col().gap_2();
            for (i, r) in self.followed.iter().enumerate() {
                let (what, tone) = match r.became {
                    wb::Became::Moved => ("Up to date", GOOD),
                    wb::Became::Held => ("Already in your project", MUTED),
                    wb::Became::Left => (r.why.as_str(), WARN),
                };
                let said = format!("{}. {what}", r.goal.trim_end_matches('.'));
                lines = lines.child(spoken(
                    row()
                        .items_start()
                        .gap_3()
                        .child(dot(tone).mt(px(6.)))
                        .child(
                            col()
                                .min_w_0()
                                .flex_1()
                                .child(heading(&r.goal, 14.).truncate())
                                .child(label(what, 13., MUTED)),
                        ),
                    gpui::SharedString::from(format!("followed-{i}")),
                    said,
                ));
            }
            body = body
                .child(heading("Your finished results", 17.))
                .child(lines);
        }
        let said = match self.late.len() {
            0 => return (!self.followed.is_empty()).then_some(body),
            1 => "Your project has moved on since 1 finished result.".to_owned(),
            n => format!("Your project has moved on since {n} finished results."),
        } + " Formation can make the same changes on your newest commit in private copies and run the checks again. No model is asked.";
        Some(
            body.child(spoken(
                div().child(label(&said, 14., INK)),
                "runs-late",
                said.clone(),
            ))
            .child(
                row().child(
                    button(
                        cx,
                        "refresh-all",
                        if self.late.len() == 1 {
                            "Bring it up to date   Ctrl P"
                        } else {
                            "Bring them up to date   Ctrl P"
                        },
                        Tap::UpdateAll,
                        false,
                    )
                    .aria_keyshortcuts("Control+P"),
                ),
            ),
        )
    }

    /// The project has moved on since this result.
    fn behind_card(&self, cx: &Context<Self>) -> Div {
        const SAID: &str = "Your project has moved on since this result. Formation can make the same change on your newest commit in a private copy and run its checks again. No model is asked, unless the change comes out different and needs a review. If both changed the same place, a model can do it again instead. This run stays as it is.";
        card()
            .p_4()
            .gap_3()
            .child(heading("Bring it up to date", 17.))
            .child(spoken(
                div().child(label(SAID, 14., INK)),
                "runs-behind",
                SAID.into(),
            ))
            .child(
                row()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        button(
                            cx,
                            "refresh",
                            "Bring it up to date   Ctrl U",
                            Tap::Update,
                            false,
                        )
                        .aria_keyshortcuts("Control+U"),
                    )
                    .child(
                        button(
                            cx,
                            "redo",
                            "Do it again instead   Ctrl Shift U",
                            Tap::Redo,
                            false,
                        )
                        .aria_keyshortcuts("Control+Shift+U"),
                    ),
            )
    }

    /// Ask for something different about a finished result.
    fn revise_card(&self, window: &Window, cx: &Context<Self>) -> Div {
        if !self.revising {
            return row().child(
                button(
                    cx,
                    "revise",
                    "Ask for changes…   Ctrl K",
                    Tap::Revise,
                    false,
                )
                .aria_keyshortcuts("Control+K"),
            );
        }
        const SAID: &str = "Formation makes a new run that starts from this result, keeps what you asked for before and tests both. This run stays as it is, and so does its branch. Starting asks no model. Esc closes this.";
        card()
            .p_4()
            .gap_3()
            .child(heading("Ask for changes", 17.))
            .child(spoken(
                div().child(label(SAID, 14., INK)),
                "runs-revise",
                SAID.into(),
            ))
            .child(views::field(&self.note, window, cx))
            .child(self.attached_row(
                self.run.as_ref().map_or(&[], |r| &r.policy.attached[..]),
                cx,
            ))
            .when(!self.review.remarks.is_empty(), |c| {
                c.child(hint(match self.review.remarks.len() {
                    1 => "Your comment on the change below goes along.".into(),
                    n => format!("Your {n} comments on the change below go along."),
                }))
            })
            .child(
                row()
                    .child(
                        primary(
                            cx,
                            "confirm-revise",
                            "Start from this result   Ctrl Enter",
                            Tap::ConfirmRevise,
                        )
                        .aria_keyshortcuts("Control+Enter"),
                    )
                    .child(
                        button(
                            cx,
                            "queue-revise",
                            "Add to queue   Ctrl Shift Enter",
                            Tap::QueueRevise,
                            false,
                        )
                        .aria_keyshortcuts("Control+Shift+Enter"),
                    ),
            )
    }

    /// The parts before they start, or those left when a run stopped.
    fn parts_card(&self, run: &wb::RunView, window: &Window, cx: &Context<Self>) -> Div {
        let first = matches!(run.ask.as_deref(), Some(wb::Ask::Approve { .. }));
        let done = run.parts.iter().filter(|p| p.done).count();
        let mut body = col().gap_3();
        if !first {
            body = body.child(portions(run, |_, _| None));
            if !self.changing {
                return body.child(
                    row().child(
                        button(
                            cx,
                            "change-parts",
                            "Change the parts that are left…   Ctrl S",
                            Tap::Parts,
                            false,
                        )
                        .aria_keyshortcuts("Control+S"),
                    ),
                );
            }
        }
        let shift = run.policy.shift.is_some();
        if first && run.parts.iter().any(settled) {
            body = body.child(portions(run, |_, _| None));
        }
        let said = if first && shift {
            "Formation proposes these improvements, one on each line. Change or remove any of them. Nothing is written until you start them, and starting them asks no model."
        } else if first {
            "Read the proposed parts and change them if you like, one on each line. They are done in this order. Nothing is written until you start them, and starting them asks no model."
        } else {
            "Write the parts that are left, one on each line. Parts that are done stay as they are."
        };
        let mut controls = row().flex_wrap().gap_2().child(
            primary(
                cx,
                "start-parts",
                if shift {
                    "Start these improvements   Ctrl Shift S"
                } else {
                    "Start these parts   Ctrl Shift S"
                },
                Tap::StartParts,
            )
            .aria_keyshortcuts("Control+Shift+S"),
        );
        if done > 0 || shift {
            controls = controls.child(button(
                cx,
                "end-parts",
                match (shift, done) {
                    (true, 0) => "Make none of them",
                    (true, _) => "End with the improvements that are done",
                    _ => "End with the parts that are done",
                },
                Tap::EndParts,
                false,
            ));
        }
        body.child(
            card()
                .p_4()
                .gap_3()
                .child(spoken(
                    div().child(label(said, 14., WARN)),
                    "runs-parts",
                    said.into(),
                ))
                .child(views::field(&self.parts, window, cx))
                .children(reasons(run))
                .child(controls),
        )
    }

    fn detail(&self, run: &wb::RunView) -> Div {
        let mut d = col().gap_4();
        if let Some(c) = &run.criteria {
            let digest = run
                .criteria_digest
                .get(..12)
                .unwrap_or(&run.criteria_digest);
            let frozen = format!("Frozen before any change. Digest {digest}.");
            let closed = if c.protect.is_empty() {
                String::new()
            } else {
                format!("Closed to every change: {}.", c.protect.join(", "))
            };
            d = d.child(spoken(
                col()
                    .gap_1()
                    .child(heading("Frozen acceptance criteria", 17.))
                    .child(label(&c.statement, 14., INK))
                    .child(hint(&frozen))
                    .when(!closed.is_empty(), |b| b.child(hint(&closed))),
                "runs-criteria",
                format!(
                    "Frozen acceptance criteria. {} {frozen} {closed}",
                    c.statement
                ),
            ));
        }
        let Some(bundle) = &self.bundle else {
            return d.child(hint("Reading the evidence…"));
        };
        if !bundle.attempts.is_empty() {
            let mut attempts = col().gap_1().child(heading("Attempts", 17.));
            for a in &bundle.attempts {
                let (standing, color) = match a.standing {
                    wb::Standing::Refused => ("refused", WARN),
                    wb::Standing::Failed => ("failed its checks", BAD),
                    wb::Standing::Rejected => ("rejected in review", BAD),
                    wb::Standing::Verified => ("verified", GOOD),
                };
                let title = format!("Attempt {} by {}: {standing}", a.attempt, a.by);
                let why = format!("{}. {}", a.summary.trim_end_matches('.'), a.reason);
                attempts = attempts.child(
                    spoken(
                        col()
                            .gap_1()
                            .child(label(&title, 14., color))
                            .child(hint(&why)),
                        gpui::SharedString::from(format!("attempt-{}", a.attempt)),
                        format!("{title}. {why}"),
                    )
                    .role(Role::ListItem),
                );
            }
            d = d.child(attempts);
        }
        let declined: Vec<String> = bundle
            .exchanges
            .iter()
            .filter(|e| !e.declined.is_empty() && e.request != "change")
            .map(|e| {
                format!(
                    "{} declined the request for {}: {}",
                    e.by, e.request, e.declined
                )
            })
            .collect();
        for (i, text) in declined.into_iter().enumerate() {
            d = d.child(spoken(
                div().child(label(&text, 14., WARN)),
                gpui::SharedString::from(format!("declined-{i}")),
                text,
            ));
        }
        for (i, e) in bundle.exchanges.iter().enumerate() {
            if !e.unseen.is_empty() {
                let text = format!(
                    "{} did not see all the evidence when asked for {}. These files did not fit: {}.",
                    e.by,
                    e.request,
                    e.unseen.join(", ")
                );
                d = d.child(spoken(
                    div().child(label(&text, 14., WARN)),
                    gpui::SharedString::from(format!("unseen-{i}")),
                    text,
                ));
            }
        }
        let went: std::collections::BTreeSet<String> = (bundle.exchanges.iter())
            .filter(|e| !e.attached.is_empty())
            .map(|e| format!("{} was given {}.", e.by, e.attached.join(", ")))
            .collect();
        if !went.is_empty() {
            let text = went.into_iter().collect::<Vec<_>>().join(" ");
            d = d.child(spoken(
                div().child(label(&text, 14., INK)),
                "runs-went-along",
                text,
            ));
        }
        if let Some(text) = machines::measured(bundle) {
            d = d.child(spoken(
                div().child(label(&text, 14., INK)),
                "runs-measured",
                text,
            ));
        }
        d = d.children(choosing::reasons(bundle));
        if !bundle.opinions.is_empty() {
            let mut opinions = col()
                .gap_1()
                .child(heading("Opinions", 17.))
                .child(hint(
                    "Opinions are kept apart from check results. They can block a result and never rescue one.",
                ));
            for (i, o) in bundle.opinions.iter().enumerate() {
                let text = format!(
                    "{} on attempt {}: {}. {}",
                    o.by,
                    o.attempt,
                    match o.verdict {
                        wb::Verdict::Accept => "accepted",
                        wb::Verdict::Reject => "rejected",
                    },
                    o.findings.join(" ")
                );
                opinions = opinions.child(
                    spoken(
                        col().child(label(&text, 14., INK)),
                        gpui::SharedString::from(format!("opinion-{i}")),
                        text,
                    )
                    .role(Role::ListItem),
                );
            }
            d = d.child(opinions);
        }
        if !bundle.patch.is_empty() {
            let digest = bundle.patch_sha256.get(..12);
            d = d.child(hint(format!(
                "The change is against commit {}. Its digest is {}.",
                bundle.base.get(..12).unwrap_or(&bundle.base),
                digest.unwrap_or(&bundle.patch_sha256)
            )));
        }
        let mut journal = col().gap_1().child(heading("Journal", 17.));
        for step in &bundle.journal {
            journal = journal.child(
                spoken(
                    row()
                        .gap_3()
                        .child(hint(step.stage.code()).w(px(96.)).flex_shrink_0())
                        .child(label(&step.summary, 13., INK).min_w_0()),
                    gpui::SharedString::from(format!("step-{}", step.seq)),
                    format!("{}: {}", step.stage.code(), step.summary),
                )
                .role(Role::ListItem),
            );
        }
        d.child(journal)
    }
}

impl Panel {
    /// What this page adds to the bar above it.
    pub(crate) fn bar(&self, bar: Div, cx: &Context<Self>) -> Div {
        let quiet = |id: &'static str, text: &str, tap: Tap| {
            control(row().id(id), text, Look::Quiet)
                .on_click(cx.listener(move |this, _, w, cx| this.act(tap, w, cx)))
        };
        bar.when(self.run.is_some(), |bar| {
            bar.child(quiet("back", "All runs   Esc", Tap::Back))
        })
        .child(quiet("refresh", "Refresh   F5", Tap::Refresh))
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let small = window.viewport_size().width < px(600.);
        let body = match &self.run {
            Some(run) => self.opened(run, window, cx),
            None => self.home(window, cx),
        };
        col()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(INK))
            .font_family(theme::sans())
            .id("development-runs")
            .role(Role::Group)
            .aria_label("Formation development runs")
            .track_focus(&self.root)
            .on_key_down(cx.listener(Self::key))
            .child(
                col()
                    .id("runs-scroll")
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .items_center()
                    .child(
                        body.w_full()
                            .max_w(px(860.))
                            .flex_shrink_0()
                            .when(small, |v| v.p_3())
                            .when(!small, |v| v.p_6()),
                    ),
            )
            .child(
                row()
                    .flex_wrap()
                    .flex_shrink_0()
                    .gap_3()
                    .p_3()
                    .border_t_1()
                    .border_color(rgb(EDGE))
                    .child(hint(format!(
                        "Private copy   ·   Checks run with no network   ·   {}",
                        match self.run.as_ref().map_or(0, |r| r.consults) {
                            0 => "No model requests unless you ask".into(),
                            1 => "1 model request sent for this run".to_owned(),
                            n => format!("{n} model requests sent for this run"),
                        }
                    )))
                    .when(!small, |r| {
                        r.child(spacer())
                            .child(hint("F6  Read status     Ctrl .  Stop     Ctrl R  Resume"))
                    }),
            )
    }
}
