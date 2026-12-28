use super::*;
#[path = "advice_view.rs"]
mod advice_view;
#[path = "decision_view.rs"]
mod decision_view;
#[path = "goals_view.rs"]
mod goals_view;
#[path = "passages_view.rs"]
mod passages_view;
#[path = "patch_view.rs"]
mod patch_view;
#[path = "replies_view.rs"]
mod replies_view;
#[path = "source_view.rs"]
mod source_view;
#[path = "tasks_view.rs"]
mod tasks_view;
#[path = "templates_view.rs"]
mod templates_view;
#[path = "tools_view.rs"]
mod tools_view;

const BLUE: Tone = Tone::Info;
const WARM: Tone = Tone::Warm;
const VIOLET: Tone = Tone::Violet;
const RAIL: Tone = Tone::Rail;

fn accent(r: Recipient) -> Tone {
    match r {
        Recipient::ClaudeCode => WARM,
        Recipient::Gemini => BLUE,
        Recipient::Codex => ACCENT,
        Recipient::Ollama => VIOLET,
        _ => INK,
    }
}
fn action(a: A) -> Action {
    Action::Chat(LocalAction::Develop(a))
}
fn small(t: impl Into<String>) -> Div {
    label(t, 12., MUTED)
}
fn hint(t: impl Into<String>) -> Div {
    label(t, 13., MUTED)
}
fn rule() -> Div {
    separator().flex_shrink_0()
}
fn team_name(d: &Desk, cx: &App) -> String {
    let name = value(&d.fields.team, cx);
    if name.is_empty() {
        "Untitled team".into()
    } else {
        name
    }
}

impl Desktop {
    fn dev_btn(
        &self,
        cx: &Context<Self>,
        id: impl Into<String>,
        text: &str,
        a: A,
    ) -> Stateful<Div> {
        self.button(cx, id, text, false, action(a))
    }
    fn dev_input(
        &self,
        caption: &str,
        editor: &Entity<Editor>,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let d = &self.local.dev;
        let focus = editor.read(cx).focus.clone();
        let active = focus.is_focused(window);
        let scroll = d.scroll.clone();
        col()
            .gap_2()
            .min_w_0()
            .flex_shrink_0()
            .child(
                label(caption, 13., if active { ACCENT } else { INK })
                    .font_weight(FontWeight::MEDIUM),
            )
            .child(
                col()
                    .bg(rgb(Tone::Field))
                    .border_1()
                    .rounded(theme::corner(1.3))
                    .border_color(rgb(if active { Tone::AccentEdge } else { EDGE }))
                    .px_3()
                    .py_2()
                    .child(editor.clone()),
            )
            .when(active, |c| {
                c.on_children_prepainted(move |items, window, _| {
                    if let (Some(a), Some(b)) = (items.first(), items.last()) {
                        reviews::reveal(
                            &scroll,
                            &focus,
                            a.top() - px(8.),
                            b.bottom() + px(16.),
                            false,
                            window,
                        );
                    }
                })
            })
    }

    fn dev_roles(&self, cx: &Context<Self>, wide: bool) -> Div {
        let d = &self.local.dev;
        let team = d.spec(cx);
        let mut roles = if wide {
            col().gap_2()
        } else {
            row().flex_wrap()
        };
        for (i, m) in team.members.iter().enumerate() {
            let selected = d.role == i;
            let color = accent(m.provider);
            let role = if m.role.is_empty() {
                "Untitled role"
            } else {
                &m.role
            };
            let index = label(
                (i + 1).to_string(),
                12.,
                if selected { ACCENT } else { MUTED },
            )
            .font_weight(FontWeight::SEMIBOLD);
            let btn = self
                .button(cx, format!("role-{i}"), "", selected, action(A::Choose(i)))
                .aria_label(format!(
                    "Role {}. {}. {}{}",
                    i + 1,
                    role,
                    m.provider.label(),
                    if selected { ". Selected" } else { "" }
                ))
                .when(i < 3 && matches!(d.step, Step::Draft | Step::Team), |b| {
                    b.aria_keyshortcuts(format!("Control+{}", i + 1))
                })
                .border_1()
                .border_color(rgb(if selected { Tone::AccentEdge } else { RAIL }))
                .min_w_0()
                .gap_3()
                .py_3()
                .child(index)
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(heading(role, 14.).truncate())
                        .child(label(m.provider.label(), 12., color)),
                )
                .when(selected && wide, |b| b.child(label("●", 11., ACCENT)));
            roles = roles.child(btn.when(!wide, |b| b.w(px(144.))));
        }
        roles
    }

    fn dev_runs(&self, cx: &Context<Self>, rail: bool) -> Div {
        let d = &self.local.dev;
        let mut list = col().gap_1();
        let runs = d.entries(rail);
        if runs.is_empty() {
            return list.child(
                hint("Completed and interrupted tasks will appear here.")
                    .px_2()
                    .py_2(),
            );
        }
        let offset = if rail { 0 } else { d.replies.page * PER_PAGE };
        for (i, a) in runs
            .iter()
            .skip(offset)
            .take(if rail { 5 } else { PER_PAGE })
            .enumerate()
        {
            let status = match a.state.as_str() {
                "complete" => GOOD,
                "length" => BLUE,
                _ => WARM,
            };
            let btn = self
                .dev_btn(
                    cx,
                    format!("{}-run-{}", if rail { "rail" } else { "all" }, a.turn),
                    "",
                    A::Read(a.turn),
                )
                .aria_label(format!("{} · {} · {}", a.title, a.model, a.state))
                .gap_2()
                .child(label("●", 10., status))
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(label(&a.title, 13., INK).truncate())
                        .child(small(format!("{} · {}", a.model, a.state)).truncate()),
                );
            if rail {
                list = list.child(btn);
            } else {
                let pos = d.replies.turns.iter().position(|id| *id == a.turn);
                let mark = pos.map_or("+ Pick", |n| ["✓ A", "✓ B", "✓ C", "✓ D"][n]);
                let line = row()
                    .child(btn.flex_1().min_w_0())
                    .when(a.state == "complete", |r| {
                        r.child(
                            self.button(
                                cx,
                                format!("select-answer-{}", a.turn),
                                format!("{}   {mark}", i + 1),
                                pos.is_some(),
                                action(A::SelectReply(a.turn)),
                            )
                            .aria_keyshortcuts(format!("Control+{}", i + 1))
                            .aria_label(format!(
                                "{} {}. {}. Control {}",
                                if pos.is_some() { "Remove" } else { "Select" },
                                a.title,
                                a.model,
                                i + 1
                            ))
                            .w(px(100.)),
                        )
                    });
                list = list.child(line);
            }
        }
        list
    }

    fn dev_rail(&self, cx: &Context<Self>) -> Stateful<Div> {
        let d = &self.local.dev;
        let text = if d.edition.is_some() {
            "Team settings"
        } else {
            "Edit team"
        };
        col()
            .id("develop-rail")
            .bg(rgb(RAIL))
            .w(px(249.))
            .h_full()
            .flex_shrink_0()
            .overflow_y_scroll()
            .border_r_1()
            .border_color(rgb(EDGE))
            .child(
                col()
                    .px_4()
                    .py_5()
                    .gap_3()
                    .flex_shrink_0()
                    .child(row().child(small("Team")).child(spacer()).child(small(
                        if d.spec(cx) != d.saved {
                            "Edited".to_string()
                        } else {
                            d.edition.as_ref().map_or(
                                if d.team == Team::default() {
                                    "Preset".into()
                                } else {
                                    "Unsaved".into()
                                },
                                |e| format!("v{}", e.version),
                            )
                        },
                    )))
                    .child(heading(team_name(d, cx), 17.).truncate())
                    .child(self.dev_roles(cx, true))
                    .child(
                        self.dev_btn(cx, "develop-edit-team", text, A::Team)
                            .child(spacer())
                            .when(d.step != Step::Suggest, |b| b.child(small("Ctrl T"))),
                    )
                    .when(d.step == Step::Draft, |v| {
                        v.child(
                            self.dev_btn(
                                cx,
                                "draft-templates",
                                "Team templates",
                                A::Template(K::Open),
                            )
                            .child(spacer())
                            .child(small("Ctrl I"))
                            .aria_keyshortcuts("Control+I"),
                        )
                    })
                    .child(rule())
                    .child(
                        row().child(small("Recent work")).child(spacer()).child(
                            self.dev_btn(cx, "more-runs", "Compare", A::Recent)
                                .aria_keyshortcuts("Control+H"),
                        ),
                    )
                    .child(self.dev_runs(cx, true)),
            )
    }

    fn dev_provider(&self, cx: &Context<Self>) -> Div {
        let d = &self.local.dev;
        let m = d.current(cx);
        let mut items = row().flex_wrap();
        let mut providers = PROVIDERS;
        if !providers.contains(&m.provider) {
            providers[5] = m.provider;
        }
        for (i, p) in providers.into_iter().enumerate() {
            let chosen = m.provider == p;
            items = items.child(
                self.button(
                    cx,
                    format!("recipient-{i}"),
                    p.label(),
                    chosen,
                    action(A::Recipient(p)),
                )
                .aria_label(format!(
                    "{} · {}{}",
                    p.label(),
                    p.delivery(),
                    if chosen { " · selected" } else { "" }
                ))
                .border_1()
                .border_color(rgb(if chosen { Tone::AccentEdge } else { EDGE }))
                .when(chosen, |b| b.child(label("✓", 13., ACCENT))),
            );
        }
        items = items.child(
            self.dev_btn(cx, "open-tool-directory", "All tools   ›", A::Tools)
                .aria_keyshortcuts("Control+K"),
        );
        let mut body = col().gap_2().child(items).child(small(format!(
            "{}    ·    Text only    ·    No paid API",
            m.provider.delivery()
        )));
        if d.step == Step::Draft && m.provider.subscription().is_some() {
            let mut peers = row().flex_wrap().child(hint("Also ask"));
            let shortcut = if m.provider == Recipient::Gemini {
                Recipient::ClaudeCode
            } else {
                Recipient::Gemini
            };
            for other in [Recipient::ClaudeCode, Recipient::Gemini, Recipient::Codex] {
                if other == m.provider {
                    continue;
                }
                let on = d.also.contains(&other);
                peers = peers.child(
                    self.button(
                        cx,
                        format!("also-{}", other.label()),
                        format!("{}  {}", if on { "✓" } else { "+" }, other.label()),
                        on,
                        action(A::Also(other)),
                    )
                    .aria_label(format!(
                        "Also ask {}. {}. Same handoff, independent answer.",
                        other.label(),
                        if on { "Selected" } else { "Off" }
                    ))
                    .when(other == shortcut, |b| b.aria_keyshortcuts("Control+M")),
                );
            }
            body = body.child(peers.child(spacer()).child(small(if d.also.is_empty() {
                "One answer".into()
            } else {
                format!("Compare {} answers", d.also.len() + 1)
            })));
        }
        if m.provider == Recipient::Ollama && d.step == Step::Draft {
            let mut controls = row().flex_wrap().child(self.dev_btn(
                cx,
                "load-local-models",
                "List installed models",
                A::SearchModels,
            ));
            for (i, model) in self.local.models.iter().enumerate() {
                controls = controls.child(self.button(
                    cx,
                    format!("installed-{i}"),
                    model.version_label(),
                    d.selected.as_ref() == Some(model),
                    action(A::LocalModel(i)),
                ));
            }
            body = body.child(controls);
        }
        body
    }

    fn dev_draft(&self, window: &Window, cx: &Context<Self>) -> Div {
        let d = &self.local.dev;
        let f = &d.fields;
        let m = d.current(cx);
        let mut content = col()
            .gap_4()
            .child(
                row()
                    .flex_wrap()
                    .child(heading("Task brief", 24.))
                    .child(
                        self.dev_btn(cx, "project-goals", "Goals   F7", A::Goals(O::Open))
                            .aria_keyshortcuts("F7"),
                    )
                    .when_some(d.tasks.active, |r, key| {
                        r.child(tag(
                            format!("Task {}   ·   v{}", key.id, key.revision),
                            ACCENT,
                        ))
                        .when(d.tasks.clean.as_ref() != Some(&d.document(cx)), |r| {
                            r.child(small("Modified"))
                        })
                        .child(self.dev_btn(
                            cx,
                            "detach-task",
                            "Detach",
                            A::Task(T::Detach),
                        ))
                    })
                    .child(spacer())
                    .child(
                        self.dev_btn(
                            cx,
                            "suggest-tool",
                            "Suggest tool   Ctrl U",
                            A::Suggest(U::Open),
                        )
                        .aria_keyshortcuts("Control+U"),
                    )
                    .child(
                        self.dev_btn(
                            cx,
                            "saved-tasks",
                            "Saved tasks   Ctrl B",
                            A::Task(T::Browse),
                        )
                        .aria_keyshortcuts("Control+B"),
                    )
                    .when(value(&f.goal, cx).is_empty(), |r| {
                        r.child(
                            self.dev_btn(
                                cx,
                                "task-example",
                                if d.home
                                    .as_ref()
                                    .and_then(|h| h.goals.plan.current())
                                    .is_some()
                                {
                                    "Start from goal"
                                } else {
                                    "Use example"
                                },
                                A::Example,
                            )
                            .aria_keyshortcuts("Control+E"),
                        )
                    }),
            )
            .when_some(
                d.home.as_ref().and_then(|h| h.goals.plan.current()),
                |v, g| {
                    v.child(
                        row()
                            .flex_wrap()
                            .child(tag("Active goal", MUTED))
                            .child(label(g.outcome.clone(), 14., INK).flex_1().min_w_0())
                            .child(hint("Included in the review")),
                    )
                },
            )
            .child(
                card()
                    .p_4()
                    .gap_3()
                    .child(
                        row()
                            .child(tag(m.role.clone(), accent(m.provider)))
                            .child(hint(m.instructions.clone()).flex_1().min_w_0()),
                    )
                    .child(self.dev_provider(cx)),
            )
            .when_some(d.suggestion(cx), |b, choice| {
                b.child(label(
                    format!(
                        "Selected from suggestions   ·   {}   ·   {}",
                        choice.task.name(),
                        choice.note.mode.name()
                    ),
                    13.,
                    ACCENT,
                ))
            })
            .child(self.dev_input("Objective", &f.goal, window, cx));
        let constraints = self.dev_input("Constraints", &f.constraints, window, cx);
        let acceptance = self.dev_input("Acceptance criteria", &f.acceptance, window, cx);
        content = if window.viewport_size().width > px(1000.) {
            content.child(
                row()
                    .gap_4()
                    .items_start()
                    .child(constraints.flex_1().flex_shrink(1.))
                    .child(acceptance.flex_1().flex_shrink(1.)),
            )
        } else {
            content.child(constraints).child(acceptance)
        };
        let mut context = card().p_4().gap_3().child(
            row()
                .flex_wrap()
                .child(heading("Context", 15.))
                .child(spacer())
                .child(
                    self.dev_btn(cx, "dev-source", "Browse project", A::Files(B::Open))
                        .aria_keyshortcuts("Control+O"),
                )
                .child(
                    self.dev_btn(cx, "develop-pick-file", "+ File excerpt", A::PickFile)
                        .aria_keyshortcuts("Control+G"),
                )
                .child(
                    self.dev_btn(
                        cx,
                        "dev-records",
                        if d.records.selected.is_some() {
                            "Change decision"
                        } else {
                            "+ Saved decision"
                        },
                        A::Record(R::Browse),
                    )
                    .aria_keyshortcuts("Control+D"),
                )
                .child(self.dev_btn(
                    cx,
                    "develop-advanced",
                    if d.expanded {
                        "Hide details"
                    } else {
                        "+ Notes & questions"
                    },
                    A::Expanded,
                )),
        );
        if let Some(item) = &d.records.selected {
            let choice = &item.choice;
            context=context
                .child(rule())
                .child(row().flex_wrap()
                    .child(tag("Decision",BLUE))
                    .child(heading(&item.title,15.).min_w_0().flex_1().truncate())
                    .child(self.dev_btn(cx,"selection-remove","Remove decision",A::Record(R::Remove)).aria_keyshortcuts("Control+Shift+D")))
                .when(!choice.conclusion.is_empty(),|c|c.child(label(&choice.conclusion,14.,INK)))
                .when(!choice.dissent.is_empty(),|c|c.child(label(format!("Dissent   ·   {}",choice.dissent),14.,WARM)))
                .when_some(item.warning,|c,msg|c.child(label(msg,13.,WARM)))
                .child(hint("Only these passages and their evidence labels enter the message. The title stays here."));
        }
        if let Some(g) = &d.passages {
            context = context.child(rule()).child(self.dev_attached(cx, g));
        }
        if d.file.is_none()
            && d.passages.is_none()
            && d.prior.is_none()
            && d.records.selected.is_none()
            && !d.expanded
        {
            context = context.child(hint(
                "Fresh conversation. No previous messages or project files are included.",
            ));
        }
        if d.scratch.is_some() {
            context = context.child(
                row().child(
                    self.dev_btn(cx, "resume-edit", "Resume patch", A::Patch(P::Open))
                        .aria_keyshortcuts("Control+P"),
                ),
            );
        }
        if let Some(p) = &d.file {
            let basename = std::path::Path::new(p)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Selected file");
            context = context
                .child(rule())
                .child(
                    row()
                        .flex_wrap()
                        .child(tag(basename, BLUE))
                        .when(d.proof.as_ref().is_some_and(|p| p.change.is_some()), |r| {
                            r.child(tag(
                                if d.proposal.is_some() {
                                    "Proposed patch · not applied"
                                } else {
                                    "Git diff · HEAD to working file"
                                },
                                ACCENT,
                            ))
                        })
                        .child(spacer())
                        .child(self.dev_btn(
                            cx,
                            "develop-remove-file",
                            "Remove file",
                            A::RemoveFile,
                        )),
                )
                .child(self.dev_input(
                    if d.proof.as_ref().is_some_and(|p| p.change.is_some()) {
                        "Diff lines to share, inclusive"
                    } else {
                        "File lines to share, inclusive"
                    },
                    &f.lines,
                    window,
                    cx,
                ))
                .child(small(
                    "Use a range such as 10-25. The local file path is omitted.",
                ));
        }
        if let Some(a) = &d.prior {
            context=context.child(rule()).child(row().flex_wrap().child(tag(&a.model,VIOLET)).child(spacer())
                .child(self.dev_btn(cx,"develop-remove-prior","Remove reply",A::RemoveQuote)))
                .child(self.dev_input("Exact passage from the previous answer",&f.quote,window,cx))
                .child(small("Trim the beginning or end. The worker checks that the excerpt still matches the original."));
        }
        if d.expanded {
            context = context
                .child(self.dev_input("Prior decisions", &f.decisions, window, cx))
                .child(self.dev_input("Open questions", &f.questions, window, cx));
        }
        content
            .child(context)
            .child(hint(format!("Expected output · {}", m.deliverable)))
    }

    fn dev_team(&self, window: &Window, cx: &Context<Self>, wide: bool) -> Div {
        let d = &self.local.dev;
        let f = &d.fields;
        let team = d.spec(cx);
        let mut saved = row().flex_wrap();
        if let Some(h) = &d.home {
            for e in &h.teams {
                saved = saved.child(self.button(
                    cx,
                    format!("team-{}", e.id),
                    format!("{}  ·  v{}", e.name, e.version),
                    d.edition.as_ref().is_some_and(|v| v.id == e.id),
                    action(A::Version(e.id)),
                ));
            }
        }
        let mut page=col().gap_4()
            .child(row().flex_wrap().child(heading("Team settings",23.)).child(spacer())
                .child(self.dev_btn(cx,"team-templates","Templates   Ctrl I",A::Template(K::Open)).aria_keyshortcuts("Control+I"))
                .child(self.dev_btn(cx,"paste-team","Import JSON",A::PasteTeam))
                .child(self.dev_btn(cx,"clone-team","Duplicate",A::Duplicate))
                .when(d.edition.is_some(),|b|b.child(self.dev_btn(cx,"copy-team","Copy JSON",A::CopyTeam))))
            .child(hint("Ctrl Page Down or Page Up switches roles. Each run starts with no tools, files, memory or inherited permissions."))
            .when(d.home.as_ref().is_some_and(|h|!h.teams.is_empty()),|b|b.child(small("Saved in this project")).child(saved))
            .child(self.dev_input("Team name",&f.team,window,cx));
        if let Some(e) = &d.edition {
            page = page.child(
                row()
                    .flex_wrap()
                    .child(tag(format!("Version {}", e.version), BLUE))
                    .when_some(e.previous, |r, v| {
                        r.child(self.dev_btn(
                            cx,
                            "previous-team",
                            "Previous version",
                            A::Version(v),
                        ))
                    })
                    .when(e.id != e.latest, |r| {
                        r.child(self.dev_btn(
                            cx,
                            "latest-team",
                            "Latest version",
                            A::Version(e.latest),
                        ))
                    })
                    .when(e.id == e.latest, |r| {
                        r.child(spacer()).child(self.dev_btn(
                            cx,
                            "delete-team",
                            "Delete team…",
                            A::RemoveTeam,
                        ))
                    }),
            );
        }
        page.when(!wide,|p|p.child(self.dev_roles(cx,false)))
            .child(card().p_4().gap_3()
                .child(row().flex_wrap()
                    .child(heading(format!("Role {} of {}",d.role+1,team.members.len()),16.))
                    .child(spacer())
                    .when(team.members.len()>1,|r|r.child(self.dev_btn(cx,"remove-role","Remove role",A::Remove)))
                    .when(team.members.len()<8,|r|r.child(self.dev_btn(cx,"add-role","+ Add role",A::Add))))
                .child(self.dev_input("Role name",&f.role,window,cx))
                .child(self.dev_provider(cx))
                .child(self.dev_input("Instructions",&f.instructions,window,cx))
                .child(self.dev_input("Expected output",&f.deliverable,window,cx)))
            .child(small("Copy JSON exports the last saved version. Import reads the system clipboard into an unsaved draft."))
    }

    fn dev_review(&self, cx: &Context<Self>, r: &Reviewed) -> Div {
        let m = &r.draft.member;
        let mut page=col().gap_4()
            .child(row().flex_wrap().child(heading("Review handoff",23.)).child(spacer()).child(tag(r.names(),accent(m.provider))))
            .child(card().gap_3().p_4()
                .child(heading(format!("{}   /   {}",m.role,r.names()),16.))
                .child(hint(format!("{}   ·   {} of 6,144 bytes",m.provider.delivery(),r.packet.text.len())))
                .child(label("Only the packet below goes to the selected client. A native client may add its own context.",13.,INK)));
        if m.provider.subscription().is_some() {
            let mut status = row().flex_wrap().child(
                self.dev_btn(cx, "role-check", "Check usage", A::Usage)
                    .aria_keyshortcuts("Control+U")
                    .border_1()
                    .border_color(rgb(EDGE)),
            );
            for p in r.targets() {
                if let Some(i) = p.subscription() {
                    let (text, color) = self.local.plan_info(i);
                    status = status.child(label(format!("{}  ·  {text}", p.label()), 13., color));
                }
            }
            page=page.child(status)
                .when(!r.draft.also.is_empty(), |p|p.child(hint("Each subscription receives the same text independently. A model never sees another model’s answer during comparison.")))
                .child(hint(if r.targets().any(|p|p==Recipient::ClaudeCode){
                    "Verify /usage in the dedicated Claude profile. Require included allowance and usage credits off on every selected account."
                }else{"Check the active accounts and remaining allowance. Do not proceed if any paid fallback is possible."}));
        } else if m.provider == Recipient::Ollama {
            if let Some(model) = &r.draft.local {
                page = page.child(label(model.version_label(), 14., ACCENT))
            }
        } else {
            page=page.child(label("This recipient is manual. Copying uses the system clipboard. Formation cannot enforce billing in another app.",14.,WARM));
        }
        page.child(row().flex_wrap().child(heading("Exact message",15.)).child(spacer())
                .child(small(format!("SHA-256   {}…",&r.packet.digest[..12.min(r.packet.digest.len())]))))
            .child(card().p_4().child(label(&r.packet.text,14.,INK).font_family(theme::mono())))
            .child(hint("Review expires in five minutes. Changes to goals, evidence or subscription policy require a new review."))
    }

    fn dev_answer(&self, cx: &Context<Self>) -> Div {
        let d = &self.local.dev;
        let Some(a) = &d.answer else {
            return col()
                .gap_3()
                .child(heading("Starting role…", 21.))
                .child(hint("Checking the selected route before dispatch."));
        };
        let color = if a.link.state == "complete" {
            ACCENT
        } else if d.running() {
            BLUE
        } else {
            WARM
        };
        let mut page = col()
            .gap_3()
            .child(
                row()
                    .flex_wrap()
                    .child(tag(
                        a.member.as_ref().map_or("Reply", |m| m.role.as_str()),
                        color,
                    ))
                    .child(heading(&a.link.model, 16.))
                    .child(spacer())
                    .child(label(&a.link.state, 13., color)),
            )
            .child(heading(&a.link.title, 21.))
            .when(a.member.as_ref().is_some_and(|m|m.provider.manual()),|b| b.child(
                label("Pasted reply · origin and external usage unverified · excluded from performance",13.,WARM)))
            .when_some(a.problem.as_ref(), |b, problem| {
                b.child(label(problem, 14., WARM))
            });
        if let Some(b) = &a.brief {
            page = page.child(hint(&b.objective))
        }
        page.child(card().p_5().gap_3()
                .child(label(if a.text.is_empty() && d.running(){"Waiting for the first response…"}
                    else if a.text.is_empty(){"No answer text was received."}else{&a.text},15.,INK))
                .when(!d.running() && !a.text.is_empty(),|b|b.child(row().child(self.dev_btn(cx,"role-copy-answer","Copy reply",A::CopyAnswer)))))
            .when(!d.running(),|p|p.child(hint(if a.link.state=="complete"{
                "Next handoff opens an editable brief with a passage from this answer. No next step runs automatically."
            }else{"An incomplete answer cannot be passed to another role. Check the original attempt and usage before trying again."})))
    }

    fn dev_footer(&self, cx: &Context<Self>, small_screen: bool) -> Div {
        let l = &self.local;
        let d = &l.dev;
        let mut foot = col()
            .gap_2()
            .px_4()
            .py_3()
            .border_t_1()
            .border_color(rgb(EDGE))
            .bg(rgb(Tone::Panel))
            .flex_shrink_0();
        if let Some(msg) = &l.notice {
            foot = foot.child(
                label(msg, 13., WARM)
                    .id("dev-status")
                    .role(Role::Status)
                    .aria_label(msg.clone()),
            );
        }
        if l.busy() {
            return foot.child(
                row()
                    .child(hint(if d.running() {
                        "Running one role…"
                    } else {
                        "Working…"
                    }))
                    .child(spacer())
                    .child(self.button(
                        cx,
                        "role-stop",
                        "Stop    Esc",
                        false,
                        Action::Chat(LocalAction::Stop),
                    )),
            );
        }
        let mut controls = row().flex_wrap();
        match d.step {
            Step::Tools => {
                controls = controls
                    .child(self.dev_btn(cx, "tools-back", "Back", A::CloseTools))
                    .child(spacer())
                    .child(
                        self.dev_btn(cx, "refresh-tools", "Refresh command names", A::Tools)
                            .aria_keyshortcuts("Control+K"),
                    )
            }
            Step::Goals => controls = self.dev_goals_footer(cx),
            Step::Templates => controls = self.dev_templates_footer(cx),
            Step::Suggest => controls = self.dev_advice_footer(cx),
            Step::Records | Step::Record => controls = self.dev_record_footer(cx),
            Step::Tasks | Step::Task | Step::RemoveTask => controls = self.dev_task_footer(cx),
            Step::Return => controls = self.dev_return_footer(cx),
            Step::Patch => controls = self.dev_patch_footer(cx),
            Step::Files => controls = self.dev_files_footer(cx, small_screen),
            Step::Draft => {
                if d.tools.transfer.is_some() {
                    controls = controls.child(
                        self.dev_btn(
                            cx,
                            "resume-transfer",
                            "Return to transfer",
                            A::ResumeTransfer,
                        )
                        .aria_keyshortcuts("Control+R"),
                    );
                }
                controls = controls
                    .child(
                        self.dev_btn(
                            cx,
                            "save-task",
                            if d.tasks.active.is_some() {
                                "Update task   Ctrl S"
                            } else {
                                "Save task   Ctrl S"
                            },
                            A::Task(T::Save(false)),
                        )
                        .aria_keyshortcuts("Control+S"),
                    )
                    .when(d.tasks.active.is_some(), |r| {
                        r.child(
                            self.dev_btn(cx, "copy-task", "Save copy", A::Task(T::Save(true)))
                                .aria_keyshortcuts("Control+Shift+S"),
                        )
                    })
                    .when(!small_screen && d.tools.transfer.is_none(), |r| {
                        r.child(small("Brief, role and tools only"))
                    });
                controls = controls.child(spacer()).child(
                    self.primary(
                        cx,
                        "dev-preview",
                        if d.also.is_empty() {
                            "Review handoff   Ctrl ↵"
                        } else {
                            "Review comparison   Ctrl ↵"
                        },
                        action(A::Preview),
                    )
                    .aria_keyshortcuts("Control+Enter"),
                );
            }
            Step::Team => {
                controls = controls
                    .child(self.dev_btn(cx, "team-close", "Back to task", A::Brief))
                    .child(spacer())
                    .child(self.dev_btn(cx, "team-revert", "Revert", A::Restore))
                    .child(self.primary(cx, "save-team", "Save version   Ctrl S", action(A::Save)));
            }
            Step::Delete => {
                controls = controls
                    .child(self.dev_btn(cx, "cancel-delete-team", "Cancel", A::Team))
                    .child(spacer())
                    .child(self.dev_btn(
                        cx,
                        "confirm-delete-team",
                        "Delete all versions",
                        A::ConfirmRemove,
                    ));
            }
            Step::Review => {
                if let Some(r) = &d.review {
                    let p = r.draft.member.provider;
                    let mut gates = row().flex_wrap();
                    if r.packet.needs_evidence {
                        gates = gates.child(
                            self.button(
                                cx,
                                "role-evidence",
                                if d.home
                                    .as_ref()
                                    .and_then(|h| h.goals.plan.current())
                                    .is_some()
                                {
                                    if r.evidence {
                                        "✓ Share goal and context"
                                    } else {
                                        "Confirm goal and context"
                                    }
                                } else if r.evidence {
                                    "✓ Share selected evidence"
                                } else {
                                    "Confirm selected evidence"
                                },
                                r.evidence,
                                action(A::Evidence),
                            )
                            .aria_keyshortcuts("Control+E"),
                        );
                    }
                    let ready = if p.subscription().is_some() {
                        let allowed = r.eligible(&l.plans);
                        if allowed {
                            gates = gates.child(
                                self.button(
                                    cx,
                                    "role-confirm",
                                    if r.approved {
                                        "✓ Included only · extras off"
                                    } else {
                                        "Confirm included usage and paid extras off"
                                    },
                                    r.approved,
                                    action(A::Approve),
                                )
                                .aria_keyshortcuts("Control+Y"),
                            );
                        }
                        allowed && r.approved
                    } else {
                        p == Recipient::Ollama
                    };
                    let evidence = !r.packet.needs_evidence || r.evidence;
                    if r.packet.needs_evidence || r.eligible(&l.plans) {
                        foot = foot.child(gates);
                    }
                    controls = controls
                        .child(self.dev_btn(cx, "edit-packet", "Back to brief", A::Brief))
                        .child(spacer());
                    if evidence {
                        controls = controls.child(
                            self.dev_btn(
                                cx,
                                "copy-packet",
                                if p.manual() {
                                    "Copy and bring back reply"
                                } else {
                                    "Copy packet"
                                },
                                A::CopyPacket,
                            )
                            .aria_keyshortcuts("Control+B"),
                        );
                    }
                    if ready && evidence {
                        controls = controls.child(
                            self.primary(
                                cx,
                                "deliver-role",
                                &if r.draft.also.is_empty() {
                                    format!("Send to {}", p.label())
                                } else {
                                    format!("Ask {} models", r.draft.also.len() + 1)
                                },
                                action(A::Send),
                            )
                            .aria_keyshortcuts("Control+Shift+Enter"),
                        );
                    } else if p.subscription().is_some() && !r.eligible(&l.plans) {
                        controls = controls.child(self.primary(
                            cx,
                            "check-at-footer",
                            "Check usage",
                            action(A::Usage),
                        ));
                    }
                }
            }
            Step::Running => {}
            Step::Answer => {
                controls = controls
                    .child(self.dev_btn(cx, "answer-back", "Back to brief", A::Brief))
                    .child(self.dev_btn(cx, "answer-chat", "Open chat", A::OpenChat))
                    .when(
                        d.scratch.is_some()
                            || (d.proof.as_ref().is_some_and(|p| p.change.is_none())
                                && d.browser.page.is_some()),
                        |r| {
                            r.child(
                                self.dev_btn(
                                    cx,
                                    "try-change",
                                    if d.scratch.is_some() {
                                        "Resume patch"
                                    } else {
                                        "Edit a copy"
                                    },
                                    A::Patch(P::Open),
                                )
                                .aria_keyshortcuts("Control+P"),
                            )
                        },
                    )
                    .child(spacer());
                if d.answer
                    .as_ref()
                    .is_some_and(|a| a.link.state == "complete" && !a.text.trim().is_empty())
                {
                    controls = controls.child(self.primary(
                        cx,
                        "pass-reply",
                        "Next handoff   Ctrl J",
                        action(A::UseAnswer),
                    ));
                }
            }
            Step::Recent => controls = self.dev_recent_footer(cx),
            Step::Compare => controls = self.dev_compare_footer(cx),
            Step::Passages => controls = self.dev_passages_footer(cx),
        }
        foot.child(controls)
    }

    pub(crate) fn development_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let width = window.viewport_size().width;
        let wide = width >= px(950.);
        let compact = width < px(680.);
        let d = &mut self.local.dev;
        if std::mem::take(&mut d.focus_goal) {
            match d.step {
                Step::Goals => focus(&d.goals.outcome, window, cx),
                Step::Draft => focus(&d.fields.goal, window, cx),
                Step::Templates | Step::Team | Step::Suggest | Step::Passages | Step::Compare => {
                    d.read_focus.focus(window, cx)
                }
                Step::Tools => focus(&d.tools.query, window, cx),
                Step::Records => focus(&d.records.query, window, cx),
                Step::Tasks => focus(&d.tasks.query, window, cx),
                _ => {}
            }
        }
        let d = &self.local.dev;
        let project = d.home.as_ref().map_or("Loading…", |h| h.name.as_str());
        let top = row()
            .px_4()
            .py_3()
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(EDGE))
            .child(
                self.dev_btn(
                    cx,
                    "dev-chats",
                    if compact { "‹" } else { "‹   Chats" },
                    A::Leave,
                )
                .when(!matches!(d.step, Step::Suggest | Step::Passages), |b| {
                    b.aria_keyshortcuts("Control+4")
                })
                .aria_label("Return to saved chats"),
            )
            .child(heading("Develop", 18.))
            .when(!compact, |r| {
                r.child(label("/", 14., MUTED))
                    .child(label(project, 14., ACCENT).truncate().min_w_0())
            })
            .child(spacer())
            .when(wide, |r| {
                r.child(
                    self.button(
                        cx,
                        "project-controls",
                        "Project controls",
                        false,
                        Action::ProjectControls,
                    )
                    .aria_keyshortcuts("Control+Shift+G"),
                )
                .child(
                    self.button(
                        cx,
                        "development-runs",
                        "Development runs",
                        false,
                        Action::DevelopmentRuns,
                    )
                    .aria_keyshortcuts("Control+Shift+U"),
                )
            })
            .when(!wide, |r| {
                r.child(
                    self.dev_btn(
                        cx,
                        "dev-recent",
                        if compact { "Recent" } else { "Compare saved" },
                        A::Recent,
                    )
                    .aria_keyshortcuts("Control+H"),
                )
            })
            .when(!compact, |r| {
                r.child(
                    self.dev_btn(cx, "dev-tools", "Tools   Ctrl K", A::Tools)
                        .aria_keyshortcuts("Control+K"),
                )
            })
            .child(
                self.dev_btn(cx, "dev-team", "Team", A::Team)
                    .when(d.step != Step::Suggest, |b| {
                        b.aria_keyshortcuts("Control+T")
                    }),
            )
            .child(
                self.dev_btn(cx, "dev-new", "+ New task", A::Reset)
                    .border_1()
                    .border_color(rgb(EDGE)),
            );
        let top = if d.step == Step::Goals {
            self.goals_top(project, cx)
        } else {
            top
        };
        let page=match d.step {
            Step::Goals=>self.dev_goals(window,cx,compact),
            Step::Templates=>self.dev_templates(cx),
            Step::Suggest=>self.dev_advice(cx),
            Step::Records=>self.dev_records(window,cx),
            Step::Record=>self.dev_record(window,cx),
            Step::Tasks=>self.dev_saved_tasks(window,cx),
            Step::Task|Step::RemoveTask=>self.dev_opened_task(cx),
            Step::Tools=>self.dev_tools(window,cx),
            Step::Return=>self.dev_return(cx),
            Step::Draft=>self.dev_draft(window,cx),
            Step::Files=>self.dev_files(window,cx,compact),
            Step::Patch=>self.dev_patch(window,cx),
            Step::Team=>self.dev_team(window,cx,wide),
            Step::Delete=>col().gap_4().child(heading("Delete all versions of this team?",21.))
                .child(hint("Saved conversations and handoffs remain available. This action cannot be undone."))
                .child(self.dev_input(&format!("Type {} to confirm",d.edition.as_ref().map_or("",|e|e.name.as_str())),&d.fields.confirmation,window,cx)),
            Step::Review=>if let Some(r)=&d.review {self.dev_review(cx,r)}else{col()},
            Step::Running|Step::Answer=>self.dev_answer(cx),
            Step::Recent=>self.dev_recent(cx),
            Step::Compare=>self.dev_review_replies(cx),
            Step::Passages=>self.dev_passages(window,cx),
        };
        let spoken = match d.step {
            Step::Goals=>Some(d.goals.spoken(project,cx)),
            Step::Templates=>d.gallery.as_ref().map(|g|g.spoken(d.unsaved_team(cx))),
            Step::Team=>Some(format!("Team settings. {}. Role {} of {}. {}. {}. Control Page Down or Page Up changes roles. Control I opens templates. Control S saves a version.",team_name(d,cx),d.role+1,d.team.members.len(),d.current(cx).role,d.current(cx).provider.label())),
            Step::Suggest=>d.advice.as_ref().map(Advice::spoken),
            Step::Records=>Some(format!("Project decisions. {} found. Control Enter to search. Control 1 through 9 to inspect.",d.records.total)),
            Step::Record=>d.records.opened.as_ref().map(|s|{
                let warning = if s.cites_unverified {"Cites an unverified reply."} else {""};
                let note=match d.records.choice(cx){Ok(item)=>item.warning.unwrap_or_default(),Err(reason)=>reason};
                format!("Use a saved decision. {}. {warning} Conclusion. {}. Dissent. {}. {note} Control 1 or 2 to edit. Control Enter to attach.",s.info.title,value(&d.records.conclusion,cx),value(&d.records.dissent,cx))
            }),
            Step::Tasks=>Some(format!("Saved tasks. {} matching. Control Enter to search. Control 1 through 9 to inspect a task.",d.tasks.total)),
            Step::Task|Step::RemoveTask=>d.tasks.opened.as_ref().map(|item|item.spoken(d.step==Step::RemoveTask)),
            Step::Recent=>Some(format!("Compare saved replies. {} selected. Control 1 through 9 to pick a reply. Control Enter to review. No tools run.",d.replies.turns.len())),
            Step::Compare=>d.replies.spoken(),
            Step::Passages=>d.selection.as_ref().map(|s|s.spoken(cx)),
            Step::Tools => Some(format!("Choose a tool for {}. Filter by name. Command detection makes no provider request.", d.current(cx).role)),
            Step::Return => d.tools.transfer.as_ref().map(|t|format!("Manual reply from {}. Unverified. Paste with Control V. Save with Control S. {}",t.reviewed.draft.member.provider.label(),t.reply)),
            Step::Files => Some(d.browser.spoken()),
            Step::Patch => d.scratch.as_ref().map(Scratch::spoken),
            Step::Review => d
                .review
                .as_ref()
                .map(|r| format!("Review handoff to {}. {}", r.names(), r.packet.text)),
            Step::Answer => d.answer.as_ref().map(|a| {
                format!(
                    "{} · {}. {}. {}",
                    a.link.model,
                    a.link.state,
                    a.problem.as_deref().unwrap_or_default(),
                    a.text
                )
            }),
            Step::Draft => Some(format!(
                "{project}. {}. {}. Review before sending.",
                d.current(cx).role,
                std::iter::once(d.current(cx).provider)
                    .chain(d.also.iter().copied())
                    .map(Recipient::label)
                    .collect::<Vec<_>>()
                    .join(" and ")
            )),
            _ => None,
        };
        let body = col()
            .id("dev-body")
            .overflow_y_scroll()
            .track_scroll(&d.scroll)
            .min_h_0()
            .flex_1()
            .items_center()
            .when(compact, |x| x.p_3())
            .when(!compact, |x| x.p_6())
            .child(
                col()
                    .max_w(px(936.))
                    .w_full()
                    .min_w_0()
                    .flex_shrink_0()
                    .gap_4()
                    .when(!wide && d.step == Step::Draft, |c| {
                        c.child(self.dev_roles(cx, false))
                    })
                    .child(
                        page.id(format!("dev-panel-{}", d.epoch))
                            .track_focus(&d.read_focus)
                            // Editable forms must expose their own names during
                            // a focus transition from a field in the old panel.
                            .role(match d.step {
                                Step::Draft
                                | Step::Goals
                                | Step::Templates
                                | Step::Team
                                | Step::Passages
                                | Step::Compare => Role::Form,
                                _ => Role::Group,
                            })
                            .when_some(spoken, |p, s| p.aria_label(s))
                            .aria_keyshortcuts("F6")
                            .focus_visible(|p| p.border_l_2().border_color(rgb(Tone::Focus)).pl_3()),
                    ),
            );
        col().size_full().child(top).child(
            row()
                .gap_0()
                .min_h_0()
                .flex_1()
                .when(
                    wide && !matches!(d.step, Step::Templates | Step::Goals),
                    |r| r.child(self.dev_rail(cx)),
                )
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(body)
                        .child(self.dev_footer(cx, compact)),
                ),
        )
    }
}
