//! Passive advice for two individually identifiable local models. No CLI probes,
//! prompts, opt-ins, automatic selection or dispatch enter this module.
use super::*;
use rusqlite::params;

const MAX_ALTERNATIVES: usize = 6;

#[path = "evidence_replay.rs"]
pub mod replay;

fn none(reason: &str) -> LocalHint {
    LocalHint {
        leader: None,
        reason: reason.into(),
    }
}

fn win(leader: LocalSide, result: Comparison, measure: &str) -> LocalHint {
    LocalHint {
        leader: Some(leader),
        reason: format!("{}/{} {measure}", result.wins, result.total()),
    }
}

#[derive(Default)]
struct Results {
    questions: BTreeSet<u64>,
    completed: [u32; 2],
    orders: [u32; 2],
    directions: [Pair; 2],
}

impl Results {
    fn record(&mut self, key: u64, selected_second: bool, a: Outcome, b: Outcome) {
        if !self.questions.insert(key) {
            return;
        }
        self.completed[0] += u32::from(a.complete);
        self.completed[1] += u32::from(b.complete);
        if self.directions[0].observe(a, b) {
            self.orders[usize::from(selected_second)] += 1;
        }
        self.directions[1].observe(b, a);
    }

    fn advice(self, alternative: Model) -> LocalComparison {
        self.assess(alternative, true)
    }

    // Local comparisons must demonstrate both column orders. Subscription
    // comparisons have fixed columns and already use the same pair thresholds.
    fn assess(&self, alternative: Model, require_order: bool) -> LocalComparison {
        let paired = self.questions.len() as u32;
        let mut report = LocalComparison {
            alternative,
            paired,
            quality: none("Need 8 distinct matched questions."),
            speed: none("Need 8 distinct matched questions."),
        };
        if paired < MIN_PAIRS {
            return report;
        }
        let best = self.completed[0].max(self.completed[1]);
        let [a, b] = &self.directions;
        let timings = a.speed.total();
        report.quality = none(&format!(
            "Decisive pairs · {} ratings, {} integer checks. A clear lead on at least {MIN_DIFFERENCES} of one kind is required.",
            a.ratings.total(),
            a.checks.total()
        ));
        let balanced = !require_order || self.orders.iter().all(|&n| n >= 2);
        report.speed = if timings < MIN_PAIRS {
            none(&format!(
                "{timings} of {MIN_PAIRS} required pairs with both response times. Serial runs are excluded."
            ))
        } else if !balanced {
            none(&format!(
                "Timed pairs by column order · {} and {}. Need at least 2 in each order.",
                self.orders[0], self.orders[1]
            ))
        } else {
            none(&format!(
                "At least 20% faster · selected {}/{timings}, alternative {}/{timings}. Neither has a clear lead.",
                a.speed.wins, b.speed.wins
            ))
        };
        for (i, side) in [LocalSide::Selected, LocalSide::Alternative]
            .into_iter()
            .enumerate()
        {
            let pair = &self.directions[i];
            let enough = reliable(self.completed[i], paired, best);
            let incomplete = || none(&reliability_reason(self.completed[i], paired, best));
            let quality = if pair.checks.strong() {
                Some((pair.checks, "decisive integer checks"))
            } else if pair.ratings.strong() {
                Some((pair.ratings, "decisive personal ratings"))
            } else {
                None
            };
            if let Some((result, measure)) = quality {
                report.quality = if pair.conflict() {
                    none("Checked answers and personal ratings disagree.")
                } else if !enough {
                    incomplete()
                } else {
                    win(side, result, measure)
                };
            }
            if balanced && pair.speed.total() >= MIN_PAIRS && pair.speed.strong() {
                report.speed = if !enough {
                    incomplete()
                } else if pair.checks.opposed() {
                    none("The faster model lost more integer checks.")
                } else {
                    win(side, pair.speed, "pairs at least 20% faster")
                };
            }
        }
        report
    }
}

/// Both original lanes share one request ID. Requiring the first two turns
/// avoids importing context from a prior exchange or comparing private replies.
fn first_lanes(
    db: &Connection,
    project: i64,
    selected: &Model,
    task: TaskKind,
) -> Result<BTreeMap<i64, (i64, usize)>> {
    let mut q = db.prepare(
        "SELECT a.id,b.id FROM threads h JOIN turns a ON a.thread=h.id AND a.lane=0
         JOIN local_outbox x ON x.turn=a.id
         JOIN local_outbox y ON y.request_id=x.request_id AND y.turn!=a.id
         JOIN turns b ON b.id=y.turn AND b.thread=h.id AND b.lane=1
         LEFT JOIN turn_metrics m ON m.turn=a.id
         WHERE h.project=?1 AND h.second_model IS NOT NULL AND h.parent IS NULL AND h.imported IS NULL
           AND ((h.model=?2 AND h.digest=?3) OR (h.second_model=?2 AND h.second_digest=?3))
           AND (m.task IS NULL OR m.task=?4)
           AND a.id=(SELECT min(id) FROM turns WHERE thread=h.id)
           AND b.id=(SELECT min(id) FROM turns WHERE thread=h.id AND id>a.id)
           AND a.prompt=b.prompt AND a.created>unixepoch()-7776000
         ORDER BY a.id DESC LIMIT ?5"
    )?;
    let mut lanes = BTreeMap::new();
    let mut rows = q.query(params![
        project,
        selected.name,
        selected.digest,
        task.key(),
        MAX_ROUNDS as u32
    ])?;
    while let Some(r) = rows.next()? {
        let (a, b) = (r.get(0)?, r.get(1)?);
        lanes.insert(a, (a, 0));
        lanes.insert(b, (a, 1));
    }
    Ok(lanes)
}

type Sample = (Model, Outcome, u64, usize);

fn comparisons(
    db: &Connection,
    project: i64,
    selected: &Model,
    installed: &[Model],
    task: TaskKind,
) -> Result<Vec<LocalComparison>> {
    let mut names = BTreeMap::<&str, usize>::new();
    for m in installed {
        *names.entry(&m.name).or_default() += 1;
    }
    let eligible: BTreeSet<_> = installed
        .iter()
        .filter(|m| names[m.name.as_str()] == 1)
        .collect();
    if !eligible.contains(selected) {
        return Ok(vec![]);
    }
    let lanes = first_lanes(db, project, selected, task)?;
    if lanes.is_empty() {
        return Ok(vec![]);
    }
    let seed = RandomState::new();
    let mut samples = BTreeMap::<i64, [Option<Sample>; 2]>::new();
    scores::walk(db, project, Some(task), Some(90), |o, prompt| {
        let s = o.sample;
        let Some(&(key, column)) = lanes.get(&s.turn) else {
            return;
        };
        if o.origin != Origin::Ollama
            || o.started != Some(true)
            || s.retry
            || s.state == "stopped"
            || !eligible.contains(&o.model)
        {
            return;
        }
        let outcome = Outcome {
            complete: s.state == "complete",
            useful: s.preference.map(|p| p == Preference::Useful),
            checked: s.verified,
            elapsed: if s.serial { None } else { s.elapsed_ms },
        };
        samples.entry(key).or_default()[column] =
            Some((o.model, outcome, seed.hash_one(prompt.trim()), column));
    })?;
    let mut totals = BTreeMap::<Model, Results>::new();
    for round in samples.into_values().rev() {
        let [Some(mut a), Some(mut b)] = round else {
            continue;
        };
        if &b.0 == selected {
            std::mem::swap(&mut a, &mut b);
        }
        if &a.0 != selected || b.0.digest == a.0.digest || b.0.name == a.0.name || a.2 != b.2 {
            continue;
        }
        totals
            .entry(b.0)
            .or_default()
            .record(a.2, a.3 == 1, a.1, b.1);
    }
    let mut reports: Vec<_> = totals
        .into_iter()
        .map(|(model, results)| results.advice(model))
        .collect();
    reports.sort_by_key(|r| std::cmp::Reverse(r.paired));
    reports.truncate(MAX_ALTERNATIVES);
    Ok(reports)
}

pub fn shadow(
    db: &Connection,
    project: i64,
    selected: &Model,
    installed: &[Model],
    task: TaskKind,
) -> LocalHistory {
    let empty = |summary: &str| LocalHistory {
        summary: summary.into(),
        comparisons: vec![],
    };
    if matches!(task, TaskKind::Mixed | TaskKind::General) {
        return empty("Choose one specific task to compare installed models.");
    }
    match comparisons(db,project,selected,installed,task) {
        Err(_) => empty("Could not read comparison history. Your selection is unchanged."),
        Ok(list) if list.is_empty() => empty("Compare two installed models on different questions in new local chats to build evidence."),
        Ok(comparisons) => LocalHistory {
            comparisons,
            summary: "First questions in this project over 90 days. Ratings are personal. Speed uses concurrent pairs and includes resource contention.".into()
        },
    }
}
