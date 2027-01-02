//! What a phone is shown. The worker's own views are read and put into short
//! cards, with the exact words its owner confirms. Each confirmation is bound
//! to what was shown by a mark, so nothing acts on a run that has moved on.
use crate::{
    Res,
    store::digest,
    wb::{self, Action, Allowed, Ask, QueueItem, QueueState, RunState, RunView, View},
    worker::{self, Drive},
};
use base64::Engine as _;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;

/// Where a run stands for its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stand {
    /// It cannot go on without its owner.
    You,
    Working,
    /// A verified change that is on no branch yet.
    Ready,
    Stopped,
    /// On a branch.
    Done,
    /// It ended without a verified change.
    Ended,
}

#[derive(Clone, Debug, Serialize)]
pub struct Card {
    pub id: String,
    pub project: i64,
    pub name: String,
    pub goal: String,
    pub stand: Stand,
    /// One short line on where it is.
    pub line: String,
    pub updated: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub simulated: bool,
    /// The project moved on since this result was made.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub late: bool,
}

/// Something its owner can do here, in the words they confirm.
#[derive(Clone, Debug, Serialize)]
pub struct Can {
    #[serde(rename = "do")]
    pub act: &'static str,
    pub label: String,
    pub text: String,
    pub mark: String,
    /// A request was interrupted, so going on may use one more.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unsure: String,
}

/// The queue as the worker answered it.
pub struct Queue {
    pub items: Vec<QueueItem>,
    pub policy: wb::QueuePolicy,
    pub working: bool,
    pub repeats: Vec<wb::Repeated>,
    pub allowed: Vec<Allowed>,
    pub watches: Vec<wb::Watch>,
}

fn unexpected<T>() -> Res<T> {
    Err("Formation's worker sent an answer this page cannot use.".into())
}

impl Queue {
    pub fn read() -> Res<Self> {
        match worker::ask(Action::Queue)?.1 {
            View::Queue {
                items,
                policy,
                working,
                repeats,
                allowed,
                watches,
                ..
            } => Ok(Self {
                items,
                policy,
                working,
                repeats,
                allowed,
                watches,
            }),
            _ => unexpected(),
        }
    }

    pub fn allowed(&self, project: i64) -> Option<&Allowed> {
        self.allowed.iter().find(|a| a.project == project)
    }

    fn entry(&self, run: &str) -> Option<&QueueItem> {
        self.items.iter().find(|i| i.run.as_deref() == Some(run))
    }

    /// Whether the queue itself carries this run on.
    fn carries(&self, run: &str) -> bool {
        self.entry(run)
            .is_some_and(|i| matches!(i.state, QueueState::Queued | QueueState::Running))
    }

    fn waiting(&self) -> impl Iterator<Item = &QueueItem> {
        // One with a time of its own starts then, whatever is pressed here.
        let waits = |i: &&QueueItem| i.state == QueueState::Queued && i.due.is_none();
        self.items.iter().filter(waits)
    }

    pub fn busy(&self) -> bool {
        self.working || self.items.iter().any(|i| i.state == QueueState::Running)
    }

    /// Everything the owner can do to the queue as a whole.
    pub fn can(&self) -> Vec<Can> {
        let mut all = vec![];
        if self.busy() {
            all.push(Can {
                act: "stop_queue",
                label: "Stop the queue".into(),
                text:
                    "Pause the queue and ask every run it started to stop at the next safe point?"
                        .into(),
                mark: String::new(),
                unsure: String::new(),
            });
        } else if self.waiting().next().is_some() {
            let mut names: Vec<String> = vec![];
            for i in self.waiting() {
                for a in std::iter::once(&i.advisor).chain(&i.reviewer) {
                    let name = who(&i.policy, a);
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
            all.push(Can {
                act: "start_queue",
                label: "Start the queue".into(),
                text: format!(
                    "Start {} now? This sends each project's text to {}, within each run's limit of requests.",
                    count(self.waiting().count(), "waiting entry", "waiting entries"),
                    names.join(", ")
                ),
                mark: self.mark(),
                unsure: String::new(),
            });
        }
        all
    }

    /// Names exactly the entries that wait and who they ask.
    pub fn mark(&self) -> String {
        let all: Vec<_> = self
            .waiting()
            .map(|i| (i.id, &i.goal, &i.policy, &i.advisor, &i.reviewer, &i.place))
            .collect();
        digest(&serde_json::to_vec(&("start_queue", all)).unwrap_or_default())
    }

    fn view(&self) -> Value {
        let open = self
            .items
            .iter()
            .filter(|i| i.run.is_none() || i.state == QueueState::Queued)
            .filter(|i| i.state != QueueState::Done)
            .map(|i| {
                json!({"id": i.id, "name": i.name, "goal": i.goal, "state": i.state,
                    "note": i.note, "run": i.run, "place": i.place,
                    "starts": i.due.as_ref().map(|d| &d.say)})
            });
        json!({
            "working": self.busy(),
            "paused": self.policy.paused,
            "entries": open.collect::<Vec<_>>(),
            "repeats": self.repeats.iter().map(|r| json!({
                "id": r.id, "name": r.name, "goal": r.goal, "every": r.every.say(),
                "due": r.due, "note": r.note, "can": repeat_now(r),
            })).collect::<Vec<_>>(),
            // To read only. They are made and ended at the computer.
            "watches": self.watches.iter().map(|w| json!({
                "id": w.id, "name": w.name, "what": w.source.say(),
                "repository": w.repository, "used": w.used, "daily": w.daily,
                "note": w.note,
            })).collect::<Vec<_>>(),
            "can": self.can(),
        })
    }
}

/// Do saved work once now, in the words its owner confirms.
pub fn repeat_now(r: &wb::Repeated) -> Can {
    let place = (r.id, &r.goal, &r.policy, &r.advisor, &r.reviewer, r.project);
    Can {
        act: "repeat_now",
        label: "Do it now".into(),
        text: format!(
            "Do this once now in {}? {}",
            r.name,
            asks(
                &r.policy,
                &r.advisor,
                r.reviewer.as_ref(),
                r.policy.consults
            )
        ),
        mark: digest(&serde_json::to_vec(&("repeat_now", place)).unwrap_or_default()),
        unsure: String::new(),
    }
}

pub fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// One advisor, and that it costs money when it does.
fn who(policy: &wb::Policy, advisor: &wb::Advisor) -> String {
    let name = policy.asks(advisor);
    match advisor.client.metered() {
        Some(_) => format!("{name} (costs money)"),
        None => name,
    }
}

/// Who is asked and how often, for the owner to read before they agree.
fn asks(
    policy: &wb::Policy,
    advisor: &wb::Advisor,
    reviewer: Option<&wb::Advisor>,
    most: u32,
) -> String {
    let review = match reviewer {
        Some(r) => format!(" and {} reviews", who(policy, r)),
        None => String::new(),
    };
    let change = if policy.race.is_empty() {
        String::new()
    } else {
        format!(", {} each make the change", policy.racing())
    };
    format!(
        "{} answers{change}{review}, with up to {}. They are sent the project's text.",
        who(policy, advisor),
        count(most as usize, "request", "requests")
    )
}

/// What a new goal in this project would mean, and the mark for it.
pub fn goals(a: &Allowed, paused: bool) -> Value {
    let pause = if paused {
        " This also ends the queue's pause."
    } else {
        ""
    };
    json!({
        "text": format!(
            "{}{pause}",
            asks(&a.policy, &a.advisor, Some(&a.reviewer), a.policy.consults)
        ),
        "left": a.daily.saturating_sub(a.used),
        "daily": a.daily,
        "mark": arranged(a, paused, None),
    })
}

/// Binds a new goal to the limits that were shown, and to the run it changes.
pub fn arranged(a: &Allowed, paused: bool, run: Option<&RunView>) -> String {
    let place = run.map(place);
    digest(&serde_json::to_vec(&("start", &a.seen, paused, place)).unwrap_or_default())
}

// ---- Where a run stands.

/// The run whose request is open: the part a split run is on, or the run.
fn front(run: &RunView) -> &RunView {
    match run.ask.as_deref() {
        Some(Ask::Part { .. }) => run.current.as_deref().unwrap_or(run),
        _ => run,
    }
}

fn busy(run: &RunView) -> bool {
    let at = |r: &RunView| r.active || !r.asking.is_empty();
    at(run) || run.current.as_deref().is_some_and(at)
}

fn approvable(run: &RunView) -> Option<&[String]> {
    match run.ask.as_deref() {
        Some(Ask::Approve { parts, .. }) if run.state == RunState::Waiting => Some(parts),
        _ => None,
    }
}

/// Model requests a waiting run may still make.
fn left(run: &RunView) -> u32 {
    let at = front(run);
    if run.simulated || at.policy.consults <= at.consults {
        return 0;
    }
    run.policy.consults.saturating_sub(run.consults)
}

fn unsure(run: &RunView) -> String {
    [&run.unconfirmed, &front(run).unconfirmed]
        .into_iter()
        .find(|u| !u.is_empty())
        .map_or(String::new(), |by| {
            format!(
                "A request to {by} was interrupted. Whether it was sent or counted is not known. Look at the provider's usage page first."
            )
        })
}

pub fn stand(run: &RunView, queue: &Queue) -> (Stand, String) {
    if let Some(away) = &run.away {
        return (Stand::Working, format!("On {}", away.name));
    }
    let at = front(run);
    if busy(run) {
        let line = if run.halting || at.halting {
            "Asked to stop. It has not ended yet.".into()
        } else if at.asking.is_empty() {
            at.stage.progress()
        } else {
            format!("Waiting for {}", at.asking)
        };
        return (Stand::Working, line);
    }
    match run.state {
        RunState::Verified if run.unfinished.is_some() => (
            Stand::You,
            "Adding its branch was interrupted. Add it again, or take it back.".into(),
        ),
        RunState::Verified => match &run.delivered {
            Some(d) => (Stand::Done, format!("On branch {}", d.branch)),
            None => (Stand::Ready, "Verified, and not on a branch yet.".into()),
        },
        RunState::Unverified => (Stand::Ended, "No verified change".into()),
        _ if approvable(run).is_some() => {
            (Stand::You, "Its parts wait for you to read them.".into())
        }
        _ if queue.carries(&run.id) => {
            let line = match run.resumes {
                Some(at) => format!("Its subscription is full. Goes on in {}.", wb::wait(at)),
                None => "Goes on from the queue".into(),
            };
            (Stand::Working, line)
        }
        RunState::Stopped => (Stand::Stopped, "Stopped".into()),
        RunState::Working => (Stand::You, "Its worker was lost. It can go on.".into()),
        RunState::Waiting if left(run) == 0 => {
            (Stand::You, "It has used all its model requests.".into())
        }
        RunState::Waiting => (Stand::You, "It waits for an answer.".into()),
    }
}

// ---- What can be done with a run.

/// Everything that changes when a run moves on.
fn place(run: &RunView) -> impl Serialize + use<> {
    (
        run.id.clone(),
        run.state,
        run.stage,
        run.attempt,
        (run.step, run.updated, run.journal.len()),
        run.delivered.as_ref().map(|d| d.commit.clone()),
        run.unfinished.as_ref().map(|u| u.with.clone()),
        run.away.is_some(),
    )
}

fn mark(act: &str, run: &RunView, with: &str) -> String {
    digest(&serde_json::to_vec(&(act, place(run), with)).unwrap_or_default())
}

/// How a run would go on from here, if it can.
fn onward(run: &RunView, queue: &Queue) -> Option<(Drive, String)> {
    let work = |first, team| Drive {
        first,
        run: Some(run.id.clone()),
        team,
        again: true,
    };
    if let Some(away) = &run.away {
        let first = vec![Action::FollowRun {
            run: run.id.clone(),
        }];
        return Some((
            work(first, None),
            format!("Look after it on {} again?", away.name),
        ));
    }
    let over = matches!(run.state, RunState::Verified | RunState::Unverified);
    if busy(run) || over || queue.carries(&run.id) {
        return None;
    }
    let most = left(run);
    let team = queue
        .allowed(run.project)
        .filter(|_| most > 0)
        .map(|a| (a.advisor.clone(), Some(a.reviewer.clone())));
    if let Some(parts) = approvable(run) {
        let mut first = vec![Action::Approve {
            run: run.id.clone(),
            step: run.step,
            parts: None,
            confirmed: true,
        }];
        let what = format!(
            "Start {}, in this order?",
            count(parts.len(), "part", "parts")
        );
        if let Some(i) = queue.entry(&run.id) {
            // The queue asks whom its owner chose when they added the run.
            first.push(Action::Attend);
            let whom = asks(&i.policy, &i.advisor, i.reviewer.as_ref(), most);
            return Some((work(first, None), format!("{what} {whom}")));
        }
        let whom = match &team {
            Some((a, r)) => asks(&run.policy, a, r.as_ref(), most),
            None => {
                "It then waits at the computer for whoever answers, because this project does not allow goals from a phone."
                    .into()
            }
        };
        return Some((work(first, team), format!("{what} {whom}")));
    }
    let still = run.state != RunState::Waiting || front(run).state == RunState::Working;
    if !still && team.is_none() {
        return None;
    }
    let first = if still {
        vec![Action::Resume {
            run: run.id.clone(),
        }]
    } else {
        vec![]
    };
    let whom = match &team {
        Some((a, r)) => asks(&run.policy, a, r.as_ref(), most),
        None => "Only its checks go on. A model is asked from the computer.".into(),
    };
    Some((
        work(first, team),
        format!("Go on from the last recorded step? {whom}"),
    ))
}

/// The same for a confirmed act, with the parts as its owner left them.
pub fn go_on(run: &RunView, queue: &Queue, parts: Option<Vec<String>>) -> Option<Drive> {
    let (mut work, _) = onward(run, queue)?;
    if let Some(Action::Approve { parts: p, .. }) = work.first.first_mut() {
        *p = parts;
    }
    Some(work)
}

/// Every act this page offers for a run now.
pub fn can(run: &RunView, queue: &Queue, late: bool) -> Vec<Can> {
    let mut all = vec![];
    // A part is steered through the run it belongs to.
    if run.whole.is_some() {
        return all;
    }
    let mut add = |act, label: &str, text: String, with: &str, unsure| {
        all.push(Can {
            act,
            label: label.into(),
            text,
            mark: mark(act, run, with),
            unsure,
        });
    };
    if let Some((_, text)) = onward(run, queue) {
        let approve = approvable(run).is_some();
        let (act, label) = if approve {
            ("approve", "Start these parts")
        } else {
            ("resume", "Go on")
        };
        // The words name who is asked, so a change there makes them stale.
        add(act, label, text.clone(), &text, unsure(run));
    }
    if run.state == RunState::Verified && run.delivered.is_none() && run.away.is_none() {
        let text = format!(
            "Add branch {} to {} on your computer?{} Its files, current branch and other branches stay as they are, and nothing is pushed.",
            run.branch,
            run.target().replacen("your", "the", 1),
            wb::all_or_none(run.lands.len())
        );
        add("deliver", "Put it on a branch", text, "", String::new());
        let done = |p: &&wb::Portion| p.done;
        if run.policy.shift.is_some() && run.parts.iter().filter(done).count() > 1 {
            let text = "Leave this one out? The others are put together again and every check runs again. No model is asked.";
            add("leave_out", "Leave out", text.into(), "", String::new());
        }
    }
    if run.state == RunState::Verified && run.away.is_none() {
        if late {
            let text = "Make the same change on your project's newer commit and run its checks again? Nobody is asked unless the change comes out different and needs a review.";
            add(
                "refresh",
                "Bring it up to date",
                text.into(),
                "",
                String::new(),
            );
        }
        if let Some(a) = queue.allowed(run.project).filter(|a| a.used < a.daily) {
            let single = a.policy.single();
            all.push(Can {
                act: "revise",
                label: "Ask for changes".into(),
                text: format!(
                    "Start a new run from this result? {} This result stays as it is.",
                    asks(&single, &a.advisor, Some(&a.reviewer), single.consults)
                ),
                mark: arranged(a, queue.policy.paused, Some(run)),
                unsure: String::new(),
            });
        }
    }
    if let Some(branch) = run.placed() {
        let text = format!(
            "Remove branch {branch} from {}? The change is kept, so you can add it again.",
            run.target().replacen("your", "the", 1)
        );
        all.push(Can {
            act: "undo",
            label: "Take the branch back".into(),
            text,
            mark: mark("undo", run, ""),
            unsure: String::new(),
        });
    }
    if run.state == RunState::Working || busy(run) || run.away.is_some() {
        all.push(Can {
            act: "stop",
            label: "Stop".into(),
            text: "Ask this run to stop at the next safe point? What it did is kept.".into(),
            // A working run moves while this is read, so a stop names it alone.
            mark: String::new(),
            unsure: String::new(),
        });
    }
    all
}

pub fn run(id: &str) -> Res<(String, RunView)> {
    if !wb::hex(id, &[32]) {
        return Err("There is no such run.".into());
    }
    match worker::ask(Action::Run { run: id.into() })? {
        (say, View::Run { run }) => Ok((say, *run)),
        _ => unexpected(),
    }
}

/// Requests carry whole source files that no phone shows. Their kind is enough.
fn slim(run: &mut Value) {
    if let Some(ask) = run.get_mut("ask")
        && !matches!(ask["ask"].as_str(), Some("approve" | "part"))
    {
        *ask = json!({"ask": ask["ask"]});
    }
    for key in ["space", "criteria_digest"] {
        if let Some(run) = run.as_object_mut() {
            run.remove(key);
        }
    }
    // The tests are in the patch.
    if let Some(criteria) = run.get_mut("criteria").and_then(Value::as_object_mut) {
        criteria.remove("tests");
    }
    if let Some(current) = run.get_mut("current").filter(|c| c.is_object()) {
        slim(current);
    }
}

pub fn page(id: &str, name: &str, late: bool) -> Res<Value> {
    let (say, run) = run(id)?;
    let queue = Queue::read()?;
    let (stand, line) = stand(&run, &queue);
    let can = can(&run, &queue, late);
    let allowed = queue.allowed(run.project).is_some();
    let mut view = serde_json::to_value(&run).map_err(|e| e.to_string())?;
    slim(&mut view);
    Ok(
        json!({"say": say, "name": name, "stand": stand, "line": line, "late": late,
        "allowed": allowed, "can": can, "run": view}),
    )
}

/// The most of a patch one page shows.
const SHOWN: usize = 512 * 1024;

pub fn evidence(id: &str) -> Res<Value> {
    if !wb::hex(id, &[32]) {
        return Err("There is no such run.".into());
    }
    let View::Evidence { mut bundle } = worker::ask(Action::Evidence { run: id.into() })?.1 else {
        return unexpected();
    };
    let whole = bundle.patch.len();
    if whole > SHOWN {
        let end = (0..=SHOWN)
            .rev()
            .find(|n| bundle.patch.is_char_boundary(*n))
            .unwrap_or(0);
        bundle.patch.truncate(end);
    }
    Ok(json!({
        "run": bundle.run, "goal": bundle.goal, "state": bundle.state, "files": bundle.files,
        "patch": bundle.patch, "cut": whole > SHOWN, "table": bundle.table,
        "beside": bundle.beside, "sights": bundle.sights, "altered": bundle.altered, "searching": bundle.searching,
        "opinions": bundle.opinions, "attempts": bundle.attempts, "moved": bundle.moved,
        "exchanges": bundle.exchanges,
    }))
}

/// One picture of a page, if this run's comparison names it.
pub fn picture(id: &str, sha: &str) -> Res<Vec<u8>> {
    if !wb::hex(id, &[32]) || !wb::hex(sha, &[64]) {
        return Err("There is no such picture.".into());
    }
    let View::Run { run } = worker::ask(Action::Run { run: id.into() })?.1 else {
        return unexpected();
    };
    if !run.sights.iter().any(|s| s.before == sha || s.after == sha) {
        return Err("There is no such picture.".into());
    }
    let action = Action::Picture {
        space: run.space.clone(),
        sha256: sha.into(),
    };
    let View::Picture { png, .. } = worker::ask(action)?.1 else {
        return unexpected();
    };
    base64::engine::general_purpose::STANDARD
        .decode(png)
        .map_err(|_| "The picture could not be read.".into())
}

// ---- The overview.

/// Runs of one project whose details are read. Older ones show their state.
const DETAILED: usize = 15;
const LISTED: usize = 60;

/// Cards of finished runs, which change only when their time does.
#[derive(Default)]
pub struct Known(HashMap<String, (i64, Card)>);

pub struct Look {
    pub view: Value,
    pub cards: Vec<Card>,
    /// Results whose project has moved on.
    pub late: Vec<String>,
    pub names: HashMap<i64, String>,
}

pub fn look(known: &mut Known) -> Res<Look> {
    let View::Projects { projects, .. } = worker::ask(Action::Projects)?.1 else {
        return unexpected();
    };
    let queue = Queue::read()?;
    let (mut cards, mut all_late, mut fresh) = (vec![], vec![], HashMap::new());
    for p in &projects {
        let View::Runs { runs, late, .. } = worker::ask(Action::Runs { project: p.project })?.1
        else {
            return unexpected();
        };
        let mut read = 0;
        for brief in runs.into_iter().take(LISTED) {
            let over = matches!(brief.state, RunState::Verified | RunState::Unverified);
            let mut card = Card {
                id: brief.id,
                project: p.project,
                name: p.name.clone(),
                goal: brief.goal,
                stand: match brief.state {
                    // Said as ready only once it is known to be on no branch.
                    RunState::Verified => Stand::Done,
                    RunState::Unverified => Stand::Ended,
                    RunState::Stopped => Stand::Stopped,
                    _ => Stand::You,
                },
                line: match brief.state {
                    RunState::Verified => "Verified",
                    RunState::Unverified => "No verified change",
                    RunState::Stopped => "Stopped",
                    _ => "Open",
                }
                .into(),
                updated: brief.updated,
                simulated: brief.simulated,
                late: false,
            };
            card.late = late.contains(&card.id);
            let mut settled = brief.state == RunState::Unverified;
            let same = known
                .0
                .get(&card.id)
                .filter(|(at, _)| over && *at == brief.updated);
            if let Some((_, old)) = same {
                (card.stand, card.line) = (old.stand, old.line.clone());
                settled = true;
            } else if read < DETAILED && brief.state != RunState::Unverified {
                read += 1;
                // One removed a moment ago is simply not listed.
                let Ok((_, run)) = self::run(&card.id) else {
                    continue;
                };
                (card.stand, card.line) = stand(&run, &queue);
                settled = over;
            }
            if settled {
                fresh.insert(card.id.clone(), (card.updated, card.clone()));
            }
            cards.push(card);
        }
        all_late.extend(late);
    }
    known.0 = fresh;
    cards.sort_by_key(|c| std::cmp::Reverse(c.updated));
    let list: Vec<Value> = projects
        .iter()
        .map(|p| {
            let goals = queue
                .allowed(p.project)
                .filter(|_| p.checks > 0)
                .map(|a| goals(a, queue.policy.paused));
            json!({"id": p.project, "name": p.name, "checks": p.checks, "goals": goals})
        })
        .collect();
    Ok(Look {
        view: json!({"projects": list, "queue": queue.view(), "runs": cards}),
        cards,
        late: all_late,
        names: projects.into_iter().map(|p| (p.project, p.name)).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(state: &str, more: Value) -> RunView {
        let mut all = json!({
            "id": "0".repeat(32), "project": 1, "goal": "Add triple.", "space": "s",
            "simulated": false, "active": false, "halting": false, "table": [], "branch": "formation/add-triple", "state": state, "stage": "prepare", "attempt": 1,
            "step": 7, "updated": 100, "created": 90, "consults": 2, "journal": [],
            "policy": {"consults": 12},
        });
        for (k, v) in more.as_object().into_iter().flatten() {
            all[k] = v.clone();
        }
        serde_json::from_value(all).unwrap()
    }

    fn queue(allowed: bool) -> Queue {
        let who = json!({"client": "claude", "model": "claude-example"});
        let allowed = json!([{"project": 1, "name": "Calculator", "policy": {"consults": 12},
            "advisor": who, "reviewer": {"client": "codex"}, "daily": 2, "used": 0, "seen": "s"}])
        .as_array()
        .filter(|_| allowed)
        .map_or(json!([]), |a| json!(a));
        Queue {
            items: vec![],
            policy: serde_json::from_value(json!({"revision": 0, "paused": false, "slots": 1}))
                .unwrap(),
            working: false,
            repeats: vec![],
            allowed: serde_json::from_value(allowed).unwrap(),
            watches: vec![],
        }
    }

    fn offers(run: &RunView, queue: &Queue) -> Vec<&'static str> {
        can(run, queue, false).iter().map(|c| c.act).collect()
    }

    #[test]
    fn a_page_offers_only_what_fits_the_run_now() {
        let (open, shut) = (queue(true), queue(false));
        let ready = run("verified", json!({}));
        assert_eq!(stand(&ready, &shut).0, Stand::Ready);
        assert_eq!(offers(&ready, &shut), ["deliver"]);
        assert_eq!(offers(&ready, &open), ["deliver", "revise"]);
        let waits = run("waiting", json!({}));
        assert_eq!(stand(&waits, &open).0, Stand::You);
        assert_eq!(offers(&waits, &open), ["resume"]);
        // Whom to ask was never arranged, so nobody is asked from a phone.
        assert!(offers(&waits, &shut).is_empty());
        let spent = run("waiting", json!({"consults": 12}));
        assert!(offers(&spent, &open).is_empty());
        let busy = run("working", json!({"active": true}));
        assert_eq!(stand(&busy, &open).0, Stand::Working);
        assert_eq!(offers(&busy, &open), ["stop"]);
        assert!(offers(&run("verified", json!({"whole": "1".repeat(32)})), &open).is_empty());
    }

    #[test]
    fn a_run_that_waits_for_its_subscription_asks_nothing_of_its_owner() {
        let full = run("waiting", json!({"resumes": 4_000_000_000_i64}));
        let mut open = queue(true);
        let entry = json!({"id": 1, "project": 1, "name": "Calculator", "goal": "Add triple.",
            "policy": {"consults": 12}, "advisor": {"client": "claude", "model": "claude-example"},
            "state": "queued", "run": full.id});
        open.items = vec![serde_json::from_value(entry).unwrap()];
        let (place, line) = stand(&full, &open);
        assert_eq!(place, Stand::Working);
        assert!(line.starts_with("Its subscription is full. Goes on in "));
        assert!(offers(&full, &open).is_empty());
    }

    #[test]
    fn a_race_names_every_model_before_it_goes_on() {
        let race = json!({"policy": {"consults": 20, "race": [{"client": "claude"}, {"client": "codex"}]}});
        let offered = can(&run("waiting", race), &queue(true), false);
        let [resume] = offered.as_slice() else {
            panic!("only going on fits a waiting race")
        };
        let said = serde_json::to_string(resume).unwrap();
        assert!(
            said.contains("Claude Code and Codex each make the change"),
            "{said}"
        );
    }

    #[test]
    fn a_mark_holds_only_for_what_was_shown() {
        let open = queue(true);
        let mark = |run: &RunView, queue: &Queue| can(run, queue, false)[0].mark.clone();
        let waits = run("waiting", json!({}));
        assert_eq!(mark(&waits, &open), mark(&waits, &queue(true)));
        assert_ne!(
            mark(&waits, &open),
            mark(&run("waiting", json!({"step": 8})), &open)
        );
        let mut other = queue(true);
        other.allowed[0].advisor.model = "claude-other".into();
        assert_ne!(mark(&waits, &open), mark(&waits, &other));
        let a = &open.allowed[0];
        assert_ne!(arranged(a, false, None), arranged(a, true, None));
        assert_ne!(arranged(a, false, None), arranged(a, false, Some(&waits)));
    }

    #[test]
    fn an_interrupted_request_is_said_before_going_on() {
        let lost = run("waiting", json!({"unconfirmed": "Claude Code"}));
        let all = can(&lost, &queue(true), false);
        assert!(all[0].unsure.contains("not known"));
        assert!(all[0].text.contains("costs money") == all[0].text.contains("API"));
    }
}
