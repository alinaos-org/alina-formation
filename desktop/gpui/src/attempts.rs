//! Read-only comparison of two saved attempts, computed once per selection.
use super::*;
use Action::Chat;
use gpui::{HighlightStyle, StyledText};
use protocol::Attempt;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

const CORAL: Tone = Tone::Bad;
const MAX_CELLS: usize = 1_000_000;
type Spans = Vec<Range<usize>>;

pub(super) struct Difference {
    turns: [i64; 2],
    answers: [String; 2],
    spans: [Spans; 2],
    coarse: bool,
}

fn tokens(text: &str) -> Vec<(usize, &str)> {
    text.split_word_bound_indices().collect()
}

impl Difference {
    pub(super) fn new(turns: [i64; 2], answers: [String; 2]) -> Self {
        let a = tokens(&answers[0]);
        let b = tokens(&answers[1]);
        let (mut start, mut end_a, mut end_b) = (0, a.len(), b.len());
        while start < end_a.min(end_b) && a[start].1 == b[start].1 {
            start += 1;
        }
        while end_a > start && end_b > start && a[end_a - 1].1 == b[end_b - 1].1 {
            end_a -= 1;
            end_b -= 1;
        }
        let (left, right) = (&a[start..end_a], &b[start..end_b]);
        let (m, n) = (left.len(), right.len());
        let coarse = (m + 1).saturating_mul(n + 1) > MAX_CELLS;
        let mut changed = [vec![true; m], vec![true; n]];
        // Bound both CPU and memory for unrelated long answers. A large edit
        // becomes one block between the common prefix and suffix.
        if !coarse && m > 0 && n > 0 {
            let stride = n + 1;
            let mut lcs = vec![0u16; (m + 1) * stride];
            for i in (0..m).rev() {
                for j in (0..n).rev() {
                    let k = i * stride + j;
                    lcs[k] = if left[i].1 == right[j].1 {
                        1 + lcs[k + stride + 1]
                    } else {
                        lcs[k + stride].max(lcs[k + 1])
                    };
                }
            }
            let (mut i, mut j) = (0, 0);
            while i < m && j < n {
                let k = i * stride + j;
                if left[i].1 == right[j].1 {
                    changed[0][i] = false;
                    changed[1][j] = false;
                    i += 1;
                    j += 1;
                } else if lcs[k + stride] >= lcs[k + 1] {
                    i += 1;
                } else {
                    j += 1;
                }
            }
        }
        let spans = std::array::from_fn(|side| {
            let mut result: Spans = vec![];
            for (&(offset, word), &edit) in [left, right][side].iter().zip(&changed[side]) {
                if !edit {
                    continue;
                }
                let end = offset + word.len();
                if let Some(prev) = result.last_mut()
                    && prev.end == offset
                {
                    prev.end = end;
                } else {
                    result.push(offset..end);
                }
            }
            result
        });
        Self {
            turns,
            answers,
            spans,
            coarse,
        }
    }

    fn pane(&self, side: usize, a: &Attempt) -> Div {
        let (color, background, legend) = if side == 0 {
            (CORAL, Tone::BadSoft, "Removed")
        } else {
            (GOOD, Tone::GoodSoft, "Added")
        };
        let text = &self.answers[side];
        let changed = &self.spans[side];
        let title = if a.number == 1 {
            "Original answer".to_string()
        } else {
            format!("Attempt {}", a.number)
        };
        let mut pane = card()
            .p_5()
            .gap_3()
            .child(
                row()
                    .flex_wrap()
                    .child(heading(title, 18.))
                    .child(spacer())
                    .child(tag(
                        if changed.is_empty() {
                            "No edits"
                        } else {
                            legend
                        },
                        color,
                    )),
            )
            .child(label(&a.model, 14., INK))
            .child(
                row()
                    .flex_wrap()
                    .child(label(&a.started, 13., MUTED))
                    .child(spacer())
                    .child(state(a)),
            )
            .child(separator());
        if text.is_empty() {
            pane = pane.child(label("No answer text was received.", 15., MUTED));
        } else {
            let marked = StyledText::new(text.clone()).with_highlights(
                changed.iter().cloned().map(|span| {
                    (
                        span,
                        HighlightStyle {
                            background_color: Some(rgb(background).into()),
                            color: Some(rgb(color).into()),
                            ..Default::default()
                        },
                    )
                }),
            );
            pane = pane.child(
                div()
                    .text_size(theme::text(16.))
                    .line_height(px(26.))
                    .text_color(rgb(INK))
                    .child(marked),
            );
        }
        pane
    }
}

fn state(a: &Attempt) -> Div {
    let (text, color) = match a.state.as_str() {
        "complete" => ("Complete", GOOD),
        "length" => ("Length limit", CORAL),
        _ => ("Interrupted", CORAL),
    };
    tag(text, color)
}

impl Desktop {
    pub(super) fn attempt_view(
        &self,
        diff: &Difference,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let l = &self.local;
        let back = self.button(
            cx,
            "back-attempts",
            "‹   Back to answers",
            false,
            Chat(LocalAction::Cancel),
        );
        let find = |turn| l.attempts.iter().find(|a| a.turn == turn);
        let [Some(left), Some(right)] = diff.turns.map(find) else {
            return col().child(back).child(label(
                "Reopen this chat to refresh its history.",
                14.,
                MUTED,
            ));
        };
        let title = format!("{}  ·  Retry history", left.origin.label());
        let mut body = col()
            .gap_4()
            .child(
                row()
                    .flex_wrap()
                    .child(heading(title, 24.))
                    .child(spacer())
                    .child(back),
            )
            .child(label(&l.turns[0].prompt, 16., INK));
        let versions: Vec<_> = l
            .attempts
            .iter()
            .filter(|a| a.origin == left.origin)
            .collect();
        let mut history = card().p_4().gap_2().child(
            row()
                .flex_wrap()
                .child(heading("Saved attempts", 17.))
                .child(spacer())
                .child(label("Start times in local time", 13., MUTED)),
        );
        for v in &versions {
            let current = l
                .thread()
                .is_some_and(|t| t.sources.iter().any(|s| s.turn == v.turn));
            let mut line = row()
                .flex_wrap()
                .child(heading(format!("#{}", v.number), 15.).w(px(40.)))
                .child(label(&v.started, 14., INK))
                .child(state(v))
                .when_some(v.duration_ns, |r, ns| {
                    r.child(label(format!("{:.1} s", ns as f64 / 1e9), 13., MUTED))
                })
                .when(current, |r| r.child(tag("In this chat", Tone::Info)))
                .child(spacer());
            if versions.len() > 2 {
                if v.number < right.number {
                    line = line.child(self.button(
                        cx,
                        format!("earlier-{}", v.turn),
                        "Earlier",
                        v.turn == left.turn,
                        Chat(LocalAction::CompareAttempts([v.turn, right.turn])),
                    ));
                }
                if v.number > left.number {
                    line = line.child(self.button(
                        cx,
                        format!("later-{}", v.turn),
                        "Later",
                        v.turn == right.turn,
                        Chat(LocalAction::CompareAttempts([left.turn, v.turn])),
                    ));
                }
            }
            if Some(v.chat) != l.id {
                line = line.child(self.button(
                    cx,
                    format!("open-attempt-{}", v.turn),
                    format!("Open chat {}", v.chat),
                    false,
                    Chat(LocalAction::Open(v.chat)),
                ));
            }
            history = history.child(separator()).child(line);
        }
        body = body.child(history);
        if diff.answers[0] == diff.answers[1] {
            body = body.child(label("The saved text is identical.", 14., MUTED));
        } else if diff.coarse {
            body = body.child(label(
                "Large edit · Highlighting the changed block between matching sections.",
                14.,
                MUTED,
            ));
        }
        body.child(self.columns(window, vec![diff.pane(0, left), diff.pane(1, right)]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn compare(a: &str, b: &str) -> Difference {
        Difference::new([1, 2], [a.into(), b.into()])
    }
    #[test]
    fn unicode_and_repeated_context_preserve_byte_boundaries() {
        let d = compare(
            "Keep café ☕. Keep the old draft.",
            "Keep café 🌿. Keep the new draft.",
        );
        let edits = |i: usize| {
            d.spans[i]
                .iter()
                .map(|span| &d.answers[i][span.clone()])
                .collect::<Vec<_>>()
        };
        assert_eq!(edits(0), ["☕", "old"]);
        assert_eq!(edits(1), ["🌿", "new"]);
        assert!(!d.coarse);
    }
    #[test]
    fn identical_empty_partial_and_whitespace() {
        assert_eq!(compare("same", "same").spans, [Spans::new(), Spans::new()]);
        let empty = compare("", "answer");
        assert!(empty.spans[0].is_empty());
        assert_eq!(empty.spans[1].first(), Some(&(0..6)));
        let partial = compare("One", "One more");
        assert!(partial.spans[0].is_empty());
        assert_eq!(partial.spans[1].first(), Some(&(3..8)));
        assert_ne!(compare("a b", "a  b").spans, [Spans::new(), Spans::new()]);
    }
    #[test]
    fn large_rewrite_collapses_to_a_bounded_block() {
        let d = compare(
            &format!("Start {}end", "a ".repeat(8000)),
            &format!("Start {}end", "b ".repeat(8000)),
        );
        assert!(d.coarse);
        for (i, spans) in d.spans.iter().enumerate() {
            assert_eq!(spans.len(), 1);
            assert_eq!(&d.answers[i][..spans[0].start], "Start ");
            assert_eq!(&d.answers[i][spans[0].end..], " end");
        }
    }
}
