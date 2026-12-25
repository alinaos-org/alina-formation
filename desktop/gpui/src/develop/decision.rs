//! An attached record is separate from typed task fields. It must be
//! inspected again before the next handoff and is never a reusable grant.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RecordAction {
    Browse,
    Search,
    Page(bool),
    Open(DecisionKey),
    Reset,
    Attach,
    Remove,
}

pub(super) struct Selected {
    pub choice: DecisionChoice,
    pub title: String,
    pub warning: Option<&'static str>,
}

pub(super) struct Records {
    pub query: Entity<Editor>,
    pub conclusion: Entity<Editor>,
    pub dissent: Entity<Editor>,
    pub total: usize,
    pub page: u32,
    pub matches: Vec<DecisionSummary>,
    pub opened: Option<DecisionSource>,
    pub selected: Option<Selected>,
}

impl Records {
    pub(super) fn new(cx: &mut Context<Desktop>) -> Self {
        Self {
            query: input(
                "Find a decision",
                "Search title, conclusion or dissent…",
                1,
                150,
                cx,
            ),
            conclusion: input(
                "Conclusion to include",
                "Keep a passage or clear this field",
                5,
                8000,
                cx,
            ),
            dissent: input(
                "Dissent to include",
                "Keep a passage or clear this field",
                4,
                4000,
                cx,
            ),
            total: 0,
            page: 0,
            matches: vec![],
            opened: None,
            selected: None,
        }
    }

    pub(super) fn restore(&self, cx: &mut Context<Desktop>) {
        if let Some(source) = self.opened.as_ref() {
            self.conclusion
                .update(cx, |e, cx| e.set_excerpt(&source.conclusion, cx));
            self.dissent
                .update(cx, |e, cx| e.set_excerpt(&source.dissent, cx));
        }
    }

    pub(super) fn choice(&self, cx: &App) -> Result<Selected, &'static str> {
        let source = self.opened.as_ref().ok_or("Choose a decision.")?;
        let choice = DecisionChoice {
            key: source.info.key,
            conclusion: value(&self.conclusion, cx),
            dissent: value(&self.dissent, cx),
        };
        choice.check()?;
        if !source.conclusion.contains(&choice.conclusion)
            || !source.dissent.contains(&choice.dissent)
        {
            return Err("Keep one exact passage per field. Add new text in your brief.");
        }
        let warning = if source.info.has_dissent && choice.dissent.is_empty() {
            Some("Dissent omitted. The next tool will see that dissent exists.")
        } else if choice.conclusion.is_empty() {
            Some("Dissent only. The conclusion will stay here.")
        } else if choice.conclusion != source.conclusion.trim()
            || choice.dissent != source.dissent.trim()
        {
            Some("An excerpt will be marked as partial.")
        } else {
            None
        };
        Ok(Selected {
            choice,
            title: source.info.title.clone(),
            warning,
        })
    }
}

impl Local {
    pub(super) fn record_action(
        &mut self,
        action: RecordAction,
        cx: &mut Context<Desktop>,
    ) -> Option<Command> {
        let d = &mut self.dev;
        let project = d.project().unwrap_or(self.project);
        match action {
            R::Open(key) => {
                if !d.active {
                    d.active = true;
                    d.change(Step::Draft);
                    self.review.hide();
                }
                self.plans = [None; 3];
                return Some(development(Operation::DecisionSource {
                    project: self.project,
                    key,
                }));
            }
            R::Browse | R::Search | R::Page(_) => {
                if action == R::Browse {
                    put(&d.records.query, "", cx);
                }
                let page = match action {
                    R::Page(true) => d
                        .records
                        .page
                        .saturating_add(1)
                        .min((d.records.total.saturating_sub(1) / PER_PAGE) as u32),
                    R::Page(false) => d.records.page.saturating_sub(1),
                    _ => 0,
                };
                d.change(Step::Records);
                self.plans = [None; 3];
                return Some(development(Operation::FindDecisions {
                    project,
                    page,
                    query: value(&d.records.query, cx),
                }));
            }
            R::Reset if d.step == Step::Record => d.records.restore(cx),
            R::Attach if d.step == Step::Record => match d.records.choice(cx) {
                Ok(item) => {
                    d.records = Records::new(cx);
                    d.records.selected = Some(item);
                    d.change(Step::Draft);
                    d.focus_goal = true;
                    self.plans = [None; 3];
                    self.notice = Some(
                        "Decision attached here. Review the exact message before sharing.".into(),
                    );
                }
                Err(reason) => self.notice = Some(reason.into()),
            },
            R::Remove if d.step == Step::Draft => {
                d.records = Records::new(cx);
                d.change(Step::Draft);
            }
            _ => {}
        }
        None
    }
}
