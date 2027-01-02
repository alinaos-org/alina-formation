use super::*;

fn button(
    cx: &Context<Panel>,
    id: impl Into<gpui::ElementId>,
    text: &'static str,
    tap: Tap,
    active: bool,
) -> Stateful<Div> {
    let choice = matches!(tap, Tap::Access(_) | Tap::Surface(_));
    let look = match (active, choice) {
        (false, _) => Look::usual(text, false),
        (true, true) => Look::Chosen,
        (true, false) => Look::Primary,
    };
    control(row().id(id), text, look)
        .when(active && choice, |b| {
            b.aria_label(format!("{text}, selected"))
        })
        .on_click(cx.listener(move |this, _, w, cx| this.act(tap, w, cx)))
}
fn access_name(access: Access) -> &'static str {
    match access {
        Access::Inspect => "Read only",
        Access::Goals => "Edit goals",
        Access::Projects => "Manage projects",
    }
}
fn surface_name(surface: Surface) -> &'static str {
    match surface {
        Surface::Desktop => "Desktop",
        Surface::Voice => "Voice",
        Surface::AiGlasses => "AI glasses",
        Surface::ArGlasses => "AR glasses",
    }
}
fn private_status(message: &str) -> Stateful<Div> {
    label(message, 14., Tone::Warn)
        .id("controls-status")
        .role(Role::Status)
        .aria_label(message.to_owned())
}

impl Panel {
    fn locked(&self, cx: &Context<Self>) -> Div {
        let mut modes = row().flex_wrap();
        for (id, mode) in [
            ("desktop", Surface::Desktop),
            ("voice", Surface::Voice),
            ("ai", Surface::AiGlasses),
            ("ar", Surface::ArGlasses),
        ] {
            modes = modes.child(button(
                cx,
                id,
                surface_name(mode),
                Tap::Surface(mode),
                self.surface == mode,
            ));
        }
        let mut permissions = row().flex_wrap();
        for (id, access) in [
            ("read", Access::Inspect),
            ("edit", Access::Goals),
            ("manage", Access::Projects),
        ] {
            permissions = permissions.child(button(
                cx,
                id,
                access_name(access),
                Tap::Access(access),
                self.access == access,
            ));
        }
        let mode = match self.surface {
            Surface::Desktop => "Read a private result or review an exact change on this screen.",
            Surface::Voice if voice::supported() => {
                "Listen once uses your default microphone for up to eight seconds of local English dictation. Microphone off."
            }
            Surface::Voice => "Use a transcript from local dictation. Nothing is listening.",
            Surface::AiGlasses if speech::supported() => {
                "Preview a private reply as text, or turn on Read aloud once the session is open. No glasses connection."
            }
            Surface::AiGlasses => {
                "Preview a private reply as text. No spoken output or glasses connection."
            }
            Surface::ArGlasses => "Preview a glanceable card. No headset connected.",
        };
        let access = match self.access {
            Access::Inspect => "Read the current project, selected goal and latest change.",
            Access::Goals => {
                "Also add, choose, edit and pause goals or interrupt this project’s current stream."
            }
            Access::Projects => {
                "Also list, create, open and rename projects. Each change needs a separate confirmation."
            }
        };
        col().gap_5()
            .child(heading("Open a private session",27.))
            .child(label("Choose how you want to interact and what this session can do.",16.,MUTED))
            .child(card().gap_3().p_5()
                .child(heading("Interface",17.)).child(modes).child(label(mode,14.,MUTED))
                .child(separator().my_1())
                .child(heading("Permissions",17.)).child(permissions).child(label(access,14.,MUTED)))
            .child(label("Use a private display. Switching windows locks the session. Idle access expires after two minutes, with a ten-minute maximum.",14.,MUTED))
            .when(!self.status.is_empty(),|v|v.child(private_status(&self.status)))
            .child(row().flex_wrap()
                .child(button(cx,"open-session","Start private session   Ctrl Enter",Tap::Start,true).aria_keyshortcuts("Control+Enter"))
)
    }
    fn response(&self, page: &Card, cx: &Context<Self>) -> Stateful<Div> {
        let voice = matches!(self.surface, Surface::Voice | Surface::AiGlasses);
        let ar = self.surface == Surface::ArGlasses;
        let mut out = card()
            .id("controls-response")
            .track_focus(&self.result)
            .tab_stop(true)
            .role(Role::Group)
            .w_full()
            .p_5()
            .gap_3()
            .when(ar, |c| {
                c.bg(rgb(Tone::AccentSoft))
                    .border_color(rgb(Tone::AccentEdge))
                    .max_w(px(560.))
            })
            .focus_visible(|c| c.border_color(rgb(Tone::Focus)))
            .child(label(
                if self.aloud {
                    "ALINA, read aloud"
                } else if voice {
                    "ALINA, silent transcript"
                } else if ar {
                    "AR card preview"
                } else if self.seal.is_some() {
                    "Review change"
                } else {
                    "Private result"
                },
                12.,
                ACCENT,
            ))
            .child(heading(&page.title, if ar { 23. } else { 19. }));
        for (index, item) in page.fields.iter().enumerate() {
            let value = if item.text.is_empty() {
                "(empty)"
            } else {
                &item.text
            };
            out = out.child(
                col()
                    .gap_1()
                    .min_w_0()
                    .child(label(&item.label, 13., MUTED))
                    .child(
                        label(value, if voice || ar { 18. } else { 16. }, INK).whitespace_normal(),
                    ),
            );
            let pick = match &item.pick {
                Some(Intent::Open { .. }) => Some("Open"),
                Some(Intent::Choose { .. }) => Some("Select"),
                Some(Intent::ReadResult { .. }) => Some("Read"),
                Some(
                    Intent::DeliverResult { .. }
                    | Intent::RefreshResult { .. }
                    | Intent::RefreshAll,
                ) => Some("Review"),
                Some(Intent::LeaveOut { .. }) => Some("Leave out"),
                Some(Intent::KeepChange { .. }) => Some("Keep this one"),
                Some(
                    Intent::Projects { .. }
                    | Intent::Goals { .. }
                    | Intent::Results { .. }
                    | Intent::Find { .. },
                ) => Some("Browse"),
                Some(Intent::ReadAnswer { .. }) => Some("Read"),
                _ => None,
            };
            if let Some(title) = pick {
                out = out.child(
                    row().child(
                        button(
                            cx,
                            ("control-option", index),
                            title,
                            Tap::Pick(index),
                            false,
                        )
                        .aria_label(format!("{title} {}. {}", item.label, value)),
                    ),
                );
            }
        }
        out = out.child(label(&page.note, 14., MUTED));
        if self.seal.is_some() {
            out = out.child(
                row()
                    .flex_wrap()
                    .child(button(
                        cx,
                        "confirm",
                        "Confirm   Ctrl Y",
                        Tap::Approve,
                        true,
                    ))
                    .child(button(
                        cx,
                        "correct",
                        "Correct   Ctrl E",
                        Tap::Correct,
                        false,
                    ))
                    .when(
                        voice::supported() && self.surface != Surface::Desktop,
                        |b| {
                            b.child(button(
                                cx,
                                "dictate-again",
                                "Speak again",
                                Tap::Dictate,
                                false,
                            ))
                        },
                    )
                    .child(button(cx, "cancel", "Cancel   Esc", Tap::Clear, false)),
            );
        } else {
            out = out.child(row().child(button(cx, "hide", "Dismiss   Esc", Tap::Clear, false)));
        }
        out.aria_label(said(page))
    }
    fn active(&self, s: &State, small: bool, cx: &Context<Self>) -> Div {
        let scope = if let Some(n) = s.selected {
            format!("Goal {n} of {}", s.goals)
        } else if s.goals == 0 {
            "No goals".into()
        } else {
            "Guidance paused".into()
        };
        let mut quick = row().flex_wrap();
        for (id, title, instruction) in [
            ("name", "Project", "project"),
            ("goal", "Goal", "goal"),
            ("verify", "Verification", "verify"),
            ("feedback", "Feedback", "feedback"),
            ("last", "Last change", "last change"),
        ] {
            quick = quick.child(button(cx, id, title, Tap::Ask(instruction), false));
        }
        let mut panel = col()
            .gap_4()
            .w_full()
            .child(
                row()
                    .flex_wrap()
                    .child(heading(scope, 22.))
                    .child(tag(format!("Revision {}", s.revision), MUTED)),
            )
            .when(!small || self.view.is_none(), |v| v.child(quick));
        if let Some(page) = &self.view {
            panel = panel.child(self.response(page, cx));
        } else {
            if self.access != Access::Inspect {
                let mut group = row()
                    .flex_wrap()
                    .child(button(cx, "add", "Add goal", Tap::Edit("New goal "), false))
                    .child(button(
                        cx,
                        "choose",
                        "Browse goals",
                        Tap::Ask("list goals"),
                        false,
                    ));
                if s.selected.is_some() {
                    group = group
                        .child(button(
                            cx,
                            "change",
                            "Edit outcome",
                            Tap::Edit("Set goal "),
                            false,
                        ))
                        .child(button(
                            cx,
                            "test",
                            "Edit verification",
                            Tap::Edit("Set verification "),
                            false,
                        ))
                        .child(button(
                            cx,
                            "note",
                            "Edit feedback",
                            Tap::Edit("Set feedback "),
                            false,
                        ))
                        .child(button(
                            cx,
                            "pause",
                            "Pause guidance",
                            Tap::Ask("pause guidance"),
                            false,
                        ));
                }
                panel = panel.child(
                    col()
                        .gap_2()
                        .child(label("Guidance", 12., MUTED))
                        .child(group),
                );
            }
            if self.access == Access::Projects {
                panel = panel.child(
                    col().gap_2().child(label("Projects", 12., MUTED)).child(
                        row()
                            .flex_wrap()
                            .child(button(cx, "list", "List", Tap::Ask("list projects"), false))
                            .child(button(
                                cx,
                                "new",
                                "Create",
                                Tap::Edit("New project "),
                                false,
                            ))
                            .child(button(
                                cx,
                                "open",
                                "Open",
                                Tap::Edit("Open project "),
                                false,
                            ))
                            .child(button(
                                cx,
                                "rename",
                                "Rename",
                                Tap::Edit("Rename project "),
                                false,
                            )),
                    ),
                );
            }
            if self.help || self.access == Access::Inspect {
                let mut examples = card()
                    .p_4()
                    .gap_2()
                    .child(heading("Try a command", 16.))
                    .child(label(
                        "What is the goal?     ·     Read feedback     ·     Last change",
                        15.,
                        INK,
                    ));
                if self.access != Access::Inspect {
                    examples = examples
                        .child(label(
                            "New goal Reduce latency verify with 50 ms at p95",
                            15.,
                            INK,
                        ))
                        .child(label(
                            "Set feedback Use at most 96 MiB     ·     Choose goal two",
                            15.,
                            INK,
                        ));
                }
                if self.access == Access::Projects {
                    examples = examples.child(label(
                        "New project Logbook     ·     Open project Personal",
                        15.,
                        INK,
                    ));
                }
                panel = panel.child(examples);
            }
        }
        panel
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(theme::rem());
        let small = window.viewport_size().width < px(600.);
        let mut top = row()
            .flex_wrap()
            .flex_shrink_0()
            .p_3()
            .border_b_1()
            .border_color(rgb(EDGE))
            .child(icon(Icon::Mark, ACCENT))
            .child(heading("Project controls", 14.))
            .child(spacer());
        let mut main = col()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(INK))
            .font_family(theme::sans())
            .id("project-controls")
            .role(Role::Application)
            .aria_label("Formation project controls")
            .track_focus(&self.root)
            .on_key_down(cx.listener(Self::key));
        if self.connection.is_some() {
            if self.access != Access::Inspect && self.state.is_some() {
                top = top.child(
                    button(cx, "interrupt", "Stop work", Tap::Stop, false)
                        .text_color(rgb(Tone::Bad))
                        .aria_keyshortcuts("Control+."),
                );
            }
            top = top
                .child(button(cx, "lock", "Lock", Tap::Lock, false).aria_keyshortcuts("Control+L"));
        } else {
            top = top.child(tag("Locked", MUTED));
        }
        let body = match &self.state {
            Some(s) => col()
                .gap_4()
                .child(
                    row()
                        .flex_wrap()
                        .child(tag(surface_name(self.surface), MUTED))
                        .child(tag(access_name(self.access), INK))
                        .child(label("Local  ·  No provider calls", 13., MUTED)),
                )
                .child(self.active(s, small, cx)),
            None if self.connection.is_some() => col().child(private_status(&self.status)),
            None => self.locked(cx),
        };
        let id = if self.view.is_some() {
            "result-scroll"
        } else {
            "panel-scroll"
        };
        main = main.child(top).child(
            col()
                .id(id)
                .track_scroll(&self.scroll)
                .overflow_y_scroll()
                .flex_1()
                .min_h_0()
                .items_center()
                .child(
                    body.w_full()
                        .max_w(px(800.))
                        .flex_shrink_0()
                        .when(small, |v| v.p_3())
                        .when(!small, |v| v.p_6()),
                ),
        );
        if self.state.is_some() {
            let mut footer = col()
                .flex_shrink_0()
                .border_t_1()
                .border_color(rgb(EDGE))
                .bg(rgb(PANEL))
                .gap_2()
                .p_3()
                .child(private_status(&self.status));
            if speech::supported() && self.voice.is_none() {
                footer = footer.child(
                    row().child(
                        button(
                            cx,
                            "aloud",
                            if self.aloud {
                                "Read aloud: on   Ctrl S"
                            } else {
                                "Read aloud: off   Ctrl S"
                            },
                            Tap::Aloud,
                            self.aloud,
                        )
                        .aria_keyshortcuts("Control+S"),
                    ),
                );
            }
            if let Some(job) = &self.voice {
                footer = footer.child(
                    row()
                        .flex_wrap()
                        .when(job.listening, |b| {
                            b.child(button(
                                cx,
                                "finish",
                                "Done speaking   Ctrl M",
                                Tap::Dictate,
                                true,
                            ))
                        })
                        .child(button(cx, "discard", "Discard   Esc", Tap::Clear, false)),
                );
            } else if self.seal.is_none() && !self.busy() {
                footer = footer.child(views::field(&self.editor, window, cx)).child(
                    row()
                        .flex_wrap()
                        .child(button(cx, "send", "Review   Ctrl Enter", Tap::Submit, true))
                        .when(
                            voice::supported() && self.surface != Surface::Desktop,
                            |r| {
                                r.child(button(
                                    cx,
                                    "listen",
                                    if self.editor.read(cx).value().is_empty() {
                                        "Listen once   Ctrl M"
                                    } else if !self.prefix(cx).is_empty() {
                                        "Dictate value   Ctrl M"
                                    } else {
                                        "Replace by voice   Ctrl M"
                                    },
                                    Tap::Dictate,
                                    false,
                                ))
                            },
                        )
                        .child(button(cx, "help", "Examples   F1", Tap::Help, false))
                        .when(!small, |r| {
                            r.child(spacer()).child(label(
                                "F6  Read result     Ctrl L  Lock",
                                13.,
                                MUTED,
                            ))
                        }),
                );
            }
            main = main.child(footer);
        } else if self.connection.is_none() {
            main = main.child(
                row()
                    .flex_wrap()
                    .p_4()
                    .border_t_1()
                    .border_color(rgb(EDGE))
                    .child(label(
                        "Personal library   ·   Local processing   ·   No provider calls",
                        13.,
                        MUTED,
                    )),
            );
        }
        main
    }
}
