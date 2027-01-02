//! What each advisor's requests came to in this project's own runs. Only
//! requests Formation sent itself count, never a typed name or a recorded
//! script. The result can name an advisor to try. It asks nobody and cannot
//! turn on a paid route. An automatic choice in `choose` reads the same counts.
use super::cycle::{self, History};
use crate::{Result, bench::*, budget, scores};
use rusqlite::Connection;
use std::collections::BTreeMap;

/// Runs an advisor needs before it is compared. The same number of matched
/// questions a conversation route needs.
pub(super) const MIN_RUNS: u32 = 8;
pub(super) const DAYS: i64 = 90;

#[derive(Default)]
struct Tally {
    score: Score,
    millis: Vec<u64>,
    cost: i64,
}

/// How one change that Formation asked for ended. None while it is open.
fn fate(h: &History, e: &Exchange) -> Option<Standing> {
    if !e.used {
        return Some(Standing::Refused);
    }
    // Every accepted change opens exactly one attempt, in the same order.
    let at = h
        .authors
        .iter()
        .filter(|a| a.request == "change")
        .position(|a| a.step == e.step && a.asked)?;
    h.attempts.get(at).map(|a| a.standing)
}

pub(super) fn tally(histories: &[History]) -> Vec<Score> {
    let mut all = BTreeMap::<String, Tally>::new();
    for h in histories {
        let mut tried = false;
        // A stop is the owner's choice and says nothing about the advisor.
        for e in h.exchanges.iter().filter(|e| e.reached() && !e.stopped) {
            let t = all.entry(e.by.clone()).or_default();
            t.score.by.clone_from(&e.by);
            t.score.requests += 1;
            t.score.unusable += u32::from(!e.used);
            t.score.input_tokens += e.input_tokens.unwrap_or(0);
            t.score.output_tokens += e.output_tokens.unwrap_or(0);
            t.cost += e
                .cost
                .as_deref()
                .and_then(|c| budget::parse(c).ok())
                .unwrap_or(0);
            if e.request != "change" {
                continue;
            }
            t.millis.push(e.millis);
            let Some(standing) = fate(h, e) else { continue };
            let good = standing == Standing::Verified;
            t.score.changes += 1;
            t.score.verified += u32::from(good);
            // Later attempts in a run share its goal and its feedback, so
            // only the first one is an independent observation, whoever
            // makes the others. A model called in late gets harder work.
            if !tried {
                tried = true;
                t.score.runs += 1;
                t.score.first += u32::from(good);
            }
        }
    }
    all.into_values()
        .map(|mut t| {
            t.millis.sort_unstable();
            t.score.millis = median(&t.millis);
            t.score.cost = (t.cost > 0).then(|| budget::usd(t.cost));
            t.score
        })
        .collect()
}

/// The advisor whose first changes were verified clearly more often, or why
/// there is none to name.
pub(super) fn suggest(scores: &[Score]) -> (Option<Advisor>, String) {
    let ready: Vec<_> = scores
        .iter()
        .filter(|s| s.runs >= MIN_RUNS)
        .filter_map(|s| Some((s, Advisor::parse(&s.by)?)))
        .collect();
    if ready.len() < 2 {
        return (
            None,
            match scores.iter().max_by_key(|s| s.runs).filter(|s| s.runs > 0) {
                None => "No model has proposed a change in this project yet.".into(),
                Some(most) => format!(
                    "Not enough results to suggest a model. Two need {MIN_RUNS} runs each. {} has the most, with {}.",
                    most.by, most.runs
                ),
            },
        );
    }
    let low = |s: &Score| {
        scores::estimate(s.first, s.runs)
            .interval
            .map_or(0, |[lo, _]| lo)
    };
    let (best, advisor) = ready
        .iter()
        .max_by_key(|(s, _)| low(s))
        .expect("two are ready");
    let clear = ready
        .iter()
        .filter(|(s, _)| s.by != best.by)
        .all(|(s, _)| u32::from(low(best)) * s.runs > s.first * 100);
    if !clear {
        return (
            None,
            "No model is clearly ahead in this project. Choose by cost or speed.".into(),
        );
    }
    let mut why = format!(
        "{} got {} of {} first changes verified here, ahead of the others. Their goals differed, so this is a guide.",
        best.by, best.first, best.runs
    );
    if advisor.client.metered().is_some() {
        why.push_str(" It costs money for each request.");
    }
    (Some(advisor.clone()), why)
}

pub(super) fn scorecard(db: &Connection, project: i64) -> Result<View> {
    let scores = tally(&cycle::histories(db, project, DAYS)?);
    let (suggested, why) = suggest(&scores);
    Ok(View::Scorecard {
        project,
        days: DAYS,
        scores,
        suggested,
        why,
    })
}

/// The routing study's records pin the source of `scores`, so its own median
/// stays private there.
fn median(sorted: &[u64]) -> Option<u64> {
    let mid = sorted.len() / 2;
    let high = *sorted.get(mid)?;
    Some(if sorted.len().is_multiple_of(2) {
        sorted[mid - 1].midpoint(high)
    } else {
        high
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HAIKU: &str = "Claude Code claude-haiku-5-5";
    const LUNA: &str = "OpenAI API gpt-6-luna";

    fn change(step: i64, by: &str, used: bool) -> Exchange {
        Exchange {
            step,
            request: "change".into(),
            by: by.into(),
            sent: true,
            used,
            millis: 1000 * step as u64,
            ..Exchange::default()
        }
    }

    /// One run whose changes ended as given, all asked of one advisor.
    fn run(by: &str, ends: &[Standing]) -> History {
        History {
            exchanges: (1..=ends.len() as i64)
                .map(|n| change(n, by, true))
                .collect(),
            authors: (1..=ends.len() as i64)
                .map(|step| Author {
                    step,
                    request: "change".into(),
                    by: by.into(),
                    asked: true,
                })
                .collect(),
            attempts: ends
                .iter()
                .map(|standing| Attempt {
                    attempt: 1,
                    by: by.into(),
                    summary: String::new(),
                    checkpoint: None,
                    standing: *standing,
                    reason: String::new(),
                    table: vec![],
                })
                .collect(),
        }
    }

    #[test]
    fn a_run_is_one_observation_and_a_stop_is_none() {
        use Standing::*;
        let mut h = run(HAIKU, &[Failed, Verified]);
        h.exchanges.push(Exchange {
            stopped: true,
            ..change(9, HAIKU, false)
        });
        let s = &tally(&[h])[0];
        assert_eq!(
            (s.requests, s.changes, s.verified, s.runs, s.first),
            (2, 2, 1, 1, 0)
        );
        assert_eq!(s.millis, Some(1500));
        // An unusable reply is a first change that did not stand.
        let mut h = run(HAIKU, &[]);
        h.exchanges.push(change(1, HAIKU, false));
        // A typed reply that names a client is only a claim.
        h.authors.push(Author {
            step: 1,
            request: "change".into(),
            by: LUNA.into(),
            asked: false,
        });
        let all = tally(&[h]);
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].runs, all[0].first, all[0].unusable), (1, 0, 1));
        // An open attempt has no result yet.
        let mut h = run(HAIKU, &[Verified]);
        h.attempts.clear();
        assert_eq!(tally(&[h])[0].runs, 0);
    }

    #[test]
    fn only_a_clear_lead_over_enough_runs_is_suggested() {
        use Standing::*;
        let many = |by, good, bad| {
            let mut all: Vec<_> = (0..good).map(|_| run(by, &[Verified])).collect();
            all.extend((0..bad).map(|_| run(by, &[Failed])));
            all
        };
        let judge = |a: Vec<History>, b: Vec<History>| suggest(&tally(&[a, b].concat()));
        assert!(suggest(&[]).1.contains("No model has proposed"));
        let (who, why) = judge(many(HAIKU, 7, 0), many(LUNA, 0, 20));
        assert!(who.is_none() && why.contains("Not enough"), "{why}");
        let (who, why) = judge(many(HAIKU, 7, 3), many(LUNA, 6, 4));
        assert!(who.is_none() && why.contains("clearly ahead"), "{why}");
        let (who, why) = judge(many(HAIKU, 12, 0), many(LUNA, 3, 9));
        assert_eq!(who.unwrap().label(), HAIKU);
        assert!(!why.contains("money"), "{why}");
        // A paid model can be named, and says so. Naming it does not use it.
        let (who, why) = judge(many(LUNA, 12, 0), many(HAIKU, 3, 9));
        assert!(who.unwrap().client.metered().is_some() && why.contains("costs money"));
    }
}
