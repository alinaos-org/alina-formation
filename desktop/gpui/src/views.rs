use super::*;
use Action::*;

fn section(title: &str) -> Div {
    label(title, 11., MUTED)
        .font_weight(FontWeight::SEMIBOLD)
        .mt_2()
}
pub(super) fn field(input: &Entity<Editor>, window: &Window, cx: &App) -> Div {
    let focus = input.read(cx).focus.clone();
    div()
        .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
            window.prevent_default();
            focus.focus(window, cx)
        })
        .bg(rgb(BG))
        .rounded_md()
        .border_1()
        .border_color(rgb(if input.read(cx).focus.is_focused(window) {
            MINT
        } else {
            EDGE
        }))
        .p_3()
        .child(input.clone())
}
impl Desktop {
    pub(super) fn button(
        &self,
        cx: &Context<Self>,
        id: impl Into<String>,
        name: impl Into<String>,
        active: bool,
        action: Action,
    ) -> Stateful<Div> {
        self.button_on(cx, row().id(id.into()), name, active, action)
    }
    pub(super) fn button_on(
        &self,
        cx: &Context<Self>,
        surface: Stateful<Div>,
        name: impl Into<String>,
        active: bool,
        action: Action,
    ) -> Stateful<Div> {
        self.button_base(cx, surface, name, active, action)
            .hover(|b| b.bg(rgb(0x303c42)).text_color(rgb(INK)))
            .focus_visible(|b| b.bg(rgb(0x365566)).text_color(rgb(INK)))
    }
    fn button_base(
        &self,
        cx: &Context<Self>,
        surface: Stateful<Div>,
        name: impl Into<String>,
        active: bool,
        action: Action,
    ) -> Stateful<Div> {
        let name = name.into();
        surface
            .focusable()
            .tab_stop(true)
            .role(Role::Button)
            .aria_label(name.clone())
            .px_3()
            .py_2()
            .rounded_md()
            .text_size(px(13.))
            .text_color(rgb(if active { MINT } else { 0xc2cbd6 }))
            .when(active, |b| b.bg(rgb(GREEN)))
            .cursor_pointer()
            // A tile without a name draws its own heading.
            .when(!name.is_empty(), |b| b.child(name))
            .on_click(cx.listener(move |this, _, window, cx| this.act(action, window, cx)))
    }
    pub(super) fn primary(
        &self,
        cx: &Context<Self>,
        id: &str,
        name: &str,
        action: Action,
    ) -> Stateful<Div> {
        self.primary_on(cx, row().id(id.to_owned()), name, action)
    }
    pub(super) fn primary_on(
        &self,
        cx: &Context<Self>,
        surface: Stateful<Div>,
        name: &str,
        action: Action,
    ) -> Stateful<Div> {
        self.button_base(cx, surface, name, false, action)
            .bg(rgb(MINT))
            .hover(|b| b.bg(rgb(0xa7f2dc)))
            .focus_visible(|b| b.bg(rgb(0xffffff)))
            .text_color(rgb(0x102420))
            .font_weight(FontWeight::SEMIBOLD)
    }
    fn sidebar(&self, cx: &Context<Self>) -> Div {
        let logo = row()
            .gap(px(3.))
            .items_end()
            .children([22., 16., 10.].map(|h| div().w(px(5.)).h(px(h)).bg(rgb(MINT)).rounded_sm()));
        let mut nav = col()
            .w(px(232.))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(0x15191e))
            .border_r_1()
            .border_color(rgb(EDGE))
            .p_4()
            .gap_1()
            .child(
                row()
                    .px_2()
                    .py_4()
                    .child(logo)
                    .child(heading("Formation", 19.))
                    .child(label("by Alina", 11., MUTED)),
            )
            .child(
                if self.page == Page::Local {
                    self.button(
                        cx,
                        "new",
                        "+   New local chat",
                        false,
                        Chat(LocalAction::List),
                    )
                } else if self.example {
                    self.button(cx, "new", "+   New thread", false, New)
                } else {
                    self.button(cx, "new", "+   Improve a project", false, DevelopmentRuns)
                }
                .bg(rgb(0x242b33))
                .mb_3(),
            );
        if !self.example {
            // One row for each row of the example, in the same places.
            let local = self.page == Page::Local;
            for (name, key, shown, action) in [
                ("Start", "1", true, Go(Page::Start)),
                ("Development runs", "2", true, DevelopmentRuns),
                (
                    "Search",
                    "K",
                    local,
                    Chat(LocalAction::Form(local::Form::Search)),
                ),
                ("Voice and glasses", "3", true, ProjectControls),
                (
                    "Decisions",
                    "H",
                    local,
                    Chat(LocalAction::Review(local::ReviewAction::Index)),
                ),
                ("Local chats", "4", true, Go(Page::Local)),
            ] {
                let here = match name {
                    "Start" => self.page == Page::Start,
                    "Local chats" => local,
                    _ => false,
                };
                nav = nav.when(shown, |nav| {
                    nav.child(
                        self.button(cx, name, name, here, action)
                            .aria_keyshortcuts(format!("Control+{key}"))
                            .child(spacer())
                            .child(label(format!("Ctrl {key}"), 11., MUTED)),
                    )
                });
            }
        }
        for (name, page) in [
            ("Home", Page::Home),
            ("Workspace", Page::Workspace),
            ("Search", Page::Search),
            ("Apps", Page::Apps),
            ("Decisions", Page::Decisions),
            ("Local chats", Page::Local),
        ]
        .into_iter()
        .filter(|_| self.example)
        {
            let destination = if self.page == Page::Local && page == Page::Decisions {
                Chat(LocalAction::Review(local::ReviewAction::Index))
            } else if self.page == Page::Local && page == Page::Search {
                Chat(LocalAction::Form(local::Form::Search))
            } else {
                Go(page)
            };
            nav = nav.child(
                self.button(cx, name, name, self.page == page, destination)
                    .child(spacer())
                    .when(page == Page::Search, |b| {
                        b.child(label("Ctrl K", 11., MUTED))
                    })
                    .when(page == Page::Local, |b| {
                        b.child(label("Ctrl 4", 11., MUTED))
                    })
                    .when(
                        page == Page::Decisions
                            && self.page != Page::Local
                            && !self.decisions.is_empty(),
                        |b| b.child(tag(self.decisions.len().to_string(), MINT)),
                    ),
            );
        }
        if self.page == Page::Local {
            nav = nav.child(self.local_navigation(cx));
        }
        nav = nav.child(
            self.button(
                cx,
                "assistants",
                "Assistants",
                self.page == Page::Assistants,
                Go(Page::Assistants),
            )
            .aria_keyshortcuts("Control+5")
            .child(spacer())
            .child(label("Ctrl 5", 11., MUTED)),
        );
        nav = nav.child(
            self.button(
                cx,
                "nav-develop",
                "Develop",
                false,
                Chat(LocalAction::Develop(local::DevAction::Open)),
            )
            .aria_label("Develop with a team")
            .aria_keyshortcuts("Control+6")
            .child(spacer())
            .child(label("Ctrl 6", 11., MUTED)),
        );
        if self.example && self.page != Page::Local && self.page != Page::Assistants {
            nav = nav
                .child(section("PROJECTS").px_3().mt_5())
                .child(self.button(
                    cx,
                    "project",
                    if self.folded {
                        "▸   Formation OS"
                    } else {
                        "▾   Formation OS"
                    },
                    false,
                    Project,
                ));
            if !self.folded {
                for (i, name) in NAMES.iter().enumerate() {
                    nav = nav.child(
                        self.button(
                            cx,
                            format!("thread-{i}"),
                            *name,
                            self.page == Page::Workspace && self.title() == *name,
                            Open(i),
                        )
                        .ml_2(),
                    );
                }
            }
        }
        nav.when(self.page != Page::Local, |nav| nav.child(spacer()))
            .child(if self.example {
                self.button(
                    cx,
                    "about",
                    "Demo workspace   ›",
                    self.page == Page::About,
                    Go(Page::About),
                )
            } else {
                self.button(cx, "about", "Offline example   ›", false, Example)
            })
            .child(separator())
            .child(row().pt_3().child(tag("P", MINT)).child(
                col().child(heading("Personal", 13.)).child(label(
                    "Saved on this device",
                    12.,
                    MUTED,
                )),
            ))
    }
    fn library(&self, window: &Window, cx: &Context<Self>) -> Div {
        let mut list = col().w_full().max_w(px(800.)).gap_4().pt_6();
        match self.page {
            Page::Assistants => return self.assistant_page(window, cx),
            Page::Search => {
                list = list.child(heading("Search examples", 26.)).child(field(
                    &self.query,
                    window,
                    cx,
                ));
                if self.matches(cx).next().is_none() {
                    list = list.child(label("No matching threads", 14., MUTED))
                }
                for i in self.matches(cx) {
                    list = list.child(
                        self.button(cx, format!("found-{i}"), NAMES[i], false, Open(i))
                            .bg(rgb(PANEL))
                            .p_4(),
                    );
                }
            }
            Page::Models(slot) => {
                list = list.child(heading("Choose a model", 26.)).child(label(
                    "Preview a route. All responses are scripted.",
                    14.,
                    MUTED,
                ));
                for (i, m) in self.work.catalog.models.iter().enumerate() {
                    let current = self.work.models[slot] == i;
                    let swap = self.work.models[..self.work.count].contains(&i);
                    list = list.child(
                        self.button(cx, format!("choice-{i}"), &m.name, current, Choose(slot, i))
                            .when(!current, |b| b.bg(rgb(PANEL)))
                            .p_4()
                            .flex_wrap()
                            .child(label(
                                format!("{}  ·  {}", m.provider, m.access),
                                13.,
                                MUTED,
                            ))
                            .child(spacer())
                            .child(label(
                                if current {
                                    "Selected"
                                } else if swap {
                                    "Swap"
                                } else {
                                    "Choose"
                                },
                                12.,
                                MINT,
                            )),
                    );
                }
            }
            Page::Decisions => {
                list = list.child(heading("Decisions", 26.)).child(label(
                    "Saved for this session. Export Markdown to keep a copy in Downloads.",
                    14.,
                    MUTED,
                ));
                if self.decisions.is_empty() {
                    list = list.child(label(
                        "Add excerpts or write a conclusion in Decision, then save it here.",
                        14.,
                        INK,
                    ))
                }
                for (i, d) in self.decisions.iter().enumerate() {
                    let mut block = card()
                        .p_5()
                        .gap_3()
                        .child(heading(&d.title, 18.))
                        .child(label(&d.question, 14., MUTED))
                        .child(label(&d.note, 15., INK));
                    for c in &d.excerpts {
                        block = block.child(label(
                            format!("{}   ·   {}", c.model, c.quote),
                            13.,
                            0xc0cdd8,
                        ));
                    }
                    if !d.files.is_empty() {
                        block = block.child(label(d.files.join("   ·   "), 12., MUTED))
                    }
                    list = list.child(block.child(row().child(self.button(
                        cx,
                        format!("export-{i}"),
                        "Export Markdown",
                        true,
                        Export(Some(i)),
                    ))));
                }
            }
            Page::About => {
                list = list.child(heading("Formation by Alina", 26.)).child(label(
                    "Rust + GPUI   /   Offline preview",
                    14.,
                    MINT,
                ));
                for (title, text) in [
                    (
                        "Single · Compare · Formation",
                        "Use one model, compare two answers or rehearse three roles. All examples use fixed responses. No provider receives data or bills you.",
                    ),
                    (
                        "Keep a decision",
                        "Add excerpts and write your conclusion. Reopening a thread resets it. Saved decisions last for this session. Export Markdown to Downloads to keep them.",
                    ),
                    (
                        "Keyboard",
                        "Ctrl N   New thread    ·    Ctrl K   Search    ·    Ctrl B   Sidebar\nCtrl 1 / 2 / 3   Home, Workspace, Apps    ·    Alt 1 / 2 / 3   Change mode\nCtrl I   Context    ·    Ctrl D   Decision    ·    Ctrl S   Save draft    ·    Ctrl H   Decisions\nEnter   Send    ·    Shift Enter   New line    ·    Esc   Close or stop",
                    ),
                ] {
                    list = list.child(
                        card()
                            .p_5()
                            .gap_2()
                            .child(heading(title, 16.))
                            .child(label(text, 14., MUTED)),
                    )
                }
            }
            Page::Home | Page::Apps => {
                let home = self.page == Page::Home;
                list = list
                    .child(label(
                        if home {
                            "PERSONAL WORKSPACE"
                        } else {
                            "LIBRARY  /  03 APPS"
                        },
                        12.,
                        MINT,
                    ))
                    .child(heading(
                        if home {
                            "Welcome back"
                        } else {
                            "Formation Apps"
                        },
                        28.,
                    ))
                    .child(label(
                        if home {
                            "Continue an example or start with a blank prompt."
                        } else {
                            "Choose a skill, then inspect its instructions under Context."
                        },
                        15.,
                        MUTED,
                    ));
                if home {
                    list = list.child(
                        row()
                            .child(self.primary(cx, "start", "Start a thread", New))
                            .child(self.button(cx, "browse", "Browse apps", false, Go(Page::Apps)))
                            .child(self.button(
                                cx,
                                "leave",
                                "Leave the example   Ctrl 0",
                                false,
                                Go(Page::Start),
                            )),
                    );
                } else if !self.work.busy() {
                    list = list.child(
                        row()
                            .child(self.button(
                                cx,
                                "plain",
                                "No app",
                                self.work.direct,
                                if self.work.direct {
                                    Go(Page::Workspace)
                                } else {
                                    Direct
                                },
                            ))
                            .child(label("Use just your prompt and context.", 13., MUTED)),
                    );
                }
                for (i, app) in self.work.catalog.apps.iter().enumerate() {
                    list = list.child(
                        card()
                            .p_5()
                            .gap_2()
                            .child(
                                row()
                                    .flex_wrap()
                                    .child(tag(format!("0{}", i + 1), MINT))
                                    .child(heading(if home { NAMES[i] } else { &app.name }, 18.))
                                    .child(spacer())
                                    .child(self.button(
                                        cx,
                                        format!("open-{i}"),
                                        if home { "Open  →" } else { "Try app  →" },
                                        true,
                                        Open(i),
                                    )),
                            )
                            .child(label(
                                if home { &app.question } else { &app.summary },
                                14.,
                                MUTED,
                            ))
                            .when(!home && app.id == "budget", |d| {
                                d.child(label("Includes an interactive A2UI checklist", 12., MINT))
                            }),
                    );
                }
            }
            Page::Start => return self.start_page(cx),
            Page::Workspace | Page::Local => unreachable!(),
        }
        list
    }
    fn inspector(&mut self, window: &Window, cx: &Context<Self>, panel: Panel) -> Div {
        let mut content = col()
            .w_full()
            .p_4()
            .gap_3()
            .child(
                row()
                    .child(heading(
                        if panel == Panel::Context {
                            "Context"
                        } else {
                            "Draft decision"
                        },
                        18.,
                    ))
                    .child(spacer())
                    .child(self.button(cx, "close-panel", "Close", false, Show(None))),
            )
            .child(separator());
        if panel == Panel::Draft {
            content = content.child(section(&format!(
                "SELECTED EXCERPTS   ·   {}",
                self.work.draft.len()
            )));
            if self.work.draft.is_empty() {
                content = content.child(label(
                    "Choose a quote from a response or write your conclusion below.",
                    13.,
                    MUTED,
                ))
            }
            for (i, item) in self.work.draft.iter().enumerate() {
                content = content.child(
                    card()
                        .p_3()
                        .gap_1()
                        .child(
                            row()
                                .child(heading(&item.model, 14.))
                                .child(spacer())
                                .child(self.button(
                                    cx,
                                    format!("remove-{i}"),
                                    "Remove",
                                    false,
                                    Remove(i),
                                )),
                        )
                        .child(label(&item.quote, 13., 0xc9d3df)),
                );
            }
            content = content
                .child(section("YOUR CONCLUSION"))
                .child(field(&self.note, window, cx))
                .child(label(
                    "Saved decisions last for this session. Export to Downloads to keep a copy.",
                    13.,
                    MUTED,
                ));
            if !self.work.draft.is_empty() || !self.note.read(cx).value().trim().is_empty() {
                content = content
                    .child(
                        row()
                            .flex_wrap()
                            .child(self.primary(cx, "save", "Save decision", Save))
                            .child(self.button(
                                cx,
                                "export",
                                "Export Markdown",
                                false,
                                Export(None),
                            )),
                    )
                    .child(
                        row()
                            .child(self.button(cx, "copy", "Copy Markdown", false, Copy))
                            .child(self.button(cx, "clear", "Clear draft", false, Clear)),
                    );
            }
        } else {
            let w = &self.work;
            content = content.child(section("APP INSTRUCTIONS")).child(label(
                if w.direct {
                    "None. Only your prompt and selected context."
                } else {
                    &w.skill().instruction
                },
                14.,
                INK,
            ));
            if !w.busy() {
                content = content.child(self.button(
                    cx,
                    "direct",
                    if w.direct {
                        format!("Use {}", w.skill().name)
                    } else {
                        "Remove app instructions".into()
                    },
                    true,
                    Direct,
                ));
            }
            content = content.child(section("PROJECT FILES"));
            for (i, file) in w.catalog.sources.iter().enumerate() {
                let selected = w.sources.contains(&file.id);
                content = content.child(
                    row()
                        .flex_wrap()
                        .child(self.button(
                            cx,
                            format!("source-{i}"),
                            format!("{}  {}", if selected { "✓" } else { "+" }, file.name),
                            selected,
                            Source(i),
                        ))
                        .child(spacer())
                        .child(self.button(
                            cx,
                            format!("peek-{i}"),
                            "Preview",
                            self.preview == Some(i),
                            Preview(i),
                        )),
                );
                if self.preview == Some(i) {
                    content = content.child(label(&file.text, 13., MUTED))
                }
            }
            if w.busy() {
                content = content.child(label("Stop playback to change context.", 13., MUTED))
            }
            content = content.child(section("SIMULATED DESTINATIONS"));
            for &model in &w.models[..w.count] {
                let m = &w.catalog.models[model];
                content = content.child(
                    row()
                        .child(heading(&m.name, 14.))
                        .child(spacer())
                        .child(tag(&m.access, MINT)),
                );
            }
            if w.count == 3 {
                content = content.child(label(
                    "Timed handoff preview. No model requests.",
                    13.,
                    MUTED,
                ))
            } else {
                content = content.child(self.button(
                    cx,
                    "packet",
                    "View request JSON",
                    self.packet,
                    Packet,
                ));
                if self.packet {
                    let packet = self.work.prepare(self.prompt.read(cx).value());
                    content = content.child(
                        label(
                            if packet.is_null() {
                                "Enter a prompt to preview the request.".into()
                            } else {
                                format!("{packet:#}")
                            },
                            13.,
                            0xc9d3df,
                        )
                        .p_3()
                        .bg(rgb(BG))
                        .rounded_md(),
                    );
                }
            }
        }
        content
    }
    fn answer_text(&self, cx: &Context<Self>, i: usize) -> impl IntoElement {
        use gpui::{
            CursorStyle, HighlightStyle, MouseButton, MouseDownEvent, MouseMoveEvent, StyledText,
        };
        let lane = &self.work.lanes[i];
        let mut text = StyledText::new(lane.text.clone());
        if let Some((slot, a, b)) = self.selection
            && slot == i
            && a != b
            && lane.text.get(a.min(b)..a.max(b)).is_some()
        {
            text = text.with_highlights([(
                a.min(b)..a.max(b),
                HighlightStyle {
                    background_color: Some(rgb(0x315a63).into()),
                    ..Default::default()
                },
            )]);
        }
        let down = text.layout().clone();
        let moving = down.clone();
        div()
            .id(format!("answer-{i}"))
            .text_size(px(15.))
            .line_height(px(22.5))
            .text_color(rgb(0xc9d3df))
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    let index = down.index_for_position(e.position).unwrap_or_else(|n| n);
                    this.selection = Some((i, index, index));
                    this.selecting = true;
                    this.focus.focus(window, cx);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if this.selecting
                    && let Some((slot, _, to)) = &mut this.selection
                    && *slot == i
                {
                    *to = moving.index_for_position(e.position).unwrap_or_else(|n| n);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.selecting = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.selecting = false),
            )
            .child(text)
    }
    fn lane(&self, cx: &Context<Self>, i: usize) -> Div {
        let w = &self.work;
        let lane = &w.lanes[i];
        let model = &w.catalog.models[w.models[i]];
        let answer = &w.skill().answers[i];
        let color = u32::from_str_radix(model.color.trim_start_matches('#'), 16).unwrap_or(MINT);
        let status = match lane.state {
            Status::Idle => "Ready",
            Status::Complete => "Complete",
            Status::Stopped => "Stopped",
            Status::Streaming => "Streaming",
            Status::Error => "Error",
        };
        let mut block = card()
            .flex_1()
            .min_w_0()
            .child(
                row()
                    .p_3()
                    .child(div().size(px(10.)).rounded_full().bg(rgb(color)))
                    .child(self.button(
                        cx,
                        format!("model-{i}"),
                        format!("{}  ▾", model.name),
                        false,
                        Go(Page::Models(i)),
                    ))
                    .child(spacer())
                    .child(label(
                        status,
                        12.,
                        if lane.state == Status::Complete {
                            MINT
                        } else {
                            MUTED
                        },
                    )),
            )
            .child(separator());
        let mut body = col()
            .p_5()
            .gap_3()
            .flex_1()
            .child(heading(&answer.title, 19.))
            .child(self.answer_text(cx, i));
        if lane.state == Status::Complete {
            if w.skill == 0 {
                body = body.child(diagram::diagram(i == 0));
            }
            body = body.child(label(&answer.note, 13., MUTED));
        }
        block = block.child(body).child(separator());
        let footer = row().flex_wrap().p_2();
        block.child(match lane.state {
            Status::Streaming => footer.child(
                self.button(cx, format!("stop-{i}"), "Stop", false, Stop(i))
                    .text_color(rgb(0xff9988)),
            ),
            Status::Complete => footer
                .child(self.quote_button(cx, i))
                .child(spacer())
                .child(self.button(cx, format!("copy-{i}"), "Copy", false, CopyAnswer(i)))
                .child(self.button(cx, format!("retry-{i}"), "Replay", false, Retry(i))),
            _ => footer.child(self.button(cx, format!("retry-{i}"), "Retry", true, Retry(i))),
        })
    }
    fn quote_button(&self, cx: &Context<Self>, i: usize) -> Stateful<Div> {
        let included = self
            .work
            .excerpt(i)
            .is_some_and(|e| self.work.draft.contains(&e));
        self.button(
            cx,
            format!("quote-{i}"),
            if included {
                "Added to decision"
            } else {
                "Use in decision"
            },
            included,
            Quote(i),
        )
    }
    fn checklist(&self, cx: &Context<Self>) -> Div {
        let Some(checks) = &self.checks else {
            return label(
                "Unsupported review. The text response is still available.",
                13.,
                MUTED,
            );
        };
        let mut block = card().p_4().gap_1().bg(rgb(0x182326)).child(
            row()
                .flex_wrap()
                .child(heading(&checks.title, 15.))
                .child(spacer())
                .child(tag("A2UI  /  Sample", MINT)),
        );
        for (i, (title, value)) in checks.items.iter().enumerate() {
            block = block.child(self.button(
                cx,
                format!("check-{i}"),
                format!("{}   {title}", if *value { "[x]" } else { "[  ]" }),
                *value,
                Check(i),
            ));
        }
        block = block.child(
            row()
                .flex_wrap()
                .when(checks.items.iter().any(|item| item.1), |b| {
                    b.child(self.button(cx, "add", "Add tests to draft  →", true, AddTests))
                })
                .child(self.button(
                    cx,
                    "description",
                    "View UI description",
                    self.description,
                    Description,
                )),
        );
        if self.description {
            block = block.child(label(checklist::SAMPLE, 12., MUTED).bg(rgb(BG)).p_3())
        }
        block
    }
    fn workspace(&self, cx: &Context<Self>, narrow: bool) -> Div {
        let w = &self.work;
        let mut content = col()
            .w_full()
            .max_w(px(1120.))
            .gap_4()
            .pt_2()
            .child(
                row()
                    .flex_wrap()
                    .child(self.button(cx, "single", "Single", w.count == 1, Mode(1)))
                    .child(self.button(cx, "compare", "Compare", w.count == 2, Mode(2)))
                    .child(self.button(cx, "team", "Formation", w.count == 3, Mode(3)))
                    .child(spacer())
                    .child(self.button(
                        cx,
                        "skill",
                        format!("{}   ▾", if w.direct { "No app" } else { &w.skill().name }),
                        false,
                        Go(Page::Apps),
                    )),
            )
            .child(heading(
                if w.question.is_empty() {
                    "What would you like to work on?"
                } else {
                    &w.question
                },
                if narrow { 19. } else { 24. },
            ));
        let mut files = row().flex_wrap();
        for (i, s) in w.catalog.sources.iter().enumerate() {
            if w.sources.contains(&s.id) {
                files = files.child(
                    self.button(
                        cx,
                        format!("file-{i}"),
                        &s.name,
                        false,
                        Show(Some(Panel::Context)),
                    )
                    .bg(rgb(0x20262d)),
                )
            }
        }
        content = content.child(files.child(self.button(
            cx,
            "inspect",
            "+   Context",
            self.panel == Some(Panel::Context),
            Show(Some(Panel::Context)),
        )));
        if let Some(error) = &w.error {
            content = content.child(label(error, 14., 0xf48e7d))
        }
        if w.question.is_empty() {
            content = content.child(
                card()
                    .p_5()
                    .gap_2()
                    .child(heading("Start with one model", 20.))
                    .child(label(
                        "Type below or try a sample task. Replies use fixed examples.",
                        14.,
                        MUTED,
                    ))
                    .children(w.catalog.apps.iter().enumerate().map(|(i, a)| {
                        self.button(
                            cx,
                            format!("try-{i}"),
                            format!("{}   →", a.name),
                            false,
                            Open(i),
                        )
                    })),
            );
        } else if w.count == 3 {
            for (i, role) in ["Architect", "Reviewer", "Integrator"].iter().enumerate() {
                let model = &w.catalog.models[w.models[i]];
                let active = w.team_running && i == w.step;
                if i > 0 {
                    content = content.child(label("↓    Handoff", 12., MUTED).ml_6())
                }
                content = content.child(
                    card()
                        .gap_2()
                        .p_4()
                        .when(active, |b| b.border_color(rgb(MINT)))
                        .child(
                            row()
                                .flex_wrap()
                                .child(tag(format!("0{}", i + 1), MINT))
                                .child(heading(*role, 17.))
                                .child(self.button(
                                    cx,
                                    format!("role-{i}"),
                                    format!("{}  ▾", model.name),
                                    false,
                                    Go(Page::Models(i)),
                                ))
                                .child(spacer())
                                .when(w.step > i, |b| b.child(self.quote_button(cx, i))),
                        )
                        .child(label(
                            if w.step > i {
                                &w.skill().steps[i]
                            } else if active {
                                "Working…"
                            } else if w.step == i {
                                "Stopped"
                            } else {
                                "Waiting for handoff"
                            },
                            14.,
                            if active { MINT } else { 0xc9d3df },
                        )),
                );
            }
        } else {
            let mut lanes = div().flex().gap_4().w_full().when(narrow, |d| d.flex_col());
            for i in 0..w.count {
                lanes = lanes.child(self.lane(cx, i).when(narrow, |d| d.flex_none().w_full()));
            }
            content = content.child(lanes);
            if w.skill().id == "budget"
                && !w.direct
                && w.question == w.skill().question
                && w.lanes[..w.count]
                    .iter()
                    .all(|l| l.state == Status::Complete)
            {
                content = content.child(self.checklist(cx));
            }
        }
        content
    }
    fn composer(&self, window: &Window, cx: &Context<Self>) -> Div {
        let w = &self.work;
        let input = self.prompt.read(cx);
        let mut controls = row().flex_wrap().child(
            self.button(cx, "plus", "+", false, Show(Some(Panel::Context)))
                .aria_label("Select sources"),
        );
        for i in 0..w.count {
            let m = &w.catalog.models[w.models[i]];
            controls = controls.child(
                self.button(
                    cx,
                    format!("chip-{i}"),
                    format!("{}  ▾", m.name),
                    false,
                    Go(Page::Models(i)),
                )
                .bg(rgb(0x242c35)),
            );
        }
        controls = controls.child(spacer());
        if w.busy() {
            controls = controls.child(self.button(cx, "stop-all", "Stop all", true, StopAll))
        } else if !w.question.is_empty() || !input.value().trim().is_empty() {
            controls = controls.child(self.primary(
                cx,
                "run",
                if input.value().trim().is_empty() {
                    "Replay  ↻"
                } else {
                    "Run  ↑"
                },
                Run,
            ));
        }
        col()
            .items_center()
            .px_5()
            .pb_3()
            .pt_2()
            .gap_2()
            .flex_shrink_0()
            .child(
                card()
                    .p_4()
                    .gap_3()
                    .w_full()
                    .max_w(px(1120.))
                    .when(input.focus.is_focused(window), |c| {
                        c.border_color(rgb(0x638c87))
                    })
                    .child(self.prompt.clone())
                    .child(controls),
            )
            .child(label(
                "Offline demo   ·   Sample responses   ·   No model calls",
                12.,
                MUTED,
            ))
    }
}
impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.page == Page::Local && self.local.developing() {
            return div()
                // Keep the accessible application stable when an open
                // comparison moves to Develop. Orca reads the new panel
                // instead of announcing a second application.
                .id("formation")
                .role(Role::Application)
                .aria_label("Formation by Alina")
                .flex()
                .size_full()
                .bg(rgb(BG))
                .font_family("Noto Sans")
                .text_color(rgb(INK))
                .track_focus(&self.focus)
                .on_key_down(cx.listener(Self::key))
                .child(self.development_page(window, cx));
        }
        let width = window.viewport_size().width;
        let sidebar = self.show_sidebar(window);
        let remaining = width - if sidebar { px(232.) } else { px(0.) };
        let workspace = self.page == Page::Workspace;
        let panel = self.panel.filter(|_| workspace);
        let split = self.can_split(window);
        let compact = width < px(700.);
        // Keep shortcuts reachable when a narrow window replaces the editor with a panel.
        if (panel == Some(Panel::Context)
            && !split
            && self.prompt.read(cx).focus.is_focused(window))
            || (compact
                && sidebar
                && !self.focus.is_focused(window)
                && self.prompt.read(cx).focus.is_focused(window))
        {
            self.focus.focus(window, cx);
        }
        let available = remaining
            - if panel.is_some() && split {
                px(352.)
            } else {
                px(0.)
            };
        let mut top = row()
            .px_3()
            .h(px(60.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(EDGE))
            .child(
                self.button(cx, "toggle", "☰", false, Sidebar)
                    .aria_label("Toggle sidebar"),
            );
        if self.page == Page::Local {
            top = top
                .when(remaining >= px(466.), |bar| {
                    bar.child(heading("Local chats", 15.))
                })
                .child(
                    label(self.local.project_name(), 14., MINT)
                        .truncate()
                        .min_w_0(),
                )
                .child(spacer())
                .when(remaining >= px(374.), |r| {
                    r.child(
                        self.button(
                            cx,
                            "scores",
                            if remaining >= px(890.) {
                                "Performance   Ctrl P"
                            } else {
                                "Scores"
                            },
                            false,
                            Chat(LocalAction::Review(local::ReviewAction::Scores(
                                None,
                                protocol::ScorePeriod::All,
                            ))),
                        )
                        .aria_keyshortcuts("Control+P")
                        .aria_label("Model performance"),
                    )
                })
                .child(self.button(
                    cx,
                    "spending-limits",
                    "Limits",
                    false,
                    Chat(LocalAction::Review(local::ReviewAction::Limits)),
                ))
                .when(remaining >= px(730.), |bar| {
                    bar.child(self.button(
                        cx,
                        "project-decisions",
                        "Decisions   Ctrl H",
                        false,
                        Chat(LocalAction::Review(local::ReviewAction::Index)),
                    ))
                })
                .child(self.button(
                    cx,
                    "project-search",
                    if remaining < px(680.) {
                        "Search"
                    } else {
                        "Search   Ctrl K"
                    },
                    false,
                    Chat(LocalAction::Form(local::Form::Search)),
                ));
        } else if self.page == Page::Assistants {
            // A transient status must not move Copy or Open under the pointer.
            top = if let Some(message) = &self.message {
                top.when(remaining >= px(800.), |bar| {
                    bar.child(heading("Assistants", 15.))
                })
                .child(label(message, 13., MINT).min_w_0().flex_1())
            } else {
                top.child(heading("Assistants", 15.))
                    .when(remaining >= px(575.), |top| {
                        top.child(label("Ctrl 5", 12., MUTED))
                    })
                    .child(spacer())
                    .when(remaining >= px(390.), |top| {
                        top.child(tag(
                            if self.assistants.in_lab() {
                                "Attended only"
                            } else {
                                "Manual only"
                            },
                            MINT,
                        ))
                    })
            };
        } else if self.page == Page::Start {
            top = top.child(heading("Start", 15.)).child(spacer());
        } else if remaining >= px(680.) {
            top = top
                .child(label("Formation OS   /", 13., MUTED))
                .child(heading(self.title(), 13.).truncate().flex_1().min_w_0());
        } else {
            top = top.child(spacer());
        }
        if workspace {
            if self.work.busy() {
                top = top.child(
                    self.button(cx, "halt", "Stop all", false, StopAll)
                        .text_color(rgb(0xff9988)),
                )
            }
            top = top
                .child(self.button(
                    cx,
                    "draft",
                    if self.work.draft.is_empty() {
                        "Decision".into()
                    } else {
                        format!("Decision  ·  {}", self.work.draft.len())
                    },
                    panel == Some(Panel::Draft),
                    Show(Some(Panel::Draft)),
                ))
                .child(self.button(
                    cx,
                    "context",
                    "Context",
                    panel == Some(Panel::Context),
                    Show(Some(Panel::Context)),
                ));
        } else if self.page == Page::Assistants {
            top = top.child(self.button(
                cx,
                "assistant-back",
                "Back",
                false,
                Go(self.assistants.back),
            ));
        } else if self.page != Page::Start {
            top = top.child(self.button(
                cx,
                "back",
                if remaining < px(560.) || (self.page == Page::Local && remaining < px(680.)) {
                    "Back"
                } else if self.example {
                    "Back to workspace"
                } else {
                    "Back to start"
                },
                true,
                Go(self.back_page()),
            ))
        }
        let mut body = row().items_start().gap_0().flex_1().min_h_0();
        if self.page == Page::Local {
            body = body.child(self.local_body(window, cx));
        } else if panel.is_none() || split {
            let view = if workspace {
                self.workspace(cx, available < px(790.))
            } else {
                self.library(window, cx)
            };
            let id = match self.page {
                Page::Local => unreachable!(),
                Page::Workspace => format!("workspace-{}-{}", self.work.skill, self.work.count),
                Page::Start => "start".into(),
                Page::Home => "home".into(),
                Page::Apps => "apps".into(),
                Page::Assistants => "assistants-page".into(),
                Page::Models(_) => "models".into(),
                Page::Decisions => "decisions".into(),
                Page::Search => "search".into(),
                Page::About => "info".into(),
            };
            body = body.child(
                col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(
                        col()
                            .id(id)
                            .when(self.page == Page::Assistants, |d| {
                                d.track_scroll(&self.assistants.scroll)
                            })
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .items_center()
                            .px_5()
                            .py_4()
                            .child(view.flex_shrink_0()),
                    )
                    .when(workspace, |b| b.child(self.composer(window, cx))),
            );
        }
        if let Some(panel) = panel {
            let detail = self.inspector(window, cx, panel);
            body = body.child(
                col()
                    .id(if panel == Panel::Context {
                        "source-panel"
                    } else {
                        "draft-panel"
                    })
                    .h_full()
                    .when(split, |b| b.w(px(352.)))
                    .when(!split, |b| b.flex_1().min_w_0().w_full())
                    .overflow_y_scroll()
                    .bg(rgb(0x14191f))
                    .border_l_1()
                    .border_color(rgb(EDGE))
                    .child(detail.flex_shrink_0()),
            );
        }
        let mut main = col().flex_1().min_w_0().h_full().child(top);
        if self.page != Page::Assistants
            && let Some(s) = &self.message
        {
            main = main.child(label(s, 13., MINT).bg(rgb(GREEN)).px_4().py_2())
        }
        main = main.child(body);
        self.finish_answer_frame();
        if self.smoke {
            self.smoke = false;
            cx.on_next_frame(window, |this, _, cx| {
                assert!(
                    this.work
                        .lanes
                        .iter()
                        .all(|l| l.state == Status::Complete && !l.text.is_empty())
                );
                assert!(this.checks.is_some());
                println!("GPUI preview smoke true");
                cx.quit();
            });
        }

        div()
            .id("formation")
            .role(Role::Application)
            .aria_label("Formation by Alina")
            .flex()
            .size_full()
            .bg(rgb(BG))
            .font_family("Noto Sans")
            .text_color(rgb(INK))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .when(sidebar, |d| {
                d.child(
                    col()
                        .id("navigation")
                        .h_full()
                        .flex_shrink_0()
                        .overflow_y_scroll()
                        .child(self.sidebar(cx).min_h(px(690.))),
                )
            })
            .when(!sidebar || !compact, |d| d.child(main))
            .when(sidebar && compact, |d| {
                d.child(self.button(cx, "dismiss", "Close", false, Sidebar))
            })
    }
}
