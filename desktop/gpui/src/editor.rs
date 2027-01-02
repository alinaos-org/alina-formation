//! Native editor. Byte offsets internally, grapheme boundaries for editing,
//! UTF-16 for platform text services. The caret is steady to avoid idle redraws.
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, EntityInputHandler,
    FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Role,
    TextAlign, TextRun, UTF16Selection, Window, WrappedLine, canvas, div, fill, point, prelude::*,
    px, size,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

use crate::theme::{self, Tone, rgb};

/// The height of one line of the text being typed.
fn line_height() -> Pixels {
    px(21.) * theme::scale()
}
#[derive(Clone, Default)]
struct Buffer {
    text: String,
    anchor: usize,
    head: usize,
}
impl Buffer {
    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
    fn byte(&self, units: usize) -> usize {
        let mut count = 0;
        for (i, c) in self.text.char_indices() {
            if count >= units {
                return i;
            }
            count += c.len_utf16();
        }
        self.text.len()
    }
    fn units(&self, offset: usize) -> usize {
        self.text[..offset].encode_utf16().count()
    }
    fn bytes(&self, r: Range<usize>) -> Range<usize> {
        self.byte(r.start)..self.byte(r.end.max(r.start))
    }
    fn utf16(&self, r: Range<usize>) -> Range<usize> {
        self.units(r.start)..self.units(r.end)
    }
    fn adjacent(&self, back: bool) -> usize {
        let mut iter = self.text.grapheme_indices(true);
        if back {
            iter.rfind(|(i, _)| *i < self.head).map_or(0, |p| p.0)
        } else {
            iter.find(|(i, _)| *i > self.head)
                .map_or(self.text.len(), |p| p.0)
        }
    }
    fn replace(&mut self, r: Range<usize>, s: &str, limit: usize) {
        self.insert(r, s, limit, false)
    }
    fn insert(&mut self, r: Range<usize>, s: &str, limit: usize, code: bool) {
        let remaining =
            limit.saturating_sub(self.text.chars().count() - self.text[r.clone()].chars().count());
        let insert: String = s
            .chars()
            .filter(|c| !c.is_control() || *c == '\n' || (code && *c == '\t'))
            .take(remaining)
            .collect();
        self.head = r.start + insert.len();
        self.anchor = self.head;
        self.text.replace_range(r, &insert);
    }
}

#[derive(Default)]
struct Layout {
    origin: Point<Pixels>,
    lines: Vec<WrappedLine>,
}
impl Layout {
    fn position(&self, mut offset: usize) -> Point<Pixels> {
        let mut origin = self.origin;
        for line in &self.lines {
            if offset <= line.len() {
                return origin
                    + line
                        .position_for_index(offset, line_height())
                        .unwrap_or_default();
            }
            offset -= line.len() + 1;
            origin.y += line.size(line_height()).height;
        }
        origin
    }
    fn index(&self, p: Point<Pixels>) -> usize {
        let mut pos = p - self.origin;
        if pos.y < px(0.) {
            return 0;
        }
        let mut start = 0;
        for line in &self.lines {
            let h = line.size(line_height()).height;
            if pos.y < h {
                let i = line
                    .closest_index_for_position(pos, line_height())
                    .unwrap_or_else(|i| i);
                return start + i;
            }
            pos.y -= h;
            start += line.len() + 1;
        }
        start.saturating_sub(1)
    }
}

pub struct Editor {
    pub focus: FocusHandle,
    hint: &'static str,
    pub(super) revision: u64,
    pub(super) accessible_name: Option<String>,
    rows: usize,
    limit: usize,
    pub(super) code: bool,
    /// Enter sends what is written. Shift and Enter start a new line.
    pub(super) sends: bool,
    buffer: Buffer,
    undo: Vec<Buffer>,
    redo: Vec<Buffer>,
    marked: Option<Range<usize>>,
    dragging: bool,
    layout: Layout,
    scroll: Pixels,
}
impl Editor {
    pub fn new(hint: &'static str, rows: usize, limit: usize, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            hint,
            revision: 0,
            accessible_name: None,
            rows,
            limit,
            code: false,
            sends: false,
            buffer: Buffer::default(),
            undo: vec![],
            redo: vec![],
            marked: None,
            dragging: false,
            layout: Layout::default(),
            scroll: px(0.),
        }
    }
    pub(super) fn entry(&mut self, row_count: usize, name: &'static str) {
        self.rows = row_count;
        self.accessible_name = Some(name.into());
    }
    pub fn value(&self) -> &str {
        &self.buffer.text
    }
    pub fn set(&mut self, s: &str, cx: &mut Context<Self>) {
        self.revision += 1;
        self.buffer = Buffer::default();
        self.buffer.replace(0..0, s, self.limit);
        self.marked = None;
        self.undo.clear();
        self.redo.clear();
        self.scroll = px(0.);
        self.layout = Layout::default();
        cx.notify();
    }
    // Unlike typed text, a citation must preserve every original byte, including tabs.
    pub fn set_excerpt(&mut self, text: &str, cx: &mut Context<Self>) {
        self.set("", cx);
        self.buffer.text = text.to_owned();
    }
    fn edit(
        &mut self,
        range: Option<Range<usize>>,
        s: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Range<usize> {
        let r = range
            .map(|r| self.buffer.bytes(r))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.buffer.selection());
        if self.marked.is_none() {
            if self.undo.len() >= 64 {
                self.undo.remove(0);
            }
            self.undo.push(self.buffer.clone());
            self.redo.clear();
        }
        let start = r.start;
        let text = if self.rows == 1 {
            s.replace('\n', " ")
        } else {
            s.to_owned()
        };
        self.revision += 1;
        self.buffer.insert(r, &text, self.limit, self.code);
        self.marked = None;
        self.layout = Layout::default();
        window.notify_text_input_changed(&self.focus);
        cx.notify();
        start..self.buffer.head
    }
    fn select(&mut self, offset: usize, extend: bool, window: &Window, cx: &mut Context<Self>) {
        if !self.buffer.text.is_char_boundary(offset) {
            return;
        }
        self.buffer.head = offset;
        if !extend {
            self.buffer.anchor = offset
        }
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if self.marked.is_some() || k.modifiers.alt {
            return;
        }
        let ctrl = k.modifiers.control || k.modifiers.platform;
        let shift = k.modifiers.shift;
        let b = &self.buffer;
        let range = b.selection();
        match (ctrl, k.key.as_str()) {
            (true, "a") if !shift => {
                self.buffer.anchor = 0;
                self.select(self.buffer.text.len(), true, window, cx);
            }
            (true, "c" | "x") => {
                if !range.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(b.text[range].to_string()));
                    if k.key == "x" {
                        self.edit(None, "", window, cx);
                    }
                }
            }
            (true, "v") => {
                let item = cx.read_from_clipboard();
                let words = |e: &gpui::ClipboardEntry| matches!(e, gpui::ClipboardEntry::String(_));
                // A page may take a copied picture or file. It gets the key
                // when there are no words, or when Shift asks for the rest.
                let only = (item.as_ref()).is_some_and(|i| i.entries().iter().all(words));
                match item.and_then(|i| i.text()).filter(|_| only || !shift) {
                    Some(s) => {
                        self.edit(None, &s, window, cx);
                    }
                    None => return,
                }
            }
            (true, "z" | "y") => {
                let (from, to) = if shift || k.key == "y" {
                    (&mut self.redo, &mut self.undo)
                } else {
                    (&mut self.undo, &mut self.redo)
                };
                if let Some(old) = from.pop() {
                    self.revision += 1;
                    to.push(std::mem::replace(&mut self.buffer, old));
                    self.layout = Layout::default();
                    window.notify_text_input_changed(&self.focus);
                    cx.notify();
                }
            }
            (false, "enter") if self.rows > 1 && (shift || (self.rows > 2 && !self.sends)) => {
                self.edit(None, "\n", window, cx);
            }
            (false, "backspace" | "delete") => {
                if range.is_empty() {
                    self.buffer.anchor = b.adjacent(k.key == "backspace");
                }
                if !self.buffer.selection().is_empty() {
                    self.edit(None, "", window, cx);
                }
            }
            (_, "left" | "right" | "home" | "end" | "up" | "down") => {
                let target = match k.key.as_str() {
                    "left" if !shift && !range.is_empty() => range.start,
                    "right" if !shift && !range.is_empty() => range.end,
                    "left" | "right" => b.adjacent(k.key == "left"),
                    "home" => {
                        if ctrl {
                            0
                        } else {
                            b.text[..b.head].rfind('\n').map_or(0, |i| i + 1)
                        }
                    }
                    "end" => {
                        if ctrl {
                            b.text.len()
                        } else {
                            b.text[b.head..]
                                .find('\n')
                                .map_or(b.text.len(), |i| b.head + i)
                        }
                    }
                    _ => {
                        let pos = self.layout.position(b.head);
                        self.layout.index(
                            pos + point(
                                px(0.),
                                line_height() * if k.key == "up" { -0.5 } else { 1.5 },
                            ),
                        )
                    }
                };
                self.select(target, shift, window, cx);
            }
            _ => return,
        }
        window.prevent_default();
        cx.stop_propagation();
    }
    fn paint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        window.handle_input(
            &self.focus,
            ElementInputHandler::new(bounds, cx.entity()),
            cx,
        );
        let b = &self.buffer;
        let empty = b.text.is_empty();
        let text = if empty { self.hint } else { &b.text };
        let style = window.text_style();
        let run = TextRun {
            len: text.len(),
            font: style.font(),
            color: rgb(if empty { Tone::Muted } else { Tone::Ink }).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let mut runs = vec![run.clone()];
        let selected = b.selection();
        let highlighted = self.marked.clone().unwrap_or(selected.clone());
        if !empty && !highlighted.is_empty() {
            runs = vec![
                TextRun {
                    len: highlighted.start,
                    ..run.clone()
                },
                TextRun {
                    len: highlighted.len(),
                    background_color: Some(rgb(Tone::Selection).into()),
                    ..run.clone()
                },
                TextRun {
                    len: text.len() - highlighted.end,
                    ..run
                },
            ];
        }
        let Ok(lines) = window.text_system().shape_text(
            text.to_owned().into(),
            theme::text(14.),
            &runs,
            Some((bounds.size.width - px(3.)).max(px(1.))),
            None,
        ) else {
            return;
        };
        self.layout = Layout {
            origin: bounds.origin,
            lines: lines.into_vec(),
        };
        let y = self.layout.position(b.head).y - bounds.top();
        let height: Pixels = self
            .layout
            .lines
            .iter()
            .map(|l| l.size(line_height()).height)
            .sum();
        self.scroll = self
            .scroll
            .min(y)
            .max(y + line_height() - bounds.size.height)
            .min((height - bounds.size.height).max(px(0.)));
        self.layout.origin.y -= self.scroll;
        let mut pos = self.layout.origin;
        for line in &self.layout.lines {
            let h = line.size(line_height()).height;
            if pos.y + h > bounds.top() && pos.y < bounds.bottom() {
                let _ =
                    line.paint_background(pos, line_height(), TextAlign::Left, None, window, cx);
                let _ = line.paint(pos, line_height(), TextAlign::Left, None, window, cx);
            }
            pos.y += h;
        }
        if self.focus.is_focused(window) && selected.is_empty() {
            window.paint_quad(fill(
                Bounds::new(self.layout.position(b.head), size(px(2.), line_height())),
                rgb(Tone::Focus),
            ));
        }
    }
}

impl EntityInputHandler for Editor {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let bytes = self.buffer.bytes(r);
        *actual = Some(self.buffer.utf16(bytes.clone()));
        Some(self.buffer.text[bytes].to_string())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.buffer.utf16(self.buffer.selection()),
            reversed: self.buffer.head < self.buffer.anchor,
        })
    }
    fn set_selected_text_range(
        &mut self,
        r: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let bytes = self.buffer.bytes(r);
        self.buffer.anchor = bytes.start;
        self.select(bytes.end, true, window, cx);
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.buffer.text.encode_utf16().count())
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|r| self.buffer.utf16(r))
    }
    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(r, s, window, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        selection: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inserted = self.edit(r, s, window, cx);
        if inserted.is_empty() {
            return;
        }
        if let Some(sel) = selection {
            let start = self.buffer.units(inserted.start);
            let len = self.buffer.units(inserted.end) - start;
            let bytes = self
                .buffer
                .bytes(start + sel.start.min(len)..start + sel.end.min(len));
            self.buffer.anchor = bytes.start;
            self.buffer.head = bytes.end;
        }
        self.marked = Some(inserted);
    }
    fn bounds_for_range(
        &mut self,
        r: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let bytes = self.buffer.bytes(r);
        let pos = self.layout.position(bytes.start);
        let end = self.layout.position(bytes.end);
        Some(Bounds::new(
            pos,
            size((end.x - pos.x).max(px(1.)), end.y - pos.y + line_height()),
        ))
    }
    fn character_index_for_point(
        &mut self,
        p: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let index = self.layout.index(p);
        self.buffer
            .text
            .is_char_boundary(index)
            .then(|| self.buffer.units(index))
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        div()
            .id("editor")
            .track_focus(&self.focus)
            .role(Role::TextInput)
            .aria_label(
                self.accessible_name
                    .clone()
                    .unwrap_or_else(|| self.hint.to_owned()),
            )
            .aria_value(self.buffer.text.clone())
            .cursor(CursorStyle::IBeam)
            .w_full()
            .h(line_height() * self.rows)
            .overflow_hidden()
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    this.focus.focus(window, cx);
                    this.dragging = true;
                    let ix = if this.buffer.text.is_empty() {
                        0
                    } else {
                        this.layout.index(e.position)
                    };
                    this.select(ix, e.modifiers.shift, window, cx);
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.dragging = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.dragging = false),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, window, cx| {
                if this.dragging {
                    this.select(this.layout.index(e.position), true, window, cx)
                }
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx: &mut App| {
                        view.update(cx, |this, cx| this.paint(bounds, window, cx))
                    },
                )
                .size_full(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_selection_and_deletion() {
        let mut b = Buffer::default();
        b.replace(0..0, "a😊e\u{301}", 20);
        assert_eq!(b.bytes(1..3), 1..5);
        assert_eq!(b.utf16(1..5), 1..3);
        assert_eq!(b.adjacent(true), 5);
        b.replace(5..b.head, "\nend", 20);
        assert_eq!(b.text, "a😊\nend");
        b.replace(1..5, "123456789", 7);
        assert_eq!(b.text, "a12\nend");
    }
}
