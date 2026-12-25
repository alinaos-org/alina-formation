//! Page the already loaded library. Keep the full search and decision index in
//! the worker, without building a layout tree for every conversation at once.
use super::*;
use std::ops::Range;

const PAGE_SIZE: usize = 32;

fn page(index: usize, count: usize) -> Range<usize> {
    let index = index.min(count.saturating_sub(1) / PAGE_SIZE);
    let start = index * PAGE_SIZE;
    start..start.saturating_add(PAGE_SIZE).min(count)
}

fn destination(current: usize, count: usize, movement: LibraryMove) -> usize {
    let last = count.saturating_sub(1) / PAGE_SIZE;
    let current = current.min(last);
    match movement {
        LibraryMove::First => 0,
        LibraryMove::Previous => current.saturating_sub(1),
        LibraryMove::Next => (current + 1).min(last),
        LibraryMove::Last => last,
    }
}

impl Local {
    pub(super) fn in_library(&self) -> bool {
        !self.composing() && !self.dismissible() && !self.confirm
    }

    pub(crate) fn browsing_lists(&self) -> bool {
        self.in_library() || matches!(self.review.screen, Screen::Index)
    }

    pub(in crate::local) fn move_list(
        &mut self,
        movement: LibraryMove,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) {
        if self.busy() || !self.browsing_lists() {
            return;
        }
        let decisions = matches!(self.review.screen, Screen::Index);
        let mut entries = self
            .threads
            .iter()
            .filter(|t| !decisions || t.decision_title.is_some());
        let count = entries.clone().count();
        let index = if decisions {
            &mut self.decision_page
        } else {
            &mut self.chat_page
        };
        let new = destination(*index, count, movement);
        // Home and End also establish keyboard focus on an existing page.
        // Otherwise a one-page list cannot be opened with Home then Enter.
        if count == 0
            || (*index == new && !matches!(movement, LibraryMove::First | LibraryMove::Last))
        {
            return;
        }
        *index = new;
        self.scroll.set_offset(Default::default());
        if let Some(first) = entries.nth(new * PAGE_SIZE) {
            let kind = if decisions { "record" } else { "thread" };
            self.review
                .controls
                .focus_row(format!("{kind}-{}", first.id), window, cx);
        }
    }
}

impl Review {
    pub(in crate::local) fn finish_cards(&self) {
        self.controls.finish_frame();
    }
}

impl Desktop {
    fn page_bar(
        &self,
        cx: &Context<Self>,
        visible: &Range<usize>,
        total: usize,
        edge: &str,
    ) -> Div {
        let range = if visible.len() == 1 {
            format!("{} of {total}", visible.end)
        } else {
            format!("{}–{} of {total}", visible.start + 1, visible.end)
        };
        let mut bar = row().flex_wrap().child(label(range, 13., MUTED));
        for (name, movement, enabled, key) in [
            ("First", LibraryMove::First, visible.start != 0, "Home"),
            (
                "Previous",
                LibraryMove::Previous,
                visible.start != 0,
                "Page Up",
            ),
            ("Next", LibraryMove::Next, visible.end != total, "Page Down"),
            ("Last", LibraryMove::Last, visible.end != total, "End"),
        ] {
            if enabled {
                bar = bar.child(
                    self.review_button(
                        cx,
                        format!("page-{edge}-{name}"),
                        name,
                        true,
                        Chat(LocalAction::MoveList(movement)),
                    )
                    .py_0()
                    .h(px(25.))
                    .aria_label(format!("{name} page, Ctrl {key}")),
                );
            }
        }
        bar.child(label("Ctrl + Page Up / Down", 12., MUTED))
    }

    pub(in crate::local) fn saved_chats(&self, cx: &Context<Self>, mut content: Div) -> Div {
        let l = &self.local;
        let total = l.threads.len();
        let visible = page(l.chat_page, total);
        use LocalAction::{List, Open};
        let title = if l.query.is_empty() {
            "Saved conversations".into()
        } else {
            format!("Results for “{}”", l.query)
        };
        content = content
            .child(
                row()
                    .mt_2()
                    .flex_wrap()
                    .child(heading(title, 18.))
                    .when(total <= PAGE_SIZE, |bar| {
                        bar.child(tag(total.to_string(), MUTED))
                    })
                    .when(total > PAGE_SIZE, |bar| {
                        bar.child(self.page_bar(cx, &visible, total, "top"))
                    })
                    .child(spacer())
                    .when(!l.query.is_empty(), |bar| {
                        bar.child(self.review_button(cx, "reset", "Clear search", true, Chat(List)))
                    }),
            )
            .child(label(
                "Personal profile   ·   Stored in plain text on this device",
                13.,
                MUTED,
            ));
        if l.threads.is_empty() && !l.busy() {
            content = content.child(label(
                if l.query.is_empty() {
                    "No saved conversations in this project yet."
                } else {
                    "No matching titles or messages in this project."
                },
                14.,
                MUTED,
            ));
        }
        for t in &l.threads[visible.clone()] {
            let names = if t.unified() {
                t.sources
                    .iter()
                    .map(|s| s.origin.label())
                    .collect::<Vec<_>>()
                    .join("   /   ")
            } else if let Some(b) = &t.second {
                format!("{}   /   {}", t.model.name, b.name)
            } else {
                t.model.name.clone()
            };
            let mut item = col().gap_1().child(
                self.review_button(
                    cx,
                    format!("thread-{}", t.id),
                    &t.title,
                    false,
                    Chat(Open(t.id)),
                )
                .flex_wrap()
                .bg(rgb(PANEL))
                .p_4()
                .child(spacer())
                .aria_label(format!("{}, {}, chat {}", t.title, names, t.id))
                .child(label(names, 12., MUTED)),
            );
            if let Some(text) = &t.snippet {
                item = item.child(label(text, 13., MUTED).px_3())
            }
            content = content.child(item);
        }
        if total > PAGE_SIZE && visible.len() > 5 {
            content = content.child(self.page_bar(cx, &visible, total, "bottom"));
        }
        content
    }

    pub(super) fn saved_decisions(&self, cx: &Context<Self>, mut body: Div) -> Div {
        let l = &self.local;
        let decisions = l
            .threads
            .iter()
            .filter_map(|t| Some((t.id, t.decision_title.as_ref()?)));
        let count = decisions.clone().count();
        let visible = page(l.decision_page, count);
        if count == 0 {
            return body.child(label(
                "Choose Use in decision below an answer, then open Decision to write your conclusion.",
                15.,
                MUTED,
            ));
        }
        if count > PAGE_SIZE {
            body = body.child(self.page_bar(cx, &visible, count, "records-top"));
        }
        for (id, title) in decisions.skip(visible.start).take(visible.len()) {
            body = body.child(
                self.review_button(
                    cx,
                    format!("record-{id}"),
                    title,
                    false,
                    Chat(LocalAction::Review(ReviewAction::Open(id))),
                )
                .bg(rgb(PANEL))
                .flex_wrap()
                .p_4()
                .aria_label(format!("{title}, chat {id}"))
                .child(spacer())
                .child(label(format!("Chat {id}"), 13., MUTED)),
            );
        }
        if count > PAGE_SIZE && visible.len() > 5 {
            body = body.child(self.page_bar(cx, &visible, count, "records-bottom"));
        }
        body
    }
}

impl Local {
    pub(in crate::local) fn clamp_pages(&mut self, threads: &[Thread]) {
        self.chat_page = self
            .chat_page
            .min(threads.len().saturating_sub(1) / PAGE_SIZE);
        let records = threads
            .iter()
            .filter(|t| t.decision_title.is_some())
            .count();
        self.decision_page = self
            .decision_page
            .min(records.saturating_sub(1) / PAGE_SIZE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shrinking_and_partial_lists_keep_valid_ranges() {
        assert_eq!(page(0, 0), 0..0);
        assert_eq!(page(3, 64), 32..64);
        assert_eq!(page(78, 2500), 2496..2500);
        for count in [1, 31, 32, 33, 64, 96, 500, 2500] {
            let end = destination(0, count, LibraryMove::Last);
            let items: Vec<_> = (0..=end).flat_map(|i| page(i, count)).collect();
            assert!(items.into_iter().eq(0..count));
            assert_eq!(destination(end, count, LibraryMove::Next), end);
            assert_eq!(destination(0, count, LibraryMove::Previous), 0);
            assert_eq!(destination(end, count, LibraryMove::First), 0);
        }
    }
}
