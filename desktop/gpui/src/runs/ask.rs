//! Questions about the open run. The answers are opinions from its recorded
//! evidence. They stand beside the run and change nothing in it.
use super::{
    view::{WARN, button, hint, primary, quiet, spoken},
    *,
};
use crate::controls::speech;

/// Questions a day a session may ask, as the owner steps through them.
const ALLOWED: [u32; 4] = [0, 8, 24, wb::MAX_QUESTIONS];
/// Answers on screen before the owner asks for the earlier ones.
const FIRST: usize = 3;

pub(super) struct Questions {
    /// The owner is writing one.
    pub(super) open: bool,
    text: Entity<Editor>,
    /// The run these are about.
    run: String,
    list: Vec<wb::Inquiry>,
    earlier: bool,
    /// The request this window waits for, and what was asked.
    job: Option<(Job, String)>,
    looked: Instant,
    /// The answer that is being read aloud.
    voice: Option<(i64, speech::Job)>,
}

impl Questions {
    pub(super) fn new(cx: &mut Context<Panel>) -> Self {
        let text = cx.new(|cx| {
            let mut e = Editor::new(
                "Why did this file change? What was not tested?",
                2,
                wb::MAX_QUESTION,
                cx,
            );
            e.entry(2, "Question");
            e
        });
        cx.observe(&text, |_, _, cx| cx.notify()).detach();
        Self {
            open: false,
            text,
            run: String::new(),
            list: vec![],
            earlier: false,
            job: None,
            looked: Instant::now(),
            voice: None,
        }
    }

    /// Another run is on screen, or none.
    pub(super) fn clear(&mut self) {
        self.open = false;
        self.run.clear();
        self.list.clear();
        self.earlier = false;
        self.voice = None;
    }

    /// Nothing is read aloud any more.
    pub(super) fn hush(&mut self) -> bool {
        self.voice.take().is_some()
    }

    pub(super) fn busy(&self) -> bool {
        self.job.is_some() || self.voice.is_some()
    }

    #[cfg(test)]
    pub(super) fn write(&self, text: &str, cx: &mut App) {
        self.text.update(cx, |e, cx| e.set(text, cx));
    }

    #[cfg(test)]
    pub(super) fn words(&self, cx: &App) -> String {
        self.text.read(cx).value().to_owned()
    }

    #[cfg(test)]
    pub(super) fn shown(&self) -> &[wb::Inquiry] {
        &self.list
    }

    fn asking(&self) -> bool {
        self.list
            .iter()
            .any(|q| q.state == wb::InquiryState::Asking)
    }
}

/// What a screen reader and the local voice say for one answer.
fn aloud(q: &wb::Inquiry) -> String {
    let mut say = vec![q.question.clone(), q.short.clone()];
    say.extend(q.more.iter().cloned());
    say.push(q.stands());
    say.push(q.caution());
    say.retain(|s| !s.is_empty());
    say.join("\n")
}

/// The run can be asked about: nobody is at work in it and it is here.
pub(super) fn can(run: &wb::RunView, driving: bool) -> bool {
    run.away.is_none()
        && !run.active
        && !driving
        && run.asking.is_empty()
        && run.state != wb::RunState::Working
}

impl Panel {
    /// Who is asked: the chosen reviewer, since it did not write the change.
    fn answerer(&self) -> wb::Advisor {
        self.setup
            .team
            .reviews()
            .unwrap_or_else(|| self.setup.team.answers())
    }

    pub(super) fn questioned(&mut self, run: &str, list: Vec<wb::Inquiry>) {
        if self.open_run() == Some(run) {
            self.questions.run = run.to_owned();
            self.questions.list = list;
            self.questions.looked = Instant::now();
        }
    }

    /// Follow the open question and the voice. True when something changed.
    pub(super) fn listen(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        if let Some((job, asked)) = self.questions.job.take() {
            let ended = loop {
                match job.events.try_recv() {
                    Ok(wb::Event::View { say, view, .. }) => {
                        changed = true;
                        if let wb::View::Questions { run, questions, .. } = *view {
                            if self.open_run() == Some(run.as_str()) {
                                self.status = say;
                            }
                            self.questioned(&run, questions);
                        }
                        // It was sent, so the field is free for the next one.
                        let text = self.questions.text.clone();
                        if text.read(cx).value() == asked {
                            text.update(cx, |e, cx| e.set("", cx));
                        }
                    }
                    Ok(wb::Event::Error { message }) => {
                        changed = true;
                        self.status = message;
                    }
                    Ok(_) => {}
                    Err(e) => break e == mpsc::TryRecvError::Disconnected,
                }
            };
            if ended {
                changed = true;
                if let Some(run) = self.open_run().map(str::to_owned) {
                    self.ask(wb::Action::Questions { run }, true);
                }
            } else {
                self.questions.job = Some((job, asked));
            }
        }
        if let Some((_, job)) = &mut self.questions.voice {
            // A private answer stops when this window is left or locked.
            let end = if window.is_window_active() {
                job.check()
                    .map_err(|_| "The sound output was lost or cannot be used. Reading stopped.")
            } else {
                Err("Reading stopped, because you left this window.")
            };
            match end {
                Ok(false) => {}
                Ok(true) => {
                    self.questions.voice = None;
                    changed = true;
                }
                Err(why) => {
                    self.questions.voice = None;
                    self.status = why.into();
                    changed = true;
                }
            }
        }
        if (self.questions.job.is_some() || self.questions.asking())
            && self.quick.is_none()
            && self.queue.is_empty()
            && self.questions.looked.elapsed() >= Duration::from_secs(2)
            && let Some(run) = self.open_run().map(str::to_owned)
        {
            self.questions.looked = Instant::now();
            self.ask(wb::Action::Questions { run }, true);
        }
        changed
    }

    pub(super) fn questioning(&mut self, tap: Tap, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = self.run.as_deref() else {
            return;
        };
        let (id, can) = (run.id.clone(), can(run, self.driving(run)));
        match tap {
            Tap::Question if self.questions.open => {
                self.questions.open = false;
                self.root.focus(window, cx);
            }
            Tap::Question if can => {
                self.questions.open = true;
                self.revising = false;
                self.delivering = false;
                self.removing = false;
                cx.on_next_frame(window, |this, window, cx| {
                    let text = this.questions.text.read(cx);
                    text.focus.clone().focus(window, cx);
                });
            }
            Tap::SendQuestion if self.questions.open && can => {
                if self.questions.job.is_some() {
                    self.status = "Wait for the answer to your last question, or stop it.".into();
                    return;
                }
                let question = self.questions.text.read(cx).value().to_owned();
                if !wb::valid_question(question.trim()) {
                    self.status = "Write one question in plain words first.".into();
                    return;
                }
                let advisor = self.answerer();
                self.questions.hush();
                match request(
                    wb::Action::Question {
                        run: id,
                        question: question.trim().to_owned(),
                        advisor,
                    },
                    Then::Say,
                ) {
                    Ok(job) => {
                        self.status = "Asked. Nothing in the run changes.".into();
                        self.questions.looked = Instant::now();
                        self.questions.job = Some((job, question));
                    }
                    Err(_) => self.status = UNAVAILABLE.into(),
                }
            }
            Tap::StopQuestion => self.ask(wb::Action::QuestionStop { run: id }, false),
            Tap::EarlierQuestions => self.questions.earlier = !self.questions.earlier,
            Tap::Aloud(number) => {
                let last = self.questions.list.last().map(|q| q.number);
                let number = number.or(last);
                let was = self.questions.voice.as_ref().map(|(n, _)| *n);
                self.questions.hush();
                if was.is_some() && was == number {
                    self.status = "Reading stopped.".into();
                    return;
                }
                let found = self
                    .questions
                    .list
                    .iter()
                    .find(|q| Some(q.number) == number);
                let Some(q) = found.filter(|_| speech::supported()) else {
                    return;
                };
                match speech::Job::start(&aloud(q)) {
                    Ok(job) => {
                        self.questions.voice = Some((q.number, job));
                        self.status =
                            "Reading aloud on this computer's sound output. Leaving this window stops it."
                                .into();
                    }
                    Err(_) => {
                        self.status = "No sound output can be used. Nothing was read.".into();
                    }
                }
            }
            _ => {}
        }
    }

    /// The next daily allowance for questions from private sessions.
    pub(super) fn allow_questions(&mut self) {
        if let Some(a) = self
            .lines
            .allowed
            .iter()
            .find(|a| Some(a.project) == self.project)
        {
            let next = ALLOWED.iter().find(|n| **n > a.questions);
            self.ask(
                wb::Action::AllowQuestions {
                    project: a.project,
                    daily: *next.unwrap_or(&ALLOWED[0]),
                },
                false,
            );
        }
    }

    pub(super) fn questions_card(
        &self,
        run: &wb::RunView,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let can = can(run, self.driving(run));
        let list = &self.questions.list;
        if !can && list.is_empty() {
            return None;
        }
        let waits = self.questions.job.is_some() || self.questions.asking();
        let mut body = col().gap_3();
        if !list.is_empty() {
            let skip = if self.questions.earlier {
                0
            } else {
                list.len().saturating_sub(FIRST)
            };
            let mut answers = card().p_4().gap_4().child(heading("Questions", 17.));
            if list.len() > FIRST {
                let text = if self.questions.earlier {
                    "Show only the latest".to_owned()
                } else {
                    format!("Show {skip} earlier")
                };
                answers = answers.child(row().child(quiet(
                    cx,
                    "earlier-questions",
                    text,
                    Tap::EarlierQuestions,
                )));
            }
            for (i, q) in list.iter().enumerate().skip(skip) {
                answers = answers.child(self.answer(q, i + 1 == list.len(), cx));
            }
            body = body.child(answers);
        }
        if waits {
            body = body.child(
                row().child(
                    button(
                        cx,
                        "stop-question",
                        "Stop the question",
                        Tap::StopQuestion,
                        false,
                    )
                    .text_color(rgb(Tone::Bad)),
                ),
            );
        }
        if !self.questions.open {
            return Some(body.when(can, |b| {
                b.child(
                    row().child(
                        button(
                            cx,
                            "question",
                            "Ask a question…   Ctrl J",
                            Tap::Question,
                            false,
                        )
                        .aria_keyshortcuts("Control+J"),
                    ),
                )
            }));
        }
        let advisor = self.answerer();
        let names = run.policy.reach(&advisor);
        let said = format!(
            "{} answers from what this run recorded: the change, the checks, the reviews and the steps. That is sent to them{}. Nothing in the run changes. Esc closes this.{}",
            run.policy.asks(&advisor),
            if names.iter().any(|a| a.client.subscribed()) {
                " and counts toward that subscription"
            } else {
                ""
            },
            self.accounts.price(&names)
        );
        Some(
            body.child(
                card()
                    .p_4()
                    .gap_3()
                    .child(heading("Ask about this result", 17.))
                    .child(spoken(
                        div().child(label(&said, 14., INK)),
                        "runs-question",
                        said.clone(),
                    ))
                    .child(views::field(&self.questions.text, window, cx))
                    .child(
                        row().child(
                            primary(
                                cx,
                                "send-question",
                                "Send the question   Ctrl Enter",
                                Tap::SendQuestion,
                            )
                            .aria_keyshortcuts("Control+Enter"),
                        ),
                    ),
            ),
        )
    }

    fn answer(&self, q: &wb::Inquiry, last: bool, cx: &Context<Self>) -> Div {
        let tone = match q.state {
            wb::InquiryState::Answered | wb::InquiryState::Asking => MUTED,
            _ => WARN,
        };
        let mut text = col().gap_2().child(label(&q.question, 14., MUTED));
        if !q.short.is_empty() {
            text = text.child(label(&q.short, 16., INK).whitespace_normal());
        }
        for line in &q.more {
            text = text.child(label(line, 14., INK).whitespace_normal());
        }
        text = text.child(label(q.stands(), 13., tone));
        let caution = q.caution();
        if !caution.is_empty() {
            text = text.child(label(&caution, 13., WARN));
        }
        if !q.files.is_empty() {
            text = text.child(hint(format!("Based on {}", q.files.join(", "))));
        }
        let id = gpui::SharedString::from(format!("question-{}", q.number));
        let mut body = col().gap_2().child(spoken(text, id, aloud(q)));
        if speech::supported() && q.state != wb::InquiryState::Asking {
            let reading = self
                .questions
                .voice
                .as_ref()
                .is_some_and(|(n, _)| *n == q.number);
            let what = if reading {
                "Stop reading"
            } else {
                "Read aloud"
            };
            let keys = if last { "   Ctrl Shift J" } else { "" };
            let id = gpui::SharedString::from(format!("aloud-{}", q.number));
            body = body.child(
                row().child(
                    button(
                        cx,
                        id,
                        format!("{what}{keys}"),
                        Tap::Aloud(Some(q.number)),
                        false,
                    )
                    .aria_label(format!("{what}: {}", q.question))
                    .when(last, |b| b.aria_keyshortcuts("Control+Shift+J")),
                ),
            );
        }
        body
    }
}
