use super::Form as Dialog;
use super::*;
use Action::Chat;
use LocalAction::*;

impl Desktop {
    pub(crate) fn local_navigation(&self, cx: &Context<Self>) -> Stateful<Div> {
        let l = &self.local;
        let mut list = col()
            .id("local-navigation")
            .overflow_y_scroll()
            .min_h_0()
            .flex_1()
            .gap_1()
            .child(label("LOCAL PROJECTS", 11., MUTED).px_3().mt_5());
        for p in &l.projects {
            list = list.child(
                self.button(
                    cx,
                    format!("nav-project-{}", p.id),
                    "",
                    p.id == l.project,
                    Chat(Switch(p.id)),
                )
                .aria_label(p.name.clone())
                .child(div().min_w_0().truncate().child(p.name.clone()))
                .flex_shrink_0(),
            );
        }
        if !l.threads.is_empty() {
            list = list.child(
                label(
                    if l.query.is_empty() {
                        "RECENT CHATS"
                    } else {
                        "SEARCH RESULTS"
                    },
                    11.,
                    MUTED,
                )
                .px_3()
                .mt_4(),
            );
            for thread in l.threads.iter().take(10) {
                list = list.child(
                    self.button(
                        cx,
                        format!("nav-thread-{}", thread.id),
                        "",
                        l.id == Some(thread.id),
                        Chat(Open(thread.id)),
                    )
                    .aria_label(thread.title.clone())
                    .child(div().min_w_0().truncate().child(thread.title.clone()))
                    .flex_shrink_0(),
                );
            }
        }
        list
    }

    fn local_library(&self, cx: &Context<Self>) -> Div {
        let l = &self.local;
        let mut projects = row().flex_wrap();
        for p in &l.projects {
            projects = projects.child(self.button(
                cx,
                format!("project-{}", p.id),
                &p.name,
                l.project == p.id,
                Chat(Switch(p.id)),
            ));
        }
        let mut content = col()
            .gap_3()
            .child(
                row()
                    .flex_wrap()
                    .child(heading("Projects", 23.))
                    .child(self.primary(
                        cx,
                        "live",
                        "Live compare   Ctrl L",
                        Chat(Review(ReviewAction::Live)),
                    ))
                    .child(
                        self.button(
                            cx,
                            "develop-project",
                            "Develop   Ctrl 6",
                            true,
                            Chat(Develop(DevAction::Open)),
                        )
                        .aria_keyshortcuts("Control+6"),
                    )
                    .child(self.button(
                        cx,
                        "library-goals",
                        "Goals",
                        false,
                        Chat(Develop(DevAction::GoalsHome)),
                    ))
                    .child(spacer())
                    .child(self.button(
                        cx,
                        "project-rename",
                        "Rename",
                        false,
                        Chat(Form(Dialog::RenameProject)),
                    ))
                    .when(
                        l.project != 1
                            && l.threads.is_empty()
                            && l.query.is_empty()
                            && !l
                                .projects
                                .iter()
                                .any(|p| p.id == l.project && p.has_development),
                        |bar| {
                            bar.child(self.button(
                                cx,
                                "project-remove",
                                "Delete empty project",
                                false,
                                Chat(Delete),
                            ))
                        },
                    )
                    .child(self.button(
                        cx,
                        "create-project",
                        "+ New project",
                        true,
                        Chat(Form(Dialog::NewProject)),
                    )),
            )
            .child(projects)
            .child(separator().my_1());
        if l.query.is_empty() {
            let mut picker = card().p_4().gap_3().child(
                row()
                    .flex_wrap()
                    .child(self.button(cx, "one", "Single model", !l.pairing, Chat(Pair(false))))
                    .child(self.button(cx, "pair", "Compare two", l.pairing, Chat(Pair(true))))
                    .child(self.button(
                        cx,
                        "three",
                        "Compare three",
                        false,
                        Chat(Review(ReviewAction::ChooseThree)),
                    ))
                    .child(spacer())
                    .child(self.primary(cx, "discover", "Check installed models", Chat(Refresh)))
                    .child(label("Ctrl R", 12., MUTED)),
            );
            let hint = if l.models.is_empty() {
                "Use a local Ollama daemon with cloud disabled on 127.0.0.1:11434."
            } else if l.pairing && l.models.len() < 2 {
                "Comparison needs two distinct installed models."
            } else if l.first.is_some() {
                "Choose model B. Select A again to clear it."
            } else if l.pairing {
                "Choose model A, then B. Each sees only its own history."
            } else {
                "Choose a model to start a local conversation."
            };
            picker = picker.child(label(hint, 14., MUTED));
            for (i, m) in l.models.iter().enumerate() {
                let picked = l.first.as_ref() == Some(m);
                picker = picker.child(
                    self.button(
                        cx,
                        format!("local-model-{i}"),
                        &m.name,
                        picked,
                        Chat(Pick(i)),
                    )
                    .p_3()
                    .aria_label(format!(
                        "{}{}",
                        m.version_label(),
                        if picked { ", selected" } else { "" }
                    ))
                    .when(picked, |b| b.child(tag("A", MINT)))
                    .child(spacer())
                    .child(label(m.short_digest(12), 12., MUTED)),
                );
            }
            content = content.child(picker);
        }
        self.saved_chats(cx, content)
    }

    fn local_lane(&self, lane: usize, model: &Model, cx: &Context<Self>) -> Div {
        let l = &self.local;
        let imported = l.imported() && lane == 1;
        let color = if lane == 0 { MINT } else { 0xa9bfff };
        let latest = l.turns.iter().rposition(|turn| turn.lane == lane);
        let mut lane_view = col().gap_3().min_w_0().child(
            row()
                .flex_wrap()
                .when(l.second.is_some(), |bar| {
                    bar.child(tag(if lane == 0 { "A" } else { "B" }, color))
                })
                .child(heading(&model.name, 15.))
                .child(label(
                    if imported {
                        "Imported".to_owned()
                    } else {
                        model.short_digest(12)
                    },
                    12.,
                    MUTED,
                )),
        );
        for (i, t) in l.turns.iter().enumerate().filter(|(_, t)| t.lane == lane) {
            let mut status = match t.state.as_str() {
                "complete" => match (t.input_tokens, t.output_tokens) {
                    (Some(a), Some(b)) => format!("{a} in  ·  {b} out"),
                    _ => "Complete".into(),
                },
                "streaming" if l.waiting.contains(&lane) => "Queued".into(),
                "streaming" => "Generating…".into(),
                "length" => "Output limit  ·  excluded from context".into(),
                _ => "Interrupted  ·  excluded from context".into(),
            };
            if t.serial {
                status.push_str("  ·  One at a time");
                if let Some(wait) = t.wait_ms {
                    status.push_str(&format!("  ·  Waited {wait} ms"));
                }
            }
            if t.state == "streaming"
                && let Some(clock) = l.comparison.time(t, l.waiting.contains(&lane))
            {
                status.push_str(&format!("  ·  {clock}"));
            }
            if let Some(ns) = t.duration_ns {
                status.push_str(&format!("  ·  {:.2} s", ns as f64 / 1e9))
            }
            if imported {
                status = format!("{}  ·  usage unverified", l.import_origin());
            }
            let prompt = row().child(heading("You", 13.)).child(spacer()).when(
                !l.busy() && !imported,
                |bar| {
                    bar.when(l.second.is_none() && l.edit.is_none(), |b| {
                        b.child(self.button(
                            cx,
                            format!("again-{i}"),
                            "Retry in branch",
                            false,
                            Chat(RetryLocal(i)),
                        ))
                    })
                    .child(self.button(
                        cx,
                        format!("edit-{i}"),
                        if t.state == "complete" {
                            "Edit & branch"
                        } else {
                            "Edit or retry in branch"
                        },
                        false,
                        Chat(Edit(i)),
                    ))
                },
            );
            let title = label(&model.name, 13., color);
            let title = if latest == Some(i) {
                self.read_local_answer(lane, title, &model.name, t, &status)
            } else {
                title
            };
            let mut answer = card()
                .p_4()
                .gap_2()
                .child(title)
                .child(self.markdown(t, cx))
                .child(label(status, 12., MUTED));
            if latest == Some(i) {
                answer = self.reveal_local_answer(lane, answer);
            }
            if let Some(problem) = &t.problem {
                answer = answer.child(label(problem, 13., 0xffbd92));
            }
            if !l.busy() && !t.answer.is_empty() {
                answer = answer.child(
                    row()
                        .gap_1()
                        .flex_wrap()
                        .child(self.button(cx, format!("copy-{i}"), "Copy", false, Chat(Copy(i))))
                        .when(t.state == "complete", |r| {
                            let selected = l.review.selected(t.id);
                            r.when(!imported, |r| {
                                r.child(self.button(
                                    cx,
                                    format!("branch-{i}"),
                                    "Branch here",
                                    false,
                                    Chat(Branch(t.id)),
                                ))
                            })
                            .child(self.button(
                                cx,
                                format!("cite-{i}"),
                                if selected {
                                    "✓ In decision"
                                } else {
                                    "Use in decision"
                                },
                                selected,
                                Chat(Review(ReviewAction::Toggle(t.id))),
                            ))
                            .when(!imported, |r| {
                                r.child(
                                    self.button(
                                        cx,
                                        format!("subscription-{i}"),
                                        "Compare externally",
                                        false,
                                        Chat(Review(ReviewAction::Compare(i))),
                                    )
                                    .px_2(),
                                )
                            })
                            .when(l.files.is_empty(), |r| {
                                r.child(
                                    self.button(
                                        cx,
                                        format!("handoff-local-{i}"),
                                        "Hand off",
                                        false,
                                        Chat(Develop(DevAction::FromChat(t.id))),
                                    )
                                    .px_2()
                                    .aria_label(format!("Prepare handoff from turn {}", t.id))
                                    .when(latest == Some(i), |b| b.aria_keyshortcuts("F8")),
                                )
                            })
                        }),
                );
            }
            if !l.busy()
                && let Some(buttons) = self.rating_buttons(t, &model.name, cx)
            {
                answer = answer.child(buttons);
            }
            lane_view = lane_view
                .child(
                    col()
                        .gap_1()
                        .px_2()
                        .child(prompt)
                        .child(label(&t.prompt, 15., INK)),
                )
                .child(answer);
        }
        lane_view
    }

    fn local_composer(&self, window: &Window, cx: &Context<Self>) -> Div {
        let l = &self.local;
        let mut controls = row().flex_wrap();
        let mut send = "Send  ↵";
        if let Some((i, _)) = l.edit {
            let model = l.route(l.turns[i].lane).unwrap();
            controls = controls
                .child(label(format!("New branch  ·  {}", model.name), 13., MINT))
                .child(self.button(cx, "discard-edit", "Cancel", false, Chat(Cancel)));
            send = "Send as branch  ↵";
        } else if l.second.is_some() {
            if l.id.is_some() {
                for (name, lane) in [("Both", None), ("A only", Some(0)), ("B only", Some(1))] {
                    controls = controls.child(self.button(
                        cx,
                        format!("to-{name}"),
                        name,
                        l.target == lane,
                        Chat(Target(lane)),
                    ));
                }
            }
            if l.target.is_none() {
                controls = controls
                    .child(self.button(
                        cx,
                        "source",
                        "Preview text   Ctrl+U",
                        false,
                        Chat(Form(Dialog::Source)),
                    ))
                    .child(
                        self.button(
                            cx,
                            "serial",
                            "One at a time   Ctrl+E",
                            l.serial,
                            Chat(ToggleSerial),
                        )
                        .aria_label(format!(
                            "Run one local model at a time, {}. Control E.",
                            if l.serial { "on" } else { "off" }
                        )),
                    );
            }
            send = match l.target {
                Some(0) => "Send to A  ↵",
                Some(_) => "Send to B  ↵",
                None if l.serial => "Send A then B  ↵",
                None => "Send to both  ↵",
            };
        } else {
            controls = controls
                .child(self.button(
                    cx,
                    "source",
                    "Preview / add text   Ctrl+U",
                    false,
                    Chat(Form(Dialog::Source)),
                ))
                .child(label("Local only   ·   Saved on disk", 12., MUTED));
        }
        col().items_center().p_4().child(
            card()
                .w_full()
                .max_w(px(920.))
                .p_3()
                .gap_2()
                .child(l.input.clone())
                .child(controls.child(spacer()).child(self.primary(
                    cx,
                    "send-local",
                    send,
                    Chat(Send),
                )))
                .border_color(rgb(if l.input.read(cx).focus.is_focused(window) {
                    MINT
                } else {
                    EDGE
                })),
        )
    }

    pub fn local_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.local.busy()
            && std::mem::take(&mut self.local.start_live)
            && !self.local.projects.is_empty()
        {
            self.local_action(Review(ReviewAction::Live), window, cx);
        }
        let reading = !self.local.dismissible()
            && self
                .local
                .comparison
                .answers
                .iter()
                .any(|f| f.is_focused(window));
        if std::mem::take(&mut self.local.follow_tail) && !reading && self.local.passage.is_none() {
            self.local.scroll.scroll_to_bottom();
        }
        if self.local.review.visible() {
            if !self.local.busy() {
                self.local.review.focus_recommendation(window, cx);
                self.local.review.focus_scores(window, cx);
                self.local.review.focus_cleanup(window, cx);
                self.local.review.focus_report(window, cx);
            }
            return self.review_body(window, cx);
        }
        if std::mem::take(&mut self.local.refocus) && !self.local.busy() && !reading {
            if let Some(lane) = self.local.following {
                self.local.follow_input[lane]
                    .read(cx)
                    .focus
                    .clone()
                    .focus(window, cx)
            } else if self.local.form.is_some() {
                self.local.field.read(cx).focus.clone().focus(window, cx)
            } else if self.local.snapshot.is_none()
                && self.local.composing()
                && !self.local.imported()
                && !self.local.unified()
            {
                self.local.input.read(cx).focus.clone().focus(window, cx)
            }
        }
        let l = &self.local;
        let mut panel = col().h_full().flex_1().min_w_0();
        let mut content = col()
            .w_full()
            .max_w(px(if l.unified() {
                1360.
            } else if l.second.is_some() {
                1120.
            } else {
                850.
            }))
            .gap_3()
            .flex_shrink_0();
        if let Some(form) = l.form {
            let title = match form {
                Dialog::Source => {
                    "Up to 4 absolute paths   ·   Shift+Enter for a new line   ·   #L2-5 for lines   ·   blank for chat only"
                }
                Dialog::Search => "Search titles and messages in this project",
                Dialog::NewProject => "New project",
                Dialog::RenameProject => "Rename project",
                Dialog::RenameChat => "Rename conversation",
            };
            panel = panel.child(
                col().p_3().gap_1().child(heading(title, 14.)).child(
                    row()
                        .child(views::field(&l.field, window, cx).flex_1().min_w_0())
                        .child(self.primary(
                            cx,
                            "apply-name",
                            if form == Dialog::Source {
                                "Preview"
                            } else if form == Dialog::Search {
                                "Search"
                            } else {
                                "Save"
                            },
                            Chat(Apply),
                        ))
                        .child(self.button(cx, "cancel-name", "Cancel", false, Chat(Cancel))),
                ),
            );
        } else if l.confirm {
            panel = panel.child(
                row()
                    .p_3()
                    .flex_wrap()
                    .child(label(
                        if l.id.is_some() {
                            "Delete chat and decision? Branches, comparisons and exports keep their copies."
                        } else {
                            "Delete this empty project?"
                        },
                        14.,
                        INK,
                    ))
                    .child(spacer())
                    .child(
                        self.button(cx, "delete-now", "Delete permanently", false, Chat(Confirm))
                            .text_color(rgb(0xff9988)),
                    )
                    .child(self.button(cx, "cancel-delete", "Cancel", false, Chat(Cancel))),
            );
        }
        if let Some((selection, snap)) = &l.snapshot {
            let pair = selection.second.is_some();
            let title = if selection.serial {
                "Review local requests   ·   A then B"
            } else if pair {
                "Review two local requests"
            } else {
                "Review local request"
            };
            content = content.child(heading(title, 22.)).child(label(
                format!(
                    "Local Ollama   ·   {} incomplete turns excluded   ·   No tools",
                    snap.excluded.len()
                ),
                14.,
                MINT,
            ));
            let wide = window.viewport_size().width
                - px(if self.show_sidebar(window) { 232. } else { 0. })
                >= px(1080.);
            let mut inputs = vec![];
            let paths = std::iter::once(selection.path.as_deref().unwrap_or_default())
                .chain(selection.additional.iter().map(|a| a.path.as_str()));
            for (index, (path, span)) in paths
                .zip(snap.span.iter().chain(&snap.additional))
                .enumerate()
            {
                let info = format!(
                    "Text {}   ·   Lines {}–{}   ·   {} bytes omitted",
                    index + 1,
                    span.first,
                    span.last,
                    span.omitted
                );
                let sha = format!("File SHA-256   {}", span.sha256);
                inputs.push(
                    col().child(
                        card()
                            .p_3()
                            .gap_1()
                            .child(heading(&info, 14.))
                            .child(label(path, 14., INK))
                            .child(label(&sha, 12., MUTED))
                            .id(("preview-file", index))
                            .role(Role::Group)
                            .focusable()
                            .tab_stop(true)
                            .aria_label(format!("{info}. {path}. {sha}"))
                            .focus_visible(|v| v.bg(rgb(GREEN))),
                    ),
                );
            }
            if wide && matches!(inputs.len(), 2 | 4) {
                while !inputs.is_empty() {
                    let rest = inputs.split_off(2);
                    content = content.child(self.columns(window, inputs));
                    inputs = rest;
                }
            } else {
                content = content.children(inputs)
            }
            content=content.child(label("Only the JSON below goes to Ollama. Selected text is saved in your message and included in later turns. Each model keeps its own history.",14.,MUTED));
            let requests = std::iter::once((&selection.model, &snap.payload))
                .chain(selection.second.as_ref().zip(snap.second_payload.as_ref()));
            let mut cards = vec![];
            for (index, (model, payload)) in requests.enumerate() {
                let lane = if index == 0 { "A" } else { "B" };
                let name = if pair {
                    format!("{lane}   /   {}", model.name)
                } else {
                    model.name.clone()
                };
                let data = serde_json::to_string_pretty(payload).unwrap_or_default();
                let digest = format!("Model digest   {}", model.digest);
                cards.push(
                    col().child(
                        card()
                            .p_4()
                            .gap_2()
                            .id(("preview-payload", index))
                            .role(Role::Group)
                            .focusable()
                            .tab_stop(true)
                            .aria_label(format!("{name}. {digest}. Request JSON. {data}"))
                            .focus_visible(|v| v.bg(rgb(GREEN)))
                            .child(heading(name, 16.))
                            .child(label(digest, 12., MUTED))
                            .child(separator())
                            .child(label(data, 14., INK).font_family("monospace")),
                    ),
                );
            }
            content = if wide && pair {
                content.child(self.columns(window, cards))
            } else {
                content.children(cards)
            };
            let send = if pair {
                "Send to both   Ctrl+Enter"
            } else {
                "Send locally   Ctrl+Enter"
            };
            content = content.child(
                row()
                    .flex_wrap()
                    .child(self.button(cx, "cancel-preview", "Cancel", false, Chat(Cancel)))
                    .child(spacer())
                    .child(self.primary(cx, "confirm-preview", send, Chat(SendSnapshot))),
            );
        } else if let Some(model) = &l.model {
            let mut bar = row().flex_wrap().child(self.button(
                cx,
                "history",
                "‹   Saved chats",
                false,
                Chat(List),
            ));
            if let Some(thread) = l.thread() {
                bar = bar.child(heading(&thread.title, 14.).truncate().min_w_0().flex_1());
                if let Some(parent) = thread.parent {
                    bar = bar.child(self.button(
                        cx,
                        "parent",
                        "Open original",
                        false,
                        Chat(Open(parent)),
                    ))
                }
                if !l.busy() && !l.dismissible() {
                    let single_role = l
                        .thread()
                        .is_some_and(|t| t.role_run && t.sources.len() == 1);
                    bar = bar
                        .child(self.button(
                            cx,
                            "review",
                            if single_role {
                                "Back to Develop".to_owned()
                            } else if thread.role_run {
                                "Compare saved replies".to_owned()
                            } else if l.live() {
                                "New live comparison".to_owned()
                            } else if l.unified() {
                                "Change providers".to_owned()
                            } else {
                                format!("Decision  ·  {}", l.review.count())
                            },
                            l.unified() || l.review.count() > 0,
                            if single_role {
                                Chat(Develop(DevAction::OpenRole))
                            } else if thread.role_run {
                                Chat(Develop(DevAction::Recent))
                            } else {
                                Chat(Review(if l.live() {
                                    ReviewAction::Live
                                } else if l.unified() {
                                    ReviewAction::ChooseThree
                                } else {
                                    ReviewAction::Edit
                                }))
                            },
                        ))
                        .child(self.button(
                            cx,
                            "rename",
                            "Rename",
                            false,
                            Chat(Form(Dialog::RenameChat)),
                        ))
                        .child(self.button(cx, "delete", "Delete chat", false, Chat(Delete)));
                }
            } else {
                bar = bar.child(tag(
                    if l.second.is_some() {
                        "Local comparison"
                    } else {
                        "Local conversation"
                    },
                    MINT,
                ))
            }
            panel = panel.child(bar.p_3()).child(separator());
            if let Some(lane) = l.following {
                content = content.max_w(px(900.)).child(self.follow_history(lane, cx));
            } else if l.unified() {
                content = content.child(self.three_body(window, cx));
            } else {
                if l.turns.is_empty() {
                    content=content.child(heading(if l.second.is_some(){"Compare two models"}else{"New local conversation"},23.))
                    .child(label("Ollama receives your message and completed turns for each model separately. Local compute · 8,192 context · 512 output · thinking off · no tools.",14.,MUTED));
                }
                if l.second.is_some() {
                    let mut info = row().flex_wrap().child(label(
                    if l.imported(){"Saved comparison   ·   Imported context and billing unverified   ·   Branch from A to continue locally"}else if l.serial && l.target.is_none() && l.edit.is_none() {"One at a time   ·   B waits until the first client returns   ·   Separate histories"}else{"Local compute   ·   Ollama may queue requests   ·   Separate histories"},
                    12.,
                    MUTED,
                ));
                    let totals = l.turns.iter().try_fold((0i64, 0i64), |(a, b), t| {
                        Some((
                            a.checked_add(t.input_tokens?)?,
                            b.checked_add(t.output_tokens?)?,
                        ))
                    });
                    if !l.turns.is_empty()
                        && let Some((input, output)) = totals
                    {
                        info = info.child(spacer()).child(label(
                            format!("Both models   ·   {input} in   ·   {output} out"),
                            12.,
                            MUTED,
                        ));
                    }
                    if !l.turns.is_empty() {
                        let help = if self.can_resize(window, 2) {
                            "F6  Resize    ·    Home  Reset    ·    F7  Read"
                        } else {
                            "F7  Read answers"
                        };
                        info = info.child(spacer()).child(label(help, 12., MUTED));
                    }
                    content = content.child(info);
                }
                let left = self.local_lane(0, model, cx);
                if let Some(second) = &l.second {
                    let right = self.local_lane(1, second, cx);
                    content = content.child(self.comparison_columns(window, cx, vec![left, right]));
                } else {
                    content = content.child(left)
                }
            }
        } else {
            content = content.child(self.local_library(cx))
        }
        if !l.files.is_empty()
            && !l.busy()
            && l.snapshot.is_none()
            && l.id.is_some()
            && l.following.is_none()
        {
            let mut files=card().p_4().gap_2()
                .child(heading("Linked file versions",16.))
                .child(label("Only selected text, line numbers and file hashes are saved. Review linked chats before removing history.",13.,MUTED));
            for file in &l.files {
                let range = match (file.first_line, file.last_line) {
                    (Some(a), Some(b)) => format!("Latest range   ·   Lines {a}–{b}"),
                    _ => "Inherited file selection".to_owned(),
                };
                let count = if file.chats == 1 {
                    "1 chat".to_string()
                } else {
                    format!("{} chats", file.chats)
                };
                let scope = protocol::CleanupScope::Source { reference: file.id };
                files = files
                    .child(separator())
                    .child(
                        row()
                            .flex_wrap()
                            .child(label(format!("{range}   ·   {count}"), 14., INK))
                            .child(spacer())
                            .child(
                                self.button(
                                    cx,
                                    format!("preview-removal-{}", file.id),
                                    "Review removal",
                                    false,
                                    Chat(Review(ReviewAction::PreviewCleanup(scope))),
                                )
                                .aria_label(format!(
                                    "Review removal of {count} linked to file hash {}. {range}",
                                    file.sha256
                                )),
                            ),
                    )
                    .child(label(format!("SHA-256   {}", file.sha256), 12., MUTED));
            }
            content = content.child(files);
        }
        panel = panel.child(
            col()
                .id("chat-scroll")
                .track_scroll(&l.scroll)
                .overflow_y_scroll()
                .flex_1()
                .min_h_0()
                .items_center()
                .px_5()
                .py_5()
                .child(content),
        );
        if let Some(text) = &l.notice {
            panel = panel.child(label(text, 14., INK).bg(rgb(PANEL)).p_3())
        }
        if l.busy() {
            let mut bar = row()
                .p_4()
                .flex_wrap()
                .child(label(
                    if l.checking {
                        "Checking selected plans without sending a question…"
                    } else if l.following.is_some() {
                        "Waiting for the selected model…"
                    } else if l.live() {
                        "Waiting for providers…"
                    } else {
                        "Local operation in progress…"
                    },
                    14.,
                    MUTED,
                ))
                .child(spacer());
            if !l.checking
                && (l.live() || (l.second.is_some() && l.target.is_none() && l.edit.is_none()))
            {
                for t in l.turns.iter().filter(|t| t.state == "streaming") {
                    bar = bar.child(self.button(
                        cx,
                        format!("stop-{}", t.lane),
                        if t.serial && l.waiting.contains(&t.lane) {
                            "Cancel queued B"
                        } else {
                            ["Stop A", "Stop B", "Stop C", "Stop D"][t.lane]
                        },
                        false,
                        Chat(StopLane(t.lane)),
                    ));
                }
            }
            panel =
                panel.child(bar.child(self.button(cx, "stop-local", "Stop all", true, Chat(Stop))));
        } else if let Some(lane) = l.following {
            panel = panel.child(self.follow_composer(lane, window, cx))
        } else if l.snapshot.is_none()
            && l.composing()
            && !l.imported()
            && !l.unified()
            && l.form.is_none()
            && !l.confirm
        {
            panel = panel.child(self.local_composer(window, cx))
        }
        l.review.finish_cards();
        panel
    }
}
