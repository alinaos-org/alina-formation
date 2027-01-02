//! Rank checked subscriptions without accepting prompts or dispatching a model.
use crate::{native, protocol::*};

fn remaining(origin: Origin, status: Option<PlanStatus>) -> Result<u8, &'static str> {
    match (origin, status) {
        (
            Origin::Codex,
            Some(PlanStatus::Codex {
                credits_available: Some(true),
                ..
            }),
        ) => Err("Credit fallback possible"),
        (
            Origin::Codex,
            Some(PlanStatus::Codex {
                included: Some(true),
                credits_available: Some(false),
                primary,
                secondary,
            }),
        ) => {
            let used = [primary, secondary]
                .into_iter()
                .flatten()
                .max()
                .ok_or("Quota unknown")?;
            u8::try_from(used)
                .ok()
                .and_then(|u| 100u8.checked_sub(u))
                .ok_or("Invalid quota")
        }
        (Origin::Codex, Some(PlanStatus::Codex { .. })) => Err("Included usage unconfirmed"),
        (Origin::Gemini, Some(PlanStatus::GeminiCreditsBlocked)) => {
            Err("AI credits setting blocked")
        }
        (
            Origin::Gemini,
            Some(PlanStatus::Gemini {
                available: true,
                minimum_remaining: n,
            }),
        ) if n <= 100 => Ok(n),
        (Origin::Gemini, Some(PlanStatus::Gemini { .. })) => Err("No confirmed quota"),
        // Claude's auth check cannot establish the account's credit preference.
        (Origin::ClaudeCode, Some(PlanStatus::Claude { .. })) => {
            Err("Manual only. Verify quota and credits in /usage")
        }
        _ => Err("Client or quota unavailable"),
    }
}

pub fn rank(
    mode: RouteMode,
    task: TaskKind,
    enabled: [bool; 3],
    policy: &SubscriptionPolicy,
    reports: [Option<PlanStatus>; 3],
    local_available: bool,
) -> RoutePreview {
    rank_set(
        mode,
        task,
        enabled,
        policy,
        reports,
        Baseline::Local(local_available),
    )
}

/// One independent role, with no local reference requested. A failed
/// inventory check on a mixed request cannot enter this branch.
pub fn subscriptions(
    mode: RouteMode,
    task: TaskKind,
    enabled: [bool; 3],
    policy: &SubscriptionPolicy,
    reports: [Option<PlanStatus>; 3],
) -> RoutePreview {
    rank_set(mode, task, enabled, policy, reports, Baseline::Omitted)
}

enum Baseline {
    Local(bool),
    Omitted,
}
fn rank_set(
    mode: RouteMode,
    task: TaskKind,
    enabled: [bool; 3],
    policy: &SubscriptionPolicy,
    reports: [Option<PlanStatus>; 3],
    baseline: Baseline,
) -> RoutePreview {
    let local_available = matches!(baseline, Baseline::Local(true));
    let mut eligible = [None; 3];
    if mode == RouteMode::LocalOnly {
        return RoutePreview {
            task,
            local_available,
            selected: local_available.then_some(Origin::Ollama),
            remaining: eligible,
            history: None,
            local_history: None,
            reasons: std::array::from_fn(|_| "Local only. No subscription checked".into()),
        };
    }
    let mut best = None;
    let reasons = std::array::from_fn(|i| {
        let origin = NATIVE[i];
        if !enabled[i] {
            return "Excluded by selection".to_owned();
        }
        if let Err(reason) = native::check(policy, origin, 1) {
            return reason.to_string();
        }
        let left = match remaining(origin, reports[i]) {
            Ok(n) if n > policy.settings.reserve_pct => n,
            Ok(n) => {
                return format!(
                    "{n}% left. At or below the {}% reserve",
                    policy.settings.reserve_pct
                );
            }
            Err(reason) => return reason.to_owned(),
        };
        eligible[i] = Some(left);
        // A modest, explicit preference. Unknown or blocked routes never score.
        let preferred = matches!(
            (task, origin),
            (TaskKind::Code, Origin::Codex)
                | (TaskKind::Research, Origin::Gemini)
                | (TaskKind::Writing, Origin::ClaudeCode)
        );
        let (score, note) = match (mode, preferred) {
            (RouteMode::Balanced | RouteMode::Quality | RouteMode::Speed, true) => {
                (left + 15, " · +15 for task fit in Balanced")
            }
            (RouteMode::TaskFirst, true) => (left + 100, " · preferred for this task"),
            _ => (left, ""),
        };
        if best.is_none_or(|(prior, _)| score > prior) {
            best = Some((score, origin))
        }
        let cap = policy.settings.daily[i].map_or(String::new(), |max| {
            format!(" · {} daily starts left", max - policy.starts[i])
        });
        format!("{left}% left{cap}{note}")
    });
    RoutePreview {
        task,
        local_available,
        selected: if !matches!(baseline, Baseline::Local(false)) {
            best.map(|(_, o)| o)
        } else {
            None
        },
        reasons,
        remaining: eligible,
        history: None,
        local_history: None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn policy() -> SubscriptionPolicy {
        SubscriptionPolicy {
            day: "test".into(),
            revision: 0,
            settings: SubscriptionSettings {
                daily: [None; 3],
                reserve_pct: 5,
                parallel: 2,
            },
            starts: [0; 3],
            blocked: [false; 3],
            resumes: [None; 3],
        }
    }
    pub(crate) fn reports() -> [Option<PlanStatus>; 3] {
        [
            Some(PlanStatus::Codex {
                included: Some(true),
                credits_available: Some(false),
                primary: Some(1),
                secondary: Some(32),
            }),
            Some(PlanStatus::Claude {
                limited: false,
                window: None,
                used: None,
            }),
            Some(PlanStatus::Gemini {
                minimum_remaining: 75,
                available: true,
            }),
        ]
    }
    #[test]
    fn preference_is_bounded_and_respects_worst_window() {
        let choose = |t, r| rank(RouteMode::Balanced, t, [true; 3], &policy(), r, true).selected;
        assert_eq!(choose(TaskKind::General, reports()), Some(Origin::Gemini));
        assert_eq!(choose(TaskKind::Code, reports()), Some(Origin::Codex));
        let mut r = reports();
        r[2] = Some(PlanStatus::Gemini {
            minimum_remaining: 90,
            available: true,
        });
        assert_eq!(choose(TaskKind::Code, r), Some(Origin::Gemini));
        r[2] = Some(PlanStatus::Gemini {
            minimum_remaining: 60,
            available: true,
        });
        assert_eq!(choose(TaskKind::Research, r), Some(Origin::Gemini));
    }
    #[test]
    fn explicit_selection_reserves_caps_and_warning_latches_veto() {
        let mut p = policy();
        p.settings.reserve_pct = 68;
        assert_eq!(
            rank(
                RouteMode::Balanced,
                TaskKind::Code,
                [true, true, false],
                &p,
                reports(),
                true
            )
            .selected,
            None
        );
        p.settings.reserve_pct = 0;
        p.settings.daily[0] = Some(1);
        p.starts[0] = 1;
        p.blocked[2] = true;
        assert_eq!(
            rank(
                RouteMode::Balanced,
                TaskKind::Writing,
                [true; 3],
                &p,
                reports(),
                true
            )
            .selected,
            None
        );
        assert_eq!(
            rank(
                RouteMode::Balanced,
                TaskKind::General,
                [true; 3],
                &policy(),
                reports(),
                false
            )
            .selected,
            None
        );
    }
    #[test]
    fn no_credit_fallback_or_unknown_quota() {
        let mut r = reports();
        r[2] = Some(PlanStatus::GeminiCreditsBlocked);
        for flags in [None, Some(true), Some(false)] {
            r[0] = Some(PlanStatus::Codex {
                included: Some(true),
                credits_available: flags,
                primary: None,
                secondary: None,
            });
            assert_eq!(
                rank(
                    RouteMode::Balanced,
                    TaskKind::Code,
                    [true; 3],
                    &policy(),
                    r,
                    true
                )
                .selected,
                None
            );
        }
    }
}

#[cfg(test)]
#[path = "route_benchmark.rs"]
mod benchmark;

#[cfg(test)]
#[path = "previous_detector.rs"]
mod previous_detector;

#[cfg(test)]
#[path = "routing_trials.rs"]
mod trials;
