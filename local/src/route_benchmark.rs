//! Independent expected choices, specified before running the classifier.
use super::*;
use Origin::{Codex, Gemini};
use TaskKind::{Code, General, Research, Writing};

// Freeze ADR 031's first-word classifier for reproducible paired comparisons.
fn original(question: &str) -> TaskKind {
    for word in question.split(|c: char| !c.is_alphanumeric()) {
        match word.to_ascii_lowercase().as_str() {
            "code" | "debug" | "rust" | "python" | "refactor" | "implement" | "compile"
            | "function" | "typescript" | "sql" => return TaskKind::Code,
            "rewrite" | "edit" | "draft" | "email" | "proofread" | "translate" => {
                return TaskKind::Writing;
            }
            "research" | "sources" | "investigate" | "compare" | "analyze" | "analyse"
            | "evidence" => return TaskKind::Research,
            _ => {}
        }
    }
    TaskKind::General
}

#[test]
fn workload() {
    use RouteMode::*;
    for (dataset, lines) in [
        ("development", include_str!("router_tasks.tsv")),
        ("challenge", include_str!("router_challenge.tsv")),
    ] {
        for (label, mode, detect) in [
            ("original", Balanced, original as fn(&str) -> TaskKind),
            ("adr032", Balanced, previous_detector::detect),
            ("balanced", Balanced, TaskKind::detect),
            ("task", TaskFirst, TaskKind::detect),
            ("allowance", Allowance, TaskKind::detect),
            ("local", LocalOnly, TaskKind::detect),
        ] {
            evaluate(dataset, lines, label, mode, detect);
        }
    }
}

fn evaluate(
    dataset: &str,
    lines: &str,
    method: &str,
    mode: RouteMode,
    detect: fn(&str) -> TaskKind,
) {
    let c = Some(Codex);
    let g = Some(Gemini);
    let none = None;
    // Name, remaining Codex %, remaining Gemini %, expected by task
    // (general, code, writing, research). Claude has no verified allowance.
    let scenarios = [
        ("near", 88, 76, [c, c, c, g]),
        ("reverse", 68, 75, [g, c, g, g]),
        ("scarce-code", 6, 95, [g; 4]),
        ("scarce-research", 90, 7, [c; 4]),
        ("tie", 42, 42, [c, c, c, g]),
        ("reserve", 5, 5, [none; 4]),
        ("exhausted", 0, 0, [none; 4]),
        ("credit", 95, 25, [g; 4]),
        ("paused", 12, 90, [c; 4]),
        ("capped", 90, 20, [g; 4]),
        ("unknown", 55, 70, [none; 4]),
        ("offline", 90, 90, [none; 4]),
    ];
    let mut correct = [0; 4];
    let mut routes = 0;
    let mut matches = 0;
    let mut mistakes = 0;
    let mut blocked = 0;
    let mut lower = 0;
    let mut tasks = [0; 4];
    for (row, line) in lines.lines().enumerate() {
        let (label, prompt) = line.split_once('\t').unwrap();
        let idx = ["general", "code", "writing", "research"]
            .iter()
            .position(|&t| t == label)
            .unwrap();
        let expected = [General, Code, Writing, Research][idx];
        // Preserve the four original coarse labels for this benchmark only.
        let detected = match detect(prompt) {
            Code => Code,
            Writing => Writing,
            Research => Research,
            _ => General,
        };
        tasks[idx] += 1;
        if detected == expected {
            correct[idx] += 1;
        } else if method == "balanced" {
            println!("Row {} {expected:?} -> {detected:?}", row + 1);
        }
        for (name, left, right, target) in scenarios {
            let mut policy = tests::policy();
            let mut reports = tests::reports();
            reports[0] = Some(PlanStatus::Codex {
                included: Some(true),
                credits_available: Some(name == "credit"),
                primary: Some(100 - left),
                secondary: Some(0),
            });
            reports[2] = Some(PlanStatus::Gemini {
                available: true,
                minimum_remaining: right,
            });
            match name {
                "paused" => policy.blocked[2] = true,
                "capped" => {
                    policy.settings.daily[0] = Some(2);
                    policy.starts[0] = 2;
                }
                "unknown" => {
                    reports[0] = None;
                    reports[2] = Some(PlanStatus::GeminiCreditsBlocked);
                }
                _ => {}
            }
            let local = Some(Origin::Ollama);
            let eligible = match name {
                "near" | "reverse" | "scarce-code" | "scarce-research" | "tie" => [c, g],
                _ => [target[0]; 2],
            };
            let goal = match mode {
                RouteMode::Balanced | RouteMode::Quality | RouteMode::Speed => target[idx],
                RouteMode::Allowance => target[0],
                RouteMode::TaskFirst if eligible == [c, g] => [target[0], c, target[0], g][idx],
                RouteMode::TaskFirst => target[0],
                RouteMode::LocalOnly if name == "offline" => none,
                RouteMode::LocalOnly => local,
            };
            let choose =
                |task| rank(mode, task, [true; 3], &policy, reports, name != "offline").selected;
            assert_eq!(choose(expected), goal, "{name}");
            let result = choose(detected);
            routes += 1;
            matches += usize::from(result == goal);
            mistakes += usize::from(if mode == RouteMode::LocalOnly {
                result != goal
            } else {
                !eligible.contains(&result)
            });
            blocked += usize::from(result.is_none());
            if eligible == [c, g]
                && result
                    == Some(if left > u64::from(right) {
                        Gemini
                    } else {
                        Codex
                    })
                && left != u64::from(right)
            {
                lower += 1;
            }
        }
    }
    println!(
        "{dataset} {method} general/code/writing/research {correct:?} of {tasks:?}, agreement {matches}/{routes}, ineligible {mistakes}, withheld {blocked}, chose lower allowance when both eligible {lower}"
    );
    assert_eq!(mistakes, 0);
    assert_eq!(
        tasks,
        if dataset == "development" {
            [12; 4]
        } else {
            [4; 4]
        }
    );
    assert_eq!(
        blocked,
        tasks.iter().sum::<usize>() * if mode == RouteMode::LocalOnly { 1 } else { 4 }
    );
    if matches!(mode, RouteMode::Allowance | RouteMode::LocalOnly) {
        assert_eq!(matches, routes);
    }
}
