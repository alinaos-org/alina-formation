//! Where Formation opens: what you can do, and what a first run still needs.
//! It reads this computer and the local ledger. It contacts no provider.
use super::{bench as wb, *};

#[derive(Default)]
pub(super) struct Start {
    needs: Vec<wb::Need>,
    /// The worker's own sentence about what is missing, or that nothing is.
    said: String,
    queue: String,
    runs: usize,
    failed: bool,
    reading: bool,
}

const CHOICES: [(&str, &str, &str, &str, Action); 4] = [
    (
        "start-runs",
        "Improve a project",
        "Describe a change. Formation builds and tests it in a private copy, and puts it on a branch when you say so.",
        "2",
        Action::DevelopmentRuns,
    ),
    (
        "start-ask",
        "Ask and compare models",
        "Ask one model or several side by side, then keep the decision with its sources.",
        "4",
        Action::Go(Page::Local),
    ),
    (
        "start-team",
        "Plan with a team",
        "Split a task into roles, hand each one a reviewed brief and bring the replies together.",
        "6",
        Action::Chat(LocalAction::Develop(local::DevAction::Open)),
    ),
    (
        "start-controls",
        "Use voice or glasses",
        "Open a private session to follow, correct or stop a project without this screen.",
        "3",
        Action::ProjectControls,
    ),
];

impl Desktop {
    /// Read what is ready, off the interface thread.
    pub(super) fn read_start(&mut self, cx: &mut Context<Self>) {
        if self.start.reading {
            return;
        }
        self.start.reading = true;
        cx.spawn(async move |view, cx| {
            let answers = cx
                .background_executor()
                .spawn(async {
                    [wb::Action::Ready, wb::Action::Queue, wb::Action::Projects].map(runs::once)
                })
                .await;
            let _ = view.update(cx, |this, cx| {
                this.start.reading = false;
                this.start.failed = false;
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
                        Ok((_, wb::View::Projects { projects, .. })) => {
                            this.start.runs = projects.iter().map(|p| p.open).sum()
                        }
                        Ok(_) => {}
                        Err(said) => {
                            this.start.said = said;
                            this.start.failed = true;
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn start_page(&self, cx: &Context<Self>) -> Div {
        let s = &self.start;
        let mut page = col()
            .w_full()
            .max_w(px(880.))
            .gap_4()
            .pt_4()
            .child(heading("What would you like to do?", 28.));
        let mut choices = row().flex_wrap().items_stretch().gap_3();
        for (id, title, about, key, action) in CHOICES {
            choices = choices.child(
                self.button(cx, id, "", false, action)
                    .aria_label(format!("{title}. {about}"))
                    .aria_keyshortcuts(format!("Control+{key}"))
                    .flex_col()
                    .items_start()
                    .gap_2()
                    .p_5()
                    .w(px(300.))
                    .flex_grow(1.)
                    .bg(rgb(PANEL))
                    .border_1()
                    .border_color(rgb(EDGE))
                    .child(
                        row()
                            .w_full()
                            .child(heading(title, 18.))
                            .child(spacer())
                            .child(label(format!("Ctrl {key}"), 12., MUTED)),
                    )
                    .child(label(about, 14., MUTED)),
            );
        }
        page = page.child(choices);
        let mut now = vec![];
        if s.runs > 0 {
            now.push(match s.runs {
                1 => "1 development run is open.".to_owned(),
                n => format!("{n} development runs are open."),
            });
        }
        if !s.queue.is_empty() {
            now.push(s.queue.clone());
        }
        if !now.is_empty() {
            page = page.child(label(now.join(" "), 15., MINT));
        }
        let said = if s.said.is_empty() {
            "Checking what is set up…"
        } else {
            &s.said
        };
        let missing = s.needs.iter().take(4).any(|n| !n.done);
        let mut ready = card().p_5().gap_3().child(heading("Set up", 18.)).child(
            label(said, 15., if missing || s.failed { 0xffce94 } else { INK })
                .id("start-status")
                .role(Role::Status)
                .aria_label(said.to_owned()),
        );
        for (i, need) in s.needs.iter().enumerate() {
            // The routes to a model are shown until one of them works.
            if i >= 4 && s.needs[3].done && !need.done {
                continue;
            }
            let standing = if need.done { "Ready" } else { "Not set up" };
            let mut line = row()
                .id(format!("need-{}", need.key))
                .role(Role::ListItem)
                .aria_label(format!("{}. {standing}. {}", need.title, need.detail))
                .items_start()
                .gap_3()
                .child(
                    label(
                        if need.done { "✓" } else { "○" },
                        15.,
                        if need.done { MINT } else { 0xffce94 },
                    )
                    .w(px(18.)),
                )
                .child(label(&need.title, 14., INK).w(px(150.)).flex_shrink_0())
                .child(label(&need.detail, 14., MUTED).flex_1().min_w_0());
            if i >= 4 {
                line = line.ml_5();
            }
            ready = ready.child(line);
        }
        if let Some(need) = s.needs.iter().find(|n| !n.command.is_empty()) {
            ready = ready.child(
                row()
                    .flex_wrap()
                    .child(label("In a terminal, run", 14., MUTED))
                    .child(tag(need.command.clone(), INK))
                    .child(self.button(cx, "copy-setup", "Copy", true, Action::CopySetup)),
            );
        }
        ready = ready.child(
            row()
                .child(
                    self.button(
                        cx,
                        "start-refresh",
                        "Check again   F5",
                        false,
                        Action::ReadStart,
                    )
                    .bg(rgb(0x242b33))
                    .aria_keyshortcuts("F5"),
                )
                .child(self.button(
                    cx,
                    "start-example",
                    "Offline example",
                    false,
                    Action::Example,
                )),
        );
        page.child(ready)
    }

    pub(super) fn setup_command(&self) -> Option<String> {
        self.start
            .needs
            .iter()
            .map(|n| &n.command)
            .find(|c| !c.is_empty())
            .cloned()
    }
}
