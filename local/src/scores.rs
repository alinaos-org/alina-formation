//! Project-scoped observations derived from original dispatches. Never persist
//! prompts in a second index, send a rating to a provider or count a copy twice.
use crate::{Result, Store, native, protocol::*};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::BTreeMap;

const DAY: i64 = 86_400;

pub fn stage(
    db: &Connection,
    turn: i64,
    task: Option<TaskKind>,
    prompt: &str,
    retry: bool,
) -> Result<()> {
    let task = task.unwrap_or_else(|| TaskKind::detect(prompt));
    db.execute(
        "INSERT INTO turn_metrics(turn,task,retry) VALUES(?,?,?)",
        params![turn, task.key(), retry],
    )?;
    Ok(())
}

pub fn saved_task(db: &Connection, turn: i64) -> Result<Option<TaskKind>> {
    let name: Option<String> = db
        .query_row(
            "SELECT task FROM turn_metrics WHERE turn=? AND task IS NOT NULL",
            [turn],
            |r| r.get(0),
        )
        .optional()?;
    name.map(|s| task_by_key(&s)).transpose()
}

pub(crate) fn task_by_key(name: &str) -> Result<TaskKind> {
    TaskKind::ALL
        .into_iter()
        .find(|t| t.key() == name)
        .ok_or_else(|| "Unrecognized saved task".into())
}

fn preference(value: Option<&str>) -> Option<Preference> {
    match value {
        Some("useful") => Some(Preference::Useful),
        Some("missed") => Some(Preference::Missed),
        _ => None,
    }
}

impl Store {
    pub fn ratings(&self, chat: i64) -> Result<Vec<Rating>> {
        let mut q = self.db.prepare(
            "SELECT turn,revision,preference FROM project_scores
            WHERE project=? AND chat=? AND state='complete' AND started=1 ORDER BY turn",
        )?;
        Ok(q.query_map([self.active()?, chat], |row| {
            Ok(Rating {
                turn: row.get(0)?,
                revision: row.get(1)?,
                preference: preference(row.get::<_, Option<String>>(2)?.as_deref()),
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }

    pub fn rate(
        &mut self,
        project: i64,
        chat: i64,
        turn: i64,
        revision: i64,
        choice: Preference,
    ) -> Result<Rating> {
        let tx = self.db.transaction()?;
        let value = match choice {
            Preference::Useful => Some("useful"),
            Preference::Missed => Some("missed"),
            Preference::Clear => None,
        };
        // Retain the revision after clearing so a stale tab cannot undo a removal.
        if tx.execute("INSERT INTO turn_metrics(turn,revision,preference)
            SELECT turn,revision+1,?5 FROM project_scores
             WHERE project=?1 AND chat=?2 AND turn=?3 AND revision=?4
               AND started=1 AND state='complete'
            ON CONFLICT(turn) DO UPDATE SET revision=excluded.revision,preference=excluded.preference",
            params![project,chat,turn,revision,value])? != 1 {
            return Err("Reopen a completed original answer in this project before rating it.".into());
        }
        tx.commit()?;
        Ok(Rating {
            turn,
            revision: revision + 1,
            preference: preference(value),
        })
    }

    pub fn scores(
        &self,
        project: i64,
        task: Option<TaskKind>,
        period: ScorePeriod,
    ) -> Result<ScoreReport> {
        let mut rows = BTreeMap::<(Origin, Model), Totals>::new();
        let mut report = ScoreReport {
            project,
            task,
            period,
            rows: vec![],
            not_sent: 0,
            unknown: 0,
            subscriptions: native::read(&self.db)?,
            routes: None,
        };
        let days = match period {
            ScorePeriod::All => None,
            ScorePeriod::Quarter => Some(90),
            ScorePeriod::Month => Some(30),
        };
        let mut notes = crate::route_notes::load(&self.db, project, days.map(|d| d * DAY))?;
        let mut routes = RouteTotals::default();
        walk(&self.db, project, task, days, |observation, _| {
            if let Some(note) = notes.remove(&observation.sample.turn) {
                routes.add(note, &observation);
            }
            match observation.started {
                Some(false) => report.not_sent += 1,
                None => report.unknown += 1,
                Some(true) => rows
                    .entry((observation.origin, observation.model.clone()))
                    .or_default()
                    .add(observation),
            }
        })?;
        report.routes = routes.finish();
        report.rows = rows
            .into_iter()
            .map(|((origin, model), t)| t.finish(origin, model))
            .collect();
        Ok(report)
    }
}

pub struct Observation {
    pub origin: Origin,
    pub model: Model,
    pub started: Option<bool>,
    pub age: i64,
    pub old_ms: Option<u64>,
    pub sample: ScoreSample,
}

/// Scan the active project only. The derived report never contains question or
/// answer text. A saved citation can be from a retry copy or a three-way snapshot.
pub fn walk(
    db: &Connection,
    project: i64,
    task: Option<TaskKind>,
    days: Option<i64>,
    mut visit: impl FnMut(Observation, &str),
) -> Result<()> {
    let mut q = db.prepare(
        "WITH cited AS (
            SELECT DISTINCT coalesce(l.source_turn,c.source_turn,e.turn) AS answer
              FROM evidence e JOIN threads h ON h.id=e.thread
              LEFT JOIN live_routes l ON l.turn=e.turn AND l.thread=e.thread
              LEFT JOIN comparison_sources c ON c.turn=e.turn AND c.thread=e.thread
             WHERE h.project=?1
        )
        SELECT s.origin,s.model,s.digest,s.started,unixepoch()-s.created,s.duration_ns,
               s.chat,s.turn,date(s.created,'unixepoch'),s.task,s.state,s.stopped,
               s.elapsed_ms,s.preference,s.retry,c.answer IS NOT NULL,
               t.prompt,
               CASE WHEN length(CAST(t.answer AS blob))<=96 THEN t.answer END,s.serial,s.wait_ms
          FROM project_scores s JOIN turns t ON t.id=s.turn
          LEFT JOIN cited c ON c.answer=s.turn
         WHERE s.project=?1 AND (?2 IS NULL OR s.created>unixepoch()-?2)
           AND (?3 IS NULL OR s.task IS NULL OR s.task=?3)
         ORDER BY s.turn DESC",
    )?;
    let mut rows = q.query(params![
        project,
        days.map(|d| d * DAY),
        task.map(TaskKind::key)
    ])?;
    while let Some(row) = rows.next()? {
        let prompt = row
            .get_ref(16)?
            .as_str()
            .map_err(|_| "Invalid stored question")?;
        let category = match row.get::<_, Option<String>>(9)? {
            Some(name) => task_by_key(&name)?,
            None => TaskKind::detect(prompt),
        };
        if task.is_some_and(|t| t != category) {
            continue;
        }
        let state = if row.get::<_, bool>(11)? {
            "stopped".to_owned()
        } else {
            row.get::<_, String>(10)?
        };
        let verified = if state == "complete" {
            row.get::<_, Option<String>>(17)?
                .as_deref()
                .and_then(|a| arithmetic(prompt, a))
        } else {
            None
        };
        let age: i64 = row.get(4)?;
        let started = if age < 0 { None } else { row.get(3)? };
        let elapsed_ms = row
            .get::<_, Option<i64>>(12)?
            .map(u64::try_from)
            .transpose()?;
        visit(
            Observation {
                origin: row.get(0)?,
                model: Model {
                    name: row.get(1)?,
                    digest: row.get(2)?,
                },
                started,
                age,
                old_ms: row
                    .get::<_, Option<i64>>(5)?
                    .and_then(|n| u64::try_from(n).ok())
                    .map(|n| n / 1_000_000),
                sample: ScoreSample {
                    serial: row.get(18)?,
                    wait_ms: row.get(19)?,
                    chat: row.get(6)?,
                    turn: row.get(7)?,
                    date: row.get(8)?,
                    task: category,
                    state,
                    elapsed_ms,
                    preference: preference(row.get::<_, Option<String>>(13)?.as_deref()),
                    verified,
                    retry: row.get(14)?,
                    cited: row.get(15)?,
                },
            },
            prompt,
        );
    }
    Ok(())
}

// A deliberately narrow, executable reference. An unparseable response is
// unscored. Never run a model's code or infer correctness from a citation.
fn arithmetic(question: &str, answer: &str) -> Option<bool> {
    if question.len() > 256 || answer.len() > 96 {
        return None;
    }
    let q = question.trim().to_ascii_lowercase();
    let q = q
        .strip_suffix(" reply with only the integer.")
        .unwrap_or(&q);
    let expr = q
        .strip_prefix("what is ")
        .or_else(|| q.strip_prefix("calculate "))
        .unwrap_or(q)
        .trim_end_matches('?');
    let mut parts = expr.split_whitespace();
    let a = parts.next()?.parse::<i64>().ok()?;
    let op = parts.next()?;
    let b = parts.next()?.parse::<i64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let result = match op {
        "+" => a.checked_add(b)?,
        "-" => a.checked_sub(b)?,
        "*" | "×" => a.checked_mul(b)?,
        "/" if a.checked_rem(b)? == 0 => a.checked_div(b)?,
        _ => return None,
    };
    Some(answer.trim().parse::<i64>().ok()? == result)
}

pub fn estimate(hits: u32, total: u32) -> RateEstimate {
    let interval = (total > 0).then(|| {
        let n = f64::from(total);
        let z = 1.96;
        let p = f64::from(hits) / n;
        let middle = p + z * z / (2. * n);
        let half = z * ((p * (1. - p) + z * z / (4. * n)) / n).sqrt();
        let scale = 100. / (1. + z * z / n);
        [
            ((middle - half) * scale).floor().max(0.) as u8,
            ((middle + half) * scale).ceil().min(100.) as u8,
        ]
    });
    RateEstimate {
        hits,
        total,
        interval,
    }
}

fn median(sorted: &[u64]) -> Option<u64> {
    let mid = sorted.len() / 2;
    let high = *sorted.get(mid)?;
    Some(if sorted.len().is_multiple_of(2) {
        sorted[mid - 1].midpoint(high)
    } else {
        high
    })
}

// Equal-tail, distribution-free interval for a population median given
// independent observations. In sorted observations 0..n-1, a lower rank i
// misses with probability at most P(Binomial(n, 0.5) <= i). Start at the
// mode with relative weight 1 to avoid overflow or a vanishing 2^-n.
fn median_interval(sorted: &[u64]) -> Option<[u64; 2]> {
    let n = sorted.len();
    if n < 6 {
        return None;
    }
    let mid = n / 2;
    let lower_weights = || {
        (0..mid).rev().scan(1.0, |w, i| {
            *w *= (i + 1) as f64 / (n - i) as f64;
            (*w > 0.).then_some((i, *w))
        })
    };
    let mut tail: f64 = lower_weights().map(|(_, w)| w).sum();
    let mass = 2. * tail + if n.is_multiple_of(2) { 1. } else { 2. };
    for (i, w) in lower_weights() {
        if 40. * tail <= mass {
            return Some([sorted[i], sorted[n - 1 - i]]);
        }
        tail -= w;
    }
    None
}

/// Apply identical denominators to model cards, task rows and rolling trends.
#[derive(Default)]
struct Measures {
    attempts: u32,
    complete: u32,
    retries: u32,
    useful: u32,
    ratings: u32,
    correct: u32,
    verified: u32,
    cited: u32,
    times: Vec<u64>,
}

#[derive(Default)]
struct RouteTotals {
    modes: BTreeMap<RouteMode, ChoiceTotals>,
    recent: Vec<RouteEntry>,
}

#[derive(Default)]
struct ChoiceTotals {
    choices: u32,
    started: u32,
    stopped: u32,
    unsent: u32,
    unknown: u32,
    used_history: u32,
    changed: u32,
    measures: Measures,
}

impl RouteTotals {
    fn add(&mut self, note: RouteNote, observation: &Observation) {
        let counts = self.modes.entry(note.mode).or_default();
        counts.choices += 1;
        counts.used_history += u32::from(note.used_history);
        counts.changed += u32::from(note.baseline != observation.origin);
        match observation.started {
            None => counts.unknown += 1,
            Some(false) => counts.unsent += 1,
            Some(true) => {
                counts.started += 1;
                counts.stopped += u32::from(observation.sample.state == "stopped");
                counts.measures.add(&observation.sample);
            }
        }
        if self.recent.len() < 24 {
            self.recent.push(RouteEntry {
                note,
                started: observation.started,
                origin: observation.origin,
                model: observation.model.clone(),
                sample: observation.sample.clone(),
            });
        }
    }
    fn finish(self) -> Option<RouteLog> {
        if self.modes.is_empty() {
            return None;
        }
        let modes = self
            .modes
            .into_iter()
            .map(|(mode, counts)| {
                let mut m = counts.measures;
                m.times.sort_unstable();
                RouteSummary {
                    mode,
                    choices: counts.choices,
                    started: counts.started,
                    stopped: counts.stopped,
                    unsent: counts.unsent,
                    unknown: counts.unknown,
                    used_history: counts.used_history,
                    changed: counts.changed,
                    completion: estimate(m.complete, m.attempts),
                    useful: estimate(m.useful, m.ratings),
                    arithmetic: estimate(m.correct, m.verified),
                    timings: m.times.len() as u32,
                    median_ms: median(&m.times),
                }
            })
            .collect();
        Some(RouteLog {
            modes,
            recent: self.recent,
        })
    }
}

impl Measures {
    fn add(&mut self, sample: &ScoreSample) {
        self.retries += u32::from(sample.retry);
        self.cited += u32::from(sample.cited);
        self.attempts += u32::from(sample.state != "stopped");
        if sample.state == "complete" {
            self.complete += 1;
            self.ratings += u32::from(sample.preference.is_some());
            self.useful += u32::from(sample.preference == Some(Preference::Useful));
            self.verified += u32::from(sample.verified.is_some());
            self.correct += u32::from(sample.verified == Some(true));
            self.times.extend(sample.elapsed_ms);
        }
    }

    fn bucket(mut self) -> ScoreBucket {
        self.times.sort_unstable();
        ScoreBucket {
            complete: self.complete,
            attempts: self.attempts,
            useful: self.useful,
            ratings: self.ratings,
            timings: self.times.len() as u32,
            median_ms: median(&self.times),
        }
    }

    fn p90(&self) -> Option<u64> {
        self.times
            .get((self.times.len() * 9).div_ceil(10).saturating_sub(1))
            .copied()
    }

    fn task(mut self, task: TaskKind) -> TaskScore {
        self.times.sort_unstable();
        TaskScore {
            task,
            completion: estimate(self.complete, self.attempts),
            useful: estimate(self.useful, self.ratings),
            arithmetic: estimate(self.correct, self.verified),
            retries: self.retries,
            cited: self.cited,
            timings: self.times.len() as u32,
            median_ms: median(&self.times),
            p90_ms: self.p90(),
            median_interval_ms: median_interval(&self.times),
        }
    }
}

#[derive(Default)]
struct Totals {
    all: Measures,
    tasks: BTreeMap<TaskKind, Measures>,
    trend: [Measures; 3],
    interrupted: u32,
    truncated: u32,
    stopped: u32,
    serial_attempts: u32,
    waited: Vec<u64>,
    legacy: Vec<u64>,
    recent: Vec<ScoreSample>,
}

impl Totals {
    fn add(&mut self, o: Observation) {
        let s = o.sample;
        self.serial_attempts += u32::from(s.serial);
        if s.serial && s.state == "complete" {
            self.waited.extend(s.wait_ms.map(u64::from));
        }
        self.all.add(&s);
        self.tasks.entry(s.task).or_default().add(&s);
        let bucket = (o.age / (30 * DAY)) as usize;
        if bucket < 3 {
            self.trend[2 - bucket].add(&s);
        }
        match s.state.as_str() {
            "complete" if s.elapsed_ms.is_none() => self.legacy.extend(o.old_ms),
            "complete" => (),
            "stopped" => self.stopped += 1,
            "length" => self.truncated += 1,
            _ => self.interrupted += 1,
        }
        if self.recent.len() < 6 {
            self.recent.push(s);
        }
    }
    fn finish(mut self, origin: Origin, model: Model) -> ModelScore {
        self.all.times.sort_unstable();
        self.legacy.sort_unstable();
        self.waited.sort_unstable();
        let all = self.all;
        ModelScore {
            serial_attempts: self.serial_attempts,
            queue_median_ms: median(&self.waited),
            origin,
            model,
            completion: estimate(all.complete, all.attempts),
            useful: estimate(all.useful, all.ratings),
            arithmetic: estimate(all.correct, all.verified),
            retries: all.retries,
            cited: all.cited,
            interrupted: self.interrupted,
            truncated: self.truncated,
            stopped: self.stopped,
            timings: all.times.len() as u32,
            median_ms: median(&all.times),
            p90_ms: all.p90(),
            median_interval_ms: median_interval(&all.times),
            legacy_timings: self.legacy.len() as u32,
            legacy_median_ms: median(&self.legacy),
            trend: self.trend.map(Measures::bucket),
            by_task: self
                .tasks
                .into_iter()
                .map(|(task, m)| m.task(task))
                .collect(),
            recent: self.recent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_unearned_accuracy() {
        assert_eq!(arithmetic("What is -9 * 11?", "-99"), Some(true));
        assert_eq!(arithmetic("12 - 14", "2"), Some(false));
        assert_eq!(
            arithmetic("What is 24 / 3? Reply with only the integer.", "8"),
            Some(true)
        );
        assert_eq!(
            arithmetic("What is 24 / 3? Reply with only the integer. Or 7", "7"),
            None
        );
        for prompt in [
            "1 + 1 = 2",
            "5 / 3",
            "45 / 0",
            "9223372036854775807 + 1",
            "-9223372036854775808 / -1",
            "Find a proof",
        ] {
            assert_eq!(arithmetic(prompt, "1"), None);
        }
        assert_eq!(arithmetic("4 + 4", "I think 8."), None);
    }
    #[test]
    fn timing_interval_has_binomial_coverage() {
        for n in 0..=110usize {
            let sorted = (0..n as u64).collect::<Vec<_>>();
            // Independent calculation from exact integer tail probabilities.
            let mut weight = 1u128;
            let mut tail = 0u128;
            let mut expected = None;
            for i in 0..n / 2 {
                tail += weight;
                if tail * 40 > 1u128 << n {
                    break;
                }
                expected = Some([i as u64, (n - 1 - i) as u64]);
                weight = weight * (n - i) as u128 / (i + 1) as u128;
            }
            assert_eq!(median_interval(&sorted), expected, "n={n}");
        }
        assert_eq!(median_interval(&[99; 19]), Some([99, 99]));
        let sorted = (0..100_000).collect::<Vec<_>>();
        let [lo, hi] = median_interval(&sorted).unwrap();
        assert!(lo < 50_000 && hi > 50_000 && lo + hi == 99_999);
        assert!((618..=624).contains(&(hi - lo)));
    }
    #[test]
    fn uncertainty_and_missing_measurements() {
        assert_eq!(estimate(0, 0).interval, None);
        assert_eq!(estimate(1, 1).interval, Some([20, 100]));
        assert_eq!(estimate(0, 4).interval, Some([0, 49]));
        assert_eq!(estimate(50, 100).interval, Some([40, 60]));
        assert_eq!(median(&[]), None);
        assert_eq!(median(&[10, 20, 100, 400]), Some(60));
    }
}
