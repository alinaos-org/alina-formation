//! Static regression over frozen questions and counterfactual histories.
//! No profile, network service, model or account is involved.
use super::*;
use crate::routing::{
    self,
    tests::{policy, reports},
};

#[test]
fn no_implicit_local_baseline() {
    for (split, rows) in [
        ("development", include_str!("routing_development.tsv")),
        ("holdout", include_str!("routing_holdout.tsv")),
    ] {
        let (mut samples, mut declined, mut first, mut second) = (0, 0, 0, 0);
        for row in rows.lines() {
            let (_, question) = row.split_once('\t').unwrap();
            let task = TaskKind::detect(question);
            for mask in 0..8 {
                let enabled = std::array::from_fn(|i| mask & (1 << i) != 0);
                for case in 0..12 {
                    let mut p = policy();
                    let mut r = reports();
                    let (mut codex, mut google) = (true, true);
                    match case {
                        0 => {}
                        1 => {
                            r[0] = None;
                            codex = false;
                        }
                        2 => {
                            r[2] = None;
                            google = false;
                        }
                        3 => {
                            r[0] = Some(PlanStatus::Codex {
                                credits_available: Some(true),
                                included: Some(true),
                                primary: Some(1),
                                secondary: Some(5),
                            });
                            codex = false;
                        }
                        4 => {
                            r[2] = Some(PlanStatus::GeminiCreditsBlocked);
                            google = false;
                        }
                        5 => {
                            p.settings.reserve_pct = 68;
                            codex = false;
                        }
                        6 => {
                            p.settings.reserve_pct = 75;
                            codex = false;
                            google = false;
                        }
                        7 => {
                            p.settings.daily[2] = Some(2);
                            p.starts[2] = 2;
                            google = false;
                        }
                        8 => {
                            p.settings.daily[0] = Some(0);
                            codex = false;
                        }
                        9 => {
                            p.blocked[0] = true;
                            codex = false;
                        }
                        10 => {
                            r[0] = Some(PlanStatus::Codex {
                                credits_available: Some(false),
                                included: Some(false),
                                primary: Some(1),
                                secondary: None,
                            });
                            codex = false;
                        }
                        11 => {
                            r[2] = Some(PlanStatus::Gemini {
                                available: true,
                                minimum_remaining: 0,
                            });
                            google = false;
                        }
                        _ => unreachable!(),
                    }
                    let allowed = [enabled[0] && codex, false, enabled[2] && google];
                    for mode in [
                        RouteMode::Balanced,
                        RouteMode::Allowance,
                        RouteMode::TaskFirst,
                    ] {
                        let original = routing::rank(mode, task, enabled, &p, r, true);
                        let missing = routing::rank(mode, task, enabled, &p, r, false);
                        let current = routing::subscriptions(mode, task, enabled, &p, r);
                        assert!(!current.local_available);
                        assert!(missing.selected.is_none());
                        assert_eq!(current.selected, original.selected);
                        assert_eq!(current.remaining.map(|v| v.is_some()), allowed);
                        assert_eq!(current.remaining, original.remaining);
                        assert_eq!(current.reasons, original.reasons);
                        assert_eq!(current.selected.is_none(), !allowed.contains(&true));
                        match current.selected {
                            Some(Origin::Codex) if allowed[0] => first += 1,
                            Some(Origin::Gemini) if allowed[2] => second += 1,
                            None => declined += 1,
                            _ => panic!("ineligible choice"),
                        }
                        samples += 1;
                    }
                }
            }
        }
        assert_eq!(samples, 128 * 8 * 12 * 3);
        println!(
            "ROLE {split} {samples} cases, {first} Codex, {second} Gemini, {declined} declines, zero mismatches or ineligible choices."
        );
    }
}

#[test]
fn isolated_pair_history() {
    for scenario in [
        "ratings",
        "checks",
        "conflict",
        "equal",
        "sparse",
        "serial",
        "unreliable",
        "unavailable",
        "reserve",
        "mixed",
        "general",
    ] {
        let mut r = reports();
        let task = match scenario {
            "mixed" => TaskKind::Mixed,
            "general" => TaskKind::General,
            _ => TaskKind::Research,
        };
        if scenario == "unavailable" {
            r[0] = None;
        }
        if scenario == "reserve" {
            r[0] = Some(PlanStatus::Codex {
                credits_available: Some(false),
                included: Some(true),
                primary: Some(3),
                secondary: Some(91),
            });
        }
        let preview = routing::subscriptions(RouteMode::Balanced, task, [true; 3], &policy(), r);
        assert_eq!(preview.selected, Some(Origin::Gemini));
        let rows = if scenario == "sparse" { 7 } else { 12 };
        let candidates = participants(&preview);
        let rounds = (0..rows)
            .map(|i| {
                candidates
                    .iter()
                    .map(|&candidate| {
                        let a = candidate == Origin::Codex;
                        let complete = !(scenario == "unreliable" && a && i < 4);
                        (
                            candidate,
                            Outcome {
                                complete,
                                useful: match scenario {
                                    "checks" => None,
                                    "equal" => Some(true),
                                    _ => Some(a),
                                },
                                checked: match scenario {
                                    "checks" => Some(a),
                                    "conflict" => Some(!a),
                                    _ => None,
                                },
                                elapsed: (scenario != "serial").then_some(if a {
                                    1000
                                } else {
                                    2000
                                }),
                            },
                        )
                    })
                    .collect::<Round>()
            })
            .collect::<Vec<_>>();
        let hint = evaluate(&preview, 5, &rounds);
        assert_eq!(
            hint.quality.winner,
            matches!(scenario, "ratings" | "checks" | "serial").then_some(Origin::Codex),
            "{scenario}"
        );
        assert_eq!(
            hint.speed.winner,
            matches!(scenario, "ratings" | "checks" | "equal").then_some(Origin::Codex),
            "{scenario}"
        );
        assert_eq!(preview.selected, Some(Origin::Gemini));
        println!(
            "ROLE {scenario} {:?} {:?} shadow-only, static baseline unchanged.",
            hint.quality.winner, hint.speed.winner
        );
    }
}
