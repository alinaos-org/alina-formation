//! Optional author-entered fields stay independent of model proposals and workspace notes.
use super::*;
use protocol::DecisionDetails;

pub(super) struct Fields {
    pub open: bool,
    pub inputs: [Entity<Editor>; 4],
}

impl Fields {
    pub(super) fn new(current: Option<&Record>, cx: &mut Context<Desktop>) -> Box<Self> {
        let empty = DecisionDetails::default();
        let saved = current.and_then(|r| r.details.as_deref());
        let inputs = saved.unwrap_or(&empty).sections().map(|(name, value)| {
            let input = editor(cx, name, 3, DecisionDetails::LIMIT, value);
            input.update(cx, |e, cx| {
                e.accessible_name = Some(format!(
                    "{name}. Optional decision detail. Up to 2000 characters."
                ));
                cx.notify();
            });
            input
        });
        Box::new(Self {
            open: saved.is_some(),
            inputs,
        })
    }

    pub(super) fn values(&self, cx: &Context<Desktop>) -> Box<DecisionDetails> {
        let [rationale, alternatives, open_questions, acceptance_evidence] = self
            .inputs
            .each_ref()
            .map(|e| e.read(cx).value().to_owned());
        Box::new(DecisionDetails {
            rationale,
            alternatives,
            open_questions,
            acceptance_evidence,
        })
    }

    pub(super) fn form(&self, desktop: &Desktop, window: &Window, cx: &Context<Desktop>) -> Div {
        let toggle=desktop.review_button(cx,"decision-details",
            if self.open {"Hide decision details"} else {"Decision details"},
            self.open,Chat(LocalAction::Review(ReviewAction::Details)))
            .aria_label(if self.open {"Hide decision details. Fields will still be saved."} else {
                "Show decision details. Rationale, alternatives, open questions and acceptance evidence."
            });
        let mut panel = col()
            .gap_2()
            .child(row().flex_wrap().child(toggle).child(label(
                if self.open {
                    "Saved locally with the decision. Include separately in a detailed export."
                } else {
                    "Optional rationale, alternatives, open questions and acceptance evidence."
                },
                13.,
                MUTED,
            )));
        if self.open {
            let mut fields = vec![];
            for ((heading_text, _), e) in DecisionDetails::default()
                .sections()
                .into_iter()
                .zip(&self.inputs)
            {
                fields.push(
                    col()
                        .gap_2()
                        .child(heading(heading_text, 14.))
                        .child(desktop.decision_field(e, window, cx)),
                );
                if fields.len() == 2 {
                    panel = panel.child(desktop.columns(window, std::mem::take(&mut fields)));
                }
            }
            panel = panel.child(label(
                "To remove saved details, clear the fields and save the decision.",
                13.,
                MUTED,
            ));
        }
        panel
    }
}

pub(super) fn read(notes: &DecisionDetails) -> Div {
    let mut panel=card().p_3().gap_2().child(heading("Decision details",16.))
        .child(label("Omitted from brief exports. Choose Include decision details in the detailed preview to share them.",13.,MUTED));
    for (name, value) in notes.sections() {
        if !value.trim().is_empty() {
            panel = panel
                .child(heading(name, 14.))
                .child(label(value, 15., INK));
        }
    }
    panel
}
