//! Paired evidence for the already-eligible candidates. Nothing here can probe,
//! launch a client, authorize spend, persist feedback or see the current draft.
use crate::{Result, protocol::*, scores};
use rusqlite::Connection;
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{BuildHasher, RandomState},
};

const MIN_PAIRS: u32 = 8;
const MIN_DIFFERENCES: u32 = 6;
const MAX_ROUNDS: usize = 512;

#[path = "local_history.rs"]
pub mod local;

#[derive(Clone, Copy, Default)]
struct Outcome {
    complete: bool,
    useful: Option<bool>,
    checked: Option<bool>,
    elapsed: Option<u64>,
}

type Round = BTreeMap<Origin, Outcome>;

#[derive(Default)]
struct Group {
    prompt: Option<u64>,
    round: Round,
    inconsistent: bool,
    codex: Option<String>,
}

fn paired(
    db: &Connection,
    project: i64,
    local: Option<&Model>,
    gemini: &str,
    candidates: &[Origin],
    task: TaskKind,
) -> Result<Option<Vec<Round>>> {
    // Deduplicate repeated questions within this one read. Randomized keys never
    // leave the worker. The newest matched original wins over an older repeat.
    let seed = RandomState::new();
    let mut groups = BTreeMap::<i64, Group>::new();
    scores::walk(db, project, Some(task), Some(90), |o, prompt| {
        let s = o.sample;
        if o.started != Some(true)
            || s.retry
            || s.state == "stopped"
            || !candidates.contains(&o.origin)
            || (o.origin == Origin::Ollama && Some(&o.model) != local)
            || (o.origin == Origin::Gemini && o.model.name != gemini)
            || (groups.len() >= MAX_ROUNDS && !groups.contains_key(&s.chat))
        {
            return;
        }
        let g = groups.entry(s.chat).or_default();
        let key = seed.hash_one(prompt.trim());
        g.inconsistent |= *g.prompt.get_or_insert(key) != key || g.round.contains_key(&o.origin);
        let complete = s.state == "complete";
        if o.origin == Origin::Codex && complete {
            g.inconsistent |= o.model.name.is_empty() || o.model.name == "ChatGPT default";
            g.codex = Some(o.model.name);
        }
        g.round.insert(
            o.origin,
            Outcome {
                complete,
                useful: s.preference.map(|p| p == Preference::Useful),
                checked: s.verified,
                elapsed: if s.serial { None } else { s.elapsed_ms },
            },
        );
    })?;
    let mut seen = BTreeSet::new();
    let mut defaults = BTreeSet::new();
    let mut rounds = vec![];
    for g in groups.into_values().rev() {
        if g.inconsistent || g.round.len() != candidates.len() {
            continue;
        }
        if let Some(name) = g.codex {
            defaults.insert(name);
        }
        if seen.insert(g.prompt) {
            rounds.push(g.round);
        }
    }
    Ok((defaults.len() <= 1).then_some(rounds))
}

fn abstain(reason: impl Into<String>) -> HistoryHint {
    HistoryHint {
        winner: None,
        reason: reason.into(),
    }
}

fn defer(baseline: Option<Origin>, paired: u32, why: &str) -> HistoryAdvice {
    HistoryAdvice {
        baseline,
        paired,
        quality: abstain(why),
        speed: abstain(why),
    }
}

pub fn shadow(
    db: &Connection,
    project: i64,
    local: &Model,
    gemini: &str,
    preview: &RoutePreview,
    reserve: u8,
) -> HistoryAdvice {
    if !preview.local_available {
        return defer(preview.selected, 0, "No eligible comparison.");
    }
    matched_history(db, project, Some(local), gemini, preview, reserve)
}

pub fn subscriptions(
    db: &Connection,
    project: i64,
    gemini: &str,
    preview: &RoutePreview,
    reserve: u8,
) -> HistoryAdvice {
    if preview.local_available || participants(preview).len() < 2 {
        return defer(
            preview.selected,
            0,
            "Need two eligible subscriptions for paired history.",
        );
    }
    matched_history(db, project, None, gemini, preview, reserve)
}

fn matched_history(
    db: &Connection,
    project: i64,
    local: Option<&Model>,
    gemini: &str,
    preview: &RoutePreview,
    reserve: u8,
) -> HistoryAdvice {
    let baseline = preview.selected;
    if baseline.is_none() || matches!(preview.task, TaskKind::General | TaskKind::Mixed) {
        return evaluate(preview, reserve, &[]);
    }
    let candidates = participants(preview);
    match paired(db, project, local, gemini, &candidates, preview.task) {
        Ok(Some(rounds)) => evaluate(preview, reserve, &rounds),
        Ok(None) => defer(
            baseline,
            0,
            "Codex model changed during the comparison window.",
        ),
        Err(_) => defer(baseline, 0, "Project history could not be read."),
    }
}

/// Promote only an explicitly requested signal after the billing layer
/// provided an eligible baseline. Never turn a refusal into a selection.
pub fn apply(preview: &mut RoutePreview, mode: RouteMode, advice: HistoryAdvice) {
    apply_eligible(preview, mode, advice, preview.local_available);
}

/// No Ollama route can be elected in this population. Keep the mixed
/// comparison's required-local guard independent of this one-role path.
pub fn apply_subscriptions(preview: &mut RoutePreview, mode: RouteMode, advice: HistoryAdvice) {
    let allowed = !preview.local_available
        && advice.paired >= MIN_PAIRS
        && !matches!(preview.task, TaskKind::General | TaskKind::Mixed)
        && participants(preview).len() >= 2
        && preview
            .selected
            .is_some_and(|o| participants(preview).contains(&o));
    apply_eligible(preview, mode, advice, allowed);
}

fn apply_eligible(
    preview: &mut RoutePreview,
    mode: RouteMode,
    advice: HistoryAdvice,
    allowed: bool,
) {
    let recommended = match mode {
        RouteMode::Quality => advice.quality.winner,
        RouteMode::Speed => advice.speed.winner,
        _ => None,
    };
    if allowed
        && preview.selected.is_some()
        && preview.selected == advice.baseline
        && let Some(candidate) = recommended
        && participants(preview).contains(&candidate)
    {
        preview.selected = Some(candidate);
    }
    preview.history = Some(advice);
}

fn participants(preview: &RoutePreview) -> Vec<Origin> {
    let mut candidates = Vec::new();
    if preview.local_available {
        candidates.push(Origin::Ollama);
    }
    for (i, origin) in NATIVE.into_iter().enumerate() {
        if preview.remaining[i].is_some() {
            candidates.push(origin);
        }
    }
    candidates
}

#[derive(Debug, Clone, Copy, Default)]
struct Comparison {
    wins: u32,
    losses: u32,
}

impl Comparison {
    fn observe(&mut self, a: Option<bool>, b: Option<bool>) {
        match (a, b) {
            (Some(true), Some(false)) => self.wins += 1,
            (Some(false), Some(true)) => self.losses += 1,
            _ => {}
        }
    }
    fn total(&self) -> u32 {
        self.wins + self.losses
    }
    fn strong(&self) -> bool {
        self.total() >= MIN_DIFFERENCES
            && scores::estimate(self.wins, self.total())
                .interval
                .is_some_and(|[lo, _]| lo > 50)
    }
    fn opposed(&self) -> bool {
        self.losses > self.wins
    }
}

#[derive(Default)]
struct Pair {
    ratings: Comparison,
    checks: Comparison,
    speed: Comparison,
}

impl Pair {
    fn collect(rounds: &[Round], a: Origin, b: Origin) -> Self {
        let mut pair = Self::default();
        for r in rounds {
            pair.observe(r[&a], r[&b]);
        }
        pair
    }

    fn observe(&mut self, x: Outcome, y: Outcome) -> bool {
        if !x.complete || !y.complete {
            return false;
        }
        self.ratings.observe(x.useful, y.useful);
        self.checks.observe(x.checked, y.checked);
        if let (Some(t), Some(u)) = (x.elapsed, y.elapsed)
            && t > 0
            && u > 0
        {
            if u128::from(t) * 5 <= u128::from(u) * 4 {
                self.speed.wins += 1;
            } else {
                // A tie or a small difference provides no evidence of a
                // material time saving for this direction.
                self.speed.losses += 1;
            }
            return true;
        }
        false
    }

    fn conflict(&self) -> bool {
        (self.checks.strong() && self.ratings.opposed())
            || (self.ratings.strong() && self.checks.opposed())
    }
}

fn reliable(completed: u32, paired: u32, best: u32) -> bool {
    completed * 5 >= paired * 4 && completed + 1 >= best
}

fn reliability_reason(completed: u32, paired: u32, best: u32) -> String {
    let minimum = (paired * 4).div_ceil(5).max(best.saturating_sub(1));
    format!(
        "Leader completed {completed}/{paired}. Need at least {minimum} completions with the best at {best}."
    )
}

fn evaluate(preview: &RoutePreview, reserve: u8, rounds: &[Round]) -> HistoryAdvice {
    let baseline = preview.selected;
    if baseline.is_none() || participants(preview).len() < 2 || baseline == Some(Origin::Ollama) {
        return defer(baseline, 0, "No eligible comparison.");
    }
    if matches!(preview.task, TaskKind::General | TaskKind::Mixed) {
        return defer(
            baseline,
            0,
            "Choose one specific task to compare related history.",
        );
    }
    let paired = rounds.len() as u32;
    if paired < MIN_PAIRS {
        return defer(
            baseline,
            paired,
            "Need 8 distinct matched questions over 90 days.",
        );
    }
    let candidates = participants(preview);
    let completions = |a: Origin| rounds.iter().filter(|r| r[&a].complete).count() as u32;
    let best = candidates
        .iter()
        .copied()
        .map(completions)
        .max()
        .unwrap_or(0);
    let (mut ratings, mut checks, mut timed) = (paired, paired, paired);
    let (mut quality_hint, mut speed_hint) = (None, None);
    for &origin in &candidates {
        let others: Vec<_> = candidates
            .iter()
            .copied()
            .filter(|&b| b != origin)
            .collect();
        let rivals: Vec<_> = others
            .iter()
            .copied()
            .map(|b| Pair::collect(rounds, origin, b))
            .collect();
        for pair in &rivals {
            ratings = ratings.min(pair.ratings.total());
            checks = checks.min(pair.checks.total());
            timed = timed.min(pair.speed.total());
        }
        let conflict = rivals.iter().any(Pair::conflict);
        if conflict && quality_hint.is_none() {
            quality_hint = Some(abstain("Checked answers and personal ratings disagree."));
        }
        let reliable = reliable(completions(origin), paired, best);
        let low = NATIVE
            .iter()
            .position(|&o| o == origin)
            .and_then(|i| preview.remaining[i])
            .is_some_and(|left| left <= reserve.saturating_add(5));
        let completion;
        let guard = if low {
            Some("Leader is within 5 points of the reserve.")
        } else if !reliable {
            completion = reliability_reason(completions(origin), paired, best);
            Some(completion.as_str())
        } else {
            None
        };
        let quality = if rivals.iter().all(|p| p.checks.strong()) {
            Some((
                "integer checks",
                rivals.iter().map(|p| p.checks).collect::<Vec<_>>(),
            ))
        } else if rivals.iter().all(|p| p.ratings.strong()) {
            Some((
                "personal ratings",
                rivals.iter().map(|p| p.ratings).collect::<Vec<_>>(),
            ))
        } else {
            None
        };
        if let Some((metric, evidence)) = quality
            && !conflict
        {
            quality_hint = Some(hint(origin, guard, &others, &evidence, metric));
        }
        if rivals
            .iter()
            .all(|p| p.speed.total() >= MIN_PAIRS && p.speed.strong())
        {
            let votes: Vec<_> = rivals.iter().map(|p| p.speed).collect();
            let guard = guard.or_else(|| {
                rivals
                    .iter()
                    .any(|p| p.checks.opposed())
                    .then_some("Faster candidate lost more integer checks.")
            });
            speed_hint = Some(hint(origin, guard, &others, &votes, "at least 20% faster"));
        }
    }
    HistoryAdvice {
        baseline,
        paired,
        quality: quality_hint.unwrap_or_else(|| abstain(format!(
            "Fewest decisive pairs per matchup · {ratings} ratings, {checks} integer checks. Need a clear lead on {MIN_DIFFERENCES}+ of one kind against each rival."
        ))),
        speed: speed_hint.unwrap_or_else(|| abstain(format!(
            "Fewest timed pairs per matchup · {timed}. Need {MIN_PAIRS}+ and a consistent 20% saving against each rival."
        ))),
    }
}

fn hint(
    origin: Origin,
    guard: Option<&str>,
    others: &[Origin],
    comparisons: &[Comparison],
    metric: &str,
) -> HistoryHint {
    if let Some(why) = guard {
        return abstain(why);
    }
    let results = comparisons
        .iter()
        .zip(others)
        .map(|(p, rival)| {
            format!(
                "{}/{} vs {}",
                p.wins,
                p.total(),
                match rival {
                    Origin::Ollama => "Ollama",
                    Origin::Gemini => "Gemini",
                    Origin::Codex => "Codex",
                    _ => "other",
                }
            )
        })
        .collect::<Vec<_>>();
    HistoryHint {
        winner: Some(origin),
        reason: format!("{metric} · {}.", results.join(", ")),
    }
}

#[cfg(test)]
#[path = "advice_trials.rs"]
mod advice_trials;

#[cfg(test)]
#[path = "history_trials.rs"]
mod trials;

#[cfg(test)]
#[path = "window_trials.rs"]
mod windows;

#[cfg(test)]
mod authorization {
    use super::*;
    use crate::routing::{
        rank,
        tests::{policy, reports},
    };

    #[test]
    fn advice_cannot_expand_eligibility_or_switch_a_static_mode() {
        for mode in [
            RouteMode::Balanced,
            RouteMode::LocalOnly,
            RouteMode::TaskFirst,
            RouteMode::Allowance,
            RouteMode::Quality,
            RouteMode::Speed,
        ] {
            for enabled in [
                [true, true, true],
                [true, false, false],
                [false, false, true],
                [false; 3],
            ] {
                for local in [true, false] {
                    for proposed in [
                        Origin::Ollama,
                        Origin::Codex,
                        Origin::Gemini,
                        Origin::ClaudeCode,
                        Origin::Chatgpt,
                    ] {
                        let mut p =
                            rank(mode, TaskKind::Code, enabled, &policy(), reports(), local);
                        let base = p.selected;
                        let fake = HistoryHint {
                            winner: Some(proposed),
                            reason: String::new(),
                        };
                        let advice = HistoryAdvice {
                            baseline: base,
                            paired: 10,
                            quality: fake.clone(),
                            speed: fake,
                        };
                        if mode != RouteMode::LocalOnly {
                            apply(&mut p, mode, advice);
                        }
                        let eligible = match proposed {
                            Origin::Codex => enabled[0],
                            Origin::Gemini => enabled[2],
                            Origin::Ollama => true,
                            _ => false,
                        };
                        if matches!(mode, RouteMode::Quality | RouteMode::Speed)
                            && eligible
                            && base.is_some()
                        {
                            assert_eq!(p.selected, Some(proposed));
                        } else {
                            assert_eq!(p.selected, base);
                        }
                    }
                }
            }
        }
    }
}
