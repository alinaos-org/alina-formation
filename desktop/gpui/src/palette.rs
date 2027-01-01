//! Go anywhere by name: pages, projects, common actions and themes.
use super::*;
use runs::Visit;

/// More rows than this are found by typing.
const SHOWN: usize = 9;

pub(super) struct Palette {
    open: bool,
    query: Entity<Editor>,
    at: usize,
    /// Where the keys went before.
    from: Option<FocusHandle>,
}

struct Entry {
    icon: Icon,
    name: String,
    keys: &'static str,
    action: Action,
}

/// Every word of the query is somewhere in the name.
fn found(name: &str, query: &str) -> bool {
    let name = name.to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| name.contains(word))
}

impl Palette {
    pub(super) fn new(cx: &mut Context<Desktop>) -> Self {
        let query = cx.new(|cx| Editor::new("Go to a page, project or theme…", 1, 100, cx));
        cx.observe(&query, |this: &mut Desktop, _, cx| {
            this.palette.at = 0;
            cx.notify()
        })
        .detach();
        Self {
            open: false,
            query,
            at: 0,
            from: None,
        }
    }
}

impl Desktop {
    fn entries(&self, cx: &App) -> Vec<Entry> {
        let entry = |icon, name: &str, keys, action| Entry {
            icon,
            name: name.to_owned(),
            keys,
            action,
        };
        let mut all = vec![
            entry(Icon::Home, "Home", "Ctrl 0", Action::Go(Page::Start)),
            entry(
                Icon::Plus,
                "Improve a project",
                "",
                Action::Visit(Visit::Describe),
            ),
            entry(Icon::Runs, "Runs", "Ctrl 2", Action::DevelopmentRuns),
            entry(
                Icon::Live,
                "Edit live with an agent",
                "Ctrl 7",
                Action::Go(Page::Talk),
            ),
            entry(Icon::Chat, "Chats", "Ctrl 4", Action::Go(Page::Local)),
            entry(
                Icon::Team,
                "Team",
                "Ctrl 6",
                Action::Chat(LocalAction::Develop(local::DevAction::Open)),
            ),
            entry(
                Icon::List,
                "Project goals",
                "",
                Action::Chat(LocalAction::Develop(local::DevAction::GoalsHome)),
            ),
            entry(
                Icon::Assistant,
                "Assistants",
                "Ctrl 5",
                Action::Go(Page::Assistants),
            ),
            entry(
                Icon::Voice,
                "Voice and glasses",
                "Ctrl 3",
                Action::ProjectControls,
            ),
            entry(Icon::Look, "Appearance", "", Action::Go(Page::Look)),
            entry(Icon::Check, "Health", "", Action::ShowHealth),
            entry(Icon::Panel, "Show or hide the sidebar", "", Action::Sidebar),
            entry(Icon::Sample, "Offline example", "", Action::Example),
        ];
        if let Some(panel) = &self.runs {
            for p in panel.read(cx).projects() {
                all.push(entry(
                    Icon::Folder,
                    &format!("Project: {}", p.name),
                    "",
                    Action::Visit(Visit::Project(p.project)),
                ));
            }
        }
        for (i, theme) in theme::themes().iter().enumerate() {
            let side = if theme.dark { "dark" } else { "light" };
            all.push(entry(
                Icon::Look,
                &format!("Theme: {} ({side})", theme.name),
                "",
                Action::Restyle(look::Change::Theme(i)),
            ));
        }
        let query = self.palette.query.read(cx).value();
        all.retain(|e| found(&e.name, query));
        all
    }

    pub(super) fn jump(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if open == self.palette.open {
            return;
        }
        self.palette.open = open;
        if open {
            self.palette.from = window.focused(cx);
            self.palette.at = 0;
            self.palette.query.update(cx, |q, cx| q.set("", cx));
            self.palette.query.read(cx).focus.clone().focus(window, cx);
        } else {
            let from = self.palette.from.take().unwrap_or(self.focus.clone());
            from.focus(window, cx);
        }
        cx.notify();
    }
    pub(super) fn jumping(&self) -> bool {
        self.palette.open
    }

    /// Whether the open palette used this key.
    pub(super) fn jump_key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let count = self.entries(cx).len();
        match e.keystroke.key.as_str() {
            "escape" | "f1" => self.jump(false, window, cx),
            "up" if count > 0 => self.palette.at = (self.palette.at + count - 1) % count,
            "down" if count > 0 => self.palette.at = (self.palette.at + 1) % count,
            "enter" => self.take(self.palette.at, window, cx),
            // One field takes the keys while this is open.
            "tab" => {}
            _ => return false,
        }
        cx.notify();
        true
    }

    fn take(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let entries = self.entries(cx);
        if let Some(entry) = entries.get(at) {
            self.jump(false, window, cx);
            self.act(entry.action, window, cx);
        }
    }

    pub(super) fn palette_view(&self, cx: &Context<Self>) -> Stateful<Div> {
        let entries = self.entries(cx);
        let at = self.palette.at.min(entries.len().saturating_sub(1));
        let first = (at + 1).saturating_sub(SHOWN);
        let mut list = col().p_1().gap(px(1.)).border_t_1().border_color(rgb(EDGE));
        if entries.is_empty() {
            list = list.child(label("Nothing by that name.", 13., MUTED).p_2());
        }
        for (i, e) in entries.iter().enumerate().skip(first).take(SHOWN) {
            let here = i == at;
            let look = if here { Look::Chosen } else { Look::Quiet };
            list = list.child(
                control(row().id(format!("jump-{i}")), "", look)
                    .tab_stop(false)
                    .border_color(gpui::transparent_black())
                    .gap(gpui::rems(0.625))
                    .py(gpui::rems(0.375))
                    .aria_label(format!(
                        "{}{}",
                        e.name,
                        if here { ", selected" } else { "" }
                    ))
                    .child(icon(e.icon, if here { Tone::Ink } else { Tone::Muted }))
                    .child(e.name.clone())
                    .child(spacer())
                    .when(!e.keys.is_empty() && theme::keys(), |b| {
                        b.child(keycap(e.keys))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| this.take(i, window, cx))),
            );
        }
        div()
            .id("palette")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .flex_col()
            .items_center()
            .px_4()
            .pt(px(96.))
            .bg(gpui::black().opacity(if theme::dark() { 0.45 } else { 0.18 }))
            .on_click(cx.listener(|this, _, window, cx| this.jump(false, window, cx)))
            .child(
                col()
                    .id("palette-box")
                    .role(Role::Dialog)
                    .aria_label("Go to")
                    // A press between two rows is not a press outside.
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .w_full()
                    .max_w(px(560.) * theme::scale().sqrt())
                    .bg(rgb(PANEL))
                    .border_1()
                    .border_color(rgb(Tone::EdgeStrong))
                    .rounded(theme::corner(2.))
                    .shadow_lg()
                    .overflow_hidden()
                    .child(
                        row()
                            .px_3()
                            .py_3()
                            .child(icon(Icon::Search, MUTED))
                            .child(self.palette.query.clone()),
                    )
                    .child(list),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::found;

    #[test]
    fn words_are_found_in_any_order() {
        assert!(found("Theme: Rosé Pine Dawn (light)", "dawn rosé"));
        assert!(found("Runs", ""));
        assert!(!found("Runs", "chat"));
    }
}
