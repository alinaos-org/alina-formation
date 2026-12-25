//! Offline-only prospective comparison. No requests, training or production switches.
use super::*;
use crate::routing::{
    rank,
    tests::{policy, reports},
};
use serde::Serialize;

const LANES: [Origin; 3] = [Origin::Ollama, Origin::Codex, Origin::Gemini];
const CASES: [&str; 9] = [
    "stable",
    "reversal",
    "gradual",
    "brief",
    "sparse",
    "lost_coverage",
    "interruptions",
    "exclusions",
    "conflict",
];
const RULES: [&str; 9] = [
    "balanced",
    "quality",
    "speed",
    "quality16",
    "speed16",
    "quality32",
    "speed32",
    "quality_veto",
    "speed_veto",
];

struct Draw(u64);
impl Draw {
    // Deterministic sampling for repeated synthetic paths.
    fn percent(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 32) % 100
    }
}

fn generate(rng: &mut Draw, case: &str, step: usize, first: usize, next: usize) -> (Round, bool) {
    let later = step >= 64;
    let roll = rng.percent();
    let shifted = later
        && match case {
            "reversal" | "sparse" | "lost_coverage" | "exclusions" => true,
            "brief" => step < 72,
            "gradual" => roll * 32 < (step - 63) as u64 * 100,
            _ => false,
        };
    let best = if shifted { next } else { first };
    let rated = rng.percent() < if later && case == "sparse" { 25 } else { 100 };
    let mut answers = Round::new();
    for (i, m) in LANES.into_iter().enumerate() {
        let useful = rng.percent() < if i == best { 90 } else { 35 };
        let failure = if later && case == "interruptions" && i == first {
            45
        } else {
            2
        };
        let complete = rng.percent() >= failure;
        let latency = if i == (best + 1) % 3 { 360 } else { 1180 };
        answers.insert(
            m,
            Outcome {
                complete,
                useful: Some(useful),
                checked: (case == "conflict").then_some(!useful),
                elapsed: Some(latency + rng.percent() * 2),
            },
        );
    }
    (answers, rated)
}

fn candidates(task: TaskKind, case: &str, step: usize) -> RoutePreview {
    let mut p = policy();
    let mut data = reports();
    let mut local = true;
    if case == "exclusions" && step >= 64 {
        match step % 8 {
            0 => p.settings.daily[0] = Some(0),
            1 => data[2] = None,
            2 => p.blocked[0] = true,
            3 => p.settings.reserve_pct = 70,
            4 => local = false,
            _ => {}
        }
    }
    rank(RouteMode::Balanced, task, [true; 3], &p, data, local)
}

#[derive(Default, Serialize)]
struct Measures {
    picks: u32,
    advice: u32,
    changed: u32,
    useful: u32,
    failures: u32,
    wait: u64,
    gains: u32,
    losses: u32,
    early: u32,
    late: u32,
}

fn gained(outcome: Outcome) -> bool {
    outcome.complete && outcome.useful == Some(true)
}

fn veto(old: Option<Origin>, new: Option<Origin>) -> Option<Origin> {
    old.filter(|&prior| new.is_none_or(|recent| recent == prior))
}

fn path(task: TaskKind, case: &str, first: usize, next: usize, seed: u64) -> [Measures; 9] {
    let mut draws = Draw(seed);
    let mut evidence: Vec<Round> = Vec::with_capacity(128);
    let mut counts: [Measures; 9] = Default::default();
    for step in 0..128 {
        let p = candidates(task, case, step);
        let reserve = if case == "exclusions" && step >= 64 && step % 8 == 3 {
            70
        } else {
            5
        };
        if step < 64 {
            evidence.insert(0, generate(&mut draws, case, step, first, next).0);
            continue;
        }
        let Some(base) = p.selected else {
            assert!(evaluate(&p, reserve, &evidence).quality.winner.is_none());
            assert!(evaluate(&p, reserve, &evidence).speed.winner.is_none());
            generate(&mut draws, case, step, first, next);
            continue;
        };
        assert_ne!(base, Origin::ClaudeCode);
        let all = evaluate(&p, reserve, &evidence);
        let short = evaluate(&p, reserve, &evidence[..16]);
        let medium = evaluate(&p, reserve, &evidence[..32]);
        let q = all.quality.winner;
        let s = all.speed.winner;
        let choices = [
            None,
            q,
            s,
            short.quality.winner,
            short.speed.winner,
            medium.quality.winner,
            medium.speed.winner,
            veto(q, short.quality.winner),
            veto(s, short.speed.winner),
        ];
        if case == "conflict" {
            for i in [1, 3, 5, 7] {
                assert_eq!(choices[i], None);
            }
        }
        // Only now sample this question. No rule gets to see its outcome first.
        let (mut future, rated) = generate(&mut draws, case, step, first, next);
        for (i, choice) in choices.into_iter().enumerate() {
            let chosen = choice.unwrap_or(base);
            assert!(p.local_available && participants(&p).contains(&chosen));
            assert_ne!(chosen, Origin::ClaudeCode);
            assert_ne!(chosen, Origin::Chatgpt);
            if choice.is_some() && chosen != Origin::Ollama {
                let j = NATIVE.iter().position(|&m| m == chosen).unwrap();
                assert!(p.remaining[j].unwrap() > reserve + 5);
            }
            let outcome = future[&chosen];
            let prior = match i {
                0 => base,
                _ if i % 2 == 1 => q.unwrap_or(base),
                _ => s.unwrap_or(base),
            };
            let was = gained(future[&prior]);
            let yes = gained(outcome);
            let score = &mut counts[i];
            score.picks += 1;
            score.advice += u32::from(choice.is_some());
            score.changed += u32::from(chosen != prior);
            score.useful += u32::from(yes);
            score.gains += u32::from(yes && !was);
            score.losses += u32::from(was && !yes);
            score.failures += u32::from(!outcome.complete);
            score.wait += if outcome.complete {
                outcome.elapsed.unwrap()
            } else {
                10000
            };
            score.early += u32::from(yes && step < 80);
            score.late += u32::from(yes && step >= 112);
        }
        // Record only new fully matched comparisons. Later exclusions can
        // still compare a subset of the same original attempts.
        if case != "lost_coverage" && participants(&p).len() == LANES.len() {
            if !rated {
                for o in future.values_mut() {
                    o.useful = None;
                }
            }
            evidence.insert(0, future);
        }
    }
    assert_eq!(counts[0].picks, if case == "exclusions" { 56 } else { 64 });
    counts
}

#[test]
fn prospective_windows() {
    let full = std::env::var("FORMATION_WINDOW_TRIAL").as_deref() == Ok("full");
    for case in CASES {
        let mut records = vec![];
        let mut seed = 75013u64;
        for task in TaskKind::ALL
            .into_iter()
            .filter(|t| !matches!(t, TaskKind::General | TaskKind::Mixed))
        {
            for first in 0..3 {
                for offset in 1..=2 {
                    for _ in 0..4 {
                        seed = seed.wrapping_mul(131).wrapping_add(13);
                        if full || records.is_empty() {
                            records.push(path(task, case, first, (first + offset) % 3, seed));
                        }
                    }
                }
            }
        }
        if full {
            assert_eq!(records.len(), 144);
            println!(
                "WINDOW {}",
                serde_json::json!({"case":case,"columns":RULES,"paths":records})
            );
        }
    }
}
