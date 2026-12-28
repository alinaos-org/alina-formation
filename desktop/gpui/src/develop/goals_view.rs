use super::*;

fn platform(target: Target) -> &'static str {
    match target {
        Target::Unknown => "Assess first",
        Target::LinuxX64 => "Linux x86-64",
        Target::Other => "Other platform",
    }
}

fn language(rattle: Rattle) -> &'static str {
    match rattle {
        Rattle::Auto => "Auto",
        Rattle::Required => "Required",
        Rattle::Off => "Off",
    }
}

fn workload(kind: Workload) -> &'static str {
    match kind {
        Workload::Auto => "Auto",
        Workload::Kernel => "Compute kernel",
        Workload::Application => "Application",
    }
}

fn explanation(a: Approach) -> &'static str {
    match a {
        Approach::Retain => {
            "Keep Rust. The Rattle trial did not establish the required gain. Recheck after the workload or design changes."
        }
        Approach::Standard => {
            "Keep the existing stack. Verify behavior and measure performance on the target."
        }
        Approach::Assess => {
            "Check target support and isolate a measurable task before recommending Rattle."
        }
        Approach::Incompatible => {
            "Rattle requires x86-64-v3 Linux. The brief will flag the unsupported target."
        }
        Approach::RattleKernel => {
            "Try Rattle on Linux x86-64-v3. Prove both versions against one AnTT specification and measure the gain. Research preview only."
        }
    }
}

fn trial_summary(t: &SyntheticTrial) -> String {
    format!(
        "Synthetic trial, {} pairs. Median batch time in Rust {:.3} ms, Rattle {:.3} ms. Upper time ratio {:.2}%. Required at most {:.2}%.",
        t.pairs,
        t.rust_ns as f64 / 1e6,
        t.rattle_ns as f64 / 1e6,
        t.upper_ratio_bp as f64 / 100.,
        100. - t.minimum_gain_bp as f64 / 100.
    )
}

impl Goals {
    pub(super) fn spoken(&self, project: &str, cx: &App) -> String {
        let goal = self.current(cx);
        format!(
            "Project goals. {project}. Rattle {}. {}. {} {} Control 1, 2 or 3 to edit. Control S saves and selects. Control Page Down or Page Up switches goals. Control P opens settings.",
            language(self.rattle),
            platform(self.target),
            explanation(approach(self.target, self.rattle, &goal)),
            goal.synthetic_trial
                .as_ref()
                .map(trial_summary)
                .unwrap_or_default()
        )
    }
}

impl Desktop {
    pub(super) fn goals_top(&self, project: &str, cx: &Context<Self>) -> Div {
        row()
            .px_4()
            .h(px(BAR) * theme::scale().sqrt())
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(EDGE))
            .child(
                self.dev_quiet(cx, "goals-back", "‹   Develop", A::Goals(O::Back))
                    .aria_keyshortcuts("Escape"),
            )
            .child(label("/", 14., MUTED))
            .child(label(project, 13., MUTED).truncate().flex_1().min_w_0())
            .child(
                self.dev_quiet(cx, "goal-settings", "Settings", A::Goals(O::Settings))
                    .aria_keyshortcuts("Control+P")
                    .aria_label("Project settings"),
            )
    }

    pub(super) fn dev_goals(&self, window: &Window, cx: &Context<Self>, compact: bool) -> Div {
        let d = &self.local.dev;
        let Some(home) = &d.home else {
            return col();
        };
        let plan = &home.goals.plan;
        let g = &d.goals;
        let goal = g.current(cx);
        let route = approach(g.target, g.rattle, &goal);
        let mut list = col().gap_2().min_w_0().child(
            row()
                .flex_wrap()
                .child(heading("Goals", 19.))
                .child(spacer())
                .when(plan.goals.len() < GOAL_LIMIT, |r| {
                    r.child(
                        self.dev_btn(cx, "goal-add", "+ New", A::Goals(O::Add))
                            .aria_keyshortcuts("Control+N")
                            .aria_label("New project goal"),
                    )
                }),
        );
        for (i, entry) in plan.goals.iter().enumerate() {
            let selected = g.editing == Some(i);
            let active = plan.active == Some(i);
            let line = entry.outcome.lines().next().unwrap_or_default();
            list = list.child(
                self.dev_btn(cx, format!("goal-{i}"), "", A::Goals(O::Select(i)))
                    .min_w_0()
                    .w_full()
                    .py_3()
                    .gap_2()
                    .bg(rgb(if selected { Tone::AccentSoft } else { RAIL }))
                    .border_1()
                    .border_color(rgb(if selected { Tone::AccentEdge } else { RAIL }))
                    .aria_label(format!(
                        "{} goal {}. {}",
                        if active { "Active" } else { "Saved" },
                        i + 1,
                        entry.outcome
                    ))
                    .child(label(
                        if active { "●" } else { "○" },
                        13.,
                        if active { ACCENT } else { MUTED },
                    ))
                    .child(label(line, 14., INK).truncate().flex_1().min_w_0()),
            );
        }
        if plan.goals.is_empty() {
            list = list.child(hint(
                "Save your first goal to guide development across tools.",
            ));
        } else {
            list = list.child(small("Ctrl Page Up / Down to switch"));
        }
        let form = col().gap_4().flex_1().min_w_0()
            .child(row().flex_wrap()
                .child(heading(if g.editing.is_none() {"New goal"} else {"Project goal"},24.))
                .when(g.editing.is_some() && g.editing == plan.active, |r|r.child(tag("Active",MUTED)))
                .when(g.dirty(plan,cx),|r|r.child(small("Unsaved")))
                .child(spacer())
                .when(g.editing.is_some(), |r|r.child(
                    self.dev_btn(cx,"goal-delete","Remove",A::Goals(O::Delete)).aria_keyshortcuts("Control+D"))))
            .child(self.dev_input("Outcome", &g.outcome, window, cx))
            .child(self.dev_input("How to verify it", &g.verify, window, cx))
            .child(self.dev_input("Current feedback   ·   optional", &g.feedback, window, cx))
            .child(card().p_4().gap_3()
                .child(row().flex_wrap()
                    .when(g.settings, |r| r.child(heading("Development settings",15.)))
                    .when(!g.settings, |r|r.child(label(format!("Rattle   ·   {}",language(g.rattle)),14.,ACCENT))
                        .child(hint(format!("Target   ·   {}",platform(g.target)))))
                    .child(spacer())
                    .child(self.dev_btn(cx,"goal-options",if g.settings{"Hide options"}else{"Change"},A::Goals(O::Settings))))
                .when(g.settings, |b| b.child(row().flex_wrap()
                    .child(self.dev_btn(cx,"goal-rattle",&format!("Rattle   ›   {}",language(g.rattle)),A::Goals(O::Language))
                        .aria_keyshortcuts("Control+R").border_1().border_color(rgb(EDGE)))
                    .child(self.dev_btn(cx,"goal-target",&format!("Target   ›   {}",platform(g.target)),A::Goals(O::Platform))
                        .aria_keyshortcuts("Control+T").border_1().border_color(rgb(EDGE)))
                    .child(self.dev_btn(cx,"goal-kind",&format!("Work   ›   {}",workload(g.workload)),A::Goals(O::Workload))
                        .aria_keyshortcuts("Control+M").border_1().border_color(rgb(EDGE))))
                    .child(small("Ctrl R and Ctrl T cycle the project settings. Ctrl M sets this goal’s workload.")))
                .when_some(goal.synthetic_trial.as_ref(),|b,t|b.child(label(trial_summary(t),14.,INK)))
                .child(label(explanation(route),13.,if route==Approach::Incompatible { WARM } else { MUTED })))
            .child(small("Only the active goal and its settings enter Develop handoffs. Saving runs no model, build or deployment."));
        if compact {
            col().gap_4().child(list).child(rule()).child(form)
        } else {
            row()
                .items_start()
                .gap_6()
                .child(list.w(px(218.)).flex_shrink_0())
                .child(form)
        }
    }

    pub(super) fn dev_goals_footer(&self, cx: &Context<Self>) -> Div {
        let d = &self.local.dev;
        let g = &d.goals;
        if g.confirm_delete || g.discard {
            let remove = g.confirm_delete;
            return row()
                .flex_wrap()
                .child(label(
                    if remove {
                        "Remove this goal? Previous messages will keep their original text."
                    } else {
                        "Discard unsaved changes?"
                    },
                    13.,
                    WARM,
                ))
                .child(spacer())
                .child(self.dev_btn(cx, "goals-cancel", "Keep editing", A::Goals(O::Cancel)))
                .child(self.dev_btn(
                    cx,
                    "goals-confirm",
                    if remove { "Remove goal" } else { "Discard" },
                    A::Goals(if remove { O::ConfirmDelete } else { O::Back }),
                ));
        }
        row()
            .flex_wrap()
            .when(
                d.home
                    .as_ref()
                    .is_some_and(|h| h.goals.plan.active.is_some()),
                |r| {
                    r.child(
                        self.dev_btn(cx, "goals-pause", "Pause active goal", A::Goals(O::Pause))
                            .aria_keyshortcuts("Control+0"),
                    )
                },
            )
            .child(spacer())
            .child(
                self.primary(
                    cx,
                    "goals-use",
                    "Save & use    Ctrl S",
                    action(A::Goals(O::Save)),
                )
                .aria_keyshortcuts("Control+S"),
            )
    }
}
