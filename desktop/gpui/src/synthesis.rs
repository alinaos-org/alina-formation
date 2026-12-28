//! Single or independent subscription reviewers. Selection, disclosure, generation and decision
//! approval are separate actions. Only Run can send the source answers.
use super::*;
use ReviewAction as A;
use protocol::{Assessment, Conflict, Dispute, Guidance, PlanStatus};
use three::COLORS;

#[derive(Clone, Copy)]
pub enum Step {
    Open,
    Blind,
    Mode,
    Combine(usize),
    Pick(usize),
    Check,
    Confirm,
    Run,
    Respond,
    Edit,
    Discard,
    ConfirmDiscard,
}

#[derive(Default)]
pub(super) struct Picker {
    selected: Option<usize>,
    pub(super) blind: bool,
    members: Vec<usize>,
    confirmed: bool,
    discard: bool,
    reply: Option<Entity<Editor>>,
    confirmed_reply: Option<String>,
}

impl Picker {
    fn new(l: &Local, blind: bool) -> Self {
        let mut picker = Self::default();
        if blind {
            picker.blind = true;
            picker.members = l
                .thread()
                .into_iter()
                .flat_map(|t| t.sources.iter().enumerate())
                .filter_map(|(i, s)| Local::plan_index(s.origin).map(|_| i))
                .collect();
            picker.selected = picker.members.first().copied();
        }
        picker
    }
    fn ready(&self, l: &Local) -> bool {
        if self.blind {
            self.members.len() >= 2
                && self.members.iter().all(|&i| l.available(i))
                && self.selected.is_some_and(|i| self.members.contains(&i))
        } else {
            self.selected.is_some_and(|i| l.available(i))
        }
    }
    pub(super) fn replying(&self) -> bool {
        self.reply.is_some()
    }
    pub(super) fn cancel_step(&mut self) -> bool {
        if self.reply.is_some() {
            *self = Self::default();
            return true;
        }
        std::mem::take(&mut self.discard)
    }
}
impl Review {
    pub(super) fn synthesis_label(&self) -> &'static str {
        match &self.synthesis {
            None => "Synthesize",
            Some(s) if s.proposal.is_some() => "Review proposal",
            Some(_) => "Review attempt",
        }
    }
}
impl Local {
    pub(super) fn quartet(&self) -> bool {
        self.live()
            && self.turns.len() == 4
            && self
                .turns
                .iter()
                .all(|t| t.state == "complete" && !t.answer.trim().is_empty())
    }
    fn available(&self, lane: usize) -> bool {
        let Some(index) = self.thread().and_then(|t| Self::plan_index(t.origin(lane))) else {
            return false;
        };
        matches!(self.plans[index],Some((PlanStatus::Codex{included:Some(true),..}|
            PlanStatus::Claude{limited:false,..}|PlanStatus::Gemini{available:true,..},time)) if time.elapsed().as_secs()<120)
    }
    pub(super) fn synthesis_action(
        &mut self,
        step: Step,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) -> Option<Command> {
        use Step::*;
        if matches!(step, Open | Blind) {
            if let Screen::Consensus(board) = &self.review.screen {
                if board.active.is_some()
                    || board.snapshot(&self.turns, cx).ok()
                        != Some(self.review.notes.as_deref().cloned().unwrap_or_default())
                {
                    self.notice = Some(
                        "Save or cancel your workspace edits before opening synthesis.".into(),
                    );
                    return None;
                }
            } else if self.review.editing() {
                self.notice = Some("Close the editor first.".into());
                return None;
            }
            if !self.quartet() {
                self.notice = Some("Open a completed four-way comparison first.".into());
                return None;
            }
            self.plans = [None; 3];
            self.review.screen = Screen::Synthesis(Picker::new(self, matches!(step, Blind)));
            self.review.original = None;
            self.scroll.set_offset(Default::default());
            return None;
        }
        let Screen::Synthesis(picker) = &self.review.screen else {
            return None;
        };
        if matches!(step, Mode) && self.review.synthesis.is_none() {
            self.plans = [None; 3];
            self.review.screen = Screen::Synthesis(Picker::new(self, !picker.blind));
            self.scroll.set_offset(Default::default());
            return None;
        }
        let selected = picker.selected;
        let available = picker.ready(self);
        let thread = self.threads.iter().find(|t| Some(t.id) == self.id)?;
        let project = self.project;
        let id = thread.id;
        let Screen::Synthesis(picker) = &mut self.review.screen else {
            return None;
        };
        if let Some(s) = self.review.synthesis.as_deref() {
            if let Some(input) = &picker.reply {
                let answer = input.read(cx).value().trim();
                let src = thread.sources.get(selected?)?;
                let question = &s.blind.as_ref()?.current()?.proposal.verify;
                match step {
                    Check => {
                        picker.confirmed_reply = None;
                        self.plans = [None; 3];
                        return Some(Command::CheckUsage {
                            codex: src.origin == Origin::Codex,
                            claude: src.origin == Origin::ClaudeCode,
                            gemini: src.origin == Origin::Gemini,
                        });
                    }
                    Confirm if available && !answer.is_empty() => {
                        picker.confirmed_reply = (picker.confirmed_reply.as_deref()
                            != Some(answer))
                        .then(|| answer.to_owned());
                    }
                    Run if available
                        && !answer.is_empty()
                        && picker.confirmed_reply.as_deref() == Some(answer) =>
                    {
                        picker.confirmed_reply = None;
                        self.review.pending = Some(Next::Synthesis);
                        self.review.progress = Some("Updating recommendation…".into());
                        self.scroll.set_offset(Default::default());
                        return Some(Command::ResolveReview {
                            project,
                            id,
                            synthesis: s.id,
                            turns: std::array::from_fn(|i| self.turns[i].id),
                            reviewer: protocol::Reviewer {
                                turn: s.reviewer,
                                model: src.model.name.clone(),
                            },
                            reply: protocol::Reply {
                                question: question.clone(),
                                answer: answer.to_owned(),
                            },
                            included_only_confirmed: true,
                        });
                    }
                    Confirm | Run => {
                        picker.confirmed_reply = None;
                        self.notice = Some(
                            "Enter your reply, check usage and confirm coverage before sending."
                                .into(),
                        );
                    }
                    _ => {}
                }
                return None;
            }
            match step {
                Respond if !picker.discard && s.proposal.is_some() => {
                    s.blind.as_ref()?.current()?;
                    let lane = self.turns.iter().position(|t| t.id == s.reviewer)?;
                    Self::plan_index(thread.sources.get(lane)?.origin)?;
                    let input = editor(cx, "Your answer or verification result", 3, 2000, "");
                    input.read(cx).focus.clone().focus(window, cx);
                    self.plans = [None; 3];
                    *picker = Picker {
                        selected: Some(lane),
                        reply: Some(input),
                        ..Picker::default()
                    };
                    self.scroll.set_offset(Default::default());
                }
                Discard => picker.discard = true,
                ConfirmDiscard if picker.discard => {
                    self.review.pending = Some(Next::Discarded);
                    return Some(Command::DiscardSynthesis {
                        project,
                        id,
                        synthesis: s.id,
                    });
                }
                Edit => {
                    let p = s.proposal.as_ref()?;
                    let report = s.blind.as_ref().and_then(|b| b.current());
                    let prefix = report.map_or_else(String::new, |r| {
                        let mut labels = vec![];
                        if let Some(action) = r.guidance() {
                            labels.push(action_label(action));
                        }
                        if r.insufficient {
                            labels.push("Insufficient evidence");
                        }
                        if labels.is_empty() {
                            String::new()
                        } else {
                            format!("{}\n", labels.join(" · "))
                        }
                    });
                    let conclusion = format!(
                        "{prefix}{}\n\nCommon ground\n{}\n\n{}\n{}",
                        p.recommendation,
                        p.consensus,
                        check_label(report),
                        p.verify
                    );
                    let draft = Draft {
                        approval: Some(s.id),
                        attached: None,
                        title: editor(
                            cx,
                            "Decision title",
                            1,
                            80,
                            self.review
                                .saved
                                .as_ref()
                                .map_or(&thread.title, |d| &d.title),
                        ),
                        conclusion: editor(
                            cx,
                            "Your recommendation and reasons",
                            6,
                            8000,
                            &conclusion,
                        ),
                        dissent: editor(cx, "Disagreement", 4, 4000, &p.disagreement),
                        details: decision_details::Fields::new(self.review.saved.as_ref(), cx),
                        quotes: self
                            .turns
                            .iter()
                            .zip(&p.quotes)
                            .map(|(t, q)| (t.id, editor(cx, "Exact excerpt", 3, 65536, q)))
                            .collect(),
                    };
                    draft.conclusion.read(cx).focus.clone().focus(window, cx);
                    self.review.original = None;
                    self.review.screen = Screen::Edit(draft);
                    self.scroll.set_offset(Default::default());
                }
                _ => {}
            }
            return None;
        }
        if picker.blind {
            match step {
                Pick(i) | Combine(i) => {
                    Self::plan_index(thread.sources.get(i)?.origin)?;
                    if matches!(step, Combine(_)) && picker.members.contains(&i) {
                        picker.selected = Some(i);
                    } else if picker.members.contains(&i) {
                        picker.members.retain(|&v| v != i);
                        if picker.selected == Some(i) {
                            picker.selected = picker.members.first().copied();
                        }
                    } else {
                        picker.members.push(i);
                        picker.selected.get_or_insert(i);
                    }
                    picker.confirmed = false;
                    self.plans = [None; 3];
                }
                Check if picker.members.len() >= 2 => {
                    self.plans = [None; 3];
                    picker.confirmed = false;
                    let has = |origin| {
                        picker
                            .members
                            .iter()
                            .any(|&i| thread.sources[i].origin == origin)
                    };
                    return Some(Command::CheckUsage {
                        codex: has(Origin::Codex),
                        claude: has(Origin::ClaudeCode),
                        gemini: has(Origin::Gemini),
                    });
                }
                Confirm if available => picker.confirmed = !picker.confirmed,
                Run if available && picker.confirmed => {
                    picker.confirmed = false;
                    self.review.progress = None;
                    self.review.pending = Some(Next::Synthesis);
                    self.scroll.set_offset(Default::default());
                    return Some(Command::BlindReview {
                        project,
                        id,
                        turns: std::array::from_fn(|i| self.turns[i].id),
                        reviewers: picker
                            .members
                            .iter()
                            .map(|&i| protocol::Reviewer {
                                turn: self.turns[i].id,
                                model: thread.sources[i].model.name.clone(),
                            })
                            .collect(),
                        combiner: self.turns[selected?].id,
                        included_only_confirmed: true,
                    });
                }
                Confirm | Run => {
                    picker.confirmed = false;
                    self.notice =
                        Some("Check the selected subscriptions again before sending.".into());
                }
                _ => {}
            }
            return None;
        }
        match step {
            Pick(i) => {
                let index = Self::plan_index(thread.sources.get(i)?.origin)?;
                self.plans[index] = None;
                picker.selected = Some(i);
                picker.confirmed = false;
            }
            Check => {
                picker.confirmed = false;
                let origin = thread.sources.get(selected?)?.origin;
                return Some(Command::CheckUsage {
                    codex: origin == Origin::Codex,
                    claude: origin == Origin::ClaudeCode,
                    gemini: origin == Origin::Gemini,
                });
            }
            Confirm if available => picker.confirmed = !picker.confirmed,
            Run if available && picker.confirmed => {
                let lane = selected?;
                picker.confirmed = false;
                self.review.pending = Some(Next::Synthesis);
                self.scroll.set_offset(Default::default());
                return Some(Command::Synthesize {
                    project,
                    id,
                    turns: std::array::from_fn(|i| self.turns[i].id),
                    reviewer: self.turns[lane].id,
                    model: thread.sources[lane].model.name.clone(),
                    included_only_confirmed: true,
                });
            }
            Confirm | Run => {
                picker.confirmed = false;
                self.notice = Some("Check usage again before confirming the subscription.".into());
            }
            _ => {}
        }
        None
    }
}

fn act(step: Step) -> Action {
    Chat(LocalAction::Review(A::Synthesis(step)))
}

impl Desktop {
    pub(super) fn synthesis_body(
        &self,
        picker: &Picker,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        use Step::*;
        let l = &self.local;
        let thread = l.thread().unwrap();
        if let Some(s) = l.review.synthesis.as_deref() {
            let Some(lane) = l.turns.iter().position(|t| t.id == s.reviewer) else {
                return body.child(label(
                    "Reviewer missing. Reopen the comparison.",
                    15.,
                    COLORS[2],
                ));
            };
            let src = &thread.sources[lane];
            let combined = s.blind.as_ref().and_then(|panel| panel.current());
            if let (Some(input), Some(report)) = (&picker.reply, combined) {
                let Some(index) = Local::plan_index(src.origin) else {
                    return body;
                };
                let answer = input.read(cx).value().trim();
                let confirmed = picker.confirmed_reply.as_deref() == Some(answer);
                let mut controls = row().flex_wrap();
                if !l.busy() {
                    controls = controls.child(self.button(
                        cx,
                        "check-reply",
                        "Check usage",
                        false,
                        act(Check),
                    ));
                    if picker.ready(l) && !answer.is_empty() {
                        controls = controls.child(self.button(
                            cx,
                            "confirm-reply",
                            if confirmed {
                                "✓  Included · extras off"
                            } else {
                                "Confirm included usage and extras off"
                            },
                            confirmed,
                            act(Confirm),
                        ));
                        if confirmed {
                            controls = controls.child(spacer()).child(self.primary(
                                cx,
                                "send-reply",
                                "Send 1 request",
                                act(Run),
                            ));
                        }
                    }
                }
                return body
                    .child(heading("Update recommendation",23.))
                    .child(label(&l.turns[0].prompt,15.,MUTED))
                    .child(card().p_4().gap_3()
                        .child(label(check_label(Some(report)),14.,ACCENT))
                        .child(heading(&report.proposal.verify,18.))
                        .child(views::field(input,window,cx))
                        .child(label("Use [A]–[D] for the original answers. Include the source and date of any new evidence. Leave out credentials.",13.,MUTED)))
                    .child(card().p_4().gap_2()
                        .child(row().flex_wrap().child(heading(&src.model.name,17.)).child(tag("Subscription only",MUTED)).child(l.plan_label(index)))
                        .child(label("One fresh session receives the question, four answers, latest combined review, prior successful replies and this reply. The decision and other reviewers stay unchanged.",14.,INK))
                        .child(label("Check the native plan and disable paid extras. For Claude, check /usage. No API fallback or automatic retry.",14.,COLORS[2]))
                        .child(controls))
                    .child(heading("Current recommendation",16.))
                    .child(label(&report.proposal.recommendation,15.,INK));
            }
            let mut header = row()
                .flex_wrap()
                .child(heading(
                    if s.proposal.is_some() {
                        if s.blind.is_some() {
                            if s.blind.as_ref().is_some_and(|panel| {
                                panel.resolutions.iter().any(|r| r.report.is_some())
                            }) {
                                "Updated proposal"
                            } else {
                                "Combined proposal"
                            }
                        } else {
                            "Proposed decision"
                        }
                    } else {
                        "No proposal"
                    },
                    23.,
                ))
                .child(tag(
                    format!(
                        "{}  ·  {}",
                        if s.blind.is_some() {
                            "Combiner"
                        } else {
                            src.origin.label()
                        },
                        src.model.name
                    ),
                    COLORS[lane],
                ))
                .child(spacer());
            if picker.discard {
                header = header.child(
                    self.button(cx, "reject", "Confirm discard", false, act(ConfirmDiscard))
                        .text_color(rgb(COLORS[2])),
                );
            } else {
                header = header.child(self.button(cx, "discard", "Discard", false, act(Discard)));
                if s.proposal.is_some() {
                    header =
                        header.child(self.primary(cx, "stage", "Review for approval", act(Edit)));
                }
            }
            body = body.child(header);
            if picker.discard {
                body=body.child(label("Discard this review and its follow-ups? Your decision, workspace and original answers will stay saved. Cancel to keep the review.",14.,COLORS[2]));
            }
            if let Some(last) = s.blind.as_ref().and_then(|panel| panel.resolutions.last()) {
                if let Some(problem) = &last.problem {
                    body = body.child(label(format!("Update unavailable. {problem} Showing the last verified proposal. Check activity and usage before sending again."),14.,COLORS[2]));
                } else {
                    body = body.child(label(
                        format!("Your reply · {}", last.reply.answer),
                        15.,
                        INK,
                    ));
                }
            }
            if let Some(report) = combined {
                body = body.child(flags(report));
            }
            let Some(p) = &s.proposal else {
                body = body.child(card().p_4().gap_2()
                    .child(heading(s.problem.as_deref().unwrap_or("Review interrupted before a result was saved."),16.))
                    .child(label("Check the client for activity and usage before discarding this attempt. Formation will never resend it automatically.",14.,MUTED)));
                if let Some(panel) = s.blind.as_deref() {
                    body = body.child(self.panel_reports(panel, window, false));
                }
                return body;
            };
            body=body.child(label(&l.turns[0].prompt,15.,INK))
                .child(card().p_4().gap_2().child(label("Recommendation",12.,ACCENT)).child(heading(&p.recommendation,18.))
                    .child(separator()).child(label(check_label(combined),13.,COLORS[1])).child(label(&p.verify,15.,INK))
                    .when(combined.is_some() && !picker.discard, |c| c.child(row().child(self.primary(cx,"respond",match combined.and_then(Assessment::guidance){
                        Some(Guidance::Clarify)=>"Answer question",
                        Some(Guidance::Withhold)=>"Add evidence",
                        _=>"Add clarification",
                    },act(Respond))))))
                .child(self.columns(window,vec![card().p_4().gap_2().child(label("Common ground",16.,ACCENT)).child(label(&p.consensus,15.,INK)),
                    card().p_4().gap_2().child(label("Disagreement & uncertainty",16.,COLORS[2])).child(label(&p.disagreement,15.,INK))]))
                .child(heading("Evidence from all four answers",17.))
                .child(label("Formation matched each excerpt to its answer. Check the interpretation before approving. Reviewers also contributed answers.",14.,MUTED));
            let cards = l
                .turns
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let show = l.review.original == Some(t.id);
                    card()
                        .p_3()
                        .gap_2()
                        .child(three::source_header(i, &thread.sources[i]))
                        .child(label(&p.quotes[i], 15., INK))
                        .child(spacer())
                        .child(self.button(
                            cx,
                            format!("original-{i}"),
                            if show { "Hide answer" } else { "Full answer" },
                            show,
                            Chat(LocalAction::Review(A::Source(t.id))),
                        ))
                        .when(show, |c| {
                            c.child(separator()).child(label(&t.answer, 14., INK))
                        })
                })
                .collect();
            body = body.child(self.columns(window, cards));
            if let Some(panel) = s.blind.as_deref() {
                body = body.child(self.panel_reports(panel, window, false));
            }
            return body;
        }
        if picker.blind {
            return self.panel_picker(picker, body, window, cx);
        }
        body=body.child(heading("Choose one reviewer",24.))
            .child(label("The selected model receives the shared question and all four full answers, including its own. Formation omits provider labels, notes, decisions, files and chat history.",15.,INK));
        let mut cards = vec![];
        for (i, src) in thread.sources.iter().enumerate() {
            let Some(index) = Local::plan_index(src.origin) else {
                continue;
            };
            let selected = picker.selected == Some(i);
            cards.push(
                card()
                    .p_4()
                    .gap_2()
                    .when(selected, |c| c.border_color(rgb(ACCENT)))
                    .child(heading(src.origin.label(), 17.))
                    .child(label(&src.model.name, 15., COLORS[i]))
                    .child(spacer())
                    .child(l.plan_label(index))
                    .child(self.button(
                        cx,
                        format!("pick-{i}"),
                        if selected {
                            "✓  Selected"
                        } else {
                            "Select reviewer"
                        },
                        selected,
                        act(Pick(i)),
                    )),
            );
        }
        body = body.child(self.columns(window, cards));
        if let Some(i) = picker.selected {
            let src = &thread.sources[i];
            let mut controls = row().flex_wrap();
            if !l.busy() {
                controls = controls.child(self.button(
                    cx,
                    "check-reviewer",
                    "Check usage",
                    false,
                    act(Check),
                ));
                if l.available(i) {
                    controls = controls.child(self.button(
                        cx,
                        "confirm-subscription",
                        if picker.confirmed {
                            "✓  Included usage confirmed · paid extras off"
                        } else {
                            "Confirm included usage and paid extras off"
                        },
                        picker.confirmed,
                        act(Confirm),
                    ));
                    if picker.confirmed {
                        controls = controls.child(spacer()).child(self.primary(
                            cx,
                            "generate",
                            "Send four answers",
                            act(Run),
                        ));
                    }
                }
            }
            body=body.child(card().p_4().gap_2()
                .child(heading(format!("{}  ·  Subscription only",src.origin.label()),16.))
                .child(label(match src.origin{
                    Origin::ClaudeCode=>"Verify remaining limits and disabled extra usage in Claude Code /usage. Check usage verifies sign-in only.",
                    Origin::Codex=>"Check included usage and verify paid credits are disabled in your ChatGPT account.",
                    _=>"Check your included quota. Formation disables Google credit fallback.",
                },14.,COLORS[2]))
                .child(label("Check usage contacts this client without sending answers. No API or provider fallback. Skip the review if paid extras are uncertain.",14.,MUTED))
                .child(controls));
        }
        body.child(separator())
            .child(heading("Source comparison", 16.))
            .child(self.three_cards(window, cx, true))
    }
}

fn action_label(action: Guidance) -> &'static str {
    match action {
        Guidance::Proceed => "Proceed",
        Guidance::Clarify => "Clarify priorities",
        Guidance::Withhold => "Withhold judgment",
    }
}

fn check_label(report: Option<&Assessment>) -> &'static str {
    match report.and_then(Assessment::guidance) {
        Some(Guidance::Clarify) => "Question for you",
        Some(Guidance::Withhold) => "What to verify first",
        _ => "Next check",
    }
}

pub(super) fn flags(r: &Assessment) -> Div {
    let mut badges = row().flex_wrap();
    if let Some(action) = r.guidance() {
        let color = match action {
            Guidance::Proceed => GOOD,
            Guidance::Clarify => COLORS[1],
            Guidance::Withhold => COLORS[2],
        };
        badges = badges.child(tag(action_label(action), color));
    }
    match r.conflict {
        Conflict::Legacy(conflict) => {
            badges = badges.child(tag(
                if conflict {
                    "Earlier review · Unclassified disagreement"
                } else {
                    "Earlier review"
                },
                MUTED,
            ));
        }
        Conflict::Classified {
            factual,
            priorities,
        } => {
            badges = match factual {
                Dispute::Unresolved => badges.child(tag("Factual conflict", COLORS[2])),
                Dispute::Resolved => badges.child(tag("Factual conflict resolved", MUTED)),
                Dispute::None => badges,
            };
            badges = match priorities {
                Dispute::Unresolved => badges.child(tag("Differing priorities", COLORS[3])),
                Dispute::Resolved => badges.child(tag("Priorities resolved", MUTED)),
                Dispute::None => badges,
            };
        }
    }
    badges
        .when(r.insufficient, |d| {
            d.child(tag("Insufficient evidence", COLORS[2]))
        })
        .when(r.outdated, |d| d.child(tag("Possibly outdated", COLORS[2])))
}

impl Desktop {
    fn panel_picker(
        &self,
        picker: &Picker,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        use Step::*;
        let l = &self.local;
        let thread = l.thread().unwrap();
        let n = picker.members.len();
        body=body.child(heading("Choose independent reviewers",24.))
            .child(label("Each reviewer gets the question and all four answers in a different order, including its own. We omit author labels, notes and chat history. The writing may still reveal its source.",15.,INK));
        let mut cards = vec![];
        for (i, src) in thread.sources.iter().enumerate() {
            let Some(index) = Local::plan_index(src.origin) else {
                continue;
            };
            let on = picker.members.contains(&i);
            let lead = picker.selected == Some(i);
            let controls = row()
                .flex_wrap()
                .child(self.button(
                    cx,
                    format!("include-{i}"),
                    if on { "✓  Included" } else { "Include" },
                    on,
                    act(Pick(i)),
                ))
                .when(on, |d| {
                    d.child(self.button(
                        cx,
                        format!("combine-{i}"),
                        if lead { "Combiner" } else { "Set combiner" },
                        lead,
                        act(Combine(i)),
                    ))
                });
            cards.push(
                card()
                    .p_4()
                    .gap_2()
                    .when(on, |c| {
                        c.border_color(rgb(if lead { ACCENT } else { COLORS[i] }))
                    })
                    .child(heading(src.origin.label(), 17.))
                    .child(label(&src.model.name, 15., COLORS[i]))
                    .child(spacer())
                    .child(l.plan_label(index))
                    .child(controls),
            );
        }
        body = body.child(self.columns(window, cards));
        if n < 2 {
            return body.child(label(
                "Include at least two subscriptions to run a blind review.",
                15.,
                COLORS[2],
            ));
        }
        let lead = &thread.sources[picker.selected.unwrap()];
        let mut controls = row().flex_wrap();
        if !l.busy() {
            controls =
                controls.child(self.button(cx, "panel-check", "Check usage", false, act(Check)));
            if picker.ready(l) {
                controls = controls.child(self.button(
                    cx,
                    "panel-confirm",
                    if picker.confirmed {
                        "✓  All included · extras off"
                    } else {
                        "Confirm included usage and extras off for all"
                    },
                    picker.confirmed,
                    act(Confirm),
                ));
                if picker.confirmed {
                    controls = controls.child(spacer()).child(self.primary(
                        cx,
                        "panel-send",
                        &format!("Send {} requests", n + 1),
                        act(Run),
                    ));
                }
            }
        }
        body.child(card().p_4().gap_2()
            .child(heading(format!("{n} independent reviews  +  1 combined proposal"),17.))
            .child(label(format!("{} gets one more request in a fresh session with all four answers and the anonymous reviews. Check usage sends no answers.",lead.model.name),14.,INK))
            .child(label("Check each native plan and disable paid extras. Claude requires /usage. Verify ChatGPT credits are off. Google credit fallback is disabled. Skip if coverage is uncertain.",14.,COLORS[2]))
            .child(label("Subscription only · No API fallback, automatic retries or automatic approval.",14.,MUTED))
            .child(controls))
            .child(separator()).child(heading("Source comparison",16.)).child(self.three_cards(window,cx,true))
    }

    pub(super) fn panel_reports(
        &self,
        panel: &protocol::Panel,
        window: &Window,
        approved: bool,
    ) -> Div {
        let mut body = col().gap_3().child(separator());
        if !panel.resolutions.is_empty() {
            body = body.child(heading("Resolution history", 19.));
            if let Some(r) = &panel.combined {
                body = body.child(past_report("Original proposal", r));
            }
            for (i, update) in panel.resolutions.iter().enumerate() {
                body = body
                    .child(label(
                        format!("{}  ·  {}", i + 1, update.reply.question),
                        14.,
                        MUTED,
                    ))
                    .child(label(format!("You · {}", update.reply.answer), 15., INK));
                if let Some(r) = &update.report {
                    body = body.child(past_report("Updated proposal", r));
                } else if let Some(problem) = &update.problem {
                    body = body.child(label(format!("No update · {problem}"), 14., COLORS[2]));
                }
            }
        }
        body = body
            .child(heading("Independent reviews",19.))
            .child(label("Letters below match the original answers. Formation checked the exact excerpts. Reviewers assess meaning, conflicts and recency. Verify external claims separately.",14.,MUTED));
        let mut cards = vec![];
        for m in &panel.members {
            let Some(t) = self.local.turns.iter().find(|t| t.id == m.turn) else {
                continue;
            };
            let Some(model) = self.local.route(t.lane) else {
                continue;
            };
            let order = m
                .order
                .map(|i| ["A", "B", "C", "D"].get(i).copied().unwrap_or("?"))
                .join(" · ");
            let mut c = card()
                .p_4()
                .gap_2()
                .child(heading(&model.name, 16.))
                .child(label(format!("Shown in order  {order}"), 13., MUTED));
            if let Some(r) = &m.report {
                let p = &r.proposal;
                c = c
                    .child(flags(r))
                    .child(heading(&p.recommendation, 16.))
                    .child(label("Common ground", 13., ACCENT))
                    .child(label(&p.consensus, 14., INK))
                    .child(label("Disagreement", 13., COLORS[2]))
                    .child(label(&p.disagreement, 14., INK))
                    .child(label(check_label(Some(r)), 13., COLORS[1]))
                    .child(label(&p.verify, 14., INK))
                    .child(separator())
                    .child(label("4 matched excerpts", 13., GOOD));
                for (i, q) in p.quotes.iter().enumerate() {
                    c = c.child(label(
                        format!("[{}]  {q}", ["A", "B", "C", "D"][i]),
                        14.,
                        COLORS[i],
                    ));
                }
            } else {
                c = c.child(label("No verified report saved.", 14., COLORS[2]));
            }
            cards.push(c);
        }
        body = body.child(self.columns(window, cards));
        if approved
            && panel.resolutions.is_empty()
            && let Some(r) = &panel.combined
        {
            body = body
                .child(heading("Original combined recommendation", 16.))
                .child(flags(r))
                .child(label(&r.proposal.recommendation, 15., INK))
                .child(label(check_label(Some(r)), 13., COLORS[1]))
                .child(label(&r.proposal.verify, 15., INK));
        }
        body
    }
}

fn past_report(title: &str, r: &Assessment) -> Div {
    card()
        .p_4()
        .gap_2()
        .child(
            row()
                .flex_wrap()
                .child(heading(title.to_owned(), 16.))
                .child(flags(r)),
        )
        .child(label(&r.proposal.recommendation, 15., INK))
        .child(label("Disagreement & uncertainty", 13., COLORS[2]))
        .child(label(&r.proposal.disagreement, 14., INK))
        .child(label(check_label(Some(r)), 13., COLORS[1]))
        .child(label(&r.proposal.verify, 14., INK))
}
