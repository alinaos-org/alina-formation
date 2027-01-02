//! Questions about a finished change, for an owner who cannot read its patch.
//! They hear who will answer and what is sent, and confirm it. A separate
//! worker asks, and the answer is read from the ledger when they ask for it.
//! Its owner allowed this, and chose who answers, on a trusted screen. An
//! answer is an opinion. No state of a run follows from it.
use super::{
    intent::plain,
    library::Available,
    prepare::{cut, part},
    runs::{Listed, one, send},
    *,
};
use crate::{
    bench::{Action, Allowed, Inquiry, InquiryState, RunState, RunView},
    workbench,
};

pub(super) enum Kind {
    /// The last answer, a page at a time.
    Read {
        page: u8,
    },
    Ask {
        question: String,
        /// Which finished change, when the words named one.
        number: Option<u8>,
    },
    Stop,
}

pub(super) struct Control {
    kind: Kind,
    /// The run its owner was shown.
    run: Option<String>,
}

/// Further sentences on each page.
const PAGE: usize = 3;

fn askable(run: &RunView) -> bool {
    run.state != RunState::Working && run.away.is_none()
}

fn off() -> Card {
    Card {
        title: "Questions are off here".into(),
        fields: vec![],
        note: "On your computer, open Development runs, then the queue, and allow questions about results in this project.".into(),
    }
}

fn proposal(question: &str, run: &RunView, a: &Allowed) -> Card {
    let today = part("Today", &format!("{} of {} asked", a.asked, a.questions));
    if a.asked >= a.questions {
        return Card {
            title: "Today's questions are used".into(),
            fields: vec![today],
            note: "Try again later, or allow more in Development runs on your computer.".into(),
        };
    }
    Card {
        title: "Ask this about the change?".into(),
        fields: vec![
            part("Question", question),
            part("Change", &cut(&run.goal, 420)),
            part("Answers", &a.policy.asks(&a.reviewer)),
            today,
        ],
        note: "Sends your question, the change and its recorded results to the model named. Nothing in the run changes, and the answer is an opinion.".into(),
    }
}

/// The last answer, with who gave it and how far to trust it on page one.
fn answer(all: &[Inquiry], page: u8) -> Answer<Card> {
    let q = all.last().ok_or(Reason::Missing)?;
    let first = (usize::from(page) - 1) * PAGE;
    if first > 0 && first >= q.more.len() {
        return Err(Reason::Missing);
    }
    let mut fields = vec![];
    if page == 1 {
        fields.push(part("Question", &cut(&q.question, 420)));
        if !q.short.is_empty() {
            let label = match q.state {
                InquiryState::Declined => "Reason",
                _ => "Answer",
            };
            fields.push(part(label, &cut(&q.short, 420)));
        }
        fields.push(part("From", &cut(&q.stands(), 420)));
        let caution = q.caution();
        if !caution.is_empty() {
            fields.push(part("Take care", &cut(&caution, 420)));
        }
    }
    for (i, line) in q.more.iter().enumerate().skip(first).take(PAGE) {
        fields.push(part(&format!("More {}", i + 1), &cut(line, 420)));
    }
    let left = q.more.len().saturating_sub(first + PAGE);
    if left > 0 {
        fields.push(Part {
            pick: Some(Intent::ReadAnswer { page: page + 1 }),
            ..part(
                "Next",
                &format!("{left} more. Say answer page {}", page + 1),
            )
        });
    }
    Ok(Card {
        title: "Your question about a change".into(),
        fields,
        note: if q.state == InquiryState::Asking {
            "Say read the answer about the result to look again.".into()
        } else {
            String::new()
        },
    })
}

/// What a confirmation is bound to: the change, where it stood and exactly
/// what its owner allowed.
fn bound(run: &RunView, seen: &str) -> String {
    format!("{} {} {seen}", run.id, run.updated)
}

impl Control {
    pub fn new(kind: Kind) -> Self {
        Self { kind, run: None }
    }

    /// The card, and a binding when it asks for a confirmation. `None` when
    /// there is no run to ask about or no question to stop.
    pub fn present(
        &mut self,
        project: i64,
        listed: &mut Listed,
    ) -> Answer<Option<(Card, Option<String>)>> {
        let (card, binding) = match &self.kind {
            Kind::Read { page } => match workbench::inquiries(project, None).available()? {
                Some((_, all, _)) => (answer(&all, *page)?, None),
                None => (
                    Card {
                        title: "No question yet".into(),
                        fields: vec![],
                        note: "Say ask about the result, and then your question.".into(),
                    },
                    None,
                ),
            },
            Kind::Stop => {
                let Some((run, all, _)) = workbench::inquiries(project, None).available()? else {
                    return Ok(None);
                };
                let Some(q) = all.last().filter(|q| q.state == InquiryState::Asking) else {
                    return Ok(None);
                };
                let card = Card {
                    title: "Stop this question?".into(),
                    fields: vec![part("Question", &cut(&q.question, 420))],
                    note: "What was already sent stays counted.".into(),
                };
                let binding = format!("{run} {}", q.number);
                self.run = Some(run);
                (card, Some(binding))
            }
            Kind::Ask { question, number } => {
                let id = match number {
                    Some(n) => Some(listed.at(project, *n)?.0),
                    None => None,
                };
                let Some(found) = workbench::glance(project, id).available()? else {
                    // One from the list was discarded after it was read.
                    return match id {
                        Some(_) => Err(Reason::Missing),
                        None => Ok(None),
                    };
                };
                if !askable(&found.run) {
                    return Err(Reason::Unchanged);
                }
                match workbench::allowed(project).available()? {
                    Some((a, seen, _)) if a.questions > 0 => {
                        let card = proposal(question, &found.run, &a);
                        let ready = a.asked < a.questions;
                        let binding = ready.then(|| bound(&found.run, &seen));
                        self.run = Some(found.run.id);
                        (card, binding)
                    }
                    _ => (off(), None),
                }
            }
        };
        let texts = card.fields.iter().map(|p| p.text.as_str());
        for text in texts.chain([card.note.as_str()]) {
            if !text.is_empty() {
                plain(text, 420, false)?;
            }
        }
        Ok(Some((card, binding)))
    }

    /// Act on exactly what was read out.
    pub fn confirm(self, project: i64, seen: &str, live: impl Fn() -> Answer<()>) -> Answer<Reply> {
        let run = self.run.ok_or(Reason::Stale)?;
        let Kind::Ask { question, .. } = self.kind else {
            let now = workbench::inquiries(project, Some(&run)).available()?;
            let same = now.is_some_and(|(_, all, _)| {
                all.last()
                    .is_some_and(|q| format!("{run} {}", q.number) == seen)
            });
            if !same {
                return Err(Reason::Stale);
            }
            live()?;
            return Ok(if workbench::halt_question(project).available()? {
                Reply::StopRequested
            } else {
                Reply::NoRun
            });
        };
        let found = workbench::glance(project, Some(&run))
            .available()?
            .filter(|g| askable(&g.run))
            .ok_or(Reason::Stale)?;
        let (a, name, _) = workbench::allowed(project)
            .available()?
            .ok_or(Reason::Stale)?;
        if a.asked >= a.questions || bound(&found.run, &name) != seen {
            return Err(Reason::Stale);
        }
        let line = one(Action::SpokenQuestion {
            run,
            question,
            seen: name,
            confirmed: true,
        })?;
        live()?;
        send(&line)?;
        Ok(Reply::QuestionRequested)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::Stage;

    fn inquiry(more: usize) -> Inquiry {
        serde_json::from_value(serde_json::json!({
            "number":1,"question":"Why did it change?","by":"Claude","state":"answered",
            "short":"It adds a guard.","more":vec!["One more sentence."; more],
            "wrote":true,"older":true,"at":0
        }))
        .unwrap()
    }

    #[test]
    fn an_answer_is_read_with_its_source_and_in_pages() {
        let all = [inquiry(5)];
        let card = answer(&all, 1).unwrap();
        let text = |label: &str| card.fields.iter().find(|p| p.label == label).unwrap();
        assert_eq!(text("Answer").text, "It adds a guard.");
        assert!(text("From").text.contains("wrote part of this change"));
        assert!(text("Take care").text.contains("changed since"));
        assert!(text("Next").pick == Some(Intent::ReadAnswer { page: 2 }));
        let next = answer(&all, 2).unwrap();
        assert_eq!(next.fields.len(), 2);
        assert!(next.fields.iter().all(|p| p.pick.is_none()));
        assert!(matches!(answer(&all, 3), Err(Reason::Missing)));
        assert!(matches!(answer(&[], 1), Err(Reason::Missing)));
    }

    #[test]
    fn a_question_names_who_answers_and_stops_at_the_limit() {
        let mut run = runs::fixture(RunState::Verified, Stage::Prepare);
        assert!(askable(&run));
        let mut a: Allowed = serde_json::from_value(serde_json::json!({
            "project":1,"name":"P","policy":crate::bench::Policy::default(),
            "advisor":{"client":"codex"},"reviewer":{"client":"claude"},
            "daily":1,"questions":2,"asked":1
        }))
        .unwrap();
        let card = proposal("What was not tested?", &run, &a);
        let texts: Vec<_> = card.fields.iter().map(|p| p.text.as_str()).collect();
        assert!(texts.contains(&"What was not tested?") && texts.contains(&"1 of 2 asked"));
        assert!(texts.iter().any(|t| t.contains("Claude")));
        a.asked = 2;
        assert!(proposal("x", &run, &a).title.contains("used"));
        run.state = RunState::Working;
        assert!(!askable(&run));
    }
}
