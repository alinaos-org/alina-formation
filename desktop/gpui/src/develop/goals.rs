//! One active project goal can inform many independent task briefs.
use super::*;

// An older worker or a mismatched plan must not silently omit or substitute a goal.
pub(super) fn matches_packet(plan: &GoalPlan, preview: &Preview) -> bool {
    let Ok(packet) = serde_json::from_str::<serde_json::Value>(&preview.text) else {
        return false;
    };
    match (GoalContext::selected(plan), packet.get("goal")) {
        (Some(expected), Some(value)) if preview.needs_evidence => {
            serde_json::from_value::<GoalContext>(value.clone())
                .is_ok_and(|actual| actual.validate().is_ok() && actual == expected)
        }
        (None, None) => true,
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GoalAction {
    Open,
    Select(usize),
    Add,
    Save,
    Pause,
    Delete,
    ConfirmDelete,
    Cancel,
    Back,
    Settings,
    Language,
    Platform,
    Workload,
    Focus(usize),
}

pub(super) struct Goals {
    pub opening: bool,
    pub editing: Option<usize>,
    pub outcome: Entity<Editor>,
    pub verify: Entity<Editor>,
    pub feedback: Entity<Editor>,
    pub workload: Workload,
    compared: Option<Goal>,
    pub target: Target,
    pub rattle: Rattle,
    pub settings: bool,
    pub confirm_delete: bool,
    pub discard: bool,
}

impl Goals {
    pub(super) fn new(cx: &mut Context<Desktop>) -> Self {
        Self {
            opening: false,
            editing: None,
            outcome: input(
                "Project goal",
                "What should this project achieve?",
                3,
                420,
                cx,
            ),
            verify: input(
                "How to verify",
                "What must improve or stay the same?",
                3,
                420,
                cx,
            ),
            feedback: input(
                "Current feedback",
                "What should the models take into account?",
                3,
                360,
                cx,
            ),
            workload: Workload::Auto,
            compared: None,
            target: Target::Unknown,
            rattle: Rattle::Auto,
            settings: false,
            confirm_delete: false,
            discard: false,
        }
    }

    pub(super) fn load(
        &mut self,
        plan: &GoalPlan,
        index: Option<usize>,
        cx: &mut Context<Desktop>,
    ) {
        let goal = index
            .and_then(|i| plan.goals.get(i))
            .cloned()
            .unwrap_or_default();
        put(&self.outcome, &goal.outcome, cx);
        put(&self.verify, &goal.verify, cx);
        put(&self.feedback, &goal.feedback, cx);
        self.workload = goal.workload;
        self.compared = goal.synthetic_trial.is_some().then_some(goal);
        self.target = plan.target;
        self.rattle = plan.rattle;
        self.editing = index;
        self.settings = false;
        self.confirm_delete = false;
        self.discard = false;
    }

    pub(super) fn current(&self, cx: &App) -> Goal {
        let mut goal = Goal {
            outcome: value(&self.outcome, cx),
            verify: value(&self.verify, cx),
            feedback: value(&self.feedback, cx),
            workload: self.workload,
            synthetic_trial: None,
        };
        if let Some(old) = &self.compared
            && self.target == Target::LinuxX64
            && old.outcome == goal.outcome
            && old.feedback == goal.feedback
            && old.verify == goal.verify
            && old.workload == goal.workload
        {
            goal.synthetic_trial.clone_from(&old.synthetic_trial);
        }
        goal
    }

    pub(super) fn dirty(&self, plan: &GoalPlan, cx: &App) -> bool {
        let goal = self.editing.and_then(|i| plan.goals.get(i));
        self.target != plan.target
            || self.rattle != plan.rattle
            || goal.cloned().unwrap_or_default() != self.current(cx)
    }

    pub(super) fn field(&self, index: usize) -> &Entity<Editor> {
        match index {
            1 => &self.verify,
            2 => &self.feedback,
            _ => &self.outcome,
        }
    }

    pub(super) fn step(&self, count: usize, forward: bool) -> GoalAction {
        if count == 0 {
            return GoalAction::Focus(0);
        }
        let n = match self.editing {
            Some(i) if forward => (i + 1) % count,
            Some(i) => (i + count - 1) % count,
            None if forward => 0,
            None => count - 1,
        };
        GoalAction::Select(n)
    }
}

impl Desk {
    pub(super) fn show_goals(&mut self, cx: &mut Context<Desktop>) {
        self.goals.opening = false;
        if let Some(home) = &self.home {
            let plan = &home.goals.plan;
            self.goals.load(
                plan,
                plan.active.or((!plan.goals.is_empty()).then_some(0)),
                cx,
            );
            self.change(Step::Goals);
            self.focus_goal = true;
        }
    }
}

impl Local {
    pub(super) fn goal_action(
        &mut self,
        action: GoalAction,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) -> Option<Command> {
        let desk = &mut self.dev;
        let home = desk.home.as_ref()?;
        let project = home.project;
        if desk.step == Step::Draft && action == GoalAction::Open {
            return Some(development(Operation::Goals { project }));
        }
        if desk.step != Step::Goals {
            return None;
        }
        let g = &mut desk.goals;
        let mut plan = home.goals.plan.clone();
        let dirty = g.dirty(&plan, cx);
        if action != GoalAction::ConfirmDelete
            && std::mem::take(&mut g.confirm_delete)
            && action == GoalAction::Back
        {
            return None;
        }
        if action != GoalAction::Back {
            g.discard = false;
        }
        match action {
            GoalAction::Cancel => return None,
            GoalAction::Back => {
                if dirty && !g.discard {
                    g.discard = true;
                    self.notice = Some("Unsaved goal. Escape again discards these edits. Ctrl S saves and selects the goal.".into());
                    return None;
                }
                desk.change(Step::Draft);
                desk.focus_goal = true;
                return None;
            }
            GoalAction::Select(_) | GoalAction::Add | GoalAction::Pause | GoalAction::Delete
                if dirty =>
            {
                self.notice = Some(
                    "Save this goal first, or press Escape twice to discard the edits.".into(),
                );
                return None;
            }
            GoalAction::Select(_) | GoalAction::Add => {
                let index = match action {
                    GoalAction::Select(i) if i < plan.goals.len() => Some(i),
                    GoalAction::Add if plan.goals.len() < GOAL_LIMIT => None,
                    _ => return None,
                };
                g.load(&plan, index, cx);
                desk.change(Step::Goals);
                desk.focus_goal = true;
                return None;
            }
            GoalAction::Settings => {
                g.settings = !g.settings;
                return None;
            }
            GoalAction::Language => {
                g.settings = true;
                g.rattle = match g.rattle {
                    Rattle::Auto => Rattle::Required,
                    Rattle::Required => Rattle::Off,
                    Rattle::Off => Rattle::Auto,
                };
                return None;
            }
            GoalAction::Platform => {
                g.settings = true;
                g.target = match g.target {
                    Target::Unknown => Target::LinuxX64,
                    Target::LinuxX64 => Target::Other,
                    Target::Other => Target::Unknown,
                };
                return None;
            }
            GoalAction::Workload => {
                g.settings = true;
                g.workload = match g.workload {
                    Workload::Auto => Workload::Kernel,
                    Workload::Kernel => Workload::Application,
                    Workload::Application => Workload::Auto,
                };
                return None;
            }
            GoalAction::Focus(index) => {
                focus(g.field(index), window, cx);
                return None;
            }
            GoalAction::Save => {
                let goal = g.current(cx);
                if let Err(message) = goal.validate() {
                    self.notice = Some(format!("Add an outcome and a way to verify it. {message}"));
                    return None;
                }
                let index = g.editing.unwrap_or(plan.goals.len());
                if let Some(entry) = plan.goals.get_mut(index) {
                    *entry = goal;
                } else {
                    plan.goals.push(goal);
                }
                plan.active = Some(index);
                if plan.target != g.target {
                    for entry in &mut plan.goals {
                        entry.synthetic_trial = None;
                    }
                }
                plan.target = g.target;
                plan.rattle = g.rattle;
            }
            GoalAction::Pause if plan.active.is_some() => plan.active = None,
            GoalAction::Delete if g.editing.is_some() => {
                g.confirm_delete = true;
                return None;
            }
            GoalAction::ConfirmDelete if g.confirm_delete && !dirty => {
                let i = g.editing?;
                plan.goals.remove(i);
                plan.active = match plan.active {
                    Some(n) if n == i => None,
                    Some(n) if n > i => Some(n - 1),
                    other => other,
                };
                g.confirm_delete = false;
            }
            _ => return None,
        }
        if let Err(message) = plan.validate() {
            self.notice = Some(message.into());
            return None;
        }
        Some(development(Operation::SaveGoals {
            project,
            previous: home.goals.revision,
            plan: Box::new(plan),
        }))
    }
}
