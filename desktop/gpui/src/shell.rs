//! The frame every page shares: the sidebar, or the rail of icons that is
//! left when it is folded away.
use super::*;
use runs::Visit;

/// How wide the sidebar and the rail are at the standard text size.
const SIDE: f32 = 240.;
const RAIL: f32 = 52.;
/// A narrower window gives its whole width to the page.
pub(super) const NARROW: f32 = 940.;

struct Place {
    id: &'static str,
    name: &'static str,
    /// What a screen reader is told, when it is more than the name.
    spoken: &'static str,
    icon: Icon,
    key: &'static str,
    action: Action,
}

const PLACES: [Place; 7] = [
    Place {
        id: "nav-home",
        name: "Home",
        spoken: "Home",
        icon: Icon::Home,
        key: "1",
        action: Action::Go(Page::Start),
    },
    Place {
        id: "nav-runs",
        name: "Runs",
        spoken: "Development runs",
        icon: Icon::Runs,
        key: "2",
        action: Action::DevelopmentRuns,
    },
    Place {
        id: "nav-live",
        name: "Edit live",
        spoken: "Edit live with an agent",
        icon: Icon::Live,
        key: "7",
        action: Action::Go(Page::Talk),
    },
    Place {
        id: "nav-chats",
        name: "Chats",
        spoken: "Local chats",
        icon: Icon::Chat,
        key: "4",
        action: Action::Go(Page::Local),
    },
    Place {
        id: "nav-develop",
        name: "Team",
        spoken: "Develop with a team",
        icon: Icon::Team,
        key: "6",
        action: Action::Chat(LocalAction::Develop(local::DevAction::Open)),
    },
    Place {
        id: "assistants",
        name: "Assistants",
        spoken: "Assistants",
        icon: Icon::Assistant,
        key: "5",
        action: Action::Go(Page::Assistants),
    },
    Place {
        id: "nav-controls",
        name: "Voice and glasses",
        spoken: "Voice and glasses",
        icon: Icon::Voice,
        key: "3",
        action: Action::ProjectControls,
    },
];

/// The pages of the scripted example.
const EXAMPLE: [(&str, Icon, &str, Page); 6] = [
    ("Home", Icon::Home, "1", Page::Home),
    ("Workspace", Icon::Sample, "2", Page::Workspace),
    ("Search", Icon::Search, "K", Page::Search),
    ("Apps", Icon::List, "3", Page::Apps),
    ("Decisions", Icon::Decision, "H", Page::Decisions),
    ("Local chats", Icon::Chat, "4", Page::Local),
];

impl Desktop {
    pub(super) fn show_sidebar(&self, window: &Window) -> bool {
        self.sidebar
            .unwrap_or(window.viewport_size().width > px(NARROW))
    }
    /// The width the sidebar or the rail takes from the page.
    pub(super) fn side(&self, window: &Window) -> gpui::Pixels {
        let width = window.viewport_size().width;
        let team = self.page == Page::Local && self.local.developing();
        if self.show_sidebar(window) && !team {
            px(SIDE) * theme::scale().sqrt()
        } else if width > px(NARROW) {
            px(RAIL) * theme::scale().sqrt()
        } else {
            px(0.)
        }
    }

    /// Whether this place is the one on screen.
    fn here(&self, action: Action) -> bool {
        let team = self.page == Page::Local && self.local.developing();
        match action {
            Action::DevelopmentRuns => self.page == Page::Runs,
            Action::Go(Page::Local) => self.page == Page::Local && !team,
            Action::Go(page) => self.page == page,
            Action::Chat(LocalAction::Develop(_)) => team,
            _ => false,
        }
    }

    /// One row of the sidebar.
    pub(super) fn place(
        &self,
        cx: &Context<Self>,
        id: impl Into<String>,
        kind: Icon,
        name: &str,
        here: bool,
        action: Action,
    ) -> Stateful<Div> {
        self.line(cx, id, here, action)
            .aria_label(name.to_owned())
            .child(icon(kind, if here { Tone::Ink } else { Tone::Muted }))
            .child(div().flex_1().min_w_0().truncate().child(name.to_owned()))
    }
    /// A row of the sidebar without its words.
    pub(super) fn line(
        &self,
        cx: &Context<Self>,
        id: impl Into<String>,
        here: bool,
        action: Action,
    ) -> Stateful<Div> {
        let look = if here { Look::Chosen } else { Look::Quiet };
        self.control_on(cx, row().id(id.into()), "", look, action)
            .group("line")
            .w_full()
            .flex_shrink_0()
            .gap(gpui::rems(0.5))
            .px(gpui::rems(0.5))
            .border_color(gpui::transparent_black())
            .font_weight(FontWeight::NORMAL)
    }

    fn mark(&self) -> gpui::Svg {
        icon(Icon::Mark, ACCENT).size(px(18.) * theme::scale())
    }

    fn fold(&self, cx: &Context<Self>) -> Stateful<Div> {
        self.quiet(cx, "toggle", "☰", Action::Sidebar)
            .px(gpui::rems(0.375))
            .aria_label("Toggle sidebar")
    }

    /// What is left of the sidebar beside a wide page.
    pub(super) fn rail(&self, cx: &Context<Self>) -> Stateful<Div> {
        let team = self.page == Page::Local && self.local.developing();
        let mut rail = col()
            .id("navigation")
            .w(px(RAIL) * theme::scale().sqrt())
            .h_full()
            .flex_shrink_0()
            .overflow_y_scroll()
            .items_center()
            .gap_1()
            .py_3()
            .bg(rgb(Tone::Rail))
            .border_r_1()
            .border_color(rgb(EDGE))
            .child(if team {
                div().pb_3().child(self.mark())
            } else {
                div().pb_2().child(self.fold(cx))
            });
        for p in &PLACES {
            rail = rail.child(self.pip(cx, p.id, p.icon, p.spoken, self.here(p.action), p.action));
        }
        rail.child(spacer()).child(self.pip(
            cx,
            "nav-look",
            Icon::Look,
            "Appearance",
            self.page == Page::Look,
            Action::Go(Page::Look),
        ))
    }
    fn pip(
        &self,
        cx: &Context<Self>,
        id: &str,
        kind: Icon,
        name: &'static str,
        here: bool,
        action: Action,
    ) -> Stateful<Div> {
        self.line(cx, id, here, action)
            .w(px(34.) * theme::scale().sqrt())
            .h(px(32.) * theme::scale().sqrt())
            .px_0()
            .justify_center()
            .aria_label(name)
            .tooltip(tip(name))
            .child(icon(kind, if here { Tone::Ink } else { Tone::Muted }))
    }

    pub(super) fn sidebar(&self, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let local = self.page == Page::Local;
        let (words, action) = if local {
            ("+   New local chat", Action::Chat(LocalAction::List))
        } else if self.example {
            ("+   New thread", Action::New)
        } else {
            ("+   Improve a project", Action::Visit(Visit::Describe))
        };
        let mut nav = col()
            .id("navigation")
            .w(self.side(window).max(px(SIDE)))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(Tone::Rail))
            .border_r_1()
            .border_color(rgb(EDGE))
            .px_2()
            .pb_2()
            .gap(px(1.))
            .child(
                row()
                    .h(px(BAR) * theme::scale().sqrt())
                    .flex_shrink_0()
                    .pl(gpui::rems(0.5))
                    .child(self.mark())
                    .child(heading("Formation", 14.))
                    .child(spacer())
                    .child(self.fold(cx)),
            )
            .child(
                self.button(cx, "new", words, false, action)
                    .flex_shrink_0()
                    .px(gpui::rems(0.5))
                    .mb_1(),
            )
            .child(
                self.place(cx, "nav-jump", Icon::Search, "Go to…", false, Action::Jump)
                    .aria_label("Go to a page, project or theme")
                    .aria_keyshortcuts("F1")
                    .when(theme::keys(), |b| b.child(keycap("F1")))
                    .mb_2(),
            );
        if self.example {
            nav = self.example_places(nav, cx);
        } else {
            for p in &PLACES {
                nav = nav.child(
                    self.place(cx, p.id, p.icon, p.name, self.here(p.action), p.action)
                        .aria_label(p.spoken)
                        .aria_keyshortcuts(format!("Control+{}", p.key))
                        .child(self.reach(p.key)),
                );
            }
        }
        let list = if local {
            self.local_navigation(cx)
        } else if self.example {
            self.example_threads(cx)
        } else {
            self.projects(cx)
        };
        nav.child(list)
            .child(self.place(
                cx,
                "about",
                Icon::Sample,
                if self.example {
                    "Demo workspace"
                } else {
                    "Offline example"
                },
                self.page == Page::About,
                if self.example {
                    Action::Go(Page::About)
                } else {
                    Action::Example
                },
            ))
            .child(self.place(
                cx,
                "nav-look",
                Icon::Look,
                "Appearance",
                self.page == Page::Look,
                Action::Go(Page::Look),
            ))
    }

    /// The key that leads somewhere, shown while the pointer is on its row.
    fn reach(&self, key: &str) -> Div {
        div().when(theme::keys(), |d| {
            d.invisible()
                .group_hover("line", |d| d.visible())
                .child(keycap(&format!("Ctrl {key}")))
        })
    }

    fn example_places(&self, mut nav: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        for (name, kind, key, page) in EXAMPLE {
            let action = match (self.page == Page::Local, page) {
                (true, Page::Decisions) => {
                    Action::Chat(LocalAction::Review(local::ReviewAction::Index))
                }
                (true, Page::Search) => Action::Chat(LocalAction::Form(local::Form::Search)),
                _ => Action::Go(page),
            };
            let saved = self.decisions.len();
            nav = nav.child(
                self.place(cx, name, kind, name, self.page == page, action)
                    .when(
                        page == Page::Decisions && self.page != Page::Local && saved > 0,
                        |b| b.child(label(saved.to_string(), 12., MUTED)),
                    )
                    .child(self.reach(key)),
            );
        }
        nav.child(
            self.place(
                cx,
                "assistants",
                Icon::Assistant,
                "Assistants",
                self.page == Page::Assistants,
                Action::Go(Page::Assistants),
            )
            .aria_keyshortcuts("Control+5")
            .child(self.reach("5")),
        )
        .child(
            self.place(
                cx,
                "nav-develop",
                Icon::Team,
                "Develop",
                false,
                Action::Chat(LocalAction::Develop(local::DevAction::Open)),
            )
            .aria_label("Develop with a team")
            .aria_keyshortcuts("Control+6")
            .child(self.reach("6")),
        )
    }

    fn list(&self, id: &'static str) -> Stateful<Div> {
        col()
            .id(id)
            .overflow_y_scroll()
            .min_h_0()
            .flex_1()
            .gap(px(1.))
            .pt_3()
    }

    fn example_threads(&self, cx: &Context<Self>) -> Stateful<Div> {
        let mut list = self.list("threads");
        if self.page == Page::Assistants {
            return list;
        }
        list = list.child(
            self.place(
                cx,
                "project",
                if self.folded { Icon::Right } else { Icon::Down },
                "Formation OS",
                false,
                Action::Project,
            )
            .text_color(rgb(MUTED)),
        );
        if !self.folded {
            for (i, name) in NAMES.iter().enumerate() {
                let here = self.page == Page::Workspace && self.title() == *name;
                list =
                    list.child(self.nested(cx, format!("thread-{i}"), name, here, Action::Open(i)));
            }
        }
        list
    }

    /// A row that belongs to the one above it.
    pub(super) fn nested(
        &self,
        cx: &Context<Self>,
        id: String,
        name: &str,
        here: bool,
        action: Action,
    ) -> Stateful<Div> {
        self.line(cx, id, here, action)
            .aria_label(name.to_owned())
            .pl(gpui::rems(1.875))
            .child(div().min_w_0().truncate().child(name.to_owned()))
    }

    /// Linked projects, and the runs of the one that is open.
    fn projects(&self, cx: &Context<Self>) -> Stateful<Div> {
        let mut list = self.list("projects");
        let Some(panel) = &self.runs else { return list };
        let panel = panel.read(cx);
        if panel.projects().is_empty() {
            return list;
        }
        list = list.child(caption("Projects").px(gpui::rems(0.5)).pb_1());
        for p in panel.projects() {
            let open = panel.project() == Some(p.project);
            list = list.child(
                self.place(
                    cx,
                    format!("side-project-{}", p.project),
                    Icon::Folder,
                    &p.name,
                    false,
                    Action::Visit(Visit::Project(p.project)),
                )
                .aria_label(format!("Show the runs of {}. {} open.", p.name, p.open))
                .when(p.open > 0 && !open, |b| {
                    b.child(label(p.open.to_string(), 12., MUTED))
                }),
            );
            for (i, r) in panel
                .runs()
                .iter()
                .enumerate()
                .take(if open { 8 } else { 0 })
            {
                let (state, tone) = runs::state_name(r.state);
                let here = self.page == Page::Runs && panel.showing() == Some(r.id.as_str());
                list = list.child(
                    self.nested(
                        cx,
                        format!("side-run-{i}"),
                        &r.goal,
                        here,
                        Action::Visit(Visit::Run(i)),
                    )
                    .aria_label(format!(
                        "Show run. {}. {state}.",
                        r.goal.trim_end_matches('.')
                    ))
                    .child(spacer())
                    .child(dot(tone)),
                );
            }
        }
        list
    }
}
