//! Task list and inspection before replacing the open brief.
use super::*;

fn tools(first: Recipient, also: &[Recipient]) -> String {
    std::iter::once(first)
        .chain(also.iter().copied())
        .map(Recipient::label)
        .collect::<Vec<_>>()
        .join(" + ")
}

impl tasks::Opened {
    pub(super) fn spoken(&self, deleting: bool) -> String {
        let b = &self.data.brief;
        if deleting {
            return format!(
                "Delete saved task {}? {}. Conversations and decisions stay in this project. Control Shift Delete to confirm.",
                self.key.id, b.objective
            );
        }
        format!(
            "Saved task {}. Version {}. {}. {}. {}. {}. {}. {}. {}. {} replies shown. Resume with Control Enter. No approvals or attachments will be restored.",
            self.key.id,
            self.key.revision,
            b.objective,
            self.data.member.role,
            tools(self.data.member.provider, &self.data.also),
            b.constraints,
            b.acceptance,
            b.decisions,
            b.questions,
            self.replies.len()
        )
    }
}

impl Desktop {
    pub(super) fn dev_saved_tasks(&self, window: &Window, cx: &Context<Self>) -> Div {
        let d = &self.local.dev;
        let s = &d.tasks;
        let page = s.page + 1;
        let pages = s.total.div_ceil(PER_PAGE);
        let mut body = col().gap_3()
            .child(row().flex_wrap().child(heading("Saved tasks",23.)).child(spacer())
                .child(tag(format!("{} found",s.total),MINT)))
            .child(hint("Open a brief to see its replies or resume editing. Saved tasks never start a tool."))
            .child(self.dev_input("Find a saved task",&s.query,window,cx))
            .child(row().flex_wrap().child(self.dev_btn(cx,"filter-tasks","Search   Ctrl Enter",A::Task(T::Refresh)).aria_keyshortcuts("Control+Enter"))
                .child(small("Ctrl 1–9 to inspect"))
                .child(spacer())
                .when(pages>1 || page>1,|r|r.when(page>1,|r|r.child(self.dev_btn(cx,"task-prev","Previous",A::Task(T::Page(false))).aria_keyshortcuts("Control+ArrowLeft")))
                    .child(hint(format!("{page} / {}",pages.max(1))))
                    .when((page as usize)<pages,|r|r.child(self.dev_btn(cx,"task-next","Next",A::Task(T::Page(true))).aria_keyshortcuts("Control+ArrowRight")))))
            .child(rule());
        if s.entries.is_empty() {
            body = body.child(card().p_4().child(hint(if value(&s.query, cx).is_empty() {
                "No saved tasks on this page. Use Ctrl S in the brief to save your work locally."
            } else {
                "No tasks match this search. Try a word in the brief, a role or a tool."
            })));
        }
        for (i, e) in s.entries.iter().enumerate() {
            let names = tools(e.provider, &e.peers);
            let selected = s.active.is_some_and(|key| key.id == e.key.id);
            let count = if e.replies == 1 {
                "1 reply".to_owned()
            } else {
                format!("{} replies", e.replies)
            };
            let elapsed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |t| (t.as_secs() as i64).saturating_sub(e.modified));
            let age = match elapsed {
                ..0 => "check clock".into(),
                0..60 => "just now".into(),
                60..3600 => format!("{}m ago", elapsed / 60),
                3600..86400 => format!("{}h ago", elapsed / 3600),
                _ => format!("{}d ago", elapsed / 86400),
            };
            let desc = format!(
                "{}   ·   {}   ·   Task {}   ·   v{}   ·   {age}",
                e.role, names, e.key.id, e.key.revision
            );
            body = body.child(
                self.button(
                    cx,
                    format!("task-{}", e.key.id),
                    "",
                    selected,
                    action(A::Task(T::Open(e.key))),
                )
                .aria_label(format!(
                    "Open saved task {}. {}. {}. {}.",
                    i + 1,
                    e.title,
                    desc,
                    count
                ))
                .aria_keyshortcuts(format!("Control+{}", i + 1))
                .border_1()
                .border_color(rgb(EDGE))
                .py_3()
                .child(tag(format!("{:02}", i + 1), MINT))
                .child(
                    col()
                        .gap_1()
                        .min_w_0()
                        .flex_1()
                        .child(heading(&e.title, 15.).truncate())
                        .child(small(desc).truncate()),
                )
                .child(label(count, 13., if e.replies > 0 { BLUE } else { MUTED }))
                .child(label("›", 17., MUTED)),
            );
        }
        body
    }

    pub(super) fn dev_opened_task(&self, cx: &Context<Self>) -> Div {
        let d = &self.local.dev;
        let Some(item) = &d.tasks.opened else {
            return col();
        };
        let b = &item.data.brief;
        let m = &item.data.member;
        let mut body = col()
            .gap_3()
            .child(
                row()
                    .flex_wrap()
                    .child(heading(
                        if d.step == Step::RemoveTask {
                            "Delete this saved task?"
                        } else {
                            "Saved task"
                        },
                        23.,
                    ))
                    .child(tag(
                        format!("#{}   ·   v{}", item.key.id, item.key.revision),
                        MINT,
                    )),
            )
            .child(heading(&b.objective, 19.));
        if d.step == Step::RemoveTask {
            return body.child(label("This removes the saved brief and its links. Saved conversations and decisions stay in this project. This cannot be undone.",15.,WARM));
        }
        body = body.child(
            card()
                .gap_2()
                .p_4()
                .child(
                    row()
                        .flex_wrap()
                        .child(tag(m.role.clone(), accent(m.provider)))
                        .child(label(tools(m.provider, &item.data.also), 14., BLUE)),
                )
                .child(hint(&m.instructions))
                .child(small(&m.deliverable)),
        );
        for (label_text, field) in [
            ("Constraints", &b.constraints),
            ("Acceptance criteria", &b.acceptance),
            ("Decisions", &b.decisions),
            ("Open questions", &b.questions),
        ] {
            if !field.is_empty() {
                body = body.child(
                    col()
                        .gap_1()
                        .child(small(label_text))
                        .child(label(field, 15., INK)),
                );
            }
        }
        body=body.child(rule())
            .child(label("Resume replaces the open brief and scratch edit. Reattach evidence and choose a local model again. No permission to send is restored.",13.,if d.file.is_some()||d.scratch.is_some()||!value(&d.fields.goal,cx).is_empty(){WARM}else{MUTED}));
        if !item.replies.is_empty() {
            body = body.child(
                row()
                    .flex_wrap()
                    .child(heading("Recent work on this task", 16.))
                    .child(spacer())
                    .child(
                        self.dev_btn(
                            cx,
                            "task-work",
                            "View replies   Ctrl H",
                            A::Task(T::Replies),
                        )
                        .aria_keyshortcuts("Control+H"),
                    ),
            );
            for link in item.replies.iter().take(5) {
                body = body.child(
                    self.dev_btn(
                        cx,
                        format!("task-reply-{}", link.turn),
                        "",
                        A::Read(link.turn),
                    )
                    .aria_label(format!(
                        "Open {}. {}. {}",
                        link.model, link.state, link.title
                    ))
                    .child(label(&link.model, 13., BLUE))
                    .child(hint(&link.title).truncate().flex_1().min_w_0())
                    .child(small(&link.state)),
                );
            }
        }
        body
    }

    pub(super) fn dev_task_footer(&self, cx: &Context<Self>) -> Div {
        match self.local.dev.step {
            Step::Tasks => row().child(self.dev_btn(cx, "brief-return", "Back to brief", A::Brief)),
            Step::RemoveTask => row()
                .flex_wrap()
                .child(self.dev_btn(cx, "keep-task", "Cancel", A::Task(T::CancelDelete)))
                .child(spacer())
                .child(
                    self.dev_btn(
                        cx,
                        "confirm-remove-task",
                        "Delete saved task   Ctrl Shift Del",
                        A::Task(T::ConfirmDelete),
                    )
                    .aria_keyshortcuts("Control+Shift+Delete")
                    .text_color(rgb(WARM)),
                ),
            _ => row()
                .flex_wrap()
                .child(self.dev_btn(cx, "task-list", "Saved tasks", A::Task(T::Refresh)))
                .child(
                    self.dev_btn(cx, "remove-task", "Delete…", A::Task(T::Delete))
                        .aria_keyshortcuts("Control+Delete"),
                )
                .child(spacer())
                .child(
                    self.primary(
                        cx,
                        "resume-task",
                        "Resume task   Ctrl Enter",
                        action(A::Task(T::Resume)),
                    )
                    .aria_keyshortcuts("Control+Enter"),
                ),
        }
    }
}
