//! Choose one exact passage per completed reply. The selection is local
//! until the usual handoff review, disclosure and delivery checks.
use super::*;
use std::ops::Range;

const NAMES: [&str; 4] = [
    "Reply A passage",
    "Reply B passage",
    "Reply C passage",
    "Reply D passage",
];
pub(super) const LABELS: [&str; 4] = ["A", "B", "C", "D"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PassageAction {
    Open,
    Edit,
    Remove,
    Back,
    Focus(usize),
    Page(bool),
    Reset,
    Attach,
}

pub(super) struct Attached {
    pub preview: Box<ReviewPreview>,
    pub choice: PassageChoice,
}
pub(super) struct Selection {
    pub preview: Box<ReviewPreview>,
    pub entries: Vec<Section>,
    pub current: usize,
    pub editing: bool,
    pub role: usize,
}

pub(super) struct Section {
    pub editor: Entity<Editor>,
    pub ranges: Vec<Range<usize>>,
    pub page: usize,
}

// End near a natural boundary where possible, without introducing text.
// Every byte remains reachable, including non-Latin text and a long line.
fn split(text: &str) -> Vec<Range<usize>> {
    let mut start = 0;
    let mut ranges = vec![];
    while start < text.len() {
        let mut end = text.floor_char_boundary((start + 700).min(text.len()));
        if end < text.len() {
            let part = &text[start..end];
            if let Some(i) = part.rfind(char::is_whitespace).filter(|i| *i > 400) {
                end = start + i;
            }
        }
        if !text[start..end].trim().is_empty() {
            ranges.push(start..end);
        }
        start = end;
    }
    ranges
}
impl Selection {
    fn new(
        preview: Box<ReviewPreview>,
        existing: Option<&PassageChoice>,
        role: usize,
        cx: &mut Context<Desktop>,
    ) -> Option<Self> {
        if !(2..=4).contains(&preview.items.len()) {
            return None;
        }
        let mut entries = Vec::new();
        for (i, item) in preview.items.iter().enumerate() {
            let ranges = split(&item.answer);
            let quote = existing
                .and_then(|g| g.quotes.get(i))
                .map(|q| q.quote.as_str())
                .unwrap_or_else(|| ranges.first().map_or("", |r| &item.answer[r.clone()]));
            if quote.trim().is_empty() {
                return None;
            }
            let page = item
                .answer
                .find(quote)
                .and_then(|at| ranges.iter().position(|r| r.contains(&at)))
                .unwrap_or(0);
            let editor = input(NAMES[i], "Keep one continuous passage", 6, 3500, cx);
            editor.update(cx, |e, cx| e.set_excerpt(quote, cx));
            entries.push(Section {
                editor,
                ranges,
                page,
            });
        }
        Some(Self {
            preview,
            entries,
            current: 0,
            editing: existing.is_some(),
            role,
        })
    }

    pub(super) fn quote<'a>(&self, i: usize, cx: &'a App) -> Result<&'a str, &'static str> {
        let q = self.entries[i].editor.read(cx).value();
        field(q, 3500, false, true)?;
        if !self.preview.items[i].answer.contains(q) {
            return Err("Keep one continuous passage from this answer.");
        }
        Ok(q)
    }

    fn choice(&self, cx: &App) -> Result<PassageChoice, String> {
        let mut quotes = Vec::new();
        for (i, item) in self.preview.items.iter().enumerate() {
            let quote = self
                .quote(i, cx)
                .map_err(|reason| format!("Reply {}. {reason}", LABELS[i]))?;
            quotes.push(Prior {
                turn: item.source.turn,
                quote: quote.to_owned(),
            });
        }
        Ok(PassageChoice {
            comparison: self.preview.comparison,
            review_hash: self.preview.review_hash.clone(),
            accept_different: self.preview.different,
            quotes,
        })
    }

    pub(super) fn bytes(&self, cx: &App) -> usize {
        self.entries
            .iter()
            .map(|s| s.editor.read(cx).value().len())
            .sum()
    }

    fn page(&mut self, step: Option<bool>, cx: &mut Context<Desktop>) {
        let section = &mut self.entries[self.current];
        let next = match step {
            Some(true) => section.page + 1,
            Some(false) => match section.page.checked_sub(1) {
                Some(n) => n,
                None => return,
            },
            None => section.page,
        };
        let Some(range) = section.ranges.get(next) else {
            return;
        };
        let text = &self.preview.items[self.current].answer[range.clone()];
        section.page = next;
        section.editor.update(cx, |e, cx| e.set_excerpt(text, cx));
    }
}

impl Desk {
    pub(super) fn clear_passages(&mut self, thread: i64) -> bool {
        let uses = |review: &ReviewPreview| {
            review.comparison == Some(thread)
                || review.items.iter().any(|item| item.source.chat == thread)
        };
        if self.passages.as_ref().is_some_and(|g| uses(&g.preview))
            || self.selection.as_ref().is_some_and(|g| uses(&g.preview))
        {
            self.passages = None;
            self.selection = None;
            self.chosen = None;
            self.review = None;
            return true;
        }
        false
    }
}
impl Local {
    pub(in crate::local) fn can_collect(&self) -> bool {
        !self.busy()
            && !self.dev.active
            && self.following.is_none()
            && self.thread().is_some_and(|t| {
                (2..=4).contains(&t.sources.len())
                    && t.sources.len() == self.turns.len()
                    && self.turns.iter().all(|a| a.state == "complete")
                    && (t.role_run
                        || (t.live
                            && self.files.is_empty()
                            && t.sources.iter().all(|s| {
                                s.chat == t.id
                                    && matches!(
                                        s.origin,
                                        Origin::Codex | Origin::ClaudeCode | Origin::Gemini
                                    )
                            })))
            })
    }

    pub(super) fn passages_action(
        &mut self,
        a: PassageAction,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) -> Option<Command> {
        use PassageAction::*;
        let d = &mut self.dev;
        match a {
            Open if d.step == Step::Compare => {
                let p = d.replies.preview.as_ref()?;
                if p.different != d.replies.accepted {
                    self.notice = Some("Review the different inputs first. Ctrl E".into());
                    return None;
                }
                let role = d
                    .team
                    .members
                    .iter()
                    .position(|m| m.role.eq_ignore_ascii_case("Reviewer"))
                    .unwrap_or(d.role);
                d.selection = Some(Selection::new(p.clone(), None, role, cx)?);
                d.change(Step::Passages);
                d.focus_goal = true;
            }
            Edit if d.step == Step::Draft => {
                let g = d.passages.as_ref()?;
                d.selection = Some(Selection::new(
                    g.preview.clone(),
                    Some(&g.choice),
                    d.role,
                    cx,
                )?);
                d.change(Step::Passages);
                d.focus_goal = true;
            }
            Remove if d.step == Step::Draft => {
                d.passages = None;
            }
            _ if d.step != Step::Passages => {}
            Back => {
                let s = d.selection.take()?;
                if s.editing {
                    d.change(Step::Draft);
                } else {
                    d.change(Step::Compare);
                    d.replies.accepted = s.preview.different;
                    d.replies.preview = Some(s.preview);
                }
            }
            Focus(i) => {
                let s = d.selection.as_mut()?;
                let entry = s.entries.get(i)?;
                s.current = i;
                d.scroll.set_offset(Default::default());
                focus(&entry.editor, window, cx);
            }
            Page(_) | Reset => {
                let direction = if let Page(forward) = a {
                    Some(forward)
                } else {
                    None
                };
                let s = d.selection.as_mut()?;
                s.page(direction, cx);
                focus(&s.entries[s.current].editor, window, cx);
            }
            Attach => {
                let group = d.selection.as_ref()?;
                let choice = match group.choice(cx) {
                    Ok(c) => c,
                    Err(e) => {
                        self.notice = Some(e);
                        return None;
                    }
                };
                let s = d.selection.take()?;
                if !s.editing {
                    // The screen disclosed this replacement. Do not carry over
                    // old evidence or extra recipients into a new review.
                    d.prior = None;
                    put(&d.fields.quote, "", cx);
                    d.file = None;
                    d.proof = None;
                    d.proposal = None;
                    put(&d.fields.lines, "", cx);
                    d.records = Records::new(cx);
                    d.also.clear();
                    if d.role != s.role {
                        d.choose(s.role, cx);
                    }
                    if value(&d.fields.goal, cx).is_empty() {
                        put(
                            &d.fields.goal,
                            "Compare these passages. Explain where they agree, what they dispute and what remains uncertain. Propose a decision and a way to check it.",
                            cx,
                        );
                    }
                }
                self.plans = [None; 3];
                d.passages = Some(Attached {
                    preview: s.preview,
                    choice,
                });
                d.change(Step::Draft);
                self.notice=Some("Passages attached locally. Check the role, objective and recipient before sharing.".into());
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_sections_preserve_unicode_and_long_lines() {
        for text in [
            "東京📐".repeat(530),
            "words   and lines\n".repeat(291),
            "a".repeat(5001),
        ] {
            let r = split(&text);
            assert!(
                r.iter()
                    .all(|range| range.len() <= 700 && !range.is_empty())
            );
            assert_eq!(
                r.iter()
                    .map(|range| &text[range.clone()])
                    .collect::<String>(),
                text
            );
        }
    }
    #[test]
    fn blank_sections_never_become_an_automatic_choice() {
        let text = " ".repeat(1501) + "late words";
        let r = split(&text);
        assert_eq!(r.len(), 1);
        assert_eq!(text[r[0].clone()].trim(), "late words");
        assert!(split("").is_empty());
    }
    #[test]
    fn only_a_complete_answer_with_text_is_taken_for_the_next_handoff() {
        use crate::protocol::develop::{Answer, AnswerLink};
        let answer = |state: &str, text: &str| Answer {
            link: AnswerLink {
                turn: 1,
                thread: 2,
                title: "Title".into(),
                state: state.into(),
                model: "Model".into(),
            },
            task: None,
            text: text.into(),
            problem: None,
            brief: None,
            member: None,
            team_revision: None,
        };
        for (state, text) in [
            ("interrupted", "A partial reply"),
            ("failed", "A partial reply"),
            ("length", "A partial reply"),
            ("complete", ""),
            ("complete", " \n\t "),
        ] {
            let mut shown = Some(answer(state, text));
            assert!(super::super::take_attachable(&mut shown).is_none());
            let kept = shown
                .as_ref()
                .map(|a| (a.link.state.as_str(), a.text.as_str()));
            assert_eq!(kept, Some((state, text)));
        }
        let mut shown = Some(answer("complete", "A whole reply"));
        let taken = super::super::take_attachable(&mut shown);
        assert_eq!(taken.map(|a| a.text).as_deref(), Some("A whole reply"));
        assert!(shown.is_none());
        assert!(super::super::take_attachable(&mut shown).is_none());
    }
}
