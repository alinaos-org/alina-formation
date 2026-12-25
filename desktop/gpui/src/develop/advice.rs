//! Optional, prompt-free advice for a single draft. Applying a choice
//! updates the editor only. The normal review and billing checks still run.
use super::*;
use crate::protocol::{NATIVE, RouteMode, RoutePreview, TaskKind};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SuggestAction {
    Open,
    Task(TaskKind),
    Detect,
    Mode(RouteMode),
    Toggle(usize),
    Inventory,
    Model(usize),
    Omit,
    Check,
    Apply,
}

const TTL: Duration = Duration::from_secs(60);

pub(super) fn tool(origin: Origin) -> Option<Recipient> {
    match origin {
        Origin::Codex => Some(Recipient::Codex),
        Origin::ClaudeCode => Some(Recipient::ClaudeCode),
        Origin::Gemini => Some(Recipient::Gemini),
        Origin::Ollama => Some(Recipient::Ollama),
        _ => None,
    }
}

pub(super) struct Chosen {
    stamp: [u64; 10],
    provider: Recipient,
    model: Option<Model>,
    route: SuggestedRoute,
}

pub(super) struct Advice {
    pub task: TaskKind,
    pub manual: bool,
    pub mode: RouteMode,
    pub preferred: RouteMode,
    pub rule: bool,
    pub unreadable: bool,
    pub enabled: [bool; 3],
    pub local: Option<Model>,
    pub inventory: bool,
    pub result: Option<(Box<RoutePreview>, Instant)>,
}

impl Advice {
    fn new(d: &Desk, cx: &App) -> Self {
        let task = TaskKind::detect(&value(&d.fields.goal, cx));
        let (mode, rule, unreadable) = reviews::role_priority(task);
        let mut enabled = [false; 3];
        for client in d
            .team
            .members
            .iter()
            .map(|m| m.provider)
            .chain(d.also.iter().copied())
        {
            if let Some(i) = client.subscription() {
                enabled[i] = true;
            }
        }
        Self {
            task,
            manual: false,
            enabled,
            local: d.selected.clone(),
            mode,
            preferred: mode,
            rule,
            unreadable,
            inventory: false,
            result: None,
        }
    }
    fn set_task(&mut self, task: TaskKind, manual: bool) {
        self.manual = manual;
        self.task = task;
        (self.preferred, self.rule, self.unreadable) = reviews::role_priority(task);
        self.mode = self.preferred;
        self.result = None;
    }
    pub(super) fn next_task(&self) -> TaskKind {
        let i = TaskKind::ALL
            .iter()
            .position(|&v| v == self.task)
            .unwrap_or(0);
        TaskKind::ALL[(i + 1) % TaskKind::ALL.len()]
    }
    pub(super) fn next_mode(&self) -> RouteMode {
        let modes = reviews::ROLE_MODES;
        let i = modes.iter().position(|m| *m == self.mode).unwrap_or(0);
        modes[(i + 1) % modes.len()]
    }
    pub(super) fn fresh(&self) -> Option<&RoutePreview> {
        let (r, t) = self.result.as_ref()?;
        (t.elapsed() < TTL && r.task == self.task).then_some(r)
    }
    pub(super) fn picked(&self) -> Option<(Recipient, SuggestedRoute)> {
        let p = self.fresh()?;
        let (origin, note) = p.route_note(self.mode, self.manual, self.local.is_some())?;
        if (self.mode == RouteMode::LocalOnly
            || self.preferred == RouteMode::LocalOnly
            || self.unreadable)
            && origin != Origin::Ollama
        {
            return None;
        }
        if let Some(i) = NATIVE.iter().position(|&o| o == note.baseline)
            && !self.enabled[i]
        {
            return None;
        }
        if origin == Origin::Ollama {
            self.local.as_ref()?;
        } else if !self.enabled[NATIVE.iter().position(|&o| o == origin)?] {
            return None;
        }
        Some((
            tool(origin)?,
            SuggestedRoute {
                note,
                task: self.task,
            },
        ))
    }
    pub(super) fn received(&mut self, r: Box<RoutePreview>, cx: &mut Context<Desktop>) {
        self.result = Some((r, Instant::now()));
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(TTL).await;
            let _ = view.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }
}
impl Desk {
    fn stamp(&self, cx: &App) -> [u64; 10] {
        let f = &self.fields;
        [
            &f.goal,
            &f.constraints,
            &f.acceptance,
            &f.decisions,
            &f.questions,
            &f.quote,
            &f.lines,
            &f.role,
            &f.instructions,
            &f.deliverable,
        ]
        .map(|field| field.read(cx).revision)
    }
    pub(super) fn suggestion(&self, cx: &App) -> Option<SuggestedRoute> {
        let original = self.chosen.as_ref()?;
        (self.also.is_empty()
            && self.team.members[self.role].provider == original.provider
            && self.selected == original.model
            && self.stamp(cx) == original.stamp)
            .then_some(original.route)
    }
}
impl Local {
    pub(super) fn suggest_action(
        &mut self,
        action: SuggestAction,
        cx: &mut Context<Desktop>,
    ) -> Option<Command> {
        let d = &mut self.dev;
        let project = d.project()?;
        if action == U::Open && d.step == Step::Draft {
            if value(&d.fields.goal, cx).is_empty() {
                self.notice = Some("Enter an objective to suggest a tool.".into());
                d.focus_goal = true;
                return None;
            }
            d.advice = Some(Advice::new(d, cx));
            d.change(Step::Suggest);
            d.focus_goal = true;
            self.plans = [None; 3];
            return None;
        }
        if d.step != Step::Suggest {
            return None;
        }
        let s = d.advice.as_mut()?;
        // Preferences can change in another window while a result is visible.
        // Discard both the check and the pending selection in that case.
        if matches!(action, U::Check | U::Apply) {
            let current = reviews::role_priority(s.task);
            if current != (s.preferred, s.rule, s.unreadable) {
                (s.preferred, s.rule, s.unreadable) = current;
                s.mode = s.preferred;
                s.result = None;
                self.notice = Some(
                    "Routing preferences changed. Review your choices and check again.".into(),
                );
                return None;
            }
        }
        match action {
            U::Open => return None,
            U::Task(task) => s.set_task(task, true),
            U::Detect => s.set_task(TaskKind::detect(&value(&d.fields.goal, cx)), false),
            U::Mode(mode) if s.preferred != RouteMode::LocalOnly => s.mode = mode,
            U::Toggle(i) if s.mode != RouteMode::LocalOnly && i < 3 => s.enabled[i] = !s.enabled[i],
            U::Inventory => {
                s.result = None;
                s.local = None;
                s.inventory = true;
                self.models.clear();
                return Some(Command::Models);
            }
            U::Model(i) if s.inventory => s.local = Some(self.models.get(i)?.clone()),
            U::Omit => s.local = None,
            U::Check => {
                s.result = None;
                let local_only = s.mode == RouteMode::LocalOnly;
                if local_only && s.local.is_none() {
                    self.notice = Some("Find local models and choose one to check.".into());
                    return None;
                }
                if !local_only && !s.enabled.contains(&true) {
                    self.notice = Some("Select a subscription or use Local only.".into());
                    return None;
                }
                return Some(development(Operation::Suggest {
                    project,
                    task: s.task,
                    mode: s.mode,
                    enabled: if local_only { [false; 3] } else { s.enabled },
                    local: s.local.clone(),
                }));
            }
            U::Apply => {
                let Some((provider, route)) = s.picked() else {
                    self.notice = Some(
                        "No current suggestion. Check again or choose a tool manually.".into(),
                    );
                    return None;
                };
                d.selected = if provider == Recipient::Ollama {
                    s.local.clone()
                } else {
                    None
                };
                d.team.members[d.role].provider = provider;
                d.also.clear();
                self.plans = [None; 3];
                d.chosen = Some(Chosen {
                    stamp: d.stamp(cx),
                    provider,
                    model: d.selected.clone(),
                    route,
                });
                d.change(Step::Draft);
                self.notice = Some(format!(
                    "{} selected for this brief. Review and confirm separately.",
                    provider.label()
                ));
                return None;
            }
            _ => return None,
        }
        s.result = None;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{HistoryAdvice, HistoryHint};

    fn sample() -> Advice {
        Advice {
            task: TaskKind::Code,
            mode: RouteMode::Balanced,
            preferred: RouteMode::Balanced,
            rule: false,
            unreadable: false,
            manual: false,
            enabled: [false, true, true],
            inventory: false,
            local: None,
            result: Some((
                Box::new(RoutePreview {
                    task: TaskKind::Code,
                    selected: Some(Origin::Gemini),
                    remaining: [None, None, Some(30)],
                    local_available: false,
                    history: None,
                    local_history: None,
                    reasons: Default::default(),
                }),
                Instant::now(),
            )),
        }
    }

    #[test]
    fn stale_excluded_or_mismatched_role_choices_are_inert() {
        let mut s = sample();
        assert_eq!(s.picked().unwrap().0, Recipient::Gemini);
        s.enabled[2] = false;
        assert!(s.picked().is_none());
        s.enabled[2] = true;
        s.task = TaskKind::Writing;
        assert!(s.picked().is_none());
        s.task = TaskKind::Code;
        s.unreadable = true;
        assert!(s.picked().is_none());
        s.unreadable = false;
        s.preferred = RouteMode::LocalOnly;
        assert!(s.picked().is_none());
        s.preferred = RouteMode::Balanced;
        s.result.as_mut().unwrap().1 -= TTL;
        assert!(s.picked().is_none());
    }

    #[test]
    fn role_advice_does_not_fall_back_when_a_requested_model_disappears() {
        let mut s = sample();
        s.local = Some(Model {
            name: "offline".into(),
            digest: "f".repeat(64),
        });
        assert!(s.picked().is_none());
        s.mode = RouteMode::LocalOnly;
        s.result.as_mut().unwrap().0.local_available = true;
        assert!(s.picked().is_none());
        s.result.as_mut().unwrap().0.selected = Some(Origin::Ollama);
        assert_eq!(s.picked().unwrap().0, Recipient::Ollama);
        s.local = None;
        assert!(s.picked().is_none());
    }

    #[test]
    fn learned_role_choice_requires_an_included_baseline_and_supported_sample() {
        let mut s = sample();
        s.mode = RouteMode::Quality;
        let p = &mut s.result.as_mut().unwrap().0;
        p.remaining[0] = Some(55);
        p.history = Some(HistoryAdvice {
            baseline: Some(Origin::Codex),
            paired: 10,
            quality: HistoryHint {
                winner: Some(Origin::Gemini),
                reason: String::new(),
            },
            speed: HistoryHint {
                winner: None,
                reason: String::new(),
            },
        });
        assert!(s.picked().is_none());
        s.enabled[0] = true;
        assert!(s.picked().unwrap().1.note.used_history);
        for paired in [0, 7, 513, u32::MAX] {
            s.result
                .as_mut()
                .unwrap()
                .0
                .history
                .as_mut()
                .unwrap()
                .paired = paired;
            assert!(s.picked().is_none());
        }
    }
}
