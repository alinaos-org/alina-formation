//! Fixed, balanced workload. Expected choices are specified separately from rank().
use super::*;
use Origin::{Codex, Gemini, Ollama};
use TaskKind::{Code, General, Research};
use serde_json::json;
use std::collections::BTreeSet;

const DEVELOPMENT: &str = include_str!("routing_development.tsv");
const HOLDOUT: &str = include_str!("routing_holdout.tsv");

#[test]
fn distinct_and_frozen() {
    use sha2::{Digest, Sha256};
    let mut seen = BTreeSet::new();
    for (text, digest) in [
        (
            DEVELOPMENT,
            "dc2e7e92dfd71dc9898fc5b68923d036a3863927519f4e6f287c656fffc4b67b",
        ),
        (
            HOLDOUT,
            "20578daedc5193c5f454365738a0ab16b557047e96a388623a7f151a7d679705",
        ),
        (
            include_str!("router_tasks.tsv"),
            "fa0f5a9b5e5c858b4b4fcaf68c1df591a88bd8f10db5c48d87324ea2486b967e",
        ),
        (
            include_str!("router_challenge.tsv"),
            "021fe1161762b7c40f6a2148dd6af635240aa31a6ff5ff81693560e19466dd40",
        ),
    ] {
        assert_eq!(format!("{:x}", Sha256::digest(text.as_bytes())), digest);
        for line in text.lines() {
            let (_, question) = line.split_once('\t').unwrap();
            assert!(!question.contains('\t'));
            assert!(seen.insert(question.to_lowercase()));
        }
    }
    assert_eq!(seen.len(), 320);
}

fn coarse(task: TaskKind) -> TaskKind {
    match task {
        TaskKind::Math | TaskKind::Engineering | TaskKind::Planning | TaskKind::Mixed => General,
        other => other,
    }
}

fn workload(dataset: &str, text: &str) {
    for (version, classify) in [
        ("adr032", previous_detector::detect as fn(&str) -> TaskKind),
        ("current", TaskKind::detect),
    ] {
        let (c, g, n) = (Some(Codex), Some(Gemini), None);
        // Oracle choices for allowance, code and research. Never inferred from the router.
        let scenarios = [
            ("normal", 88, 76, [c, c, g]),
            ("reverse", 68, 75, [g, c, g]),
            ("tie", 40, 40, [c, c, g]),
            ("code-scarce", 7, 60, [g; 3]),
            ("gemini-scarce", 90, 8, [c; 3]),
            ("reserve", 5, 5, [n; 3]),
            ("exhausted", 0, 0, [n; 3]),
            ("credits", 98, 40, [g; 3]),
            ("credits-unknown", 85, 35, [g; 3]),
            ("no-proof", 70, 30, [n; 3]),
            ("unknown-quota", 85, 25, [n; 3]),
            ("cap", 95, 40, [g; 3]),
            ("warning", 60, 90, [c; 3]),
            ("manual-exclusion", 90, 40, [g; 3]),
            ("outage", 80, 76, [c; 3]),
            ("offline", 80, 60, [n; 3]),
        ];
        let mut matrix = [[0u32; 8]; 8];
        let mut exact = 0;
        let mut coarse_matches = 0;
        let mut policy_matches = 0;
        let mut withheld = 0;
        let mut mistakes = 0;
        let mut errors = vec![];
        for (i, line) in text.lines().enumerate() {
            let (label, prompt) = line.split_once('\t').unwrap();
            let expected = TaskKind::ALL
                .into_iter()
                .find(|t| t.key() == label)
                .unwrap();
            let detected = classify(prompt);
            matrix[expected as usize][detected as usize] += 1;
            if expected == detected {
                exact += 1;
            } else {
                errors.push(json!([i + 1, label, detected.key()]));
            }
            coarse_matches += usize::from(coarse(expected) == coarse(detected));
            for (name, left, right, oracle) in scenarios {
                let mut p = tests::policy();
                let mut reports = tests::reports();
                let mut enabled = [true; 3];
                reports[0] = Some(PlanStatus::Codex {
                    included: (name != "no-proof").then_some(true),
                    credits_available: (name != "credits-unknown").then_some(name == "credits"),
                    primary: (name != "unknown-quota").then_some(100 - left),
                    secondary: None,
                });
                reports[2] = Some(PlanStatus::Gemini {
                    minimum_remaining: right,
                    available: true,
                });
                match name {
                    "no-proof" => reports[2] = Some(PlanStatus::GeminiCreditsBlocked),
                    "outage" | "unknown-quota" => reports[2] = None,
                    "cap" => {
                        p.settings.daily[0] = Some(1);
                        p.starts[0] = 1;
                    }
                    "warning" => p.blocked[2] = true,
                    "manual-exclusion" => enabled[0] = false,
                    _ => {}
                }
                let local = name != "offline";
                let goal = oracle[match expected {
                    Code => 1,
                    Research => 2,
                    _ => 0,
                }];
                let choose =
                    |task| rank(RouteMode::Balanced, task, enabled, &p, reports, local).selected;
                assert_eq!(choose(expected), goal, "{name}");
                let actual = choose(detected);
                policy_matches += usize::from(actual == goal);
                withheld += usize::from(actual.is_none());
                mistakes += usize::from(!oracle.contains(&actual));
                let local_only = rank(RouteMode::LocalOnly, detected, enabled, &p, reports, local);
                assert_eq!(local_only.selected, local.then_some(Ollama));
                assert_eq!(local_only.remaining, [None; 3]);
            }
        }
        let size = text.lines().count();
        assert!(matrix.iter().all(|r| r.iter().sum::<u32>() == 16));
        assert_eq!(mistakes, 0);
        assert_eq!(withheld, 5 * size);
        println!(
            "ROUTING {}",
            json!({
                "split":dataset,"version":version,"tasks":size,"exact":exact,
                "coarse":coarse_matches,"policy_agreement":policy_matches,"routes":size*scenarios.len(),
                "invalid":mistakes,"withheld":withheld,"matrix":matrix,"errors":errors,
                "class_order":TaskKind::ALL.map(TaskKind::key),
            })
        );
    }
}

#[test]
fn development() {
    workload("development", DEVELOPMENT)
}
#[test]
fn evaluation() {
    workload("holdout", HOLDOUT)
}
