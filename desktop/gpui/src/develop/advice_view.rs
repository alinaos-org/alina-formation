//! A suggestion edits one in-memory role. No review permission crosses this view.
use super::*;
use crate::protocol::{NATIVE, RouteMode, TaskKind};

const CLIENTS: [&str; 3] = ["Codex", "Claude Code", "Gemini Medium"];
fn suggest(u: U) -> Action {
    action(A::Suggest(u))
}

impl Advice {
    fn prompt(&self) -> &'static str {
        if self.unreadable {
            "Could not read preferences. Only local checks are available."
        } else if self.preferred == RouteMode::LocalOnly {
            "Local only is saved. Change this preference in Chats to check subscriptions."
        } else if self.mode == RouteMode::LocalOnly {
            "Only the selected model on this device will be checked."
        } else if self.fresh().is_some() {
            "Availability is a snapshot. You’ll check usage again before sending."
        } else {
            "Check selected accounts without sharing your brief. Claude needs a manual check in /usage."
        }
    }
    fn outcome(&self) -> String {
        if self.result.is_none() {
            return "Suggest a tool".into();
        }
        let Some(preview) = self.fresh() else {
            return "Check again for a current suggestion".into();
        };
        if self.local.is_some() && !preview.local_available {
            return "Local model changed or unavailable. Accounts skipped.".into();
        }
        match self.picked() {
            Some((Recipient::Ollama, _)) => "Use the selected local model".into(),
            Some((recipient, _)) => format!(
                "Suggested for {}  ·  {}",
                self.task.name(),
                recipient.label()
            ),
            None => "No eligible suggestion".into(),
        }
    }
    fn explanation(&self) -> Option<String> {
        let result = self.fresh()?;
        let (_, selected) = self.picked()?;
        let h = result.history.as_ref()?;
        let hint = match self.mode {
            RouteMode::Quality => &h.quality,
            RouteMode::Speed => &h.speed,
            _ => return None,
        };
        let base = advice::tool(selected.note.baseline)?.label();
        let why = if selected.note.used_history {
            format!(
                "Balanced chose {base}. {} used paired history.",
                self.mode.name()
            )
        } else {
            format!("Using Balanced ({base}).")
        };
        Some(format!(
            "{why} {} matched questions in 90 days · {}",
            h.paired, hint.reason
        ))
    }
    pub(super) fn spoken(&self) -> String {
        let mut text = format!(
            "{}. {}. Task {}. Priority {}. {} ",
            self.outcome(),
            self.explanation().unwrap_or_default(),
            self.task.name(),
            self.mode.name(),
            self.prompt()
        );
        if self.mode != RouteMode::LocalOnly {
            for (i, label) in CLIENTS.iter().enumerate() {
                let state = if self.enabled[i] { "included" } else { "off" };
                let reason = self.fresh().map_or("", |p| p.reasons[i].as_str());
                text.push_str(&format!("Control {} {label} {state}. {reason}. ", i + 1));
            }
        }
        if let Some(model) = &self.local {
            text.push_str(&format!(
                "Local model {}. Control 0 to remove. ",
                model.name
            ));
        }
        text.push_str("Control T to change task. Control P for priority. Control L to find local models. Control Enter to check. Escape to return.");
        if self.picked().is_some() {
            text.push_str(" Control S to use this tool alone. Review and send separately.");
        }
        text
    }
}

impl Desktop {
    pub(super) fn dev_advice(&self, cx: &Context<Self>) -> Div {
        let d = &self.local.dev;
        let Some(s) = &d.advice else {
            return col();
        };
        let local_only = s.mode == RouteMode::LocalOnly;
        let choice = s.picked().map(|(r, _)| r);
        let mut summary = card()
            .p_4()
            .gap_2()
            .child(
                row()
                    .flex_wrap()
                    .child(heading(s.outcome(), 21.))
                    .child(spacer())
                    .child(tag("No prompt sent", MUTED)),
            )
            .child(label(
                s.prompt(),
                14.,
                if s.unreadable { WARM } else { INK },
            ));
        if let Some(p) = s.fresh() {
            if let Some(detail) = s.explanation() {
                summary = summary.child(label(detail, 14., ACCENT));
            }
            if !local_only {
                for (i, origin) in NATIVE.iter().enumerate() {
                    let highlighted = choice.is_some() && choice == advice::tool(*origin);
                    summary = summary.child(
                        row()
                            .flex_wrap()
                            .child(
                                label(CLIENTS[i], 14., if highlighted { ACCENT } else { INK })
                                    .w(px(134.)),
                            )
                            .child(
                                label(&p.reasons[i], 14., if highlighted { ACCENT } else { MUTED })
                                    .flex_1()
                                    .min_w(px(126.)),
                            ),
                    );
                }
            }
            if let Some(h) = &p.local_history {
                summary = summary.child(hint(&h.summary));
            }
            if choice.is_some() {
                summary=summary.child(small("Valid for one minute. Applying updates this draft only. Review and send separately."));
                if !d.also.is_empty() {
                    summary = summary.child(label(
                        "Using this tool will clear the other recipients.",
                        14.,
                        WARM,
                    ));
                }
            }
        }
        let mut tasks = row().flex_wrap();
        for task in TaskKind::ALL {
            tasks = tasks.child(self.button(
                cx,
                format!("suggest-task-{}", task.name()),
                task.name(),
                task == s.task,
                suggest(U::Task(task)),
            ));
        }
        let mut modes = row().flex_wrap();
        for m in reviews::ROLE_MODES {
            if s.preferred != RouteMode::LocalOnly || m == RouteMode::LocalOnly {
                modes = modes.child(self.button(
                    cx,
                    format!("suggest-mode-{}", m.name()),
                    m.name(),
                    m == s.mode,
                    suggest(U::Mode(m)),
                ));
            }
        }
        let from = if s.unreadable {
            "Safe default"
        } else if s.mode != s.preferred {
            "This brief"
        } else if s.rule {
            "Task preference"
        } else {
            "Profile"
        };
        let mut body = col()
            .gap_3()
            .child(summary)
            .child(
                row()
                    .flex_wrap()
                    .child(heading("Task", 16.))
                    .child(small("Ctrl T"))
                    .child(spacer())
                    .when(s.manual, |b| {
                        b.child(
                            self.dev_btn(
                                cx,
                                "detect-task",
                                "Detect again   Ctrl R",
                                A::Suggest(U::Detect),
                            )
                            .aria_keyshortcuts("Control+R"),
                        )
                    })
                    .when(!s.manual, |b| b.child(hint("Detected from your objective"))),
            )
            .child(tasks)
            .child(
                row()
                    .flex_wrap()
                    .child(heading("Priority", 16.))
                    .child(small("Ctrl P"))
                    .child(spacer())
                    .child(hint(from)),
            )
            .child(modes)
            .child(hint(s.mode.explanation()))
            .child(rule());
        if !local_only {
            let mut clients = row().flex_wrap();
            for (i, label) in CLIENTS.iter().enumerate() {
                let state = if s.enabled[i] { "Included" } else { "Off" };
                clients = clients.child(
                    self.button(
                        cx,
                        format!("suggest-client-{i}"),
                        format!("{}   {label}", i + 1),
                        s.enabled[i],
                        suggest(U::Toggle(i)),
                    )
                    .aria_label(format!("{label}. {state}. Toggle status checks."))
                    .aria_keyshortcuts(format!("Control+{}", i + 1)),
                );
            }
            body = body
                .child(
                    row()
                        .flex_wrap()
                        .child(heading("Subscriptions", 16.))
                        .child(small("Ctrl 1–3")),
                )
                .child(clients);
        }
        let mut locals = row().flex_wrap().child(
            self.dev_btn(
                cx,
                "find-models",
                "Find local models   Ctrl L",
                A::Suggest(U::Inventory),
            )
            .aria_keyshortcuts("Control+L"),
        );
        if let Some(model) = &s.local {
            locals = locals.child(label(&model.name, 14., VIOLET)).child(
                self.dev_btn(cx, "omit-model", "Remove   Ctrl 0", A::Suggest(U::Omit))
                    .aria_keyshortcuts("Control+0"),
            );
        } else if local_only {
            locals = locals.child(hint("Choose one exact Ollama model."));
        } else {
            locals = locals.child(hint("Subscriptions only. No local model selected."));
        }
        body = body.child(locals);
        if s.inventory {
            let mut choices = row().flex_wrap();
            for (i, model) in self.local.models.iter().enumerate() {
                let shortcut = if i < 6 {
                    format!("{}   ", i + 4)
                } else {
                    String::new()
                };
                choices = choices.child(
                    self.button(
                        cx,
                        format!("check-model-{i}"),
                        format!("{shortcut}{}", model.name),
                        s.local.as_ref() == Some(model),
                        suggest(U::Model(i)),
                    )
                    .when(i < 6, |b| b.aria_keyshortcuts(format!("Control+{}", i + 4))),
                );
            }
            if self.local.models.is_empty() && !self.local.busy() {
                choices = choices.child(hint("No local models found."));
            }
            body = body.child(choices);
        }
        body
    }

    pub(super) fn dev_advice_footer(&self, cx: &Context<Self>) -> Div {
        let mut controls = row()
            .flex_wrap()
            .child(
                self.dev_btn(cx, "suggest-brief", "Back to brief", A::Brief)
                    .aria_keyshortcuts("Escape"),
            )
            .child(spacer());
        if let Some((client, _)) = self.local.dev.advice.as_ref().and_then(Advice::picked) {
            controls = controls
                .child(
                    self.dev_btn(
                        cx,
                        "recheck-suggestion",
                        "Check again",
                        A::Suggest(U::Check),
                    )
                    .aria_keyshortcuts("Control+Enter"),
                )
                .child(
                    self.primary(
                        cx,
                        "use-suggestion",
                        &format!("Use {}   Ctrl S", client.label()),
                        suggest(U::Apply),
                    )
                    .aria_keyshortcuts("Control+S"),
                );
        } else {
            controls = controls.child(
                self.primary(
                    cx,
                    "check-suggestion",
                    "Check availability   Ctrl Enter",
                    suggest(U::Check),
                )
                .aria_keyshortcuts("Control+Enter"),
            );
        }
        controls
    }
}
