//! Select only visible answer text. Keep byte positions relative to one
//! original turn, even as the other lanes append or the view reflows.
use super::*;
use gpui::{CursorStyle, HighlightStyle, MouseButton, MouseDownEvent, MouseMoveEvent, StyledText};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug)]
pub(super) struct Passage {
    turn: i64,
    anchor: usize,
    head: usize,
    dragging: Option<usize>,
}

impl Passage {
    fn range(self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    fn in_block(self, turn: i64, block: &Range<usize>) -> Option<Range<usize>> {
        if self.turn != turn {
            return None;
        }
        let start = block.start.max(self.range().start);
        let end = block.end.min(self.range().end);
        (start < end).then(|| start - block.start..end - block.start)
    }

    fn extend(&mut self, text: &str, forward: bool) {
        let head = self.head;
        if forward {
            if let Some(next) = text.get(head..).and_then(|s| s.graphemes(true).next()) {
                self.head += next.len();
            }
        } else if let Some(prev) = text.get(..head).and_then(|s| s.graphemes(true).next_back()) {
            self.head -= prev.len();
        }
        self.dragging = None;
    }
}

fn boundary(text: &str, index: usize) -> usize {
    if index >= text.len() {
        return text.len();
    }
    text.grapheme_indices(true)
        .take_while(|(i, _)| *i <= index)
        .last()
        .map_or(0, |(i, _)| i)
}

impl Local {
    pub(crate) fn clear_passage(&mut self) {
        self.passage = None;
    }
    fn end_selection(&mut self) {
        if let Some(s) = &mut self.passage {
            s.dragging = None;
            if s.head == s.anchor {
                self.passage = None;
            }
        }
    }
}

impl Desktop {
    pub(crate) fn passage_shortcut(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let l = &mut self.local;
        let key = &e.keystroke;
        if key.key == "tab" {
            l.clear_passage();
            return false;
        }
        if l.dismissible() {
            return false;
        }
        let focused = l
            .comparison
            .answers
            .iter()
            .position(|h| h.is_focused(window));
        if !self.focus.is_focused(window) && focused.is_none() {
            return false;
        }
        let control = key.modifiers.control || key.modifiers.platform;
        if control && key.key == "a" {
            let turn = if let Some(lane) = focused {
                if l.live() {
                    l.turns.get(lane)
                } else {
                    l.turns.iter().rev().find(|t| t.lane == lane)
                }
            } else {
                l.passage
                    .and_then(|p| l.turns.iter().find(|t| t.id == p.turn))
            };
            if let Some(t) = turn.filter(|t| !t.answer.is_empty()) {
                l.passage = Some(Passage {
                    turn: t.id,
                    anchor: 0,
                    head: t.answer.len(),
                    dragging: None,
                });
                return true;
            }
        }
        let live = l.live();
        let Some(mark) = &mut l.passage else {
            return false;
        };
        let Some(t) = l.turns.iter().find(|t| t.id == mark.turn) else {
            return false;
        };
        if let Some(lane) = focused {
            let reader = if live {
                l.turns.get(lane)
            } else {
                l.turns.iter().rev().find(|t| t.lane == lane)
            };
            if reader.is_none_or(|read| read.id != t.id) {
                return false;
            }
        }
        if control && key.key == "c" {
            if let Some(text) = t.answer.get(mark.range()).filter(|s| !s.is_empty()) {
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
            }
            return true;
        }
        if key.modifiers.shift
            && !control
            && !key.modifiers.alt
            && matches!(key.key.as_str(), "left" | "right")
        {
            mark.extend(&t.answer, key.key == "right");
            return true;
        }
        if key.key == "escape" && !l.busy() {
            l.clear_passage();
            return true;
        }
        false
    }

    pub(in crate::local) fn selectable_answer(
        &self,
        t: &Turn,
        block: Range<usize>,
        size: f32,
        cx: &Context<Self>,
    ) -> Div {
        let turn = t.id;
        let start = block.start;
        let raw = &t.answer[block.clone()];
        let mut text = StyledText::new(raw.to_owned());
        if let Some(range) = self.local.passage.and_then(|s| s.in_block(turn, &block))
            && raw.get(range.clone()).is_some()
        {
            text = text.with_highlights([(
                range,
                HighlightStyle {
                    background_color: Some(rgb(Tone::Selection).into()),
                    ..Default::default()
                },
            )]);
        }
        let down = text.layout().clone();
        let moving = down.clone();
        let end = block.end;
        div()
            .text_size(theme::text(size))
            .line_height(px(size * 1.5))
            .text_color(rgb(INK))
            .min_w_0()
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    let Some(raw) = this
                        .local
                        .turns
                        .iter()
                        .find(|t| t.id == turn)
                        .and_then(|t| t.answer.get(start..end))
                    else {
                        return;
                    };
                    let index = down.index_for_position(e.position).unwrap_or_else(|n| n);
                    let at = start + boundary(raw, index);
                    this.local.passage = Some(Passage {
                        turn,
                        anchor: at,
                        head: at,
                        dragging: Some(start),
                    });
                    this.focus.focus(window, cx);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button == Some(MouseButton::Left)
                    && let Some(mark) = &mut this.local.passage
                    && mark.turn == turn
                    && mark.dragging == Some(start)
                    && let Some(raw) = this
                        .local
                        .turns
                        .iter()
                        .find(|t| t.id == turn)
                        .and_then(|t| t.answer.get(start..end))
                {
                    let index = moving.index_for_position(e.position).unwrap_or_else(|n| n);
                    let next = start + boundary(raw, index);
                    if next != mark.head {
                        mark.head = next;
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.local.end_selection()),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.local.end_selection()),
            )
            .child(text)
    }

    // A passive Markdown subset. Never interpret HTML, load images or open links.
    pub(super) fn markdown(&self, t: &Turn, cx: &Context<Self>) -> Div {
        let mut view = col().gap_1();
        let mut start = 0;
        let mut at = 0;
        let mut code = false;
        let flush = |v: Div, range: Range<usize>, fenced: bool| {
            if range.is_empty() {
                return v;
            }
            if fenced {
                v.child(
                    self.selectable_answer(t, range, 14., cx)
                        .font_family(theme::mono())
                        .bg(rgb(Tone::Field))
                        .rounded(theme::corner(1.))
                        .p_3(),
                )
            } else {
                v.child(self.selectable_answer(t, range, 15., cx))
            }
        };
        for line in t.answer.split_inclusive('\n') {
            if line.trim_start().starts_with("```") {
                view = flush(view, start..at, code);
                code = !code;
                start = at + line.len();
            } else if !code
                && let Some(title) = line
                    .strip_prefix("# ")
                    .or_else(|| line.strip_prefix("## "))
                    .or_else(|| line.strip_prefix("### "))
            {
                let title_start = at + line.len() - title.len();
                let title_end = title_start + title.trim_end().len();
                view = flush(view, start..at, false).child(
                    self.selectable_answer(t, title_start..title_end, 17., cx)
                        .font_weight(FontWeight::SEMIBOLD),
                );
                start = at + line.len();
            }
            at += line.len();
        }
        flush(view, start..at, code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_highlight_another_turn_or_hidden_marker() {
        let p = Passage {
            turn: 17,
            anchor: 28,
            head: 2,
            dragging: None,
        };
        assert_eq!(p.in_block(16, &(0..90)), None);
        assert_eq!(p.in_block(17, &(0..1)), None);
        assert_eq!(p.in_block(17, &(1..8)), Some(1..7));
        assert_eq!(p.in_block(17, &(16..24)), Some(0..8));
        assert_eq!(p.in_block(17, &(26..33)), Some(0..2));
        assert_eq!(p.in_block(17, &(28..90)), None);
    }

    #[test]
    fn avoid_partial_graphemes_when_extended_or_dragged() {
        let text = "a\u{301}👩‍🚀日本";
        let mut p = Passage {
            turn: 128,
            head: 0,
            anchor: 0,
            dragging: None,
        };
        p.extend(text, true);
        assert_eq!(&text[p.range()], "a\u{301}");
        p.extend(text, true);
        assert_eq!(&text[p.range()], "a\u{301}👩‍🚀");
        let longer = format!("{text}–more");
        assert_eq!(&longer[p.range()], "a\u{301}👩‍🚀");
        p.extend(text, false);
        assert_eq!(&text[p.range()], "a\u{301}");
        for i in 0..text.len() + 2 {
            let j = boundary(text, i);
            assert!(j <= i && text.get(..j).is_some());
            assert!(text.grapheme_indices(true).any(|(pos, _)| pos == j) || j == text.len());
        }
        assert_eq!(boundary(text, 2), 0);
        assert_eq!(boundary(text, 5), 3);
    }
}
