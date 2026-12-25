//! Walk retained comparison pairs in insertion order. No prompt leaves the
//! process, no output changes eligibility and no prediction uses its test row.
use super::*;
use std::cmp::Ordering;
use std::collections::VecDeque;

type Identity = (Origin, Model);
type GroupKey = (TaskKind, [Identity; 2]);

struct Item {
    model: Identity,
    task: TaskKind,
    outcome: Outcome,
    key: u64,
    column: usize,
    rated_after: Option<i64>,
}

#[derive(Clone, Copy)]
struct Example {
    second: bool,
    samples: [Outcome; 2],
    rated_after: i64,
}

impl Example {
    // Only decisions where both current ratings differed can change a vote.
    fn as_of(self, through: i64) -> ([Outcome; 2], Option<[bool; 2]>) {
        let mut samples = self.samples;
        if self.rated_after > through
            && samples.iter().all(|s| s.complete)
            && let [Some(x), Some(y)] = samples.map(|s| s.useful)
            && x != y
        {
            samples[0].useful = None;
            samples[1].useful = None;
            return (samples, Some([x, y]));
        }
        (samples, None)
    }
}

#[derive(Default)]
struct Sequence {
    history: Results,
    latest: BTreeMap<u64, Example>,
    recent: VecDeque<(u64, Example)>,
    windows: [ReplayWindow; 2],
    // Ratings entered or changed later are available to subsequent chats
    // only. Hold each decisive pair until *both* current ratings existed.
    pending: BTreeMap<(i64, u64), [bool; 2]>,
    withheld: u32,
    quality: ReplayTally,
    speed: ReplayTally,
}

fn measure(metric: &mut ReplayComparison, outcome: Ordering, chat: i64) {
    match outcome {
        Ordering::Greater => metric.wins += 1,
        Ordering::Equal => metric.ties += 1,
        Ordering::Less => {
            metric.losses += 1;
            metric.last_loss = Some(chat);
        }
    }
}

fn test(tally: &mut ReplayTally, side: Option<LocalSide>, samples: [Outcome; 2], chat: i64) {
    let Some(side) = side else { return };
    let i = usize::from(side == LocalSide::Alternative);
    tally.suggested[i] += 1;
    let a = samples[i];
    let b = samples[1 - i];
    tally.completed += u32::from(a.complete);
    if !a.complete && b.complete {
        tally.missed_completion += 1;
        tally.latest_missed = Some(chat);
    }
    if !(a.complete && b.complete) {
        return;
    }
    if let (Some(x), Some(y)) = (a.useful, b.useful) {
        measure(&mut tally.ratings, x.cmp(&y), chat);
    }
    if let (Some(x), Some(y)) = (a.checked, b.checked) {
        measure(&mut tally.checks, x.cmp(&y), chat);
    }
    if let (Some(x), Some(y)) = (a.elapsed, b.elapsed)
        && x > 0
        && y > 0
    {
        let (x, y) = (u128::from(x), u128::from(y));
        let result = if 5 * x <= 4 * y {
            Ordering::Greater
        } else if 5 * y <= 4 * x {
            Ordering::Less
        } else {
            Ordering::Equal
        };
        measure(&mut tally.timing, result, chat);
    }
}

impl Sequence {
    fn remember(&mut self, key: u64, example: Example) {
        self.recent.retain(|&(old, _)| old != key);
        self.recent.push_front((key, example));
        self.recent.truncate(32);
    }

    fn compare_windows(
        &mut self,
        future: [Outcome; 2],
        chat: i64,
        local: bool,
        full: &LocalComparison,
    ) {
        let mut limited = Results::default();
        let mut withheld = false;
        let mut pairs = self.recent.iter();
        let mut used = 0;
        for (window, limit) in self.windows.iter_mut().zip([16, 32]) {
            window.limit = limit;
            // For the first questions each shorter window is still identical.
            // No time-based sorting. Only the newest distinct earlier pairs
            // and the feedback known strictly before this chat are available.
            let forecast;
            let (prediction, excluded) = if self.history.questions.len() <= usize::from(limit) {
                (full, !self.pending.is_empty())
            } else {
                for &(key, example) in pairs.by_ref().take(usize::from(limit - used)) {
                    let (samples, delayed) = example.as_of(chat.saturating_sub(1));
                    withheld |= delayed.is_some();
                    limited.record(key, example.second, samples[0], samples[1]);
                }
                used = limit;
                forecast = limited.assess(full.alternative.clone(), local);
                (&forecast, withheld)
            };
            window.withheld += u32::from(excluded);
            window.quality_changed += u32::from(prediction.quality.leader != full.quality.leader);
            window.speed_changed += u32::from(prediction.speed.leader != full.speed.leader);
            test(&mut window.quality, prediction.quality.leader, future, chat);
            test(&mut window.speed, prediction.speed.leader, future, chat);
        }
    }

    fn learn(&mut self, key: u64, example: Example, chat: i64) {
        let (samples, delayed) = example.as_of(chat);
        if let Some(ratings) = delayed {
            self.pending.insert((example.rated_after, key), ratings);
        }
        self.history
            .record(key, example.second, samples[0], samples[1]);
    }

    fn include_prior_ratings(&mut self, chat: i64) {
        while let Some(entry) = self.pending.first_entry() {
            if entry.key().0 >= chat {
                break;
            }
            let [x, y] = entry.remove();
            self.history.directions[0].ratings.observe(Some(x), Some(y));
            self.history.directions[1].ratings.observe(Some(y), Some(x));
        }
    }

    fn add(&mut self, a: &Item, b: &Item, chat: i64) {
        let samples = [a.outcome, b.outcome];
        // Relative order stays binary even for columns C and D of a full comparison.
        let second = a.column > b.column;
        let example = Example {
            second,
            samples,
            rated_after: a
                .rated_after
                .zip(b.rated_after)
                .map_or(i64::MAX, |(x, y)| x.max(y)),
        };
        if self.latest.insert(a.key, example).is_some() {
            // Update the example for future decisions without treating it
            // as another independent prediction. The window is bounded.
            self.history = Results::default();
            self.pending.clear();
            for (key, item) in self.latest.clone() {
                self.learn(key, item, chat);
            }
            self.remember(a.key, example);
            return;
        }
        if self.history.questions.len() >= MIN_PAIRS as usize {
            self.include_prior_ratings(chat);
            self.withheld += u32::from(!self.pending.is_empty());
            let local = a.model.0 == Origin::Ollama && b.model.0 == Origin::Ollama;
            let forecast = self.history.assess(b.model.1.clone(), local);
            test(&mut self.quality, forecast.quality.leader, samples, chat);
            test(&mut self.speed, forecast.speed.leader, samples, chat);
            self.compare_windows(samples, chat, local, &forecast);
        }
        self.learn(a.key, example, chat);
        self.remember(a.key, example);
    }
}

// Match only original live launches, or the first two local turns sharing a
// receipt. A private continuation or a later send to Both is not another trial.
struct Position {
    column: usize,
    rated_after: Option<i64>,
}

fn originals(db: &Connection, project: i64) -> Result<(BTreeMap<i64, Position>, u32, bool)> {
    let mut q=db.prepare(
        "WITH recent AS (
           SELECT h.id FROM threads h
            WHERE h.project=?1 AND h.parent IS NULL AND h.imported IS NULL
              AND h.created>unixepoch()-7776000 AND h.created<=unixepoch()
              AND (h.second_model IS NOT NULL OR EXISTS(
                SELECT 1 FROM live_routes l WHERE l.thread=h.id AND l.source_turn IS NULL AND l.attempt=1))
           ORDER BY h.id DESC LIMIT ?2
         ), initial(thread,turn) AS (
            SELECT h.id, (SELECT min(t.id) FROM turns t WHERE t.thread=h.id)
            FROM recent h
         ), allowed(thread,turn,position) AS (
         SELECT r.id,l.turn,l.position FROM recent r JOIN live_routes l ON l.thread=r.id
            WHERE l.source_turn IS NULL AND l.attempt=1 AND l.dispatch='started'
         UNION ALL
         SELECT i.thread,t.id,t.lane FROM initial i
            JOIN local_outbox x ON x.turn=i.turn
            JOIN local_outbox y ON y.request_id=x.request_id
            JOIN turns t ON t.id=y.turn AND t.thread=i.thread
            WHERE (SELECT count(*) FROM local_outbox WHERE request_id=x.request_id)=2
         )
         SELECT r.id,a.turn,a.position,m.rated_after_chat FROM recent r
         LEFT JOIN allowed a ON a.thread=r.id LEFT JOIN turn_metrics m ON m.turn=a.turn
         ORDER BY r.id DESC"
    )?;
    let mut result = BTreeMap::new();
    let mut chats = BTreeSet::new();
    let mut rows = q.query(params![project, MAX_ROUNDS as u32 + 1])?;
    while let Some(r) = rows.next()? {
        let id: i64 = r.get(0)?;
        chats.insert(id);
        if chats.len() > MAX_ROUNDS {
            return Ok((result, MAX_ROUNDS as u32, true));
        }
        if let Some(turn) = r.get(1)? {
            result.insert(
                turn,
                Position {
                    column: usize::from(r.get::<_, u8>(2)?),
                    rated_after: r.get(3)?,
                },
            );
        }
    }
    Ok((result, chats.len() as u32, false))
}

pub fn inspect(db: &Connection, project: i64) -> Result<ReplayReport> {
    let (allowed, chats, truncated) = originals(db, project)?;
    let mut items = BTreeMap::<i64, Vec<Item>>::new();
    let seed = RandomState::new();
    if !allowed.is_empty() {
        scores::walk(db, project, None, Some(90), |o, prompt| {
            let s = o.sample;
            let Some(position) = allowed.get(&s.turn) else {
                return;
            };
            if o.started != Some(true)
                || s.retry
                || s.state == "stopped"
                || matches!(s.task, TaskKind::Mixed | TaskKind::General)
                || matches!(
                    o.model.name.as_str(),
                    "" | "ChatGPT default" | "Claude Code default"
                )
                || (o.origin == Origin::Ollama && o.model.digest.is_empty())
            {
                return;
            }
            items.entry(s.chat).or_default().push(Item {
                model: (o.origin, o.model),
                task: s.task,
                key: seed.hash_one(prompt.trim()),
                column: position.column,
                rated_after: position.rated_after,
                outcome: Outcome {
                    complete: s.state == "complete",
                    useful: s.preference.map(|p| p == Preference::Useful),
                    checked: s.verified,
                    elapsed: if s.serial { None } else { s.elapsed_ms },
                },
            });
        })?;
    }
    let mut groups = BTreeMap::<GroupKey, Sequence>::new();
    for (chat, mut lanes) in items {
        lanes.sort_by(|x, y| x.model.cmp(&y.model));
        for (index, a) in lanes.iter().enumerate() {
            for b in &lanes[index + 1..] {
                if a.key != b.key
                    || a.task != b.task
                    || a.model == b.model
                    || (a.model.0 == b.model.0
                        && (a.model.1.digest == b.model.1.digest
                            || a.model.1.name == b.model.1.name))
                {
                    continue;
                }
                groups
                    .entry((a.task, [a.model.clone(), b.model.clone()]))
                    .or_default()
                    .add(a, b, chat);
            }
        }
    }
    let mut report = ReplayReport {
        project,
        chats,
        truncated,
        cold_groups: 0,
        rows: vec![],
    };
    for ((task, models), s) in groups {
        let matched = s.latest.len() as u32;
        if matched <= MIN_PAIRS {
            report.cold_groups += 1;
            continue;
        }
        report.rows.push(ReplayRow {
            task,
            models,
            matched,
            opportunities: matched - MIN_PAIRS,
            withheld: s.withheld,
            quality: s.quality,
            speed: s.speed,
            windows: s
                .windows
                .into_iter()
                .filter(|w| matched > u32::from(w.limit) + 1)
                .collect(),
        });
    }
    report
        .rows
        .sort_by_key(|r| std::cmp::Reverse(r.opportunities));
    Ok(report)
}
