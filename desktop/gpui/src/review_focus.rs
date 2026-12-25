//! Keep focused controls inside the scrollable review, without fighting manual
//! scrolling. The fixed toolbar never participates.
use super::*;
use gpui::{Pixels, Size};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

#[derive(Default)]
pub(super) struct Controls(RefCell<BTreeMap<String, Control>>);

struct Control {
    focus: FocusHandle,
    visible: Rc<Cell<Option<Size<Pixels>>>>,
    rendered: bool,
}

impl Control {
    fn new(cx: &Context<Desktop>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            visible: Rc::default(),
            rendered: false,
        }
    }
}
impl Controls {
    pub(super) fn focus_row(&self, id: String, window: &mut Window, cx: &mut Context<Desktop>) {
        let focus = self
            .0
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| Control::new(cx))
            .focus
            .clone();
        focus.focus(window, cx);
    }

    // Keep identity between redraws but discard handles for old results.
    pub(super) fn finish_frame(&self) {
        self.0
            .borrow_mut()
            .retain(|_, b| std::mem::take(&mut b.rendered));
    }
}

pub(in crate::local) fn reveal(
    scroll: &gpui::ScrollHandle,
    focus: &FocusHandle,
    top: Pixels,
    bottom: Pixels,
    resized: bool,
    window: &mut Window,
) {
    if !resized && !window.last_input_was_keyboard() {
        return;
    }
    let area = scroll.bounds();
    if area.size.height <= px(0.) {
        return;
    }
    let mut offset = scroll.offset();
    let prior = offset;
    let dy = if top < area.top() || bottom - top > area.size.height {
        area.top() - top
    } else {
        (area.bottom() - bottom).min(px(0.))
    };
    offset.y = (offset.y + dy).clamp(-scroll.max_offset().y, px(0.));
    if (offset.y - prior.y).abs() > px(1.) {
        let scroll = scroll.clone();
        let focus = focus.clone();
        window.on_next_frame(move |window, _| {
            if focus.is_focused(window)
                && (resized || window.last_input_was_keyboard())
                && scroll.offset() == prior
            {
                scroll.set_offset(offset);
                window.refresh();
            }
        });
    }
}

impl Desktop {
    pub(super) fn review_surface(
        &self,
        surface: Div,
        id: String,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let mut handles = self.local.review.controls.0.borrow_mut();
        let button = handles.entry(id).or_insert_with(|| Control::new(cx));
        button.rendered = true;
        let visible = button.visible.clone();
        let focus = button.focus.clone();
        let scroll = self.local.scroll.clone();
        surface
            .track_focus(&focus)
            .on_children_prepainted(move |items, window, _| {
                if !focus.is_focused(window) {
                    visible.set(None);
                    return;
                }
                let viewport = window.viewport_size();
                let previous = visible.replace(Some(viewport));
                if previous == Some(viewport) {
                    return;
                }
                let Some(first) = items.first() else { return };
                let (top, bottom) = items
                    .iter()
                    .fold((first.top(), first.bottom()), |(t, b), i| {
                        (t.min(i.top()), b.max(i.bottom()))
                    });
                reveal(
                    &scroll,
                    &focus,
                    top - px(18.),
                    bottom + px(18.),
                    previous.is_some(),
                    window,
                );
            })
            // A freshly mounted control needs a new AccessKit node. Reusing
            // the deleted node's ID can leave a defunct target in Orca.
            .id(&button.focus)
    }

    pub(super) fn review_button(
        &self,
        cx: &Context<Self>,
        id: impl Into<String>,
        name: impl Into<String>,
        active: bool,
        action: Action,
    ) -> Stateful<Div> {
        self.button_on(
            cx,
            self.review_surface(row(), id.into(), cx),
            name,
            active,
            action,
        )
    }

    pub(super) fn review_primary(
        &self,
        cx: &Context<Self>,
        id: &str,
        name: &str,
        action: Action,
    ) -> Stateful<Div> {
        self.primary_on(cx, self.review_surface(row(), id.into(), cx), name, action)
    }

    pub(super) fn decision_field(
        &self,
        e: &Entity<Editor>,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let control = views::field(e, window, cx);
        let focus = e.read(cx).focus.clone();
        if !focus.is_focused(window) {
            return control;
        }
        // Resizing a Wayland output can move the pointer and switch GPUI to
        // mouse input even though the same text field retains keyboard focus.
        let viewport = window.viewport_size();
        let resized = self
            .local
            .review
            .editor_viewport
            .replace(Some(viewport))
            .is_some_and(|previous| previous != viewport);
        let scroll = self.local.scroll.clone();
        control.on_children_prepainted(move |items, window, _| {
            if let Some(b) = items.first() {
                reveal(
                    &scroll,
                    &focus,
                    b.top() - px(44.),
                    b.bottom() + px(20.),
                    resized,
                    window,
                );
            }
        })
    }
}
