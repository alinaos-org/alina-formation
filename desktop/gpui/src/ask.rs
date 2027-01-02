//! Each invocation starts a new set of independent native client sessions.
use super::*;
use ReviewAction as A;
use protocol::{GEMINI_MODELS, RouteMode, RoutePreview, TaskKind};

const GEMINI_EFFORTS: [&str; GEMINI_MODELS.len()] = ["Low", "Medium", "High", "XHigh"];

impl TaskKind {
    pub(in crate::local) fn name(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Code => "Code",
            Self::Writing => "Writing",
            Self::Research => "Research",
            Self::Engineering => "Engineering",
            Self::Math => "Math",
            Self::Planning => "Planning",
            Self::Mixed => "Mixed",
        }
    }
}

impl RouteMode {
    pub(in crate::local) fn name(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::TaskFirst => "Task first",
            Self::Allowance => "Most allowance",
            Self::LocalOnly => "Local only",
            Self::Quality => "Quality",
            Self::Speed => "Speed",
        }
    }
    pub(in crate::local) fn explanation(self) -> &'static str {
        match self {
            Self::Balanced => "Add 15 points for task fit to the lowest remaining percentage.",
            Self::TaskFirst => {
                "Prefer the task match whenever eligible, even if its allowance is low."
            }
            Self::Allowance => {
                "Choose the largest remaining percentage across the tightest usage windows."
            }
            Self::LocalOnly => "Use only Ollama. Auto route skips all subscription checks.",
            Self::Quality => {
                "Prefer clear wins on paired ratings or integer checks. Otherwise use Balanced."
            }
            Self::Speed => {
                "Prefer reliable time savings of at least 20%. Ratings may be lower. Otherwise use Balanced."
            }
        }
    }
}

#[path = "priorities.rs"]
mod priorities;
use priorities::Priorities;
pub(in crate::local) fn role_priority(task: TaskKind) -> (RouteMode, bool, bool) {
    let Ok(p) = Priorities::read() else {
        return (RouteMode::LocalOnly, false, true);
    };
    (
        p.resolve(task),
        p.profile != RouteMode::LocalOnly && p.rule(task).is_some(),
        false,
    )
}
pub(in crate::local) const MODES: [RouteMode; 6] = [
    RouteMode::Quality,
    RouteMode::Speed,
    RouteMode::Balanced,
    RouteMode::TaskFirst,
    RouteMode::Allowance,
    RouteMode::LocalOnly,
];

struct Routing {
    revision: u64,
    model: Model,
    task: TaskKind,
    manual_task: bool,
    preview: Option<(RoutePreview, std::time::Instant)>,
}
impl RoutePreview {
    pub(in crate::local) fn route_note(
        &self,
        mode: RouteMode,
        manual_task: bool,
        require_local: bool,
    ) -> Option<(Origin, protocol::RouteNote)> {
        let p = self;
        let selected = p.selected?;
        let eligible = |o| {
            protocol::NATIVE
                .iter()
                .zip(p.remaining)
                .any(|(&client, allowance)| client == o && matches!(allowance, Some(1..=100)))
        };
        if (require_local && !p.local_available)
            || (selected == Origin::Ollama && !p.local_available)
            || (selected != Origin::Ollama && !eligible(selected))
            || (mode == RouteMode::LocalOnly && selected != Origin::Ollama)
        {
            return None;
        }
        let mut note = protocol::RouteNote {
            mode,
            baseline: selected,
            manual_task,
            paired: 0,
            used_history: false,
        };
        if matches!(mode, RouteMode::Quality | RouteMode::Speed) {
            let history = p.history.as_ref()?;
            note.baseline = history.baseline?;
            note.paired = history.paired.try_into().ok()?;
            let leader = if mode == RouteMode::Quality {
                history.quality.winner
            } else {
                history.speed.winner
            };
            if !eligible(note.baseline) || leader.unwrap_or(note.baseline) != selected {
                return None;
            }
            note.used_history = leader.is_some();
        }
        note.consistent(self.task, selected)
            .then_some((selected, note))
    }
}
impl Routing {
    fn confirmed(&self, mode: RouteMode, revision: u64) -> Option<(Origin, protocol::RouteNote)> {
        let p = self.current(revision)?;
        p.route_note(mode, self.manual_task, true)
    }

    fn current(&self, revision: u64) -> Option<&RoutePreview> {
        let (p, checked) = self.preview.as_ref()?;
        (self.revision == revision
            && p.task == self.task
            && checked.elapsed() < Duration::from_secs(60))
        .then_some(p)
    }
}
impl Review {
    pub(in crate::local) fn focus_recommendation(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) {
        if let Screen::Ask(a) = &mut self.screen
            && std::mem::take(&mut a.focus_result)
            && !a.prompt.read(cx).focus.is_focused(window)
        {
            a.route_focus.focus(window, cx);
        }
    }
    pub(in crate::local) fn route_received(
        &mut self,
        preview: RoutePreview,
        cx: &mut Context<Desktop>,
    ) {
        if let Screen::Ask(ask) = &mut self.screen
            && let Some(r) = &mut ask.routing
        {
            ask.focus_result = true;
            r.preview = Some((preview, std::time::Instant::now()));
            cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(60))
                    .await;
                let _ = view.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
    }
}

pub(super) struct Ask {
    pub(super) prompt: Entity<Editor>,
    local: usize,
    pub(super) include_local: bool,
    enabled: [bool; 3],
    gemini: usize,
    confirmed: Option<u64>,
    route_focus: FocusHandle,
    focus_result: bool,
    routing: Option<Routing>,
    mode: RouteMode,
    pub(super) preference_error: bool,
    priorities: Priorities,
    editing_task: Option<TaskKind>,
    check_remote: bool,
    controls: Option<Controls>,
}

impl Ask {
    pub(super) fn routing(&self) -> bool {
        self.routing.is_some()
    }
    pub(super) fn new(
        draft: Option<SubscriptionDraft>,
        prefer_subscriptions: bool,
        cx: &mut Context<Desktop>,
    ) -> Self {
        let saved = Priorities::read();
        let preference_error = saved.is_err();
        let priorities = saved.unwrap_or_else(|_| Priorities::offline());
        Self {
            preference_error,
            mode: priorities.profile,
            priorities,
            editing_task: None,
            check_remote: false,
            prompt: editor(
                cx,
                "Ask the selected models one question…",
                if draft.is_some() { 8 } else { 4 },
                6144,
                draft.as_ref().map_or("", |d| d.prompt.as_str()),
            ),
            local: 0,
            include_local: draft.is_none() && !prefer_subscriptions,
            enabled: draft
                .as_ref()
                .map_or([!prefer_subscriptions, true, true], |d| {
                    [d.codex, d.claude, d.gemini]
                }),
            gemini: 1,
            confirmed: None,
            route_focus: cx.focus_handle().tab_stop(true),
            focus_result: false,
            routing: None,
            controls: None,
        }
    }
    pub(super) fn revoke_confirmation(&mut self) {
        self.confirmed = None;
    }
    pub(super) fn usage_targets(&mut self) -> [bool; 3] {
        self.confirmed = None;
        if self.managing() {
            [true; 3]
        } else {
            self.enabled
        }
    }
    fn detect(&self, cx: &App) -> TaskKind {
        TaskKind::detect(self.prompt.read(cx).value())
    }

    pub(super) fn has_candidates(&self, task: Option<TaskKind>, cx: &App) -> bool {
        self.enabled.contains(&true)
            || self
                .priorities
                .resolve(task.unwrap_or_else(|| self.detect(cx)))
                == RouteMode::LocalOnly
    }

    pub(super) fn editing_priority(&self) -> bool {
        self.editing_task.is_some()
    }

    fn invalidate(&mut self) {
        self.confirmed = None;
        if let Some(route) = &mut self.routing {
            route.preview = None;
        }
    }

    fn set_priority(&mut self, mode: RouteMode) {
        self.check_remote = self.routing.is_some()
            && mode != RouteMode::LocalOnly
            && (self.mode == RouteMode::LocalOnly || self.check_remote);
        self.mode = mode;
    }

    pub(super) fn change_mode(&mut self, mode: RouteMode) {
        self.invalidate();
        self.set_priority(mode);
        self.preference_error = self.priorities.select(mode).is_err();
    }

    pub(super) fn priority_action(
        &mut self,
        action: A,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) -> Option<&'static str> {
        self.invalidate();
        match action {
            A::Priorities => {
                self.editing_task = Some(
                    self.routing
                        .as_ref()
                        .map_or_else(|| self.detect(cx), |r| r.task),
                );
                self.route_focus.focus(window, cx);
            }
            A::RuleTask(task) if self.editing_task.is_some() => self.editing_task = Some(task),
            A::SetRule(mode) => {
                let task = self.editing_task?;
                if self.priorities.save_rule(task, mode).is_err() {
                    return Some(
                        "Could not save. Reopen the question and check the preference files.",
                    );
                }
                let next = self
                    .routing
                    .as_ref()
                    .map_or(self.priorities.profile, |r| self.priorities.resolve(r.task));
                self.set_priority(next);
                self.preference_error = false;
            }
            _ => {}
        }
        None
    }
    fn local_route(&self, revision: u64) -> bool {
        matches!(
            self.mode,
            RouteMode::LocalOnly | RouteMode::Quality | RouteMode::Speed
        ) && self
            .routing
            .as_ref()
            .and_then(|r| r.current(revision))
            .is_some_and(|p| p.local_available && p.selected == Some(Origin::Ollama))
    }
    fn targets(&self, revision: u64) -> [bool; 3] {
        let Some(r) = &self.routing else {
            return self.enabled;
        };
        if self.mode == RouteMode::LocalOnly {
            return [false; 3];
        }
        let choice = r.current(revision).and_then(|p| p.selected);
        std::array::from_fn(|i| self.enabled[i] && Some(protocol::NATIVE[i]) == choice)
    }
    fn ready(&self, models: &[Model], cx: &App) -> bool {
        let revision = self.prompt.read(cx).revision;
        self.confirmed == Some(revision)
            && (self.local_route(revision) || self.targets(revision).contains(&true))
            && !self.managing()
            && !self.editing_priority()
            && if self.include_local {
                models
                    .get(self.local)
                    .is_some_and(|m| self.routing.as_ref().is_none_or(|r| *m == r.model))
            } else {
                self.routing.is_none() && self.enabled.iter().filter(|&&v| v).count() >= 2
            }
            && self.prompt.read(cx).value().trim().len() <= 6144
            && !self.prompt.read(cx).value().trim().is_empty()
    }
    pub(super) fn apply(
        &mut self,
        action: A,
        project: i64,
        models: &[Model],
        cx: &App,
    ) -> Option<Command> {
        if self.editing_priority() {
            return None;
        }
        match action {
            A::Manual => {
                self.routing = None;
            }
            A::CompareLocalHistory(i) if self.mode == RouteMode::LocalOnly => {
                self.confirmed = None;
                let route = self.routing.as_ref()?;
                let p = route.current(self.prompt.read(cx).revision)?;
                if p.selected != Some(Origin::Ollama)
                    || models.get(self.local) != Some(&route.model)
                {
                    return None;
                }
                let choice = &p.local_history.as_ref()?.comparisons.get(i)?.alternative;
                self.local = models.iter().position(|m| m == choice)?;
                let task = route.manual_task.then_some(route.task);
                return self.apply(A::Recommend(task), project, models, cx);
            }
            A::Recommend(task) | A::Recheck(task) => {
                self.confirmed = None;
                if !self.include_local {
                    return None;
                }
                let editor = self.prompt.read(cx);
                let revision = editor.revision;
                let manual_task = task.is_some();
                let task = task.unwrap_or_else(|| TaskKind::detect(editor.value()));
                let next = self.priorities.resolve(task);
                // Correcting a task or editing the question must never silently
                // turn a local-only check into a subscription probe.
                if matches!(action, A::Recheck(_))
                    && self
                        .routing
                        .as_ref()
                        .is_some_and(|r| r.task == task && r.revision == revision)
                {
                    self.check_remote = false;
                }
                self.set_priority(next);
                self.routing = Some(Routing {
                    revision,
                    model: models.get(self.local)?.clone(),
                    task,
                    manual_task,
                    preview: None,
                });
                if self.check_remote {
                    self.focus_result = true;
                    return None;
                }
                return Some(Command::RecommendRoute {
                    project,
                    task,
                    mode: self.mode,
                    gemini: Some(GEMINI_MODELS[self.gemini].into()),
                    model: models.get(self.local)?.clone(),
                    enabled: self.enabled,
                });
            }
            A::Native(i) => {
                self.routing = None;
                self.enabled[i] = !self.enabled[i];
            }
            A::LocalModel(i) => {
                self.routing = None;
                self.local = i;
            }
            A::GeminiModel(i) => {
                self.routing = None;
                self.gemini = i;
            }
            A::Included => {
                let p = self.prompt.read(cx);
                self.confirmed = (self.confirmed != Some(p.revision)
                    && !p.value().trim().is_empty())
                .then_some(p.revision);
                return None;
            }
            A::ToggleOllama => {
                self.confirmed = None;
                self.routing = None;
                self.include_local = !self.include_local;
                self.local = 0;
                if self.include_local && models.is_empty() {
                    return Some(Command::Models);
                }
            }
            A::RefreshLocal if self.include_local => {
                self.routing = None;
                self.local = 0;
                self.confirmed = None;
                return Some(Command::Models);
            }
            A::RunLive if self.ready(models, cx) => {
                self.confirmed = None;
                // Capture the approved destination and annotation together.
                // Expiring just after ready() must never expose manual targets.
                let revision = self.prompt.read(cx).revision;
                let confirmed = match &self.routing {
                    Some(r) => Some(r.confirmed(self.mode, revision)?),
                    None => None,
                };
                let route = confirmed.map(|(_, note)| note);
                if matches!(confirmed, Some((Origin::Ollama, _))) {
                    return Some(Command::Send {
                        task: self.routing.as_ref().map(|r| r.task),
                        route,
                        project: Some(project),
                        id: None,
                        lane: 0,
                        model: models[self.local].clone(),
                        prompt: self.prompt.read(cx).value().to_owned(),
                    });
                }
                let [codex, claude, google] = match confirmed {
                    Some((chosen, _)) => {
                        std::array::from_fn(|i| self.enabled[i] && protocol::NATIVE[i] == chosen)
                    }
                    None => self.enabled,
                };
                if !self.include_local {
                    return Some(Command::AskSubscriptions {
                        project,
                        prompt: self.prompt.read(cx).value().to_owned(),
                        codex,
                        claude,
                        gemini: google.then(|| GEMINI_MODELS[self.gemini].into()),
                        included_only_confirmed: true,
                    });
                }
                return Some(Command::Ask {
                    task: self.routing.as_ref().map(|r| r.task),
                    route,
                    project,
                    model: models[self.local].clone(),
                    prompt: self.prompt.read(cx).value().to_owned(),
                    codex,
                    claude,
                    gemini: google.then(|| GEMINI_MODELS[self.gemini].into()),
                    included_only_confirmed: true,
                });
            }
            _ => {}
        }
        self.confirmed = None;
        None
    }
}

impl Desktop {
    fn route_modes(&self, a: &Ask, cx: &Context<Self>) -> Div {
        let mut modes = row().flex_wrap().child(heading("Auto route", 14.));
        let task = a
            .routing
            .as_ref()
            .map(|r| r.task)
            .or_else(|| a.priorities.any().then(|| a.detect(cx)));
        let effective = task.map_or(a.mode, |t| a.priorities.resolve(t));
        for mode in MODES {
            let on = mode == effective;
            modes = modes.child(
                self.review_button(
                    cx,
                    format!("mode-{}", mode.name()),
                    mode.name(),
                    on,
                    Chat(LocalAction::Review(A::Mode(mode))),
                )
                .aria_label(format!(
                    "Auto route. {}. {} {}",
                    mode.name(),
                    if on { "Selected." } else { "" },
                    mode.explanation()
                )),
            );
        }
        if let Some(task) = task.filter(|_| a.priorities.any()) {
            let note = if a.priorities.explicit {
                "Explicit choice for this draft".to_owned()
            } else if a.priorities.profile == RouteMode::LocalOnly {
                "Local only overrides task priorities".to_owned()
            } else if a.priorities.rule(task).is_some() {
                format!("Saved for {}", task.name())
            } else {
                format!("{} uses profile default", task.name())
            };
            modes = modes.child(tag(note, MUTED));
        }
        modes
    }
    pub(super) fn ask_body(
        &self,
        a: &Ask,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        if let Some(task) = a.editing_task {
            return self.priority_body(a, task, body, cx);
        }
        if let Some(controls) = &a.controls {
            return self.controls_body(controls, body, window, cx);
        }
        let action = |x| Chat(LocalAction::Review(x));
        let models = &self.local.models;
        if let Some(route) = &a.routing {
            return self.route_body(a, route, body, window, cx);
        }
        let confirmed = a.confirmed == Some(a.prompt.read(cx).revision);
        let count = usize::from(a.include_local) + a.enabled.iter().filter(|&&on| on).count();
        let mut recipients = Vec::with_capacity(count);
        if a.include_local {
            recipients.push("Ollama".to_string());
        }
        for (i, origin) in protocol::NATIVE.iter().enumerate() {
            if a.enabled[i] {
                recipients.push(if *origin == Origin::Gemini {
                    format!("Gemini {}", GEMINI_EFFORTS[a.gemini])
                } else {
                    origin.label().to_string()
                });
            }
        }
        let scope = if a.include_local {
            "Includes a local model"
        } else {
            "Subscriptions only"
        };
        let selected = if recipients.is_empty() {
            "No providers selected".to_string()
        } else {
            recipients.join(", ")
        };
        let recipients = format!("{scope}. {selected}. API fallback is off.");
        body=body.child(heading(if a.include_local {"One question, side by side"}else{"Subscriptions only"},24.))
            .child(label("Each client receives the same question in a fresh session. Formation adds no chat history or files.",14.,MUTED))
            .child(views::field(&a.prompt,window,cx))
            .child(row().flex_wrap().child(heading("Providers",17.)).child(tag(format!("{count} selected"),MUTED)).child(spacer())
                .when(a.enabled.contains(&true),|r|r.child(self.review_button(cx,"check-usage","Check usage",false,Chat(LocalAction::CheckUsage))
                    .aria_label(format!("Check usage. {recipients} Check selected subscriptions without sending the question."))))
                .when(a.include_local, |r|r.child(self.review_button(cx,"refresh-local","Refresh Ollama",false,action(A::RefreshLocal)))));
        let mut panels = vec![];
        let mut local = card()
            .p_4()
            .gap_2()
            .child(heading("Ollama", 17.))
            .child(label(
                if a.include_local {
                    "Local compute"
                } else {
                    "Off"
                },
                13.,
                if a.include_local { ACCENT } else { MUTED },
            ));
        if a.include_local && models.is_empty() {
            local = local.child(label(
                "Start Ollama with cloud disabled, then refresh.",
                14.,
                MUTED,
            ));
        }
        for (i, m) in models.iter().enumerate().filter(|_| a.include_local) {
            local = local.child(
                self.review_button(
                    cx,
                    format!("local-{i}"),
                    &m.name,
                    i == a.local,
                    action(A::LocalModel(i)),
                )
                .flex_wrap(),
            );
        }
        panels.push(local.child(spacer()).child(self.review_button(
            cx,
            "toggle-ollama",
            if a.include_local {
                "Exclude Ollama"
            } else {
                "Include Ollama"
            },
            false,
            action(A::ToggleOllama),
        )));
        for (i, (title, source, detail)) in [
            ("Codex", "ChatGPT sign-in", "Client default"),
            ("Claude Code", "Claude.ai sign-in", "Client default"),
            ("Gemini", "Google via agy", "Gemini 4 Hydrogen"),
        ]
        .iter()
        .enumerate()
        {
            panels.push(
                card()
                    .gap_2()
                    .p_4()
                    .child(heading(*title, 17.))
                    .child(label(*source, 13., three::COLORS[i + 1]))
                    .child(label(*detail, 14., MUTED))
                    .child(if a.enabled[i] {
                        self.local.plan_label(i)
                    } else {
                        label("Off", 12., MUTED)
                    })
                    .child(spacer())
                    .child(
                        self.review_button(
                            cx,
                            format!("native-{i}"),
                            if a.enabled[i] {
                                "✓   Selected"
                            } else {
                                "Add provider"
                            },
                            a.enabled[i],
                            action(A::Native(i)),
                        )
                        .aria_label(format!(
                            "{} subscription. {}. {}",
                            title,
                            if a.enabled[i] { "Selected" } else { "Off" },
                            self.local.plan_info(i).0
                        )),
                    ),
            );
        }
        body = body.child(self.columns(window, panels));
        if a.enabled[2] {
            let mut effort = row().flex_wrap().child(heading("Gemini effort", 14.));
            for (i, name) in GEMINI_EFFORTS.iter().enumerate() {
                effort = effort.child(
                    self.review_button(
                        cx,
                        format!("gemini-{i}"),
                        *name,
                        a.gemini == i,
                        action(A::GeminiModel(i)),
                    )
                    .aria_label(format!(
                        "Gemini effort. {name}{}",
                        if a.gemini == i { ". Selected" } else { "" }
                    )),
                );
            }
            body = body.child(effort);
        }
        let mut controls = row()
            .flex_wrap()
            .child(
                self.review_button(
                    cx,
                    "confirm-plan",
                    if confirmed {
                        "✓   Included usage available and paid extras off"
                    } else {
                        "Confirm included usage and paid extras off"
                    },
                    confirmed,
                    action(A::Included),
                )
                .aria_label(format!(
                    "{}. {recipients}",
                    if confirmed {
                        "Included usage and paid extras off confirmed. Activate to clear"
                    } else {
                        "Confirm included usage and paid extras off"
                    }
                ))
                .bg(rgb(if confirmed { ACCENT_SOFT } else { Tone::Raised })),
            )
            .child(spacer());
        if a.ready(models, cx) && !self.local.busy() {
            controls = controls.child(
                self.review_primary(
                    cx,
                    "send-live",
                    &format!("Ask {count} models"),
                    action(A::RunLive),
                )
                .aria_label(format!(
                    "Ask {count} models. {recipients} Send the same question to each."
                )),
            );
        } else {
            controls = controls.child(tag(
                if !a.include_local && count < 2 {
                    "Select at least two subscriptions"
                } else if count < 2 {
                    "Select a remote provider"
                } else if a.include_local && models.is_empty() {
                    "Waiting for Ollama"
                } else if a.prompt.read(cx).value().trim().len() > 6144 {
                    "Shorten the question to 6,144 bytes"
                } else if a.prompt.read(cx).value().trim().is_empty() {
                    "Enter a question"
                } else {
                    "Confirm usage to send"
                },
                MUTED,
            ));
        }
        body.child(separator()).child(label("Check usage contacts selected clients without sending your question. Verify paid extras separately. API fallback is off.",14.,MUTED)).child(controls)
            .when(a.include_local, |body| body.child(self.route_modes(a,cx))
            .child(label(format!("{} Manual comparisons use the selections above.",if a.priorities.any() {a.priorities.resolve(a.detect(cx))} else {a.mode}.explanation()),13.,MUTED)))
            .when(!a.include_local, |body|body.child(label(format!("{selected} · No local answer or automatic routing."),13.,MUTED)))
    }
}

impl Local {
    pub(in crate::local) fn plan_index(origin: Origin) -> Option<usize> {
        protocol::NATIVE.iter().position(|o| *o == origin)
    }

    pub(super) fn plan_label(&self, i: usize) -> Div {
        let (text, color) = self.plan_info(i);
        label(text, 12., color)
    }
    pub(in crate::local) fn plan_info(&self, i: usize) -> (String, Tone) {
        let Some((status, checked)) = self.plans[i] else {
            return (
                if self.checking {
                    "Checking usage…"
                } else {
                    "Usage not checked"
                }
                .into(),
                MUTED,
            );
        };
        let (text, color) = plan_summary(status);
        let age = checked.elapsed().as_secs() / 60;
        if age >= 1 {
            (format!("{text} · {age}m ago"), MUTED)
        } else {
            (text, color)
        }
    }
}

fn plan_summary(status: PlanStatus) -> (String, Tone) {
    let warn = three::COLORS[2];
    match status {
        PlanStatus::Unavailable => ("Usage unavailable · Check client".into(), warn),
        PlanStatus::Codex {
            credits_available,
            included,
            primary,
            secondary,
        } => {
            let (mut text, color) = match included {
                Some(true) => (String::from("Included at check"), ACCENT),
                Some(false) => (String::from("Limited"), warn),
                None if credits_available == Some(true) => {
                    (String::from("Blocked · Credits available"), warn)
                }
                None => (String::from("Blocked · Verify plan and credits"), warn),
            };
            if let Some(n) = primary {
                text.push_str(&format!(" · {n}% used"));
            }
            if let Some(n) = secondary {
                text.push_str(&format!(" · {n}% secondary"));
            }
            (text, color)
        }
        PlanStatus::Claude { limited: true, .. } => ("Claude limit reached".into(), warn),
        PlanStatus::Claude {
            used: Some(n),
            window: Some(window),
            ..
        } => {
            let span = match window {
                protocol::Window::FiveHour => "5h",
                protocol::Window::SevenDay => "7d",
            };
            (format!("{span} · {n}% used · Check /usage"), ACCENT)
        }
        PlanStatus::Claude { .. } => ("Verify credits off in /usage".into(), MUTED),
        PlanStatus::GeminiCreditsBlocked => ("Blocked · Check AI credits setting".into(), warn),
        PlanStatus::Gemini {
            available: false, ..
        } => ("Gemini quota exhausted".into(), warn),
        PlanStatus::Gemini {
            minimum_remaining: n,
            ..
        } => {
            let value = if n == 0 {
                "<1".to_string()
            } else {
                n.to_string()
            };
            (
                format!("{value}% left · AI credits off for this run"),
                if n <= 10 { warn } else { ACCENT },
            )
        }
    }
}

struct Controls {
    policy: protocol::SubscriptionPolicy,
    caps: [Entity<Editor>; 3],
    reserve: Entity<Editor>,
    clear: [bool; 3],
}

impl Review {
    pub(in crate::local) fn load_subscriptions(
        &mut self,
        policy: protocol::SubscriptionPolicy,
        cx: &mut Context<Desktop>,
    ) {
        if let Screen::Ask(ask) = &mut self.screen {
            let caps = policy.settings.daily.map(|n| {
                editor(
                    cx,
                    "No local cap",
                    1,
                    12,
                    &n.map(|v| v.to_string()).unwrap_or_default(),
                )
            });
            let reserve = editor(cx, "0", 1, 8, &policy.settings.reserve_pct.to_string());
            ask.controls = Some(Controls {
                policy,
                caps,
                reserve,
                clear: [false; 3],
            });
        }
    }
    pub(in crate::local) fn back_to_ask(&mut self) -> bool {
        if let Screen::Ask(a) = &mut self.screen {
            a.confirmed = None;
            return a.editing_task.take().is_some()
                || a.controls.take().is_some()
                || a.routing.take().is_some();
        }
        false
    }
}

impl Ask {
    pub(super) fn managing(&self) -> bool {
        self.controls.is_some()
    }
    pub(super) fn manage(&mut self, action: A, cx: &App) -> Result<Option<Command>, &'static str> {
        self.confirmed = None;
        if let Some(r) = &mut self.routing {
            r.preview = None;
        }
        if matches!(action, A::Subscriptions) {
            return Ok(Some(Command::Subscriptions));
        }
        let Some(c) = &mut self.controls else {
            return Ok(None);
        };
        match action {
            A::Parallel(n) => c.policy.settings.parallel = n,
            A::ClearBlock(i) if c.policy.blocked[i] => c.clear[i] = !c.clear[i],
            A::SaveSubscriptions => {
                let mut settings = c.policy.settings;
                for (i, limit) in c.caps.iter().enumerate() {
                    let value = limit.read(cx).value().trim();
                    settings.daily[i] =
                        if value.is_empty() {
                            None
                        } else {
                            Some(value.parse().map_err(
                                |_| "Enter a whole daily request count or leave it blank.",
                            )?)
                        };
                }
                settings.reserve_pct = c
                    .reserve
                    .read(cx)
                    .value()
                    .trim()
                    .parse()
                    .map_err(|_| "Reserve must be a whole percentage from 0 to 99.")?;
                return Ok(Some(Command::SetSubscriptions {
                    revision: c.policy.revision,
                    settings,
                    clear_blocks: c.clear,
                }));
            }
            _ => {}
        }
        Ok(None)
    }
}

impl Desktop {
    fn controls_body(
        &self,
        c: &Controls,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let action = |a| Chat(LocalAction::Review(a));
        let p = &c.policy;
        body=body.child(row().flex_wrap().child(heading("Subscription controls",23.)).child(spacer())
            .child(tag("No API fallback",MUTED))
            .child(self.review_button(cx,"check-clients","Check all three",false,Chat(LocalAction::CheckUsage))))
            .child(label(format!("All personal projects  ·  {} UTC  ·  Each submitted prompt counts once, including retries and reviews. Counts reset at midnight UTC.",p.day),14.,MUTED))
            .child(label("Daily requests in Formation  ·  Enter 0 to pause a provider or leave blank for no local cap. Provider quotas still apply.",14.,INK));
        let mut cards = vec![];
        for (i, origin) in protocol::NATIVE.iter().enumerate() {
            let used = p.starts[i];
            let cap = p.settings.daily[i];
            let (status, color) = if let Some(at) = p.resumes[i] {
                (
                    format!("Plan full · Again in {}", crate::bench::wait(at)),
                    three::COLORS[2],
                )
            } else if p.blocked[i] {
                ("Usage alert".into(), three::COLORS[2])
            } else if cap == Some(0) {
                ("Paused".into(), MUTED)
            } else if let Some(max) = cap {
                (
                    format!("{} left", max.saturating_sub(used)),
                    if used >= max {
                        three::COLORS[2]
                    } else {
                        ACCENT
                    },
                )
            } else {
                ("No local cap".into(), MUTED)
            };
            cards.push(
                card()
                    .p_4()
                    .gap_2()
                    .child(heading(origin.label(), 17.))
                    .child(self.local.plan_label(i))
                    .child(separator())
                    .child(
                        row()
                            .flex_wrap()
                            .child(label(format!("{used} attempts today"), 14., INK))
                            .child(spacer())
                            .child(tag(status, color)),
                    )
                    .child(label("Daily request cap", 13., MUTED))
                    .child(views::field(&c.caps[i], window, cx))
                    .when(p.blocked[i], |panel| {
                        panel.child(self.review_button(
                            cx,
                            format!("resume-{i}"),
                            if c.clear[i] {
                                "✓ Resume on save"
                            } else if p.resumes[i].is_some() {
                                "Ask again sooner"
                            } else {
                                "Billing checked · Resume"
                            },
                            c.clear[i],
                            action(A::ClearBlock(i)),
                        ))
                    }),
            );
        }
        let mut parallel = row()
            .flex_wrap()
            .child(heading("Concurrent subscriptions", 15.));
        for n in 1..=3 {
            parallel = parallel.child(self.review_button(
                cx,
                format!("slots-{n}"),
                n.to_string(),
                p.settings.parallel == n,
                action(A::Parallel(n)),
            ));
        }
        body.child(self.columns(window,cards))
            .child(card().p_4().gap_2()
                .child(parallel.child(label("Ollama runs independently. Starting order rotates.",13.,MUTED)))
                .child(row().flex_wrap().child(heading("Keep above",15.)).child(div().w(px(82.)).child(views::field(&c.reserve,window,cx)))
                    .child(label("% remaining in every reported window",14.,INK)))
                .child(label("A positive reserve blocks Claude because it cannot report remaining quota before sending. At 0%, check /usage and disable paid extras yourself.",13.,MUTED)))
            .child(row().flex_wrap().child(label("Checks send no question. Quota can change during a request.",13.,MUTED))
                .child(spacer()).child(self.review_primary(cx,"save-subscriptions","Save controls",action(A::SaveSubscriptions))))
    }
}

impl Desktop {
    fn route_body(
        &self,
        a: &Ask,
        r: &Routing,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let action = |x| Chat(LocalAction::Review(x));
        let revision = a.prompt.read(cx).revision;
        let local = self.local.models.get(a.local);
        let preview = r.current(revision).filter(|_| local == Some(&r.model));
        let selected = preview.and_then(|p| p.selected);
        let busy = self.local.busy();
        let local_only = a.mode == RouteMode::LocalOnly || selected == Some(Origin::Ollama);
        let title = if busy && a.mode == RouteMode::LocalOnly {
            "Checking Ollama…".to_owned()
        } else if busy {
            "Checking selected clients…".to_owned()
        } else if selected == Some(Origin::Ollama) {
            format!(
                "{} · Local only",
                local.map_or("Ollama", |m| m.name.as_str())
            )
        } else if let Some(origin) = selected {
            let provider = if origin == Origin::Gemini {
                GEMINI_MODELS[a.gemini]
            } else {
                origin.label()
            };
            format!(
                "{} + {provider}",
                local.map_or("Ollama", |m| m.name.as_str())
            )
        } else if preview.is_some_and(|p| !p.local_available) {
            "Ollama model unavailable. Refresh the local list.".to_owned()
        } else if preview.is_some() {
            "No eligible subscription".to_owned()
        } else if a.check_remote {
            "This task uses subscriptions. Choose Check again to contact the selected clients."
                .to_owned()
        } else {
            "Check again before sending".to_owned()
        };
        let mut tasks = row().flex_wrap().child(heading(
            if r.manual_task { "Your task" } else { "Task" },
            15.,
        ));
        for task in TaskKind::ALL {
            tasks = tasks.child(
                self.review_button(
                    cx,
                    format!("route-{}", task.name()),
                    task.name(),
                    task == r.task,
                    action(A::Recommend(Some(task))),
                )
                .aria_label(format!(
                    "{} task. {} {}.",
                    task.name(),
                    if task == r.task { "Selected." } else { "" },
                    a.priorities.resolve(task).name()
                )),
            );
        }
        body=body.child(heading("Automatic routing",24.))
            .child(label("Formation reads the question locally. Only selected subscriptions are checked. No question is sent during routing.",14.,MUTED))
            .child(views::field(&a.prompt,window,cx))
            .child(tasks)
            .child(self.route_modes(a,cx));
        let fit = match r.task {
            TaskKind::Code => "Code favors Codex.",
            TaskKind::Research => "Research favors Gemini.",
            TaskKind::Writing => "Claude needs manual verification. Using available allowance.",
            TaskKind::General => "General uses the largest remaining percentage.",
            TaskKind::Mixed => {
                "Several goals or unclear scope. Select the main task or use allowance."
            }
            TaskKind::Engineering | TaskKind::Math | TaskKind::Planning => {
                "No fixed provider preference for this task."
            }
        };
        let explain = match a.mode {
            RouteMode::Quality | RouteMode::Speed => {
                let hint = preview.and_then(|p| p.history.as_ref()).map(|h| {
                    if a.mode == RouteMode::Quality {
                        &h.quality
                    } else {
                        &h.speed
                    }
                });
                if let Some(hint) = hint {
                    if hint.winner.is_some() {
                        format!("{} from matched history · {}", a.mode.name(), hint.reason)
                    } else {
                        format!("Balanced fallback · {} {fit}", hint.reason)
                    }
                } else {
                    a.mode.explanation().to_owned()
                }
            }
            RouteMode::Allowance | RouteMode::LocalOnly => a.mode.explanation().to_owned(),
            _ => format!("{} {fit}", a.mode.explanation()),
        };
        let mut card = card()
            .p_4()
            .gap_2()
            .child(
                heading(&title, 18.)
                    .id("route-summary")
                    .role(Role::Group)
                    .track_focus(&a.route_focus)
                    .aria_label(format!("{} task. {title}. {explain}", r.task.name()))
                    .focus_visible(crate::ui::reading),
            )
            .child(label(explain, 13., MUTED));
        if let Some(p) = preview.filter(|_| a.mode != RouteMode::LocalOnly) {
            for (i, origin) in protocol::NATIVE.iter().enumerate() {
                let reason = &p.reasons[i];
                let picked = Some(*origin) == selected;
                let text = format!("{}   ·   {reason}", origin.label());
                let aria = if picked {
                    format!("{text}. Selected.")
                } else {
                    text.clone()
                };
                card = card.child(
                    self.review_surface(row(), format!("route-reason-{i}"), cx)
                        .flex_wrap()
                        .child(label(&text, 14., if picked { ACCENT } else { INK }))
                        .when(picked, |v| v.child(tag("Selected", GOOD)))
                        .when_some(
                            p.remaining[i].filter(|_| window.viewport_size().width >= px(880.)),
                            |v, left| {
                                v.child(spacer())
                                    .child(div().w(px(112.)).child(scorecard::bar(
                                        u32::from(left),
                                        100,
                                        scorecard::color(*origin),
                                    )))
                            },
                        )
                        .role(Role::Group)
                        .focusable()
                        .tab_stop(true)
                        .aria_label(aria)
                        .focus_visible(crate::ui::reading),
                );
            }
        }
        let mut bar = row()
            .flex_wrap()
            .child(self.review_button(
                cx,
                "manual-route",
                "Manual selection",
                false,
                action(A::Manual),
            ))
            .child(
                self.review_button(
                    cx,
                    "recheck-route",
                    "Check again",
                    false,
                    action(A::Recheck(r.manual_task.then_some(r.task))),
                )
                .aria_label(if r.manual_task {
                    format!("Check again. Keep your {} task", r.task.name())
                } else {
                    "Check again. Detect task from the current question".to_owned()
                }),
            );
        if let Some(origin) = selected
            && !busy
        {
            let confirmed = a.confirmed == Some(revision);
            bar = bar.child(
                self.review_button(
                    cx,
                    "route-confirm",
                    if confirmed && local_only {
                        "✓  Local model confirmed"
                    } else if local_only {
                        "Confirm local model"
                    } else if confirmed {
                        "✓  Included usage confirmed"
                    } else {
                        "Confirm included usage and paid extras off"
                    },
                    confirmed,
                    action(A::Included),
                )
                .aria_label({
                    let verb = if confirmed { "Unconfirm" } else { "Confirm" };
                    if local_only {
                        format!("{verb} local model only")
                    } else {
                        format!(
                            "{verb} included usage and paid extras off for Ollama and {}",
                            origin.label()
                        )
                    }
                }),
            );
            if a.ready(&self.local.models, cx) {
                let send = if local_only {
                    "Ask Ollama".to_owned()
                } else {
                    format!("Ask Ollama + {}", origin.label())
                };
                bar = bar.child(spacer()).child(self.review_primary(
                    cx,
                    "route-send",
                    &send,
                    action(A::RunLive),
                ));
            }
        }
        let body = body.child(card).child(label("Checks expire in 60 seconds. No paid API or substitute provider will be used if a check fails.",13.,MUTED)).child(bar);
        if a.mode == RouteMode::LocalOnly
            && let Some(info) = preview.and_then(|p| p.local_history.as_ref())
        {
            return body.child(self.local_advice(&r.model, info, cx));
        }
        let Some(history) = preview.and_then(|p| p.history.as_ref()) else {
            return body;
        };
        body.child(self.history_summary(a.mode, history, cx))
    }

    fn local_advice(
        &self,
        selected: &Model,
        info: &protocol::LocalHistory,
        cx: &Context<Self>,
    ) -> Div {
        use protocol::LocalSide;
        let mut view = col()
            .gap_2()
            .child(separator())
            .child(
                row()
                    .flex_wrap()
                    .child(heading("Local comparisons", 16.))
                    .child(tag("Advice only", MUTED)),
            )
            .child(label(&info.summary, 13., MUTED));
        for (i, pair) in info.comparisons.iter().enumerate() {
            let other = &pair.alternative;
            let mut panel = card().p_3().gap_2().child(
                row()
                    .flex_wrap()
                    .child(heading(&other.name, 15.))
                    .child(tag(format!("{} matched questions", pair.paired), GOOD)),
            );
            for (j, (name, hint)) in [("Quality", &pair.quality), ("Speed", &pair.speed)]
                .into_iter()
                .enumerate()
            {
                let lead = match hint.leader {
                    Some(LocalSide::Selected) => selected.name.as_str(),
                    Some(LocalSide::Alternative) => other.name.as_str(),
                    None => "No clear leader",
                };
                panel = panel.child(self.review_surface(row(),format!("local-hint-{i}-{j}"),cx).flex_wrap().gap_2()
                    .role(Role::Group).focusable().tab_stop(true)
                    .aria_label(format!("Local comparison of {} and {}. {} paired questions over 90 days. {name}. {lead}. {}. Advice only.", selected.name,other.name,pair.paired,hint.reason))
                    .focus_visible(crate::ui::reading)
                    .child(label(name,14.,MUTED).w(px(66.)))
                    .child(heading(lead,14.))
                    .child(label(&hint.reason,13.,INK)));
            }
            if self.local.models.contains(other) {
                panel = panel.child(
                    row()
                        .flex_wrap()
                        .child(
                            self.review_button(
                                cx,
                                format!("check-local-{i}"),
                                "Select and recheck",
                                false,
                                Chat(LocalAction::Review(A::CompareLocalHistory(i))),
                            )
                            .aria_label(format!(
                                "Select and recheck {} without sending the question",
                                other.name
                            )),
                        )
                        .child(label("Requires a new confirmation", 13., MUTED)),
                );
            }
            view = view.child(panel);
        }
        view
    }

    fn history_summary(
        &self,
        mode: RouteMode,
        history: &protocol::HistoryAdvice,
        cx: &Context<Self>,
    ) -> Div {
        let active = matches!(mode, RouteMode::Quality | RouteMode::Speed);
        let title = if active {
            "Project history"
        } else {
            "Shadow recommendations"
        };
        let mut view = col().gap_2().child(separator()).child(
            row()
                .flex_wrap()
                .child(heading(title, 16.))
                .child(tag(
                    format!("{} matched questions   ·   90 days", history.paired),
                    ACCENT,
                ))
                .child(spacer())
                .child(label(
                    if active {
                        format!(
                            "Balanced choice   ·   {}",
                            history.baseline.map_or("None", Origin::label)
                        )
                    } else {
                        "Preview only   ·   Current choice unchanged".into()
                    },
                    13.,
                    MUTED,
                )),
        );
        for (i, (priority, hint)) in [
            (RouteMode::Quality, &history.quality),
            (RouteMode::Speed, &history.speed),
        ]
        .into_iter()
        .enumerate()
        {
            let name = hint.winner.map_or("No change", Origin::label);
            let status = if mode == priority {
                "Selected"
            } else {
                "Preview"
            };
            let summary = format!(
                "{title}. {} matched questions over 90 days. {status}. {}. {name}. {}",
                history.paired,
                priority.name(),
                hint.reason
            );
            view = view.child(
                self.review_surface(row(), format!("history-hint-{i}"), cx)
                    .flex_wrap()
                    .gap_2()
                    .child(label(priority.name(), 14., MUTED).w(px(66.)))
                    .child(heading(name, 14.).w(px(94.)))
                    .child(label(
                        &hint.reason,
                        13.,
                        if mode == priority { ACCENT } else { INK },
                    ))
                    .role(Role::Group)
                    .focusable()
                    .tab_stop(true)
                    .aria_label(summary)
                    .focus_visible(crate::ui::reading),
            );
        }
        view.child(label("Ratings are personal. Codex uses its recent model as a guide and its default can change. Speed may trade off usefulness.",13.,MUTED))
    }
}

#[cfg(test)]
mod routing_tests {
    use super::*;
    #[test]
    fn tasks_use_whole_words_and_a_neutral_default() {
        assert_eq!(TaskKind::detect("Debug this RUST function"), TaskKind::Code);
        assert_eq!(TaskKind::detect("Analyze the evidence"), TaskKind::Research);
        assert_eq!(TaskKind::detect("Draft an email"), TaskKind::Writing);
        assert_eq!(TaskKind::detect("What is trust?"), TaskKind::General);
    }
    #[test]
    fn prompt_changes_and_expired_checks_invalidate_choice() {
        let mut r = Routing {
            revision: 41,
            model: Model {
                name: "example".into(),
                digest: "a".repeat(64),
            },
            manual_task: false,
            task: TaskKind::General,
            preview: Some((
                RoutePreview {
                    remaining: [None; 3],
                    history: None,
                    local_history: None,
                    local_available: true,
                    selected: Some(Origin::Gemini),
                    task: TaskKind::General,
                    reasons: Default::default(),
                },
                std::time::Instant::now(),
            )),
        };
        assert!(r.current(41).is_some());
        assert!(r.current(42).is_none());
        assert!(r.confirmed(RouteMode::Balanced, 41).is_none());
        r.preview.as_mut().unwrap().0.remaining[2] = Some(66);
        assert_eq!(
            r.confirmed(RouteMode::Balanced, 41).unwrap().0,
            Origin::Gemini
        );
        assert!(r.confirmed(RouteMode::Balanced, 42).is_none());
        assert!(r.confirmed(RouteMode::Quality, 41).is_none());
        assert!(r.confirmed(RouteMode::LocalOnly, 41).is_none());
        r.preview.as_mut().unwrap().0.history = Some(protocol::HistoryAdvice {
            baseline: Some(Origin::Gemini),
            paired: 0,
            quality: protocol::HistoryHint {
                winner: None,
                reason: String::new(),
            },
            speed: protocol::HistoryHint {
                winner: Some(Origin::Ollama),
                reason: String::new(),
            },
        });
        let (_, fallback) = r.confirmed(RouteMode::Quality, 41).unwrap();
        assert!(!fallback.used_history);
        assert_eq!(fallback.baseline, Origin::Gemini);
        assert!(r.confirmed(RouteMode::Speed, 41).is_none());
        r.preview.as_mut().unwrap().1 -= Duration::from_secs(61);
        assert!(r.current(41).is_none());
        assert!(r.confirmed(RouteMode::Balanced, 41).is_none());
    }
}
