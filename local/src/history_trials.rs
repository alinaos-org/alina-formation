//! Offline shadow comparisons. Generated utility and timings are policy stress
//! inputs, never measurements of the named providers. The labels are used only
//! to produce the synthetic next outcome after computing the recommendation.
use super::*;
use crate::routing::{
    rank,
    tests::{policy, reports},
};
use Origin::{Codex, Gemini, Ollama};
use serde::Serialize;

const LANES: [Origin; 3] = [Ollama, Codex, Gemini];
const CASES: [&str; 14] = [
    "stable",
    "alternate",
    "sparse",
    "conflict",
    "cold",
    "interruption",
    "quota",
    "disabled",
    "offline",
    "credit",
    "reserve",
    "unavailable",
    "shift",
    "noise",
];

fn preview(task: TaskKind, case: &str) -> RoutePreview {
    let mut policy = policy();
    let mut data = reports();
    let mut enabled = [true; 3];
    let mut local = true;
    match case {
        "quota" => policy.settings.daily[0] = Some(0),
        "disabled" => enabled[2] = false,
        "credit" => {
            data[0] = Some(PlanStatus::Codex {
                primary: Some(0),
                secondary: Some(0),
                included: Some(true),
                credits_available: Some(true),
            })
        }
        "reserve" => policy.settings.reserve_pct = 66,
        "offline" => local = false,
        "unavailable" => data[2] = None,
        _ => {}
    }
    rank(RouteMode::Balanced, task, enabled, &policy, data, local)
}

// Repeatable trial generator, with no dependency on process random seeds.
struct Sample(u64);
impl Sample {
    fn percent(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 32) % 100
    }
}
fn simulate(task: TaskKind, case: &str, sample: &mut Sample, future: bool) -> Round {
    let offset = usize::from(case == "alternate" || (case == "shift" && future));
    let best = (task as usize + offset) % LANES.len();
    let fastest = (best + 1) % LANES.len();
    let mut round = Round::new();
    for (idx, lane) in LANES.into_iter().enumerate() {
        let useful = sample.percent()
            < if case == "noise" {
                55
            } else if idx == best {
                93
            } else {
                37
            };
        let ms = if idx == fastest {
            360
        } else {
            1200 + idx as u64 * 130
        };
        let elapsed = ms + sample.percent() * 2;
        let complete = sample.percent()
            >= if case == "interruption" && idx == best {
                43
            } else {
                2
            };
        round.insert(
            lane,
            Outcome {
                complete,
                useful: Some(useful),
                checked: (case == "conflict").then_some(idx != best),
                elapsed: Some(elapsed),
            },
        );
    }
    round
}

#[derive(Default, Serialize)]
struct Score {
    selected: u32,
    changed: u32,
    useful: u32,
    faster: u32,
    slower: u32,
    gained: u32,
    lost: u32,
    interrupted: u32,
    elapsed_ms: u64,
    local_only: u32,
}

impl Score {
    fn add(&mut self, base: Origin, chosen: Origin, future: &Round) {
        let hit = |lane| future[&lane].complete && future[&lane].useful == Some(true);
        // Cost of waiting for the selected lane, with a fixed synthetic 10-second
        // penalty if the selected response is interrupted.
        let duration = |lane| {
            if future[&lane].complete {
                future[&lane].elapsed.unwrap()
            } else {
                10_000
            }
        };
        self.selected += 1;
        self.changed += u32::from(base != chosen);
        self.useful += u32::from(hit(chosen));
        self.gained += u32::from(!hit(base) && hit(chosen));
        self.lost += u32::from(hit(base) && !hit(chosen));
        self.faster += u32::from(duration(chosen) < duration(base));
        self.slower += u32::from(duration(chosen) > duration(base));
        self.interrupted += u32::from(!future[&chosen].complete);
        self.elapsed_ms += duration(chosen);
        self.local_only += u32::from(chosen == Ollama);
    }
}

fn trial(split: &str, text: &str, seed: u64) {
    let mut sample = Sample(seed);
    let mut total: [Score; 3] = Default::default();
    let mut withheld = 0;
    let mut by_case = BTreeMap::new();
    for case in CASES {
        let mut case_scores: [Score; 3] = Default::default();
        let count = match case {
            "cold" => 0,
            "sparse" => 5,
            _ => 32,
        };
        for line in text.lines() {
            let (label, prompt) = line.split_once('\t').unwrap();
            let detected = TaskKind::detect(prompt);
            let p = preview(detected, case);
            let base = p.selected;
            let rounds: Vec<Round> = (0..count)
                .map(|_| simulate(detected, case, &mut sample, false))
                .collect();
            let advice = evaluate(&p, if case == "reserve" { 66 } else { 5 }, &rounds);
            assert_eq!(base, p.selected);
            assert_eq!(advice.baseline, base);
            if case == "conflict" {
                assert_eq!(advice.quality.winner, None);
            }
            if count < 8
                || base.is_none()
                || matches!(detected, TaskKind::Mixed | TaskKind::General)
            {
                assert_eq!(advice.quality.winner, None);
                assert_eq!(advice.speed.winner, None);
            }
            let Some(base) = base else {
                withheld += 1;
                continue;
            };
            let choices = [
                base,
                advice.quality.winner.unwrap_or(base),
                advice.speed.winner.unwrap_or(base),
            ];
            let truth = TaskKind::ALL
                .into_iter()
                .find(|x| x.key() == label)
                .unwrap();
            let future = simulate(truth, case, &mut sample, true);
            for (k, choice) in choices.into_iter().enumerate() {
                assert!(match case {
                    "quota" | "credit" => matches!(choice, Gemini | Ollama),
                    "disabled" | "unavailable" => matches!(choice, Codex | Ollama),
                    _ => LANES.contains(&choice),
                });
                total[k].add(base, choice, &future);
                case_scores[k].add(base, choice, &future);
            }
        }
        by_case.insert(case, case_scores);
    }
    assert_eq!(withheld, 128);
    assert_eq!(total[0].selected, 128 * 13);
    for s in &total[1..] {
        assert_eq!(total[0].useful + s.gained, s.useful + s.lost);
        assert!(s.changed > 0);
    }
    println!(
        "SHADOW {}",
        serde_json::json!({
            "split":split,"source":"simulation","seed":seed,"order":["balanced","quality","speed"],
            "summary":total,"withheld":withheld,"cases":by_case
        })
    );
}

#[test]
fn development() {
    trial("development", include_str!("routing_development.tsv"), 721)
}
#[test]
fn evaluation() {
    trial("holdout", include_str!("routing_holdout.tsv"), 1381)
}
