//! Desktop-only comparison controls. Widths and live clocks never enter a prompt.
use super::*;
use gpui::{MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent};
use std::time::Instant;

const GAP: f32 = 12.;
const MIN: f32 = 212.;
const STEP: f32 = 32.;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Grid {
    across: usize,
    available: f32,
    gap: f32,
    minimum: f32,
}

impl Grid {
    fn new(width: f32, count: usize) -> Self {
        let fits = |n: usize| width + GAP >= n as f32 * (240. + GAP);
        let across = if count > 1 && fits(count) {
            count
        } else if count == 4 && fits(2) {
            2
        } else {
            1
        };
        Self {
            across,
            available: width - (across - 1) as f32 * GAP,
            gap: GAP,
            minimum: MIN,
        }
    }
    fn local(width: f32) -> Self {
        // A local lane includes editing, branching and source controls.
        // Preserve the existing spacing and breakpoint for long histories.
        let width = width.min(1120.);
        let across = if width > 750. { 2 } else { 1 };
        Self {
            across,
            available: width - (across - 1) as f32 * 16.,
            gap: 16.,
            minimum: 300.,
        }
    }
    // Store proportions of the space above the minimum. Resizing a window or
    // reflowing four cards into pairs can never push a neighbour off screen.
    fn widths(self, shares: [f32; 4], start: usize) -> [f32; 4] {
        let mut result = [0.; 4];
        let range = start..start + self.across;
        let total = shares[range.clone()].iter().sum::<f32>();
        let extra = self.available - self.minimum * self.across as f32;
        for i in range {
            result[i] = self.minimum
                + extra
                    * if total > 0. {
                        shares[i] / total
                    } else {
                        1. / self.across as f32
                    };
        }
        result
    }
    fn moved(self, mut shares: [f32; 4], i: usize, dx: f32) -> [f32; 4] {
        let row = i / self.across * self.across;
        let total = shares[row..row + self.across].iter().sum::<f32>();
        let pair = shares[i] + shares[i + 1];
        let delta = dx * total / (self.available - self.minimum * self.across as f32);
        shares[i] = (shares[i] + delta).clamp(0.001, (pair - 0.001).max(0.001));
        shares[i + 1] = pair - shares[i];
        shares
    }
}

#[derive(Clone, Copy)]
struct Drag {
    grid: Grid,
    index: usize,
    x: f32,
    before: [f32; 4],
}

#[derive(Clone, Copy)]
struct ReaderPosition {
    viewport: gpui::Size<gpui::Pixels>,
    top: gpui::Pixels,
}

// A removed AT-SPI object can stay defunct in Orca. Give each mounted
// answer its own path. Streaming text and settlement keep that path alive.
#[derive(Default)]
struct ReaderNode {
    visible: std::cell::Cell<bool>,
    turn: std::cell::Cell<Option<i64>>,
    generation: std::cell::Cell<usize>,
}

impl ReaderNode {
    fn mount(&self, turn: i64) -> usize {
        self.visible.set(true);
        if self.turn.replace(Some(turn)) != Some(turn) {
            self.generation.set(self.generation.get().wrapping_add(1));
        }
        self.generation.get()
    }

    fn finish_frame(&self) {
        if !self.visible.replace(false) {
            self.turn.set(None);
        }
    }
}

pub(super) struct Comparison {
    shares: [f32; 4],
    drag: Option<Drag>,
    handles: [FocusHandle; 3],
    pub(super) cancel_retry: FocusHandle,
    pub(super) answers: [FocusHandle; 4],
    nodes: [ReaderNode; 4],
    reveal_lane: std::rc::Rc<std::cell::Cell<Option<usize>>>,
    reader: [std::rc::Rc<std::cell::Cell<Option<ReaderPosition>>>; 2],
    clocks: [Option<Instant>; 4],
    redraw: Instant,
    pub(super) show_private: bool,
    pub(super) show_question: bool,
    pub(super) policy: Option<Box<protocol::SubscriptionPolicy>>,
}

impl Comparison {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            shares: [1.; 4],
            drag: None,
            answers: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            nodes: Default::default(),
            reveal_lane: Default::default(),
            reader: Default::default(),
            cancel_retry: cx.focus_handle().tab_stop(true),
            handles: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            clocks: [None; 4],
            redraw: Instant::now(),
            show_private: false,
            show_question: false,
            policy: None,
        }
    }

    pub(super) fn answer_node(&self, lane: usize, turn: i64) -> (&'static str, usize) {
        let generation = self.nodes[lane].mount(turn);
        (
            "answer-reader",
            generation.wrapping_mul(self.nodes.len()).wrapping_add(lane),
        )
    }

    pub(super) fn reset(&mut self) {
        self.shares = [1.; 4];
        self.drag = None;
    }
    pub(super) fn start(&mut self, turns: &[Turn]) {
        self.clocks = [None; 4];
        let now = Instant::now();
        for turn in turns.iter().filter(|t| t.state == "streaming") {
            self.clocks[turn.lane] = Some(now);
        }
    }

    pub(super) fn dequeue(&mut self, previous: &[usize], waiting: &[usize]) {
        for &i in previous {
            if !waiting.contains(&i) && self.clocks[i].is_some() {
                self.clocks[i] = Some(Instant::now());
            }
        }
    }

    pub(super) fn settle(&mut self, i: usize) -> Option<i64> {
        self.clocks[i]
            .take()
            .map(|start| start.elapsed().as_nanos() as i64)
    }

    pub(super) fn tick(&mut self) -> bool {
        if self.clocks.iter().any(Option::is_some)
            && self.redraw.elapsed() >= Duration::from_millis(200)
        {
            self.redraw = Instant::now();
            return true;
        }
        false
    }

    pub(super) fn time(&self, turn: &Turn, queued: bool) -> Option<String> {
        if turn.state == "streaming" {
            let secs = self.clocks[turn.lane]?.elapsed().as_secs_f32();
            return Some(if queued {
                format!("Wait {secs:.1}s")
            } else {
                format!("{secs:.1}s")
            });
        }
        turn.duration_ns.filter(|&ns| ns >= 0).map(|ns| {
            if ns < 1_000_000 {
                "<1 ms".into()
            } else if ns < 1_000_000_000 {
                format!("{} ms", ns / 1_000_000)
            } else {
                format!("{:.1} s", ns as f64 / 1e9)
            }
        })
    }

    pub(super) fn allowance(&self, i: usize) -> (String, Tone) {
        let Some(p) = &self.policy else {
            return ("Subscription · Limits unknown".into(), MUTED);
        };
        let reserve = p.settings.reserve_pct;
        let cap = p.settings.daily[i];
        let used = p.starts[i];
        let warning = Tone::Warm;
        if p.blocked[i] {
            return ("Paused · Check billing".into(), warning);
        }
        if cap == Some(0) {
            return ("Paused · Daily cap 0".into(), warning);
        }
        if let Some(max) = cap
            && used >= max
        {
            return (format!("Daily cap reached · {used}/{max}"), warning);
        }
        if reserve > 0 && protocol::NATIVE[i] == Origin::ClaudeCode {
            return (
                format!("Blocked · Cannot verify {reserve}% reserve"),
                warning,
            );
        }
        // A started event precedes admission. Never present its counts as settled.
        let prior = if self.clocks.iter().any(Option::is_some) {
            "prior "
        } else {
            ""
        };
        let mut text = match cap {
            Some(max) => format!("Subscription · {used}/{max} {prior}starts"),
            None => format!(
                "Subscription · {used} {prior}{}",
                if used == 1 { "start" } else { "starts" }
            ),
        };
        if reserve > 0 {
            text.push_str(&format!(" · {reserve}% reserve"));
        }
        (text, MUTED)
    }
}

impl Desktop {
    pub(crate) fn finish_answer_frame(&self) {
        for node in &self.local.comparison.nodes {
            node.finish_frame();
        }
    }

    fn grid(&self, window: &Window, n: usize) -> Grid {
        let width = f32::from(window.viewport_size().width) - f32::from(self.side(window));
        if self.local.second.is_some() && !self.local.unified() {
            Grid::local(width - 40.)
        } else {
            Grid::new((width - 40.).min(1360.), n)
        }
    }

    pub(super) fn can_resize(&self, w: &Window, n: usize) -> bool {
        self.grid(w, n).across > 1
    }
    pub(crate) fn comparison_shortcut(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let l = &self.local;
        let local_pair = l.second.is_some() && !l.unified();
        let local_reader = !l.unified() && l.model.is_some();
        let role_reader = l.thread().is_some_and(|t| t.role_run);
        if (!l.live() && !local_reader && !role_reader)
            || l.review.visible()
            || l.edit.is_some()
            || l.difference.is_some()
            || l.retry.is_some()
            || l.confirm
            || l.form.is_some()
            || l.snapshot.is_some()
        {
            return false;
        }
        let key = &e.keystroke;
        if l.live()
            && l.thread().is_some_and(|t| !t.role_run)
            && key.modifiers.alt
            && !key.modifiers.control
            && !key.modifiers.platform
            && !l.busy()
            && let Some(i) = ["1", "2", "3", "4"].iter().position(|&s| key.key == s)
            && l.turns.get(i).is_some_and(|t| t.state == "complete")
        {
            self.local_action(LocalAction::Follow(i), window, cx);
            return true;
        }
        let n = if local_pair {
            2
        } else if local_reader {
            1
        } else {
            l.turns.len().min(4)
        };
        if key.key == "f10" && key.modifiers == Default::default() && l.can_collect() {
            self.local_action(LocalAction::Develop(DevAction::Collect), window, cx);
            return true;
        }
        if key.key == "f8"
            && key.modifiers == Default::default()
            && (l.live() || role_reader || (local_reader && l.files.is_empty()))
            && !l.busy()
            && l.following.is_none()
            && let Some(i) = l
                .comparison
                .answers
                .iter()
                .take(n)
                .position(|h| h.is_focused(window))
            && let Some(t) = l
                .turns
                .iter()
                .rev()
                .find(|t| t.lane == i)
                .filter(|t| t.state == "complete")
        {
            self.local_action(LocalAction::Develop(DevAction::FromChat(t.id)), window, cx);
            return true;
        }
        if key.key == "f7" && n > 0 && !l.turns.is_empty() && l.following.is_none() {
            let items = &l.comparison.answers[..n];
            let current = items.iter().position(|h| h.is_focused(window));
            let next = if key.modifiers.shift {
                (current.unwrap_or(0) + n - 1) % n
            } else {
                current.map_or(0, |i| (i + 1) % n)
            };
            items[next].focus(window, cx);
            if local_reader {
                l.comparison.reveal_lane.set(Some(next));
            }
            self.local.clear_passage();
            cx.notify();
            return true;
        }
        if key.key != "f6" || n < 2 || l.following.is_some() {
            return false;
        }
        let grid = self.grid(window, n);
        if grid.across < 2 {
            return false;
        }
        let handles = &l.comparison.handles;
        let visible = (0..n - 1)
            .filter(|i| (i + 1) % grid.across != 0)
            .collect::<Vec<_>>();
        let current = visible.iter().position(|&i| handles[i].is_focused(window));
        let next = if key.modifiers.shift {
            (current.unwrap_or(0) + visible.len() - 1) % visible.len()
        } else {
            current.map_or(0, |index| (index + 1) % visible.len())
        };
        handles[visible[next]].focus(window, cx);
        true
    }

    pub(super) fn read_local_answer(
        &self,
        lane: usize,
        title: Div,
        model: &str,
        t: &Turn,
        status: &str,
    ) -> Div {
        let focus = self.local.comparison.answers[lane].clone();
        let letter = if lane == 0 { "A" } else { "B" };
        let answer = if t.state == "streaming" {
            "Answer in progress."
        } else {
            &t.answer
        };
        let problem = t.problem.as_deref().unwrap_or_default();
        let spoken = format!(
            "Latest answer {letter}. {model}. {status}. {problem} {answer} Control A to select the entire reply, Control C to copy."
        );
        col().child(
            title
                .id(self.local.comparison.answer_node(lane, t.id))
                .track_focus(&focus)
                .role(Role::Group)
                .aria_label(spoken)
                .aria_keyshortcuts("F7")
                .focus_visible(|d| d.bg(rgb(Tone::AccentSoft))),
        )
    }

    pub(super) fn reveal_local_answer(&self, lane: usize, card: Div) -> Div {
        let reveal = self.local.comparison.reveal_lane.clone();
        let focus = self.local.comparison.answers[lane].clone();
        let scroll = self.local.scroll.clone();
        let position = self.local.comparison.reader[lane].clone();
        card.on_children_prepainted(move |items, window, _| {
            if !focus.is_focused(window) {
                position.set(None);
                return;
            }
            let [title, answer, ..] = items.as_slice() else {
                return;
            };
            let prior = scroll.offset();
            let here = ReaderPosition {
                viewport: window.viewport_size(),
                top: title.top() - prior.y,
            };
            let previous = position.replace(Some(here));
            if reveal.get() == Some(lane) || previous.is_none_or(|p| p.viewport != here.viewport) {
                reveal.set(None);
                reviews::reveal(
                    &scroll,
                    &focus,
                    title.top() - px(16.),
                    answer.bottom() + px(16.),
                    true,
                    window,
                );
            } else if let Some(previous) = previous {
                // On stacked displays the first lane can grow above the
                // second. Offset only that growth, never a manual scroll.
                let dy = here.top - previous.top;
                if dy.abs() > px(1.) {
                    let scroll = scroll.clone();
                    let focus = focus.clone();
                    window.on_next_frame(move |window, _| {
                        if focus.is_focused(window) && scroll.offset() == prior {
                            let mut adjusted = prior;
                            adjusted.y = (adjusted.y - dy).clamp(-scroll.max_offset().y, px(0.));
                            scroll.set_offset(adjusted);
                            window.refresh();
                        }
                    });
                }
            }
        })
    }

    fn divider(&self, i: usize, grid: Grid, cx: &Context<Self>) -> Stateful<Div> {
        let left = MouseButton::Left;
        let state = &self.local.comparison;
        let dragging = state.drag.is_some_and(|d| d.index == i);
        div()
            .id(("comparison-divider", i))
            .track_focus(&state.handles[i])
            .role(Role::Splitter)
            .aria_keyshortcuts("F6")
            .aria_value(format!(
                "{:.0} pixels wide",
                grid.widths(state.shares, i / grid.across * grid.across)[i]
            ))
            .aria_label(format!(
                "Resize columns {} and {}. Left or right arrow to adjust. Home to reset.",
                i + 1,
                i + 2
            ))
            .w(px(grid.gap))
            .flex_none()
            .flex()
            .justify_center()
            .pt(px(48.))
            .cursor(gpui::CursorStyle::ResizeColumn)
            .rounded(theme::corner(1.))
            .hover(|d| d.bg(rgb(Tone::Hover)))
            .focus_visible(|d| d.bg(rgb(Tone::AccentSoft)))
            .when(dragging, |d| d.bg(rgb(ACCENT_SOFT)))
            .child(
                div()
                    .w(px(3.))
                    .h(px(46.))
                    .rounded(theme::corner(1.))
                    .bg(rgb(if dragging { ACCENT } else { Tone::Faint })),
            )
            .on_mouse_down(
                left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    let state = &mut this.local.comparison;
                    state.handles[i].focus(window, cx);
                    if e.click_count >= 2 {
                        state.shares = [1.; 4];
                        state.drag = None;
                    } else {
                        state.drag = Some(Drag {
                            grid,
                            index: i,
                            x: e.position.x.into(),
                            before: state.shares,
                        });
                    }
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(move |this, e: &KeyDownEvent, window, cx| {
                let state = &mut this.local.comparison;
                match e.keystroke.key.as_str() {
                    "left" => state.shares = grid.moved(state.shares, i, -STEP),
                    "right" => state.shares = grid.moved(state.shares, i, STEP),
                    "home" => state.shares = [1.; 4],
                    _ => return,
                }
                window.prevent_default();
                cx.stop_propagation();
                cx.notify();
            }))
    }

    pub(super) fn comparison_columns(
        &self,
        window: &Window,
        cx: &Context<Self>,
        cards: Vec<Div>,
    ) -> Div {
        let grid = self.grid(window, cards.len());
        if grid.across == 1 {
            return col().gap_3().children(cards);
        }
        let mut body = col().gap_3();
        let mut line = div();
        let mut widths = [0.; 4];
        for (i, card) in cards.into_iter().enumerate() {
            if i % grid.across == 0 {
                widths = grid.widths(self.local.comparison.shares, i);
                line = div().flex().flex_row().w_full();
            } else {
                line = line.child(self.divider(i - 1, grid, cx));
            }
            // Put flex weights on an unpadded wrapper so pointer motion is 1:1.
            line = line.child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .flex_grow(widths[i])
                    .child(card.flex_1().min_w_0()),
            );
            if (i + 1) % grid.across == 0 {
                body = body.child(line);
                line = div();
            }
        }
        body.on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
            let Some(d) = this.local.comparison.drag else {
                return;
            };
            if event.pressed_button != Some(MouseButton::Left)
                || d.grid != this.grid(window, this.local.turns.len())
            {
                this.local.comparison.drag = None;
            } else {
                this.local.comparison.shares =
                    d.grid
                        .moved(d.before, d.index, f32::from(event.position.x) - d.x);
            }
            cx.notify();
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(Self::release_divider))
        .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release_divider))
    }

    fn release_divider(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.local.comparison.drag.take().is_some() {
            cx.notify()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_keeps_stream_identity_until_a_different_turn_or_remount() {
        let node = ReaderNode::default();
        let start = node.mount(7);
        node.finish_frame();
        assert_eq!(start, node.mount(7));
        node.finish_frame();
        let second = node.mount(8);
        assert_ne!(start, second);
        node.finish_frame();
        node.finish_frame();
        assert_ne!(second, node.mount(8));
    }

    #[test]
    fn dividers_move_only_the_adjacent_pair_and_keep_minimum_widths() {
        let g = Grid::new(1168., 4);
        let start = g.widths([1.; 4], 0);
        assert_eq!(start, [283.; 4]);
        let moved = g.moved([1.; 4], 1, STEP);
        assert_eq!(g.widths(moved, 0), [283., 315., 251., 283.]);
        let mut shares = moved;
        for i in [0, 1, 2, 2, 1, 0] {
            for dx in [-5000., 5000.] {
                shares = g.moved(shares, i, dx);
                let widths = g.widths(shares, 0);
                assert!(widths.iter().all(|&w| w >= MIN));
                assert!((widths.iter().sum::<f32>() - g.available).abs() < 0.01);
            }
        }
    }

    #[test]
    fn local_pair_keeps_room_for_editing_and_reflows_on_resize() {
        assert_eq!(Grid::local(740.).across, 1);
        let g = Grid::local(1870.);
        assert_eq!(g.widths([1.; 4], 0), [552., 552., 0., 0.]);
        let moved = g.moved([1.; 4], 0, STEP);
        assert_eq!(g.widths(moved, 0), [584., 520., 0., 0.]);
        let narrow = Grid::local(751.);
        let sizes = narrow.widths(g.moved(moved, 0, 5000.), 0);
        assert!(sizes[1] >= 300. && sizes[0] + sizes[1] <= 735.01);
    }

    #[test]
    fn reflow_preserves_untouched_pair_and_total_width() {
        let g = Grid::new(720., 4);
        assert_eq!(g.across, 2);
        assert_eq!(Grid::new(490., 4).across, 1);
        assert_eq!(Grid::new(720., 3).across, 1);
        assert_eq!(Grid::new(800., 3).across, 3);
        let shares = g.moved([1.; 4], 2, -STEP);
        assert_eq!(g.widths(shares, 0), [354., 354., 0., 0.]);
        assert_eq!(g.widths(shares, 2), [0., 0., 322., 386.]);
        assert_eq!(Grid::new(1168., 4).widths(shares, 0)[0], 283.);
    }
}
