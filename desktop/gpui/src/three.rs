//! Shared comparison cards for saved replies and live runs.
use super::*;
use ReviewAction as A;
use protocol::{Choice, Origin, Source};

pub(super) const COLORS: [Tone; 4] = [ACCENT, Tone::Info, Tone::Warm, Tone::Violet];
const LETTERS: [&str; 4] = ["A", "B", "C", "D"];
const PROVIDERS: [Origin; 5] = [
    Origin::Ollama,
    Origin::Codex,
    Origin::ClaudeCode,
    Origin::Chatgpt,
    Origin::Claude,
];

impl Origin {
    pub(in crate::local) fn label(self) -> &'static str {
        match self {
            Self::Ollama => "Ollama",
            Self::Gemini => "Gemini",
            Self::Codex => "Codex",
            Self::ClaudeCode => "Claude Code",
            Self::Chatgpt => "ChatGPT paste",
            Self::Claude => "Claude paste",
            Self::Manual => "Pasted reply",
        }
    }
}

pub(super) struct Selection {
    choices: Vec<Choice>,
    picks: [Option<usize>; 3],
    pub(super) active: Option<usize>,
    filter: Origin,
}

impl Selection {
    pub(super) fn new(choices: Vec<Choice>, previous: &[Source]) -> Self {
        let mut s = Self {
            choices,
            picks: [None; 3],
            active: None,
            filter: Origin::Ollama,
        };
        if previous.len() == 3 {
            for (i, src) in previous.iter().enumerate() {
                s.picks[i] = s.choices.iter().position(|c| c.source.turn == src.turn);
            }
            return s;
        }
        // Look for the newest local question with both native imports, even
        // when an unrelated local chat was added after the imports.
        let mut matches = std::collections::HashMap::<&str, [Option<usize>; 3]>::new();
        for (j, c) in s.choices.iter().enumerate() {
            if let Some(i) = PROVIDERS[..3].iter().position(|o| *o == c.source.origin) {
                matches.entry(&c.prompt).or_default()[i].get_or_insert(j);
            }
        }
        if let Some(picks) = matches
            .values()
            .filter(|p| p.iter().all(Option::is_some))
            .min_by_key(|p| p[0])
        {
            s.picks = *picks;
            return s;
        }
        // Otherwise show the best available matches with explicit confirmation.
        for (i, origin) in PROVIDERS[..3].iter().enumerate() {
            let mut candidates = s
                .choices
                .iter()
                .enumerate()
                .filter(|(_, c)| c.source.origin == *origin);
            s.picks[i] = candidates
                .clone()
                .find(|(_, c)| {
                    s.picks
                        .iter()
                        .flatten()
                        .any(|&j| s.choices[j].prompt == c.prompt)
                })
                .or_else(|| candidates.next())
                .map(|(j, _)| j);
        }
        for i in 0..3 {
            if s.picks[i].is_none() {
                s.picks[i] = (0..s.choices.len()).find(|&j| s.other_lane(i, j).is_none());
            }
        }
        s
    }

    fn other_lane(&self, lane: usize, index: usize) -> Option<usize> {
        self.picks.iter().enumerate().find_map(|(i, pick)| {
            let j = (*pick)?;
            (i != lane
                && self.choices[j]
                    .source
                    .same_model(&self.choices[index].source))
            .then_some(i)
        })
    }
    fn selected(&self) -> Option<[&Choice; 3]> {
        let [Some(a), Some(b), Some(c)] = self.picks else {
            return None;
        };
        Some([a, b, c].map(|i| &self.choices[i]))
    }
    fn different(&self) -> bool {
        self.selected()
            .is_some_and(|c| c[0].prompt != c[1].prompt || c[0].prompt != c[2].prompt)
    }
    pub(super) fn apply(&mut self, a: A, project: i64) -> Option<Command> {
        match a {
            A::Change(i) => {
                self.active = Some(i);
                self.filter = self.picks[i].map_or(PROVIDERS[i], |j| self.choices[j].source.origin);
            }
            A::Filter(provider) => self.filter = provider,
            A::Overview => self.active = None,
            A::Select(j) => {
                let i = self.active?;
                if let Some(other) = self.other_lane(i, j) {
                    if self.picks[other] != Some(j) {
                        return None;
                    }
                    self.picks.swap(i, other);
                } else {
                    self.picks[i] = Some(j);
                }
                self.active = None;
            }
            A::CreateThree if self.active.is_none() => {
                return Some(Command::SaveComparison {
                    project,
                    turns: self.selected()?.map(|c| c.source.turn),
                    allow_different_prompts: self.different(),
                });
            }
            _ => {}
        }
        None
    }
}

fn action(a: A) -> Action {
    Chat(LocalAction::Review(a))
}
pub(super) fn source_header(i: usize, source: &Source) -> Div {
    header(i, source, format!("Turn {}", source.turn))
}
fn header(i: usize, source: &Source, detail: String) -> Div {
    let name = &source.model.name;
    let model = if matches!(source.origin, Origin::Ollama | Origin::Manual) {
        name
    } else {
        name.split_once(" · ").map_or(name.as_str(), |(_, m)| m)
    };
    col()
        .gap_2()
        .child(
            row()
                .child(tag(LETTERS[i], COLORS[i]).font_weight(FontWeight::BOLD))
                .child(heading(source.origin.label(), 17.))
                .child(spacer())
                .child(label(detail, 12., MUTED).flex_shrink_0()),
        )
        .child(label(model, 14., COLORS[i]))
}
fn question_summary(prompt: &str, role_run: bool) -> String {
    if role_run
        && let Ok(value) = serde_json::from_str::<serde_json::Value>(prompt)
        && value["schema"] == "formation.handoff/1"
        && let Some(objective) = value["brief"]["objective"].as_str()
    {
        let role = value["member"]["role"].as_str().unwrap_or_default();
        let objective = objective.split_whitespace().collect::<Vec<_>>().join(" ");
        return excerpt(&format!("{role}   ·   {objective}"), 175);
    }
    let line = prompt
        .lines()
        .find(|s| !s.trim().is_empty())
        .unwrap_or_default();
    excerpt(line.trim(), 175)
}

pub(super) fn excerpt(text: &str, limit: usize) -> String {
    if let Some((end, _)) = text.char_indices().nth(limit) {
        format!("{}…", &text[..end])
    } else {
        text.to_owned()
    }
}

impl Desktop {
    pub(in crate::local) fn columns(&self, window: &Window, cards: Vec<Div>) -> Div {
        let width =
            window.viewport_size().width - self.side(window);
        if cards.len() == 4 && width < px(1000.) && width > px(580.) {
            let mut first = cards;
            let last = first.split_off(2);
            return col()
                .gap_3()
                .child(self.columns(window, first))
                .child(self.columns(window, last));
        }
        if width > px(if cards.len() == 2 { 580. } else { 830. }) {
            div()
                .flex()
                .flex_row()
                .w_full()
                .gap_3()
                .children(cards.into_iter().map(|c| c.flex_1().min_w_0()))
        } else {
            col().gap_3().children(cards)
        }
    }

    pub(super) fn choose_three(
        &self,
        s: &Selection,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        if let Some(i) = s.active {
            let mut tabs = row().flex_wrap();
            for o in PROVIDERS {
                let count = s.choices.iter().filter(|c| c.source.origin == o).count();
                tabs = tabs.child(self.button(
                    cx,
                    o.label(),
                    format!("{}  ·  {count}", o.label()),
                    s.filter == o,
                    action(A::Filter(o)),
                ));
            }
            body = body
                .child(
                    row()
                        .flex_wrap()
                        .child(heading(format!("Choose answer {}", LETTERS[i]), 23.))
                        .child(spacer())
                        .child(self.button(
                            cx,
                            "overview",
                            "Back to selection",
                            false,
                            action(A::Overview),
                        )),
                )
                .child(tabs)
                .child(separator());
            let mut empty = true;
            for (j, c) in s
                .choices
                .iter()
                .enumerate()
                .filter(|(_, c)| c.source.origin == s.filter)
            {
                empty = false;
                let mut line = row()
                    .flex_wrap()
                    .child(heading(&c.source.model.name, 15.))
                    .child(label(
                        format!("Chat {}   ·   Turn {}", c.source.chat, c.source.turn),
                        12.,
                        MUTED,
                    ))
                    .child(spacer());
                line = if s.other_lane(i, j).is_none() {
                    line.child(self.button(
                        cx,
                        format!("choose-{j}"),
                        if s.picks[i] == Some(j) {
                            "Selected"
                        } else {
                            "Choose answer"
                        },
                        true,
                        action(A::Select(j)),
                    ))
                } else if let Some(other) = s.picks.iter().position(|p| *p == Some(j)) {
                    line.child(self.button(
                        cx,
                        format!("swap-{j}"),
                        format!("Swap with {}", LETTERS[other]),
                        true,
                        action(A::Select(j)),
                    ))
                } else {
                    line.child(tag("Model already selected", MUTED))
                };
                body = body.child(
                    card()
                        .p_4()
                        .gap_2()
                        .child(line)
                        .child(label(&c.prompt, 15., INK))
                        .child(label(&c.excerpt, 14., MUTED)),
                );
            }
            if empty {
                body=body.child(label("No completed answers here. Save a local reply, then use Compare externally on that reply for a provider import.",15.,MUTED));
            }
            return body;
        }
        body=body.child(heading("Choose three answers",24.)).child(label("Pick a different model for each column. Saving creates an independent copy in this project. No requests are sent.",14.,MUTED));
        let mut cards = Vec::new();
        for (i, pick) in s.picks.iter().enumerate() {
            let mut view = card().p_4().gap_3();
            if let Some(j) = *pick {
                let c = &s.choices[j];
                view = view
                    .child(source_header(i, &c.source))
                    .child(separator())
                    .child(label(&c.prompt, 15., INK))
                    .child(label(&c.excerpt, 14., MUTED));
            } else {
                view = view
                    .child(tag(LETTERS[i], COLORS[i]))
                    .child(heading("Choose a model", 17.));
            }
            cards.push(view.child(spacer()).child(self.button(
                cx,
                format!("change-{i}"),
                "Choose provider & answer",
                true,
                action(A::Change(i)),
            )));
        }
        body = body.child(self.columns(window, cards));
        if s.selected().is_none() {
            return body.child(label("You need completed answers from three models. Open a local reply and choose Compare externally to import an answer.",14.,MUTED));
        }
        let diff = s.different();
        body.child(
            row()
                .flex_wrap()
                .child(label(
                    if diff {
                        "Questions differ. Check the wording above before saving."
                    } else {
                        "All three questions match."
                    },
                    14.,
                    if diff { COLORS[2] } else { ACCENT },
                ))
                .child(spacer())
                .child(self.primary(
                    cx,
                    "save-three",
                    if diff {
                        "Compare different questions"
                    } else {
                        "Save comparison"
                    },
                    action(A::CreateThree),
                )),
        )
    }

    pub(super) fn three_cards(&self, window: &Window, cx: &Context<Self>, compact: bool) -> Div {
        let l = &self.local;
        let thread = l.thread().unwrap();
        let different = l.turns.windows(2).any(|t| t[0].prompt != t[1].prompt);
        let mut cards = Vec::new();
        for (i, (source, t)) in thread.sources.iter().zip(&l.turns).enumerate() {
            let live = thread.live && !compact;
            let top = if live {
                let waiting = l.waiting.contains(&i);
                let detail = l
                    .comparison
                    .time(t, waiting)
                    .unwrap_or_else(|| format!("Turn {}", source.turn));
                header(i, source, detail)
            } else {
                source_header(i, source)
            };
            let provider = source.origin.label();
            let top = if live || (thread.role_run && !compact) {
                let usage = if source.origin == Origin::Manual {
                    "Pasted reply. External usage unverified.".into()
                } else if !live {
                    "Saved copy. No new usage.".into()
                } else {
                    Local::plan_index(source.origin)
                        .map(|j| format!("{}. {}", l.comparison.allowance(j).0, l.plan_info(j).0))
                        .unwrap_or_else(|| "Local compute".into())
                };
                let phase = match t.state.as_str() {
                    "streaming" if l.waiting.contains(&i) => "Queued",
                    "streaming" if t.answer.is_empty() => "Connecting",
                    "streaming" => "Answering",
                    other => other,
                };
                let mut info = format!(
                    "Column {}. {provider}. {}. {phase}. {usage}. {} Question. {} Answer. {}",
                    LETTERS[i],
                    source.model.name,
                    t.problem.as_deref().unwrap_or_default(),
                    if thread.role_run {
                        question_summary(&t.prompt, true)
                    } else {
                        t.prompt.clone()
                    },
                    t.answer
                );
                if l.comparison.show_private
                    && !l.busy()
                    && l.retry.is_none()
                    && !l.review.visible()
                {
                    for reply in l.followups.iter().filter(|f| f.lane == i) {
                        info.push_str(&format!(
                            " Private follow-up. {}. {}. {}",
                            reply.prompt, reply.state, reply.answer
                        ));
                    }
                }
                col().child(
                    top.id(l.comparison.answer_node(i, t.id))
                        .track_focus(&l.comparison.answers[i])
                        .role(Role::Group)
                        .aria_label(info)
                        .aria_keyshortcuts("F7")
                        .focus_visible(|v| v.bg(rgb(Tone::AccentSoft))),
                )
            } else {
                top
            };
            let mut item = card().p_4().gap_3().child(top);
            if thread.live && !compact {
                item = item.child(match Local::plan_index(source.origin) {
                    Some(index) => {
                        let (text, color) = l.comparison.allowance(index);
                        col()
                            .gap_1()
                            .child(label(text, 12., color))
                            .child(l.plan_label(index))
                    }
                    None => col()
                        .gap_1()
                        .child(label("Local compute", 12., MUTED))
                        .child(label("No subscription required", 12., ACCENT)),
                });
                if source.chat != thread.id {
                    item = item.child(label(format!("Kept from chat {}", source.chat), 12., MUTED));
                }
            }
            item = item.child(separator());
            if different {
                item = item.child(label(
                    if thread.role_run && (compact || !l.comparison.show_question) {
                        question_summary(&t.prompt, true)
                    } else if compact {
                        excerpt(&t.prompt, 95)
                    } else {
                        t.prompt.clone()
                    },
                    14.,
                    MUTED,
                ));
            }
            item = item.child(if compact {
                label(excerpt(&t.answer, 130), 16., INK)
            } else {
                self.selectable_answer(t, 0..t.answer.len(), 16., cx)
            });
            if thread.live {
                let (state, color) = match t.state.as_str() {
                    "streaming" if l.waiting.contains(&i) => ("Queued", MUTED),
                    "streaming" if t.answer.is_empty() => ("Connecting…", COLORS[1]),
                    "streaming" => ("Answering…", ACCENT),
                    "complete" => ("Complete", GOOD),
                    "length" => ("Length limit", COLORS[2]),
                    _ => ("Interrupted", COLORS[2]),
                };
                item = item.child(spacer()).child(
                    row()
                        .flex_wrap()
                        .child(tag(state, color))
                        .when(!compact, |r| {
                            r.child(label(format!("Turn {}", source.turn), 12., MUTED))
                        })
                        .when(
                            !compact && !l.busy() && l.retry.is_none() && !thread.role_run,
                            |r| {
                                r.child(spacer()).child(
                                    self.button(
                                        cx,
                                        format!("retry-{i}"),
                                        "Retry",
                                        false,
                                        Chat(LocalAction::Retry(t.id)),
                                    )
                                    .aria_label(format!("Retry {provider} only")),
                                )
                            },
                        ),
                );
                if !compact
                    && !l.busy()
                    && let Some(visible) = l.attempts.iter().find(|a| a.turn == source.turn)
                {
                    let mut versions = l.attempts.iter().filter(|a| a.origin == source.origin);
                    let first = versions.next().unwrap();
                    let mut stamp = col().gap_1().child(label(
                        format!("Attempt {}  ·  {}", visible.number, visible.started),
                        12.,
                        MUTED,
                    ));
                    if let Some(last) = versions.next_back()
                        && l.retry.is_none()
                    {
                        let right = if visible.turn == first.turn {
                            last
                        } else {
                            visible
                        };
                        stamp = stamp.child(
                            self.button(
                                cx,
                                format!("attempts-{i}"),
                                "Retry history",
                                true,
                                Chat(LocalAction::CompareAttempts([first.turn, right.turn])),
                            )
                            .aria_label(format!("Retry history for {provider}")),
                        );
                    }
                    item = item.child(stamp);
                }
                if let Some(msg) = &t.problem {
                    item = item.child(label(msg, 13., COLORS[2]));
                } else if t.state == "interrupted" {
                    item = item.child(label(
                        "No confirmed completion. Check the provider before retrying.",
                        13.,
                        COLORS[2],
                    ));
                }
            }
            if !compact && (!thread.live || (t.state == "complete" && !l.busy())) {
                let meta = match source.origin {
                    Origin::Ollama => match (t.input_tokens, t.output_tokens) {
                        (Some(a), Some(b)) => format!("Local   ·   {a} in   ·   {b} out"),
                        _ => "Local compute".into(),
                    },
                    Origin::ClaudeCode if thread.live => match (t.input_tokens, t.output_tokens) {
                        (Some(a), Some(b)) => format!("{a} uncached in   ·   {b} out"),
                        _ => "Native client".into(),
                    },
                    _ if thread.live => "Native client".into(),
                    Origin::Codex | Origin::ClaudeCode | Origin::Gemini if thread.role_run => {
                        "Saved client reply".into()
                    }
                    Origin::Codex | Origin::ClaudeCode => "Session import".into(),
                    Origin::Manual => "Unverified manual reply · usage unknown".into(),
                    _ => "Manual import".into(),
                };
                let selected = l.review.selected(t.id);
                item = item
                    .child(spacer())
                    .child(label(meta, 12., MUTED))
                    .child(separator())
                    .child(
                        row()
                            .gap_1()
                            .flex_wrap()
                            .child(
                                self.button(
                                    cx,
                                    format!("cite-{i}"),
                                    if selected {
                                        "✓ In decision"
                                    } else {
                                        "Use in decision"
                                    },
                                    selected,
                                    action(A::Toggle(t.id)),
                                )
                                .px_1()
                                .aria_label(format!(
                                    "{} {provider} answer {} decision",
                                    if selected { "Remove" } else { "Include" },
                                    if selected { "from" } else { "in" }
                                )),
                            )
                            .child(spacer())
                            .when(t.state == "complete" && !compact, |r| {
                                r.child(
                                    self.button(
                                        cx,
                                        format!("handoff-{i}"),
                                        "Hand off",
                                        false,
                                        Chat(LocalAction::Develop(
                                            crate::local::DevAction::FromChat(t.id),
                                        )),
                                    )
                                    .px_1()
                                    .aria_label(format!("Prepare handoff from {provider} answer"))
                                    .aria_keyshortcuts("F8"),
                                )
                            })
                            .child(
                                self.button(
                                    cx,
                                    format!("copy-{i}"),
                                    "Copy",
                                    false,
                                    Chat(LocalAction::Copy(i)),
                                )
                                .px_1()
                                .aria_label(format!("Copy {provider} answer")),
                            ),
                    );
            }
            if thread.live
                && !thread.role_run
                && !compact
                && !l.busy()
                && l.retry.is_none()
                && t.state == "complete"
                && !l.review.visible()
            {
                if l.comparison.show_private {
                    for reply in l.followups.iter().filter(|f| f.lane == i) {
                        item = item
                            .child(separator())
                            .child(label(
                                "Private follow-up · Excluded from review",
                                12.,
                                COLORS[i],
                            ))
                            .child(heading(&reply.prompt, 14.))
                            .child(label(&reply.answer, 15., INK))
                            .child(label(
                                if reply.state == "complete" {
                                    l.comparison
                                        .time(reply, false)
                                        .unwrap_or_else(|| "Complete".into())
                                } else {
                                    "Incomplete · Excluded from context".to_owned()
                                },
                                12.,
                                MUTED,
                            ));
                    }
                }
                let count = l.followups.iter().filter(|t| t.lane == i).count();
                let draft = !l.follow_input[i].read(cx).value().trim().is_empty();
                let title = if draft {
                    "Resume draft".to_string()
                } else if count == 0 {
                    "Follow up".to_string()
                } else {
                    format!("Follow-ups · {count}")
                };
                item = item.child(
                    self.button(
                        cx,
                        format!("follow-{i}"),
                        title.clone(),
                        true,
                        Chat(LocalAction::Follow(i)),
                    )
                    .aria_label(format!("{title} with {provider} only"))
                    .aria_keyshortcuts(format!("Alt+{}", i + 1)),
                );
            }
            if !compact
                && !l.review.visible()
                && !l.busy()
                && l.retry.is_none()
                && let Some(buttons) = self.rating_buttons(t, provider, cx)
            {
                item = item.child(buttons);
            }
            cards.push(item);
        }
        let mut body = col().gap_3();
        if different {
            body = body.child(
                row()
                    .flex_wrap()
                    .child(tag(
                        if thread.role_run {
                            "Inputs differ"
                        } else {
                            "Questions differ"
                        },
                        COLORS[2],
                    ))
                    .child(label(
                        if thread.role_run {
                            "Saved replies may use different roles or evidence."
                        } else {
                            "Each answer shows its original question."
                        },
                        14.,
                        MUTED,
                    ))
                    .when(thread.role_run && !compact, |r| {
                        r.child(self.button(
                            cx,
                            "saved-inputs",
                            if l.comparison.show_question {
                                "Hide exact inputs"
                            } else {
                                "Show exact inputs"
                            },
                            l.comparison.show_question,
                            Chat(LocalAction::ShowQuestion),
                        ))
                    }),
            );
        } else if let Some(t) = l.turns.first() {
            // Long inline excerpts should never hide both answers on entry.
            // Keep the source text verbatim when expanded and in the reader.
            let long = (thread.live || thread.role_run)
                && (t.prompt.lines().count() > 3 || t.prompt.chars().nth(240).is_some());
            if long && !compact {
                let expanded = l.comparison.show_question;
                body = body
                    .child(heading(question_summary(&t.prompt, thread.role_run), 19.))
                    .child(row().child(self.button(
                        cx,
                        "toggle-question",
                        if thread.role_run {
                            if expanded {
                                "Hide exact handoff"
                            } else {
                                "Show exact handoff"
                            }
                        } else if expanded {
                            "Hide full question"
                        } else {
                            "Show full question"
                        },
                        expanded,
                        Chat(LocalAction::ShowQuestion),
                    )));
                if expanded {
                    body = body.child(card().p_4().child(label(&t.prompt, 15., INK)));
                }
            } else {
                body = body.child(heading(
                    if compact && long {
                        question_summary(&t.prompt, thread.role_run)
                    } else if compact {
                        excerpt(&t.prompt, 130)
                    } else {
                        t.prompt.clone()
                    },
                    19.,
                ));
            }
        }
        if l.can_collect() {
            let button = self
                .button(
                    cx,
                    "review-current-answers",
                    "Use passages   F10",
                    false,
                    Chat(LocalAction::Develop(crate::local::DevAction::Collect)),
                )
                .aria_label("Use passages from this comparison in Develop")
                .aria_keyshortcuts("F10");
            body = body.child(row().flex_wrap().child(button).when(!compact, |r| {
                r.child(label(
                    "Review these answers together in a new brief.",
                    13.,
                    MUTED,
                ))
            }));
        }
        if (thread.live || thread.role_run) && !compact {
            let mut controls = row()
                .flex_wrap()
                .child(label(
                    if l.busy() {
                        "Paid API fallback off"
                    } else if thread.role_run {
                        "F7   Read answers    ·    F8   Hand off selected answer"
                    } else {
                        "F7   Read answers    ·    F8   Hand off    ·    Alt + 1–4   Follow up"
                    },
                    12.,
                    MUTED,
                ))
                .child(spacer());
            if !l.followups.is_empty() && !l.busy() && l.retry.is_none() {
                controls = controls.child(self.button(
                    cx,
                    "toggle-private",
                    if l.comparison.show_private {
                        "Hide follow-ups"
                    } else {
                        "Show follow-ups"
                    },
                    l.comparison.show_private,
                    Chat(LocalAction::ShowPrivate),
                ));
            }
            if self.can_resize(window, cards.len()) {
                controls = controls
                    .child(label("Drag dividers   ·   F6 then ← →", 12., MUTED))
                    .child(self.button(
                        cx,
                        "equal-widths",
                        "Equal widths",
                        false,
                        Chat(LocalAction::EqualWidths),
                    ));
            }
            body.child(controls)
                .child(self.comparison_columns(window, cx, cards))
        } else {
            body.child(self.columns(window, cards))
        }
    }

    pub(in crate::local) fn three_body(&self, window: &Window, cx: &Context<Self>) -> Div {
        let l = &self.local;
        let r = &l.review;
        let single = l
            .thread()
            .is_some_and(|t| t.role_run && t.sources.len() == 1);
        if let Some(diff) = &l.difference {
            return self.attempt_view(diff, window, cx);
        }
        if l.live() && l.turns.iter().any(|t| t.state == "streaming") {
            let done = l.turns.iter().filter(|t| t.state != "streaming").count();
            return col().gap_4().child(row().flex_wrap().child(heading("Live comparison",24.)).child(spacer()).child(tag(format!("{done} of {} finished",l.turns.len()),MUTED)))
                .child(self.three_cards(window,cx,false))
                .child(label("Answers are saved as they arrive. Stopping a client cannot confirm remote shutdown or final usage.",13.,MUTED));
        }
        let mut bar = row()
            .flex_wrap()
            .child(heading("Decision", 19.))
            .child(tag(
                format!("{} of {} selected", r.count(), l.turns.len()),
                ACCENT,
            ))
            .child(spacer());
        if r.saved.is_some() {
            bar = bar.child(self.button(
                cx,
                "view-decision",
                "View & export",
                false,
                action(A::Open(l.id.unwrap())),
            ));
        }
        if r.count() > 0 {
            bar = bar.child(self.primary(
                cx,
                "write",
                if r.saved.is_some() {
                    "Edit decision"
                } else {
                    "Write decision"
                },
                action(A::Edit),
            ));
        }
        let mut panel = card().gap_3().p_4().child(bar);
        if let Some(d) = &r.saved {
            if r.count() != d.citations.len() || d.citations.iter().any(|c| !r.selected(c.turn)) {
                panel = panel.child(label(
                    "Citation changes are pending. Edit and save the decision to apply them.",
                    14.,
                    COLORS[2],
                ));
            }
            panel = panel
                .child(heading(&d.title, 16.))
                .child(label(&d.conclusion, 15., INK));
            if !d.dissent.is_empty() {
                panel = panel
                    .child(heading("Disagreement", 14.))
                    .child(label(&d.dissent, 14., MUTED));
            }
            if d.details.is_some() {
                panel = panel.child(label(
                    "Decision details saved. Choose View & export to review them.",
                    13.,
                    MUTED,
                ));
            }
        } else if l.live() && !l.turns.iter().any(|t| t.state == "complete") {
            panel=panel.child(label("No completed replies to cite. Check client activity before starting a new comparison.",14.,MUTED));
        } else {
            panel=panel.child(label("Include the answers you want to cite, then record your conclusion and any disagreement.",14.,MUTED));
        }
        col()
            .gap_4()
            .child(
                row()
                    .flex_wrap()
                    .child(heading(if single{"Role answer"}else{"Compare answers"}, 24.))
                    .child(spacer())
                    .when(!l.busy() && l.retry.is_none() && l.quartet() && l.review.synthesis.is_none(),|r|r.child(
                        self.primary(cx,"blind","Blind review",action(A::Synthesis(Step::Blind)))))
                    .when(!l.busy() && l.retry.is_none() && l.quartet(), |r|r.child(
                        self.button(cx,"synthesis",l.review.synthesis_label(),true,action(A::Synthesis(Step::Open)))))
                    .when(!single && !l.busy() && l.retry.is_none() && l.turns.iter().any(|t|t.state=="complete"), |r|r.child(
                        self.button(cx,"consensus",if let Some(n)=&l.review.notes{format!("Consensus & disagreement  ·  {}",n.points.len())}else{"Consensus & disagreement".to_string()},true,action(A::Consensus))))
                    .when(l.live() && !l.busy() && l.retry.is_none(),|r|r.child(
                        self.button(cx,"check-usage","Check usage",false,Chat(LocalAction::CheckUsage))))
                    .child(tag(if single{"Saved handoff"}else{"Saved comparison"}, MUTED)),
            )
            .when_some(l.retry.and_then(|turn|l.turns.iter().find(|t|t.id==turn)),|body,t|{
                let source=&l.thread().unwrap().sources[t.lane];
                let local=source.origin==Origin::Ollama;
                let title=format!("Retry {} only · {}",source.origin.label(),source.model.name);
                let mut prompt=card().p_4().gap_2().child(heading(title,17.))
                    .child(label("A new comparison will keep the other replies. The original comparison and its decision stay saved.",14.,INK));
                if !local {
                    prompt=prompt.child(label("Check the earlier request in the client first. It may still be running or count toward usage. Confirm included usage and paid extras off.",14.,COLORS[2]));
                }
                body.child(prompt.child(row().flex_wrap()
                    .child(self.button(cx,"cancel-retry","Cancel",false,Chat(LocalAction::Cancel))
                        .track_focus(&l.comparison.cancel_retry).aria_label(format!("Cancel retry for {}",source.origin.label())))
                    .child(spacer())
                    .child(self.primary(cx,"confirm-retry",if local{"Retry locally"}else{"Confirm plan & retry"},Chat(LocalAction::ConfirmRetry(t.id))).aria_label(if local {"Retry locally".to_string()}else{format!("Confirm included usage and paid extras off. Retry {} only. Earlier usage is unconfirmed.",source.origin.label())}))))
            })
            .child(self.three_cards(window, cx, false))
            .child(panel)
            .child(label(
                if l.live() {format!("Formation starts · {} UTC snapshot. Check usage refreshes provider estimates only. Paid API fallback is off.",l.comparison.policy.as_ref().map_or("Unknown", |p|p.day.as_str()))}else{"Saved copies only. Provider context and billing are unverified.".into()},
                12.,
                MUTED,
            ))
    }
}

impl Desktop {
    pub(in crate::local) fn follow_history(&self, lane: usize, cx: &Context<Self>) -> Div {
        let l = &self.local;
        let source = &l.thread().unwrap().sources[lane];
        let mut tabs = row().flex_wrap();
        for (i, s) in l.thread().unwrap().sources.iter().enumerate() {
            if l.turns[i].state == "complete" && !l.busy() {
                let draft = if l.follow_input[i].read(cx).value().trim().is_empty() {
                    ""
                } else {
                    " · Draft"
                };
                tabs = tabs.child(self.button(
                    cx,
                    format!("switch-follow-{i}"),
                    format!("{}  {}{draft}", LETTERS[i], s.origin.label()),
                    lane == i,
                    Chat(LocalAction::Follow(i)),
                ));
            }
        }
        let mut body=col().gap_3().child(
            row().flex_wrap().child(self.button(cx,"back-answers","‹   Compare answers",false,Chat(LocalAction::Cancel)))
            .child(spacer()).child(tag("One model only",MUTED))
        ).child(tabs).child(source_header(lane,source))
        .child(label("Only completed exchanges here go to this model. Alt + 1–4 switches models. Drafts clear when you leave this comparison.",14.,MUTED));
        if let Some(i) = Local::plan_index(source.origin) {
            let (text, color) = l.comparison.allowance(i);
            body = body.child(
                row()
                    .flex_wrap()
                    .child(label(text, 12., color))
                    .child(l.plan_label(i)),
            );
        }
        for t in
            std::iter::once(&l.turns[lane]).chain(l.followups.iter().filter(|t| t.lane == lane))
        {
            let mut pair = card()
                .p_4()
                .gap_2()
                .child(heading("You", 14.))
                .child(label(&t.prompt, 15., INK))
                .child(separator())
                .child(
                    row()
                        .child(label(source.origin.label(), 14., COLORS[lane]))
                        .child(spacer())
                        .when_some(l.comparison.time(t, false), |r, time| {
                            r.child(label(time, 12., MUTED))
                        }),
                )
                .child(label(&t.answer, 15., INK));
            if t.state != "complete" {
                pair = pair.child(label(
                    if t.state == "streaming" {
                        "Responding…"
                    } else {
                        t.problem
                            .as_deref()
                            .unwrap_or("Incomplete reply · excluded from context")
                    },
                    13.,
                    COLORS[2],
                ));
            }
            body = body.child(
                pair.id(("exchange", t.id as usize))
                    .role(Role::Group)
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|v| v.border_color(rgb(Tone::Focus)))
                    .aria_label(format!(
                        "You. {}. {}. {}. {}. {}",
                        t.prompt,
                        source.origin.label(),
                        t.state,
                        t.problem.as_deref().unwrap_or_default(),
                        t.answer
                    )),
            );
        }
        body
    }

    pub(in crate::local) fn follow_composer(
        &self,
        lane: usize,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let l = &self.local;
        let origin = l.thread().unwrap().origin(lane);
        let text = l.follow_input[lane].read(cx).value().trim();
        let confirm = l.reviewed.as_deref() == Some(text);
        let mut actions = row()
            .flex_wrap()
            .child(tag(format!("Only {}", origin.label()), COLORS[lane]));
        let send = if let Some(i) = Local::plan_index(origin) {
            actions = actions.child(l.plan_label(i)).child(self.button(
                cx,
                "follow-check",
                "Check usage",
                false,
                Chat(LocalAction::CheckUsage),
            ));
            if confirm {
                "Confirm & send"
            } else {
                "Review send"
            }
        } else {
            "Send locally"
        };
        col().gap_2().p_4().child(separator())
            .child(views::field(&l.follow_input[lane],window,cx))
            .when(confirm,|body|body.child(label(format!("Confirm included usage and paid extras off. Send this question and the completed exchanges above to {} only.",origin.label()),14.,COLORS[2])))
            .child(actions.child(spacer()).child(self.button(cx,"follow-close","Back",false,Chat(LocalAction::Cancel)))
            .child(self.primary(cx,"follow-send",send,Chat(LocalAction::SendFollow)).aria_label(format!("{send} to {} only. {}",origin.label(),if confirm{"Confirm included usage and paid extras off. Send completed exchanges and this question."}else{""}))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn answer(origin: Origin, turn: i64, prompt: &str) -> Choice {
        Choice {
            source: Source {
                chat: turn,
                turn,
                origin,
                model: Model {
                    name: origin.label().into(),
                    digest: String::new(),
                },
            },
            prompt: prompt.into(),
            excerpt: String::new(),
        }
    }
    #[test]
    fn exact_match_and_swap_preserve_answer_order() {
        let mut s = Selection::new(
            vec![
                answer(Origin::Ollama, 4, "Later"),
                answer(Origin::ClaudeCode, 3, "Shared"),
                answer(Origin::Codex, 2, "Shared"),
                answer(Origin::Ollama, 1, "Shared"),
            ],
            &[],
        );
        assert_eq!(s.picks, [Some(3), Some(2), Some(1)]);
        s.apply(A::Change(0), 1);
        s.apply(A::Filter(Origin::ClaudeCode), 1);
        s.apply(A::Select(1), 1);
        assert!(matches!(
            s.apply(A::CreateThree, 1),
            Some(Command::SaveComparison {
                turns: [3, 2, 1],
                allow_different_prompts: false,
                ..
            })
        ));
        s.apply(A::Change(2), 1);
        s.apply(A::Select(0), 1);
        assert!(matches!(
            s.apply(A::CreateThree, 1),
            Some(Command::SaveComparison {
                turns: [3, 2, 4],
                allow_different_prompts: true,
                ..
            })
        ));
    }

    #[test]
    fn no_save_with_two_models_or_deleted_source() {
        let local = answer(Origin::Ollama, 1, "a");
        let codex = answer(Origin::Codex, 2, "a");
        let prior = [
            local.source.clone(),
            codex.source.clone(),
            answer(Origin::ClaudeCode, 3, "a").source,
        ];
        for sources in [&[][..], &prior] {
            let mut s = Selection::new(
                vec![
                    answer(Origin::Ollama, 1, "a"),
                    answer(Origin::Codex, 2, "a"),
                    answer(Origin::Ollama, 4, "b"),
                ],
                sources,
            );
            assert!(s.apply(A::CreateThree, 1).is_none());
        }
    }
}
