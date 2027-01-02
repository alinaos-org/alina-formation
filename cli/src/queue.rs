//! Runs that wait their turn, and work that repeats.
use crate::{
    Ctx, computers, project, runs,
    term::{Term, brief, clean},
    wb::{self, Action, QueueState, RunState, View},
    worker::{self, Fail, Res},
};
use std::{
    collections::HashMap,
    thread,
    time::{Duration, Instant},
};

/// The queue as the worker answered it.
pub struct Now {
    pub say: String,
    pub view: View,
}

impl Now {
    pub fn of((say, view): (String, View)) -> Res<Self> {
        match view {
            View::Queue { .. } => Ok(Self { say, view }),
            _ => project::unexpected(),
        }
    }
    pub fn read() -> Res<Self> {
        Self::of(worker::ask(Action::Queue)?)
    }
    fn items(&self) -> &[wb::QueueItem] {
        match &self.view {
            View::Queue { items, .. } => items,
            _ => &[],
        }
    }
    fn repeats(&self) -> &[wb::Repeated] {
        match &self.view {
            View::Queue { repeats, .. } => repeats,
            _ => &[],
        }
    }
    pub fn watches(&self) -> &[wb::Watch] {
        match &self.view {
            View::Queue { watches, .. } => watches,
            _ => &[],
        }
    }
    pub fn background(&self) -> bool {
        matches!(&self.view, View::Queue { background, .. } if background.on)
    }
    /// Everyone that work which starts by itself may ask.
    fn unasked(&self) -> impl Iterator<Item = Work<'_>> {
        let repeats = self.repeats().iter();
        let repeats = repeats.map(|r| (&r.policy, &r.advisor, r.reviewer.as_ref()));
        let watches = self.watches().iter();
        repeats.chain(watches.map(|w| (&w.policy, &w.advisor, Some(&w.reviewer))))
    }
    fn policy(&self) -> Res<wb::QueuePolicy> {
        match &self.view {
            View::Queue { policy, .. } => Ok(*policy),
            _ => project::unexpected(),
        }
    }
    /// Whether somebody is there when the next time comes.
    fn attended(&self) -> bool {
        self.working() || self.background()
    }
    /// Something starts by itself, and the queue lets it.
    fn scheduled(&self) -> bool {
        self.items().iter().any(|i| i.due.is_some()) && self.policy().is_ok_and(|p| !p.paused)
    }
    fn working(&self) -> bool {
        matches!(&self.view, View::Queue { working: true, .. })
    }
}

/// Whether somebody goes on with what waits in the queue.
pub fn attended() -> bool {
    Now::read().is_ok_and(|now| now.attended())
}

/// How an entry stands, in a word or two.
fn state(i: &wb::QueueItem) -> (&'static str, &'static str) {
    match (i.state, i.outcome) {
        (QueueState::Queued, _) => ("·", "Queued"),
        (QueueState::Running, _) => ("·", "Running"),
        (QueueState::Failed, _) => ("✗", "Not started"),
        (_, Some(RunState::Verified)) => ("✓", "Verified"),
        (_, Some(RunState::Unverified)) => ("✗", "Not verified"),
        (_, Some(RunState::Stopped)) => ("!", "Stopped"),
        (_, Some(_)) => ("!", "Needs you"),
        (_, None) => ("·", "Removed"),
    }
}

fn entry(i: &wb::QueueItem) -> (&'static str, String) {
    let (mark, word) = state(i);
    let run = i
        .run
        .as_deref()
        .map_or(String::new(), |r| format!(" Run {}.", runs::short(r)));
    let place = if i.place.is_empty() {
        String::new()
    } else {
        format!(" on {}", i.place)
    };
    let note = if i.note.is_empty() {
        String::new()
    } else {
        format!("\n{}", i.note)
    };
    (
        mark,
        format!(
            "{}  {word}{place}. {}: {}{run}{note}",
            i.id,
            i.name,
            brief(&i.goal, 80)
        ) + &if i.policy.race.is_empty() {
            String::new()
        } else {
            format!("\nIt races {}.", i.policy.racing())
        } + match &i.revises {
            Some(_) => "\nIt changes a finished result.",
            None => "",
        } + &i.due.as_ref().map_or(String::new(), |d| {
            format!("\nIt starts by itself at {}.", d.say)
        }) + &match &i.origin {
            Some(o) => format!("\nFrom {}.", o.say()),
            None => String::new(),
        } + &match i.policy.files() {
            none if none.is_empty() => none,
            all => format!("\nWith {all}"),
        },
    )
}

fn show(term: &Term, now: &Now) {
    for i in now.items() {
        let (mark, text) = entry(i);
        term.mark(mark, &text);
    }
    for r in now.repeats() {
        let note = if r.note.is_empty() {
            String::new()
        } else {
            format!("\n{}", r.note)
        };
        term.mark(
            "·",
            &format!(
                "{}  Repeats {}. {}: {}{note}",
                r.id,
                r.every.say(),
                r.name,
                brief(&r.goal, 80)
            ),
        );
    }
    for w in now.watches() {
        crate::issues::show(term, w);
    }
    term.line(&now.say);
}

/// One sentence about the queue, for the overview.
pub fn summary(term: &Term) -> Res<()> {
    let now = Now::read()?;
    if term.json {
        term.view(&now.say.clone(), now.view);
    } else {
        term.line(&now.say);
    }
    Ok(())
}

/// Add work and say how to start it.
pub fn add(term: &Term, action: Action) -> Res<u8> {
    let now = Now::of(worker::ask(action)?)?;
    show(term, &now);
    if now.scheduled() {
        return wait(term, now);
    }
    if !now.working() && !now.items().is_empty() {
        term.next("Nothing starts until you run", "formation queue start");
    }
    term.view(&now.say.clone(), now.view);
    Ok(0)
}

/// See that somebody is there when an entry is due.
fn wait(term: &Term, now: Now) -> Res<u8> {
    if now.attended() {
        term.view(&now.say.clone(), now.view);
        return Ok(0);
    }
    let done = launch(term, Action::CarryOn, false)?;
    term.line("It waits for that time until this computer is turned off.");
    term.next(
        "Let it start after a restart too with",
        "formation queue background on",
    );
    Ok(done)
}

/// When the owner wants this to start, if not now.
pub fn later(ctx: &Ctx) -> Res<Option<wb::Start>> {
    ctx.line.get("start").map(time).transpose()
}

fn time(text: &str) -> Res<wb::Start> {
    wb::Start::parse(text).ok_or_else(|| {
        Fail::usage(
            "Name a time such as 22:30, 'tomorrow 06:00' or '3d 06:00', at most 30 days from now.",
        )
    })
}

fn number(ctx: &Ctx, what: &str) -> Res<i64> {
    let word = ctx.line.words.get(1).and_then(|w| w.parse().ok());
    word.ok_or_else(|| Fail::usage(format!("Name the {what} by its number.")))
}

fn switch(ctx: &Ctx) -> Res<bool> {
    match ctx.line.words.get(1).map(String::as_str) {
        Some("on") => Ok(true),
        Some("off") => Ok(false),
        _ => Err(Fail::usage("Say on or off.")),
    }
}

/// The limits of some work, who answers and who reviews.
pub type Work<'a> = (&'a wb::Policy, &'a wb::Advisor, Option<&'a wb::Advisor>);

/// Everyone some work may ask, once each.
pub fn asked<'a>(all: impl Iterator<Item = Work<'a>>) -> Vec<wb::Advisor> {
    let mut names = Vec::<wb::Advisor>::new();
    for (policy, advisor, reviewer) in all {
        let who = std::iter::once(advisor).chain(reviewer);
        for a in who.flat_map(|a| policy.reach(a)) {
            if !names.contains(&a) {
                names.push(a);
            }
        }
    }
    names
}

pub fn warning(names: &[wb::Advisor]) -> Res<String> {
    let labels: Vec<_> = names.iter().map(wb::Advisor::place).collect();
    Ok(format!(
        "This sends each project's text to {}, within each run's limit of requests.{}",
        labels.join(", "),
        runs::price(names)?
    ))
}

pub fn queue(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let now = Now::read()?;
    let follow = ctx.line.has("follow");
    if ctx.line.words.len() > 3 && ctx.line.word() != Some("start-at") {
        return Err(Fail::usage(format!("Usage: {}", ctx.line.cmd.usage())));
    }
    let action = match ctx.line.word() {
        None if follow => return watch(term, now),
        None => {
            show(term, &now);
            term.view(&now.say.clone(), now.view);
            return Ok(0);
        }
        Some("start") => return start(term, now, follow),
        Some("stop") => return stop(term),
        Some("repeat-now") => {
            let id = number(ctx, "repeated work")?;
            let r = now.repeats().iter().find(|r| r.id == id);
            let r = r.ok_or(Fail::new("There is no repeated work with that number."))?;
            term.confirm(&format!(
                "Do this once now? {} {}",
                brief(&r.goal, 80),
                warning(&asked(
                    [(&r.policy, &r.advisor, r.reviewer.as_ref())].into_iter()
                ))?
            ))?;
            return launch(
                term,
                Action::RepeatNow {
                    repeat: id,
                    confirmed: true,
                },
                follow,
            );
        }
        Some("remove") => Action::Dequeue {
            item: number(ctx, "entry")?,
        },
        Some("end-repeat") => Action::EndRepeat {
            repeat: number(ctx, "repeated work")?,
        },
        Some("slots") => {
            let policy = now.policy()?;
            Action::SetQueue {
                previous: policy.revision,
                paused: policy.paused,
                slots: u32::try_from(number(ctx, "runs at once, 1 to 4,")?)
                    .map_err(|_| Fail::usage("Allow 1 to 4 runs at once."))?,
            }
        }
        Some("background") => {
            let on = switch(ctx)?;
            if on {
                let names = asked(
                    now.items()
                        .iter()
                        .filter(|i| matches!(i.state, QueueState::Queued | QueueState::Running))
                        .map(|i| (&i.policy, &i.advisor, i.reviewer.as_ref()))
                        .chain(now.unasked()),
                );
                let what = "Let this computer go on with work you started, repeat or let GitHub start, also after a restart and with nobody here?";
                let sends = if names.is_empty() {
                    String::new()
                } else {
                    format!(" {}", warning(&names)?)
                };
                term.confirm(&format!("{what}{sends}"))?;
            }
            Action::SetBackground { on }
        }
        Some("place") => {
            let item = number(ctx, "entry")?;
            let to = ctx.line.words.get(2).map(String::as_str);
            let to = to.ok_or(Fail::usage("Name a computer, or say here."))?;
            let machine = if to == "here" {
                None
            } else {
                let there = computers::named(to)?;
                term.confirm(&format!(
                    "Do entry {item} on {}? Its project files, goal and records go there, and the subscriptions signed in there answer.",
                    there.reach.name
                ))?;
                Some(there.id)
            };
            Action::PlaceEntry {
                item,
                machine,
                confirmed: true,
            }
        }
        Some("notice") => Action::SetNotice { on: switch(ctx)? },
        Some("awake") => Action::SetAwake { on: switch(ctx)? },
        Some("news") => Action::SetNews { on: switch(ctx)? },
        Some("start-at") => {
            let item = number(ctx, "entry")?;
            let when = ctx.line.words[2..].join(" ");
            let start = match when.as_str() {
                "off" => None,
                when => Some(time(when)?),
            };
            if let Some(start) = start {
                let i = now.items().iter().find(|i| i.id == item);
                let i = i.ok_or(Fail::new("There is no entry with that number."))?;
                term.confirm(&format!(
                    "Start this by itself {}? {} {}",
                    start.say(),
                    brief(&i.goal, 80),
                    warning(&asked(
                        [(&i.policy, &i.advisor, i.reviewer.as_ref())].into_iter()
                    ))?
                ))?;
            }
            return add(term, Action::StartAt { item, start });
        }
        Some(other) => {
            return Err(Fail::usage(format!(
                "The queue has no action {other:?}. See 'formation help queue'."
            )));
        }
    };
    let settles = match &action {
        Action::SetAwake { on: true } => {
            "This computer stays awake on mains power while a run works here. On battery it sleeps as usual."
        }
        Action::SetNews { on: true } => {
            "Formation asks GitHub once a day for the newest version number. It sends nothing about you and installs nothing. 'formation health' shows the answer."
        }
        _ => "",
    };
    let now = Now::of(worker::ask(action)?)?;
    show(term, &now);
    if !settles.is_empty() {
        term.line(settles);
    }
    term.view(&now.say.clone(), now.view);
    Ok(0)
}

fn start(term: &Term, now: Now, follow: bool) -> Res<u8> {
    if now.working() {
        term.line("The queue is already being worked through.");
        return if follow { watch(term, now) } else { Ok(0) };
    }
    // One with a time of its own is started then, and was read before.
    let open = |i: &&wb::QueueItem| {
        matches!(i.state, QueueState::Queued | QueueState::Running) && i.due.is_none()
    };
    let waiting: Vec<_> = now.items().iter().filter(open).collect();
    let policy = now.policy()?;
    if waiting.is_empty() && now.scheduled() {
        return wait(term, now);
    }
    if waiting.is_empty() && !policy.paused {
        return Err(Fail::new("The queue is empty."));
    }
    if waiting.is_empty() {
        // Ending a pause lets repeated work start when it is due.
        let set = now.items().iter().filter(|i| i.due.is_some());
        let set = set.map(|i| (&i.policy, &i.advisor, i.reviewer.as_ref()));
        let names = asked(now.unasked().chain(set));
        if !names.is_empty() {
            term.confirm(&format!(
                "End the pause, so that work with a time of its own, or that GitHub starts, can begin? {}",
                warning(&names)?
            ))?;
        }
    } else {
        for i in &waiting {
            let (mark, text) = entry(i);
            term.mark(mark, &text);
        }
        let names = asked(
            waiting
                .iter()
                .map(|i| (&i.policy, &i.advisor, i.reviewer.as_ref())),
        );
        term.confirm(&format!("Start the queue? {}", warning(&names)?))?;
    }
    if policy.paused {
        let now = Now::of(worker::ask(Action::SetQueue {
            previous: policy.revision,
            paused: false,
            slots: policy.slots,
        })?)?;
        if waiting.is_empty() && now.scheduled() {
            return wait(term, now);
        }
        if waiting.is_empty() {
            term.line(&now.say);
            term.view(&now.say.clone(), now.view);
            return Ok(0);
        }
    }
    launch(term, Action::WorkQueue, follow)
}

/// Start the queue's own worker and see that it took the work. It goes on
/// after this command ends.
pub fn launch(term: &Term, action: Action, follow: bool) -> Res<u8> {
    let (mut child, out) = worker::launch(action)?;
    let since = Instant::now();
    let now = loop {
        let ended = matches!(child.try_wait(), Ok(Some(_)));
        if ended {
            // It refused, or there was very little to do.
            let answer = worker::read(out, &mut |_| {})?;
            break Now::of(answer)?;
        }
        let now = Now::read()?;
        if now.working() || since.elapsed() > Duration::from_secs(20) {
            // Its steps are read from the ledger, never from this pipe.
            drop(out);
            break now;
        }
        thread::sleep(Duration::from_millis(100));
    };
    if follow {
        return watch(term, now);
    }
    term.line(&now.say);
    if now.working() {
        term.line("It goes on after you leave.");
        term.next("Follow it with", "formation queue --follow");
        term.next("Stop it with", "formation queue stop");
    }
    term.view(&now.say.clone(), now.view);
    Ok(0)
}

pub fn stop(term: &Term) -> Res<u8> {
    let mut now = Now::of(worker::ask(Action::StopQueue)?)?;
    let since = Instant::now();
    let busy = |now: &Now| now.items().iter().any(|i| i.state == QueueState::Running);
    while busy(&now) && now.working() && since.elapsed() < Duration::from_secs(120) {
        term.live("Waiting for the running work to end");
        thread::sleep(Duration::from_millis(500));
        now = Now::read()?;
    }
    let ended = !busy(&now);
    term.line(&now.say);
    if !ended {
        term.line("Asked to stop. Not everything has ended yet.");
    }
    term.view(&now.say.clone(), now.view);
    Ok(u8::from(!ended))
}

/// Each change of an entry, until nobody works through the queue.
fn watch(term: &Term, mut now: Now) -> Res<u8> {
    let mut seen = HashMap::<i64, String>::new();
    loop {
        let mut changed = false;
        for i in now.items() {
            let (mark, text) = entry(i);
            if seen.get(&i.id) != Some(&text) {
                term.mark(mark, &text);
                seen.insert(i.id, text);
                changed = true;
            }
        }
        if !now.working() {
            break;
        }
        if changed && term.json {
            term.view(&now.say.clone(), now.view);
        }
        term.live(&clean(&now.say));
        thread::sleep(Duration::from_secs(2));
        now = Now::read()?;
    }
    term.line(&now.say);
    let mine = now
        .items()
        .iter()
        .any(|i| i.state == QueueState::Done && i.outcome == Some(RunState::Verified));
    if mine {
        term.next("Read a result with", "formation show RUN");
    }
    term.view(&now.say.clone(), now.view);
    Ok(0)
}

/// Whether Formation can be left alone, and the way back from damaged work.
pub fn health(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let action = if ctx.line.has("repair") {
        term.confirm(
            "Go back to the last copy of the saved work? Work since then is not in it, and the queue is paused.",
        )?;
        Action::Mend { confirmed: true }
    } else {
        Action::Health
    };
    let (say, view) = worker::ask(action)?;
    let View::Health { needs, well } = &view else {
        return project::unexpected();
    };
    for need in needs {
        term.mark(
            if need.done { "✓" } else { "!" },
            &format!("{}. {}", need.title, need.detail),
        );
        if !need.done && !need.command.is_empty() {
            term.next("Settle it with", &need.command);
        }
    }
    let code = if *well { 0 } else { 3 };
    term.line(&say);
    term.view(&say, view);
    Ok(code)
}
