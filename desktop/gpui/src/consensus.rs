//! Local, operator-reviewed points. Shared words only suggest passages to read.
use super::*;
use protocol::{Deliberation, Issue, Point, Position, Stance};
use std::collections::BTreeMap;
use three::{COLORS, excerpt, source_header};

#[derive(Clone, Copy)]
pub enum BoardAction {
    Add(Option<usize>),
    Inspect(usize),
    Back,
    Apply,
    Remove,
    Kind(Issue),
    Mark(usize, Stance),
    Step(usize, bool),
    Resolved,
    Source(usize),
}

pub(super) struct Board {
    notes: Deliberation,
    priorities: Entity<Editor>,
    topics: Vec<String>,
    pub(super) active: Option<PointEditor>,
}

pub(super) struct PointEditor {
    index: usize,
    claim: Entity<Editor>,
    kind: Issue,
    check: Entity<Editor>,
    resolved: bool,
    lanes: Vec<Lane>,
    source: Option<usize>,
}

struct Lane {
    stance: Option<Stance>,
    quote: Entity<Editor>,
    line: usize,
    start: usize,
}

fn words(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| (4..=28).contains(&w.chars().count()))
        .map(str::to_lowercase)
}

// A word counts once per completed answer regardless of repetition.
fn topics(turns: &[Turn]) -> Vec<String> {
    let mut hits = BTreeMap::new();
    for t in turns.iter().filter(|t| t.state == "complete") {
        for word in words(&t.answer).take(4096) {
            if !matches!(
                word.as_str(),
                "this"
                    | "that"
                    | "with"
                    | "from"
                    | "into"
                    | "also"
                    | "when"
                    | "what"
                    | "then"
                    | "their"
                    | "each"
                    | "which"
                    | "should"
                    | "model"
                    | "models"
                    | "your"
                    | "have"
                    | "will"
                    | "only"
                    | "they"
                    | "would"
                    | "more"
                    | "than"
                    | "before"
                    | "after"
                    | "about"
                    | "these"
                    | "were"
                    | "them"
                    | "other"
                    | "make"
                    | "using"
            ) {
                *hits.entry(word).or_insert(0u8) |= 1 << t.lane;
            }
        }
    }
    let mut ranked: Vec<_> = hits
        .into_iter()
        .filter(|(_, bits)| bits.count_ones() > 1)
        .collect();
    ranked.sort_by_key(|(_, bits)| std::cmp::Reverse(bits.count_ones()));
    ranked.into_iter().take(6).map(|(w, _)| w).collect()
}

fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(move |s| (s.as_ptr() as usize - text.as_ptr() as usize, s))
}

impl Board {
    pub(super) fn new(
        saved: Option<&Deliberation>,
        turns: &[Turn],
        cx: &mut Context<Desktop>,
    ) -> Self {
        let notes = saved.cloned().unwrap_or_default();
        Self {
            priorities: editor(
                cx,
                "What matters most? Include constraints, risk and tradeoffs.",
                2,
                1000,
                &notes.priorities,
            ),
            notes,
            active: None,
            topics: topics(turns),
        }
    }

    pub(super) fn apply(
        &mut self,
        action: BoardAction,
        turns: &[Turn],
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) -> Result<bool, &'static str> {
        use BoardAction::*;
        if matches!(action, Add(_) | Inspect(_)) {
            if self.active.is_some() {
                return Ok(false);
            }
            let index = if let Inspect(i) = action {
                i
            } else {
                self.notes.points.len()
            };
            if index >= 16 {
                return Err("Keep up to 16 points in this comparison.");
            }
            let point = self.notes.points.get(index);
            let topic = if let Add(Some(i)) = action {
                self.topics.get(i)
            } else {
                None
            };
            let claim = editor(
                cx,
                "Describe one claim or choice to compare",
                2,
                240,
                point.map_or("", |p| &p.claim),
            );
            let check = editor(
                cx,
                "What should you verify, clarify or try next?",
                2,
                500,
                point.map_or("", |p| &p.check),
            );
            let lanes = turns
                .iter()
                .map(|t| {
                    let prior = point.and_then(|p| p.positions.iter().find(|p| p.turn == t.id));
                    let matching = lines(&t.answer).enumerate().find(|(_, (start, s))| {
                        if let Some(p) = prior {
                            (*start..*start + s.len()).contains(&p.start_byte)
                        } else {
                            topic.is_some_and(|w| words(s).any(|word| word == *w))
                        }
                    });
                    let hit = matching.is_some() && topic.is_some() && t.state == "complete";
                    let (line, (start, s)) = matching
                        .unwrap_or_else(|| (0, lines(&t.answer).next().unwrap_or_default()));
                    let text = prior.and_then(|p| p.excerpt(turns)).unwrap_or(s);
                    Lane {
                        line,
                        start: prior.map_or(start, |p| p.start_byte),
                        stance: prior.map(|p| p.stance).or(hit.then_some(Stance::Context)),
                        quote: editor(cx, "One exact excerpt", 5, 65536, text),
                    }
                })
                .collect();
            if point.is_none() {
                claim.read(cx).focus.clone().focus(window, cx);
            }
            self.active = Some(PointEditor {
                index,
                claim,
                check,
                lanes,
                kind: point.map_or(Issue::Approach, |p| p.kind),
                resolved: point.is_some_and(|p| p.resolved),
                source: None,
            });
            return Ok(true);
        }
        let Some(d) = &mut self.active else {
            return Ok(false);
        };
        match action {
            Back => self.active = None,
            Remove => {
                if d.index < self.notes.points.len() {
                    self.notes.points.remove(d.index);
                }
                self.active = None;
            }
            Apply => {
                let p = d.read(turns, cx)?;
                if d.index == self.notes.points.len() {
                    self.notes.points.push(p);
                } else {
                    self.notes.points[d.index] = p;
                }
                self.active = None;
            }
            Kind(kind) => d.kind = kind,
            Resolved => d.resolved = !d.resolved,
            Source(i) => d.source = if d.source == Some(i) { None } else { Some(i) },
            Mark(i, s) => {
                let current = &mut d.lanes[i].stance;
                *current = (*current != Some(s)).then_some(s);
            }
            Step(i, next) => {
                let lane = &mut d.lanes[i];
                let answer = &turns[i].answer;
                let n = lines(answer).count().max(1);
                lane.line = (lane.line + if next { 1 } else { n - 1 }) % n;
                if let Some((start, s)) = lines(answer).nth(lane.line) {
                    lane.start = start;
                    lane.quote.update(cx, |e, cx| e.set_excerpt(s, cx));
                }
            }
            _ => {}
        }
        Ok(self.active.is_none())
    }
    pub(super) fn snapshot(&self, turns: &[Turn], cx: &App) -> Result<Deliberation, &'static str> {
        let mut notes = self.notes.clone();
        notes.priorities = self.priorities.read(cx).value().to_owned();
        if let Some(d) = &self.active {
            let point = d.read(turns, cx)?;
            if d.index == notes.points.len() {
                notes.points.push(point);
            } else {
                notes.points[d.index] = point;
            }
        }
        Ok(notes)
    }
}

impl PointEditor {
    fn read(&self, turns: &[Turn], cx: &App) -> Result<Point, &'static str> {
        let mut positions = vec![];
        for (lane, t) in self.lanes.iter().zip(turns) {
            if let Some(stance) = lane.stance {
                let q = lane.quote.read(cx).value();
                let start = t
                    .answer
                    .get(lane.start..)
                    .and_then(|s| s.find(q))
                    .map(|n| lane.start + n)
                    .or_else(|| t.answer.find(q))
                    .filter(|_| !q.trim().is_empty())
                    .ok_or("Keep each marked excerpt exactly as it appears in the answer.")?;
                positions.push(Position {
                    turn: t.id,
                    stance,
                    start_byte: start,
                    end_byte: start + q.len(),
                });
            }
        }
        let claim = self.claim.read(cx).value().trim().to_owned();
        let check = self.check.read(cx).value().trim().to_owned();
        if claim.is_empty() || positions.is_empty() {
            return Err("Describe the point and mark at least one passage.");
        }
        if check.is_empty() && self.resolved {
            return Err("Describe what you checked first.");
        }
        Ok(Point {
            claim,
            kind: self.kind,
            positions,
            check,
            resolved: self.resolved,
        })
    }
}

fn act(a: BoardAction) -> Action {
    Chat(LocalAction::Review(ReviewAction::Board(a)))
}
fn color(s: Stance) -> Tone {
    match s {
        Stance::Supports => GOOD,
        Stance::Challenges => COLORS[2],
        Stance::Context => COLORS[1],
    }
}
fn status(point: &Point, total: usize) -> Div {
    let name = point.status(total);
    tag(
        name,
        match name {
            "Consensus" | "Shared view" => GOOD,
            "Disagreement" | "Challenged" => COLORS[2],
            _ => COLORS[1],
        },
    )
}

impl Desktop {
    pub(super) fn board_body(
        &self,
        b: &Board,
        body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        use BoardAction::*;
        let l = &self.local;
        let t = l.thread().unwrap();
        let different = l.turns.windows(2).any(|ts| ts[0].prompt != ts[1].prompt);
        let mut body = body.when(different, |body| {
            body.child(tag(
                "Questions differ · Check the original wording under each source",
                COLORS[2],
            ))
        });
        if let Some(d) = &b.active {
            let mut kinds = row()
                .flex_wrap()
                .child(heading("Compare one point", 19.))
                .child(spacer());
            for k in [
                Issue::Approach,
                Issue::Fact,
                Issue::Assumption,
                Issue::Priority,
            ] {
                kinds =
                    kinds.child(self.button(cx, k.label(), k.label(), d.kind == k, act(Kind(k))));
            }
            let mut cards = vec![];
            for (i, (lane, turn)) in d.lanes.iter().zip(&l.turns).enumerate() {
                let mut c = card()
                    .p_3()
                    .gap_2()
                    .child(source_header(turn.lane, &t.sources[turn.lane]));
                if turn.state != "complete" {
                    cards.push(c.child(label(
                        "Incomplete · unavailable as evidence",
                        14.,
                        COLORS[2],
                    )));
                    continue;
                }
                let n = lines(&turn.answer).count();
                let mut nav = row().flex_wrap();
                if n > 1 {
                    nav = nav
                        .child(self.button(
                            cx,
                            format!("prev-{i}"),
                            "‹",
                            false,
                            act(Step(i, false)),
                        ))
                        .child(label(format!("{} / {n}", lane.line + 1), 12., MUTED))
                        .child(self.button(
                            cx,
                            format!("next-{i}"),
                            "›",
                            false,
                            act(Step(i, true)),
                        ));
                }
                nav = nav.child(spacer()).child(self.button(
                    cx,
                    format!("source-{i}"),
                    "Source",
                    d.source == Some(i),
                    act(Source(i)),
                ));
                let mut stance = row().gap_1().flex_wrap();
                for s in [Stance::Supports, Stance::Challenges, Stance::Context] {
                    let active = lane.stance == Some(s);
                    stance = stance.child(
                        self.button(
                            cx,
                            format!("{}-{i}", s.label()),
                            s.label(),
                            active,
                            act(Mark(i, s)),
                        )
                        .px_1()
                        .text_size(theme::text(12.))
                        .when(active, |b| {
                            b.bg(rgb(Tone::Hover))
                                .text_color(rgb(color(s)))
                                .font_weight(FontWeight::BOLD)
                        }),
                    );
                }
                c = c
                    .child(nav)
                    .child(views::field(&lane.quote, window, cx))
                    .child(stance)
                    .when(d.source == Some(i), |c| {
                        c.child(separator())
                            .child(label(&turn.prompt, 13., MUTED))
                            .child(label(&turn.answer, 14., INK))
                    });
                cards.push(c);
            }
            return body.child(kinds).child(views::field(&d.claim,window,cx))
                .child(label("Choose an exact passage and mark its role. Click the same role to clear it. Context counts toward neither side.",14.,MUTED))
                .child(self.columns(window,cards))
                .child(row().child(heading("Next check",15.)).child(spacer()).child(self.button(cx,"resolved",if d.resolved{"✓  Checked"}else{"Mark checked"},d.resolved,act(Resolved))))
                .child(views::field(&d.check,window,cx))
                .child(row().flex_wrap().when(d.index<b.notes.points.len(),|r|r.child(self.button(cx,"remove-point","Remove point",false,act(Remove)).text_color(rgb(COLORS[2]))))
                   .child(spacer()).child(self.button(cx,"back","Discard point edits",false,act(Back)))
                   .child(self.primary(cx,"apply","Keep point",act(Apply))));
        }
        let open = b
            .notes
            .points
            .iter()
            .filter(|p| !p.resolved && !p.check.is_empty())
            .count();
        body = body
            .child(
                row()
                    .flex_wrap()
                    .child(heading("Consensus & disagreement", 24.))
                    .child(spacer())
                    .child(tag(
                        if open == 1 {
                            "1 open check".into()
                        } else {
                            format!("{open} open checks")
                        },
                        if open > 0 { COLORS[2] } else { ACCENT },
                    )),
            )
            .when(!b.notes.points.is_empty() && !different, |r| {
                r.child(label(excerpt(&l.turns[0].prompt, 240), 15., INK))
            })
            .child(heading("Priorities & constraints", 14.))
            .child(views::field(&b.priorities, window, cx));
        let mut tools = row()
            .flex_wrap()
            .child(heading("Points to review", 18.))
            .child(spacer());
        if b.notes.points.len() < 16 {
            tools = tools.child(self.button(cx, "add-point", "+  Add point", true, act(Add(None))));
        }
        body = body.child(tools);
        for (i, p) in b.notes.points.iter().enumerate() {
            let mut head = row()
                .flex_wrap()
                .child(status(p, l.turns.len()))
                .child(label(p.kind.label(), 13., MUTED))
                .child(spacer());
            for turn in &l.turns {
                if let Some(pos) = p.positions.iter().find(|s| s.turn == turn.id) {
                    head = head.child(tag(
                        format!("{}  {}", t.origin(turn.lane).label(), pos.stance.label()),
                        color(pos.stance),
                    ));
                }
            }
            head = head.child(self.button(
                cx,
                format!("inspect-{i}"),
                "Review  ›",
                false,
                act(Inspect(i)),
            ));
            body = body.child(
                card()
                    .px_4()
                    .py_2()
                    .gap_1()
                    .child(head)
                    .child(heading(&p.claim, 16.))
                    .when(!p.check.is_empty(), |c| {
                        c.child(label(
                            format!(
                                "{}   {}",
                                if p.resolved {
                                    "✓  Checked"
                                } else {
                                    "To verify"
                                },
                                p.check
                            ),
                            14.,
                            if p.resolved { GOOD } else { MUTED },
                        ))
                    })
                    .pb_3(),
            );
        }
        if !b.topics.is_empty() && b.notes.points.len() < 16 {
            let mut topics = row().flex_wrap().child(label("Shared words", 13., MUTED));
            for (i, w) in b.topics.iter().enumerate() {
                topics = topics.child(self.button(
                    cx,
                    format!("topic-{i}"),
                    w,
                    false,
                    act(Add(Some(i))),
                ));
            }
            body=body.child(topics).child(label("Choose a word to find matching passages. Review their meaning before marking agreement.",13.,MUTED));
        }
        if b.notes.points.is_empty() {
            body = body.child(self.three_cards(window, cx, true));
        }
        body.child(label(
            "Save your notes here. Attach them to a decision in the decision editor when ready.",
            13.,
            MUTED,
        ))
    }
}

impl Desktop {
    pub(super) fn notes_summary(&self, notes: &Deliberation) -> Div {
        let l = &self.local;
        let mut out = col().gap_2().child(label(&notes.priorities, 14., INK));
        for p in &notes.points {
            let mut c = card()
                .p_3()
                .gap_2()
                .child(row().child(status(p, l.turns.len())).child(label(
                    p.kind.label(),
                    13.,
                    MUTED,
                )))
                .child(heading(&p.claim, 16.));
            for pos in &p.positions {
                if let Some(q) = pos.excerpt(&l.turns) {
                    c = c.child(label(
                        format!("Turn {}  ·  {}   “{}”", pos.turn, pos.stance.label(), q),
                        14.,
                        color(pos.stance),
                    ));
                }
            }
            if !p.check.is_empty() {
                c = c.child(label(
                    format!(
                        "{}   {}",
                        if p.resolved { "Checked" } else { "To verify" },
                        p.check
                    ),
                    14.,
                    MUTED,
                ));
            }
            out = out.child(c);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn answer(lane: usize, text: &str, state: &str) -> Turn {
        Turn {
            id: lane as i64 + 1,
            lane,
            state: state.into(),
            answer: text.into(),
            prompt: String::new(),
            duration_ns: None,
            input_tokens: None,
            output_tokens: None,
            problem: None,
            serial: false,
            wait_ms: None,
        }
    }
    #[test]
    fn shared_words_use_distinct_complete_answers() {
        let ts = [
            answer(0, "Check evidence, evidence. Review risk.", "complete"),
            answer(1, "RISK varies.", "complete"),
            answer(2, "Check evidence.", "interrupted"),
        ];
        assert_eq!(topics(&ts), ["risk"]);
        let s = "  café\r\n\n   価値  \n  café";
        for (n, line) in lines(s) {
            assert!(s[n..].starts_with(line));
        }
        assert_eq!(lines(s).count(), 3);
    }
    #[test]
    fn silence_and_context_do_not_imply_agreement() {
        let mut p = Point {
            claim: "Claim".into(),
            kind: Issue::Fact,
            check: String::new(),
            resolved: false,
            positions: (0..4)
                .map(|turn| Position {
                    turn,
                    start_byte: 0,
                    end_byte: 1,
                    stance: Stance::Supports,
                })
                .collect(),
        };
        assert_eq!(p.status(4), "Consensus");
        p.positions[3].stance = Stance::Challenges;
        assert_eq!(p.status(4), "Disagreement");
        p.positions[3].stance = Stance::Context;
        assert_eq!(p.status(4), "Shared view");
        p.positions.truncate(1);
        assert_eq!(p.status(4), "One view");
        p.positions[0].stance = Stance::Context;
        assert_eq!(p.status(4), "Open question");
    }
}
