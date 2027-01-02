//! Development runs: start one, watch it, read it and decide what becomes of
//! the result.
use crate::{
    Ctx, agents, computers, project, queue,
    term::{Term, brief, count},
    wb::{self, Action, Advisor, Ask, Client, Event, Outcome, RunState, RunView, View},
    worker::{self, Fail, Res},
};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashSet},
    io::{Read, Write},
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const LOOK_FOR: &str = "Find and fix what matters most in this project.";
const HAIKU: &str = "claude-haiku-5-5";
const SONNET: &str = "claude-sonnet-5-6";

pub fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

// ---- Which run a command is about.

pub fn view(run: &str) -> Res<(String, RunView)> {
    match worker::ask(Action::Run { run: run.into() })? {
        (say, View::Run { run }) => Ok((say, *run)),
        _ => project::unexpected(),
    }
}

pub fn runs_of(project: i64) -> Res<(String, Vec<wb::RunBrief>)> {
    match worker::ask(Action::Runs { project })? {
        (say, View::Runs { runs, .. }) => Ok((say, runs)),
        _ => project::unexpected(),
    }
}

/// A run by the start of its name, in any linked project.
pub fn named(name: &str) -> Res<String> {
    let name = name.to_ascii_lowercase();
    if name.len() < 4 || !name.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(Fail::usage(
            "Name a run by the first characters of its number, at least 4.",
        ));
    }
    if name.len() == 32 {
        return Ok(name);
    }
    let mut found = vec![];
    for p in project::linked()?.1 {
        let runs = runs_of(p.project)?.1;
        found.extend(
            runs.into_iter()
                .map(|r| r.id)
                .filter(|id| id.starts_with(&name)),
        );
    }
    match &found[..] {
        [one] => Ok(one.clone()),
        [] => Err(Fail::new(format!(
            "No run starts with {name}. 'formation status' lists them."
        ))),
        _ => Err(Fail::new(format!(
            "More than one run starts with {name}. Give more of it."
        ))),
    }
}

/// The run that was named, or the project's latest one that fits.
pub fn pick(
    ctx: &Ctx,
    word: Option<&str>,
    none: &str,
    fits: &dyn Fn(&RunView) -> bool,
) -> Res<RunView> {
    if let Some(word) = word {
        return Ok(view(&named(word)?)?.1);
    }
    let p = project::choose(ctx.line.get("project"))?;
    for brief in runs_of(p.project)?.1 {
        let run = view(&brief.id)?.1;
        if fits(&run) {
            return Ok(run);
        }
    }
    Err(Fail::new(format!("{} {none}", p.name)))
}

fn latest(ctx: &Ctx) -> Res<RunView> {
    pick(ctx, ctx.line.word(), "has no runs yet.", &|_| true)
}

// ---- Who is asked.

pub fn advisor(text: &str) -> Res<Advisor> {
    let (client, model) = text.split_once(':').unwrap_or((text, ""));
    if client == "auto" {
        return if model.is_empty() && !text.contains(':') {
            Ok(Advisor {
                client: Client::Auto,
                model: String::new(),
            })
        } else {
            Err(Fail::usage(
                "With auto, Formation picks the model. Leave the name out, or name a client.",
            ))
        };
    }
    let client = Client::ROUTES
        .into_iter()
        .chain([Client::Agent])
        .find(|c| c.word() == client)
        .ok_or_else(|| {
            let all: Vec<&str> = Client::ROUTES.iter().map(|c| c.word()).collect();
            Fail::usage(format!(
                "Nobody is called {client:?}. Use auto, or one of these with a model after a colon if you like: {}, or agent:NAME.",
                all.join(", ")
            ))
        })?;
    let found = Advisor {
        client,
        model: model.into(),
    };
    if !found.valid() {
        return Err(Fail::usage(if client == Client::Agent {
            "Name an agent you added, such as agent:NAME or agent:NAME:MODEL. 'formation agent' lists them."
        } else {
            "That is not the name of a model."
        }));
    }
    if client == Client::Agent {
        return agents::full(found);
    }
    if found.client.metered().is_some() && found.model.is_empty() {
        return Err(Fail::usage(format!(
            "Name the model too, such as {text}:MODEL. 'formation account' lists them."
        )));
    }
    Ok(found)
}

/// What the owner allows and prefers when Formation picks the model.
fn choosing(line: &crate::spec::Line, base: &wb::Choosing) -> Res<wb::Choosing> {
    let mut choosing = base.clone();
    if line.has("among") {
        choosing.among = line
            .all("among")
            .iter()
            .map(|name| {
                Client::ROUTES
                    .into_iter()
                    .find(|c| c.word() == name)
                    .ok_or(Fail::usage(
                        "Name one client or account with each --among, without a model.",
                    ))
            })
            .collect::<Res<_>>()?;
    }
    if line.has("prefer") {
        choosing.prefer = line
            .all("prefer")
            .iter()
            .map(|text| {
                let (request, model) = text.split_once('=').ok_or(Fail::usage(
                    "Write it as REQUEST=MODEL, such as --prefer survey=grok-5.",
                ))?;
                Ok(wb::Preferred {
                    request: request.into(),
                    model: model.into(),
                })
            })
            .collect::<Res<_>>()?;
    }
    Ok(choosing)
}

/// Who writes and who reviews. What the owner left open is filled with
/// connected subscriptions. An API account is only used when it is named.
#[derive(Clone)]
pub struct Team {
    pub answers: Advisor,
    pub reviews: Option<Advisor>,
}

impl Team {
    pub fn of(line: &crate::spec::Line, author: Option<&str>) -> Res<Self> {
        let answers = line.get("answers").map(advisor).transpose()?;
        let reviews = match line.get("reviews") {
            Some("none") => Some(None),
            Some(text) => Some(Some(advisor(text)?)),
            None => None,
        };
        let (ready, grok) = if answers.is_none() || reviews.is_none() {
            let found = project::needs()?.1;
            let on = |key: &str| found.iter().any(|n| n.key == key && n.done);
            ((on("claude"), on("codex"), on("ollama")), on("grok"))
        } else {
            ((false, false, false), false)
        };
        // Grok Build has no model of its own to fall back on, so Formation
        // picks one of those it offers.
        let auto = advisor("auto")?;
        let open = reviews.is_none();
        let answers = answers.or((grok && !ready.0 && !ready.1).then(|| auto.clone()));
        let mut team = Self::fill(answers, reviews, ready, author)?;
        if open && grok && team.reviews.is_none() {
            team.reviews = Some(auto);
        }
        Ok(team)
    }

    /// Who answers on another computer. Only Formation there knows who is
    /// signed in, so it picks what the owner left open.
    pub fn there(ctx: &Ctx) -> Res<Self> {
        let given = |long| ctx.line.get(long).unwrap_or("auto");
        let reviews = match given("reviews") {
            "none" => None,
            text => Some(advisor(text)?),
        };
        Self::fill(
            Some(advisor(given("answers"))?),
            Some(reviews),
            (false, false, false),
            None,
        )
    }

    /// `ready` says whether Claude Code and Codex are connected, and whether
    /// Ollama has a model here. It is taken only when nobody else is left.
    fn fill(
        answers: Option<Advisor>,
        reviews: Option<Option<Advisor>>,
        ready: (bool, bool, bool),
        author: Option<&str>,
    ) -> Res<Self> {
        let claude = |model: &str| Advisor {
            client: Client::Claude,
            model: model.into(),
        };
        let codex = Advisor {
            client: Client::Codex,
            model: String::new(),
        };
        let answers = match answers {
            Some(a) => a,
            None if ready.0 => claude(SONNET),
            None if ready.1 => codex.clone(),
            None if ready.2 => Advisor {
                client: Client::Ollama,
                model: String::new(),
            },
            None => {
                return Err(Fail::new(
                    "No subscription is connected. Run 'formation connect', start Ollama with a model, or name an API account with --answers. Nothing was sent.",
                ));
            }
        };
        let label = answers.label();
        let other = |r: &Advisor| {
            r.independent(&label) && author.is_none_or(|author| r.independent(author))
        };
        let reviews = match reviews {
            Some(Some(r)) if !r.independent(&label) => {
                return Err(Fail::usage(format!(
                    "{} cannot review its own change. Name another model with --reviews.",
                    r.label()
                )));
            }
            Some(chosen) => chosen,
            None if answers.client == Client::Auto => Some(answers.clone()),
            None => [
                (ready.0, claude(HAIKU)),
                (ready.0, claude(SONNET)),
                (ready.1, codex),
            ]
            .into_iter()
            .find_map(|(on, r)| (on && other(&r)).then_some(r)),
        };
        Ok(Self { answers, reviews })
    }

    fn names(&self, policy: &wb::Policy) -> Vec<Advisor> {
        let mut all = policy.reach(&self.answers);
        all.extend(self.reviews.iter().flat_map(|r| policy.reach(r)));
        all
    }

    /// What asking them does, as the owner reads it before saying yes.
    pub fn says(&self, most: u32, policy: &wb::Policy) -> Res<String> {
        let names = self.names(policy);
        let clients: Vec<String> = names.iter().fold(vec![], |mut all, a| {
            let name = match a.client {
                Client::Auto => "your signed-in subscriptions".into(),
                Client::Ollama => "Ollama on this computer".into(),
                Client::Agent => format!("the provider of {}", a.agent().map_or("", |(n, _)| n)),
                named => named.name().into(),
            };
            if !all.contains(&name) {
                all.push(name);
            }
            all
        });
        let review = match &self.reviews {
            Some(r) if r.client == Client::Auto => {
                "It also picks another model to review the change.".into()
            }
            Some(r) => format!("{} reviews the change.", r.label()),
            None => "Nobody reviews it, so the run waits for you at the review.".into(),
        };
        let counts = if names.iter().any(|a| a.client.subscribed()) {
            " Subscription requests count toward that subscription."
        } else {
            ""
        };
        let answers = match self.answers.client {
            Client::Auto => "Formation picks who".into(),
            _ => self.answers.label(),
        };
        let (answers, review) = if policy.race.is_empty() {
            (format!("{answers} answers"), review)
        } else {
            (
                format!(
                    "{answers} says what success means, and then {} each make the change",
                    policy.racing()
                ),
                match &self.reviews {
                    Some(r) => format!(
                        "{} reviews each change, and another model does where that one wrote it.",
                        if r.client == Client::Auto {
                            "A model Formation picks".into()
                        } else {
                            r.label()
                        }
                    ),
                    None => "They review each other's changes.".into(),
                },
            )
        };
        let files = match policy.files() {
            none if none.is_empty() => none,
            all => format!(" These files go along each time: {all}."),
        };
        Ok(format!(
            "{answers}, with up to {}. {review} Each request sends project text to {}.{files}{counts}{}",
            count(most as usize, "model request", "model requests"),
            clients.join(" and "),
            price(&names)?
        ))
    }
}

/// What asking these would cost, for a confirmation.
pub fn price(names: &[Advisor]) -> Res<String> {
    let metered: Vec<_> = names.iter().filter_map(|a| a.client.metered()).collect();
    let agents = agents::price(names)?;
    if metered.is_empty() {
        return Ok(agents);
    }
    let all = project::accounts()?.1;
    Ok(agents
        + &all
            .iter()
            .filter(|a| metered.contains(&a.provider))
            .map(|a| {
                format!(
                    " {} bills for each request. It has used ${} of its ${} ceiling this month.",
                    a.provider.name(),
                    a.spent,
                    a.monthly
                )
            })
            .collect::<String>())
}

// ---- Work that outlives this terminal.

/// What the driving half does: the owner's requests in order, and then the
/// one question to a model that the owner agreed to.
#[derive(Serialize, Deserialize)]
pub struct Drive {
    pub first: Vec<Action>,
    /// Set for a run that exists already.
    pub run: Option<String>,
    pub team: Option<(Advisor, Option<Advisor>)>,
    /// The owner knows that an earlier request may have been counted.
    pub again: bool,
}

/// The run whose request is open: the part a split run is on, or the run.
pub fn front(run: &RunView) -> &RunView {
    match run.ask.as_deref() {
        Some(Ask::Part { .. }) => run.current.as_deref().unwrap_or(run),
        _ => run,
    }
}

pub fn busy(run: &RunView) -> bool {
    run.active
        || !run.asking.is_empty()
        || run
            .current
            .as_deref()
            .is_some_and(|c| c.active || !c.asking.is_empty())
}

pub fn uncertain(run: &RunView) -> Option<&str> {
    [&run.unconfirmed, &front(run).unconfirmed]
        .into_iter()
        .find(|u| !u.is_empty())
        .map(String::as_str)
}

/// Requests a waiting run could still send to a model.
pub fn left(run: &RunView) -> u32 {
    let at = front(run);
    let asks = !matches!(at.ask.as_deref(), None | Some(Ask::Approve { .. }));
    if run.state != RunState::Waiting || run.simulated || !asks || busy(run) {
        return 0;
    }
    if at.policy.consults <= at.consults {
        return 0;
    }
    run.policy.consults.saturating_sub(run.consults)
}

impl Drive {
    fn go(self, on: &mut dyn FnMut(&Event)) -> Res<()> {
        let mut run = self.run;
        for action in self.first {
            let (say, view) = worker::follow(action, on)?;
            if let View::Run { run: r } = &view {
                run = Some(r.id.clone());
            }
            on(&Event::View {
                v: wb::VERSION,
                say,
                view: Box::new(view),
            });
        }
        let (Some(run), Some((advisor, reviewer))) = (run, self.team) else {
            return Ok(());
        };
        let now = view(&run)?.1;
        let rounds = left(&now);
        if rounds == 0 || (uncertain(&now).is_some() && !self.again) {
            return Ok(());
        }
        let (say, view) = worker::follow(
            Action::Consult {
                run,
                step: now.step,
                advisor,
                reviewer,
                rounds,
            },
            on,
        )?;
        let waits = match &view {
            View::Run { run } if run.resumes.is_some() => Some(Event::Stage {
                v: wb::VERSION,
                run: run.id.clone(),
                stage: run.stage,
                say: say.clone(),
            }),
            _ => None,
        };
        on(&Event::View {
            v: wb::VERSION,
            say,
            view: Box::new(view),
        });
        if let Some(waits) = waits {
            on(&waits);
            // It stands in the queue now. With Formation in the background
            // this ends at once, and the service manager goes on with it.
            worker::follow(Action::CarryOn, on)?;
        }
        Ok(())
    }
}

/// `formation --drive`: read what to do and write one event on each line. A
/// reader that goes away does not end it.
pub fn driven() -> u8 {
    let mut put = |event: &Event| {
        let mut out = std::io::stdout().lock();
        if let Ok(line) = serde_json::to_string(event) {
            let _ = writeln!(out, "{line}").and_then(|()| out.flush());
        }
    };
    let mut text = vec![];
    let _ = std::io::stdin().lock().read_to_end(&mut text);
    let done = serde_json::from_slice::<Drive>(&text)
        .map_err(|_| Fail::usage("This option is for Formation itself."))
        .and_then(|d| d.go(&mut put));
    match done {
        Ok(()) => 0,
        Err(fail) => {
            put(&Event::Error {
                message: fail.message,
            });
            fail.code
        }
    }
}

/// Hand the work to a copy of this program in a process group of its own, so
/// it goes from one request to the next without this terminal. Then show it.
pub fn drive(term: &Term, work: Drive) -> Res<u8> {
    let (say, run) = carry(term, work)?;
    Ok(report(term, &say, run))
}

/// Start that copy and read what it says until it ends.
fn hand_over(work: &Drive, on: &mut dyn FnMut(&Event)) -> Res<(String, View)> {
    let own = std::env::current_exe().map_err(|_| Fail::new("This program cannot find itself."))?;
    let mut child = Command::new(own)
        .arg("--drive")
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Fail::new("The work could not be started."))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&serde_json::to_vec(work).unwrap_or_default());
    }
    let out = child
        .stdout
        .take()
        .ok_or(Fail::new("The work could not be started."))?;
    let answer = worker::read(std::io::BufReader::new(out), on);
    let _ = child.wait();
    answer
}

/// Runs that a copy started by `set_off` still works on.
static AT_WORK: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn at_work() -> MutexGuard<'static, BTreeSet<String>> {
    AT_WORK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether somebody works on a run. Between two of its requests nothing shows
/// in the run itself, so a copy that this program started counts as well.
pub fn going(run: &RunView) -> bool {
    busy(run) || at_work().contains(&run.id)
}

/// Start that copy and return once it has a run that is going on. The rest is
/// read and left, so the copy never waits for this program.
pub fn set_off(work: Drive) -> Res<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut run = work.run.clone();
    thread::spawn(move || {
        let done = hand_over(&work, &mut |event| {
            if let Event::Stage { run: id, .. } = event {
                run.get_or_insert_with(|| id.clone());
            }
            if let Some(run) = &run {
                at_work().insert(run.clone());
                let _ = tx.send(Ok(run.clone()));
            }
        });
        if let Some(run) = &run {
            at_work().remove(run);
        }
        let _ = tx.send(match done {
            Ok((_, View::Run { run })) => Ok(run.id),
            Ok(_) => Err(Fail::new("No run was started.")),
            Err(fail) => Err(fail),
        });
    });
    rx.recv()
        .unwrap_or_else(|_| Err(Fail::new("The work could not be started.")))
}

/// The same, up to how the run stands.
fn carry(term: &Term, work: Drive) -> Res<(String, RunView)> {
    let mut run = work.run.clone();
    let mut told = run.is_some();
    let answer = hand_over(&work, &mut |event| {
        if let Event::Stage { run: id, .. } = event {
            run.get_or_insert_with(|| id.clone());
            if !std::mem::replace(&mut told, true) {
                term.line(&format!(
                    "Run {}. It goes on if you leave. Stop it with 'formation stop {0}'.",
                    short(id)
                ));
            }
        }
        project::progress(term, event);
    });
    let Some(run) = run else {
        return Err(answer.err().unwrap_or(Fail::new("No run was started.")));
    };
    if let Err(fail) = answer {
        // The run is still there, so say where to look.
        return Err(Fail {
            message: format!("{} The run is {}.", fail.message, short(&run)),
            ..fail
        });
    }
    view(&run)
}

/// How work that was waited for ended, for the shell.
fn code(run: &RunView) -> u8 {
    if run.away.is_some() {
        return 6;
    }
    match run.state {
        RunState::Verified => 0,
        // It needs nobody, like a run that is at work.
        RunState::Waiting if run.resumes.is_some() => 0,
        RunState::Waiting => 3,
        RunState::Unverified => 4,
        RunState::Stopped => 5,
        RunState::Working if busy(run) => 0,
        RunState::Working => 5,
    }
}

// ---- Starting work.

fn goal(ctx: &Ctx) -> Res<String> {
    let text = if ctx.line.words == ["-"] {
        let mut text = String::new();
        let read = std::io::stdin()
            .lock()
            .take(16 * 1024)
            .read_to_string(&mut text);
        read.map_err(|_| Fail::new("The goal could not be read."))?;
        text
    } else {
        ctx.line.words.join(" ")
    };
    Ok(text.trim().to_owned())
}

pub fn policy(ctx: &Ctx, base: wb::Policy) -> Res<wb::Policy> {
    let line = &ctx.line;
    let policy = wb::Policy {
        attempts: line.number("attempts")?.unwrap_or(base.attempts),
        consults: line.number("requests")?.unwrap_or(base.consults),
        allow: line.all("allow"),
        deny: line.all("deny"),
        must: line.all("must"),
        choosing: choosing(line, &base.choosing)?,
        ..base
    };
    wb::validate_policy(&policy).map_err(Fail::usage)?;
    Ok(policy)
}

/// Have the worker clean and keep the files the owner named. Nothing is sent.
fn attach(ctx: &Ctx) -> Res<Vec<wb::Attached>> {
    let named = ctx.line.all("attach");
    if named.is_empty() {
        return Ok(vec![]);
    }
    let files = (named.iter())
        .map(|path| {
            let whole = std::path::absolute(path).ok();
            let whole = whole.and_then(|p| p.to_str().map(str::to_owned));
            let path = whole.ok_or_else(|| Fail::new(format!("{path} could not be read.")))?;
            Ok(wb::Handed {
                path,
                ..wb::Handed::default()
            })
        })
        .collect::<Res<Vec<_>>>()?;
    let (say, view) = worker::ask(Action::Attach { files })?;
    let View::Attached { files } = view else {
        return project::unexpected();
    };
    ctx.term.line(&say);
    Ok(files)
}

/// The models that are to race, if the owner named any.
fn race(ctx: &Ctx) -> Res<Vec<Advisor>> {
    let named = ctx.line.all("race");
    if named.is_empty() {
        return Ok(vec![]);
    }
    let all = named.iter().flat_map(|n| n.split(','));
    let all: Vec<Advisor> = all.map(|n| advisor(n.trim())).collect::<Res<_>>()?;
    if !(2..=wb::MAX_RACE).contains(&all.len()) {
        return Err(Fail::usage(
            "Name 2 to 4 models for a race, such as: --race claude,codex",
        ));
    }
    Ok(all)
}

/// Limits for a race, with enough requests for every attempt of each model
/// unless the owner says otherwise.
fn racing(ctx: &Ctx, base: wb::Policy, race: Vec<Advisor>) -> Res<wb::Policy> {
    if race.is_empty() {
        return Ok(base);
    }
    let attempts = ctx.line.number("attempts")?.unwrap_or(base.attempts);
    let base = wb::Policy { attempts, ..base };
    Ok(wb::Policy {
        consults: base.race_wants(race.len()),
        race,
        ..base
    })
}

fn document<T: serde::de::DeserializeOwned>(path: &str) -> Res<T> {
    const MOST: u64 = 4 * 1024 * 1024;
    let read = || -> std::io::Result<Vec<u8>> {
        let mut text = vec![];
        std::fs::File::open(path)?
            .take(MOST + 1)
            .read_to_end(&mut text)?;
        Ok(text)
    };
    let text = read().map_err(|_| Fail::new(format!("{path} could not be read.")))?;
    if text.len() as u64 > MOST {
        return Err(Fail::new(format!("{path} is too large.")));
    }
    serde_json::from_slice(&text)
        .map_err(|_| Fail::new(format!("{path} is not in the right format.")))
}

pub fn chosen(ctx: &Ctx) -> Res<wb::Linked> {
    let p = project::choose(ctx.line.get("project"))?;
    if p.checks == 0 {
        return Err(Fail::new(format!(
            "{} allows no checks yet, so nothing could be proved. Run 'formation checks --suggest'.",
            p.name
        )));
    }
    Ok(p)
}

/// Queue it, or start it now, once the owner has read what that means.
fn begin(
    ctx: &Ctx,
    p: &wb::Linked,
    (goal, origin): (String, Option<wb::Origin>),
    policy: wb::Policy,
    what: &str,
) -> Res<u8> {
    let term = &ctx.term;
    let script = ctx
        .line
        .get("script")
        .map(document::<wb::Script>)
        .transpose()?;
    let start = queue::later(ctx)?;
    if ctx.line.has("queue") || start.is_some() {
        if script.is_some() {
            return Err(Fail::usage("A recorded script cannot be queued."));
        }
        let team = Team::of(&ctx.line, None)?;
        alone(&policy, &team)?;
        // Other people may have written these words, so they are read first.
        if let Some(origin) = &origin {
            from(term, origin, &goal);
        }
        if let Some(start) = start {
            term.heading(&format!("{}: {}", p.name, brief(&goal, 100)));
            ahead(term, start, what, &team, &policy)?;
        } else if origin.is_some() {
            term.confirm("Put this in the queue? Other people may have written these words.")?;
        }
        return queue::add(
            term,
            Action::Enqueue {
                project: p.project,
                goal,
                policy,
                advisor: team.answers,
                reviewer: team.reviews,
                revises: None,
                remarks: vec![],
                start,
                origin,
            },
        );
    }
    let team = if script.is_some() {
        None
    } else {
        let team = Team::of(&ctx.line, None)?;
        alone(&policy, &team)?;
        term.heading(&format!("{}: {}", p.name, brief(&goal, 100)));
        if let Some(origin) = &origin {
            from(term, origin, &goal);
        }
        term.confirm(&format!(
            "{what} {} Start?",
            team.says(policy.consults, &policy)?
        ))?;
        Some((team.answers, team.reviews))
    };
    drive(
        term,
        Drive {
            first: vec![Action::Begin {
                project: p.project,
                goal,
                policy,
                script: script.map(Box::new),
                origin,
            }],
            run: None,
            team,
            again: false,
        },
    )
}

/// Nobody is asked again when the time comes, so the owner reads it all now.
fn ahead(term: &Term, start: wb::Start, what: &str, team: &Team, policy: &wb::Policy) -> Res<()> {
    term.confirm(&format!(
        "{what} {} Start it by itself {}?",
        team.says(policy.consults, policy)?,
        start.say()
    ))
}

/// The whole goal and where it came from, since others may have written it.
fn from(term: &Term, origin: &wb::Origin, goal: &str) {
    term.line(&format!(
        "From {}. This is what the models get:",
        origin.say()
    ));
    for line in goal.lines() {
        term.line(&format!("  {line}"));
    }
}

fn alone(policy: &wb::Policy, team: &Team) -> Res<()> {
    if policy.preapproved && team.reviews.is_none() {
        return Err(Fail::usage(
            "Work that starts by itself needs a second opinion. Name another model with --reviews.",
        ));
    }
    Ok(())
}

pub fn improve(ctx: &Ctx) -> Res<u8> {
    let words = goal(ctx)?;
    let (goal, origin) = match ctx.line.get("issue") {
        Some(number) => {
            let (goal, origin) = crate::issues::goal(ctx, number, &words)?;
            (goal, Some(origin))
        }
        None => (words, None),
    };
    if !wb::valid_goal(&goal) {
        return Err(Fail::usage(
            "Describe the improvement in plain words, such as: formation improve \"Refuse a negative amount\"",
        ));
    }
    let split = ctx.line.number("split")?;
    let base = match split {
        Some(0) => return Err(Fail::usage("A goal is split into 1 to 8 parts.")),
        Some(parts) => wb::Policy {
            parts,
            consults: 48,
            ..wb::Policy::default()
        },
        None => wb::Policy::default(),
    };
    let race = race(ctx)?;
    if split.is_some() && !race.is_empty() {
        return Err(Fail::usage("Use --split or --race, not both."));
    }
    let mut policy = policy(ctx, racing(ctx, base, race)?)?;
    let p = chosen(ctx)?;
    policy.attached = attach(ctx)?;
    let what = match split {
        None if !policy.race.is_empty() => {
            "Each model makes the change in a private copy of its own. Formation runs the same checks on each and keeps the best one that passes.".into()
        }
        Some(n) => format!(
            "Formation proposes up to {} and waits for you before any starts.",
            count(n as usize, "part", "parts")
        ),
        None => "Formation makes the change in a private copy and tests it.".into(),
    };
    begin(ctx, &p, (goal, origin), policy, &what)
}

/// Ask for changes to a finished result.
pub fn revise(ctx: &Ctx) -> Res<u8> {
    let remarks = (ctx.line.all("on").iter())
        .map(|r| crate::chat::remark(r))
        .collect::<Res<Vec<_>>>()?;
    let note = if ctx.line.words.is_empty() && !remarks.is_empty() {
        String::new()
    } else {
        goal(ctx)?
    };
    if !wb::valid_goal(&note) && (remarks.is_empty() || !note.is_empty()) {
        return Err(Fail::usage(
            "Say what should be different, such as: formation revise \"Name the function in the error\"",
        ));
    }
    let run = pick(
        ctx,
        ctx.line.get("run"),
        "has no finished result to change.",
        &|r| r.state == RunState::Verified,
    )?;
    if run.state != RunState::Verified {
        return Err(Fail::new(
            "Only a verified change can be changed further. Start a new run.",
        ));
    }
    change(ctx, run, note, remarks)
}

/// The earlier goal's files, unless they are left out, and then the new ones.
fn along(ctx: &Ctx, earlier: &[wb::Attached]) -> Res<Vec<wb::Attached>> {
    let mut all = if ctx.line.has("no-files") {
        vec![]
    } else {
        earlier.to_vec()
    };
    for file in attach(ctx)? {
        if all.iter().all(|f| f.sha256 != file.sha256) {
            all.push(file);
        }
    }
    Ok(all)
}

fn change(ctx: &Ctx, run: RunView, note: String, remarks: Vec<wb::Remark>) -> Res<u8> {
    let term = &ctx.term;
    let line = &ctx.line;
    // What the owner set for the earlier run holds unless said otherwise.
    let kept = racing(ctx, run.policy.single(), race(ctx)?)?;
    let or = |name: &str, before: &[String]| match line.all(name) {
        given if given.is_empty() => before.to_vec(),
        given => given,
    };
    let policy = wb::Policy {
        attempts: line.number("attempts")?.unwrap_or(kept.attempts),
        consults: line.number("requests")?.unwrap_or(kept.consults),
        allow: or("allow", &kept.allow),
        deny: or("deny", &kept.deny),
        must: or("must", &kept.must),
        choosing: choosing(line, &kept.choosing)?,
        attached: along(ctx, &kept.attached)?,
        ..kept.clone()
    };
    wb::validate_policy(&policy).map_err(Fail::usage)?;
    let script = line.get("script").map(document::<wb::Script>).transpose()?;
    let start = queue::later(ctx)?;
    if line.has("queue") || start.is_some() {
        if script.is_some() {
            return Err(Fail::usage("A recorded script cannot be queued."));
        }
        let team = Team::of(&ctx.line, None)?;
        if let Some(start) = start {
            let what = format!("This changes the result of run {}.", short(&run.id));
            ahead(term, start, &what, &team, &policy)?;
        }
        return queue::add(
            term,
            Action::Enqueue {
                project: run.project,
                goal: note,
                policy,
                advisor: team.answers,
                reviewer: team.reviews,
                revises: Some(run.id),
                remarks,
                start,
                origin: None,
            },
        );
    }
    let team = if script.is_some() {
        None
    } else {
        let team = Team::of(&ctx.line, None)?;
        term.heading(&format!(
            "Changes to run {}: {}",
            short(&run.id),
            brief(&run.goal, 100)
        ));
        if !note.is_empty() {
            term.line(&format!("  {}", brief(&note, 200)));
        }
        for r in &remarks {
            term.mark("›", &format!("{}: {}", r.place(), r.text));
        }
        term.confirm(&format!(
            "Formation starts from that result in a private copy and tests both. The earlier run stays as it is. {} Start?",
            team.says(policy.consults, &policy)?
        ))?;
        Some((team.answers, team.reviews))
    };
    drive(
        term,
        Drive {
            first: vec![Action::Revise {
                run: run.id,
                note,
                remarks,
                policy: Some(Box::new(policy)),
                script: script.map(Box::new),
            }],
            run: None,
            team,
            again: false,
        },
    )
}

/// Bring a finished result to the commit the project is at now.
pub fn refresh(ctx: &Ctx) -> Res<u8> {
    let (term, line) = (&ctx.term, &ctx.line);
    let redo = line.has("redo");
    let script = line.get("script").map(document::<wb::Script>).transpose()?;
    if script.is_some() && !redo {
        return Err(Fail::usage("--script needs --redo."));
    }
    if line.has("all") {
        if redo || line.word().is_some() {
            return Err(Fail::usage("--all takes no RUN and no --redo."));
        }
        return refresh_all(ctx);
    }
    let run = pick(
        ctx,
        line.word(),
        "has no verified change that is not on a branch.",
        &|r| r.state == RunState::Verified && r.delivered.is_none(),
    )?;
    if run.state != RunState::Verified {
        return Err(Fail::new(
            "Only a verified change can be brought up to date.",
        ));
    }
    term.heading(&format!(
        "Run {}: {}",
        short(&run.id),
        brief(&run.goal, 100)
    ));
    let policy = run.policy.single();
    let team = if script.is_some() {
        None
    } else if redo {
        let team = Team::of(&ctx.line, None)?;
        term.confirm(&format!(
            "Formation does this again on your newest commit in a private copy and shows the earlier change to the model. The earlier run stays as it is. {} Start?",
            team.says(policy.consults, &policy)?
        ))?;
        Some((team.answers, team.reviews))
    } else {
        // Whoever a review would need is asked for separately.
        None
    };
    let done = drive(
        term,
        Drive {
            first: vec![Action::Refresh {
                run: run.id.clone(),
                redo,
                policy: None,
                script: script.map(Box::new),
            }],
            run: None,
            team,
            again: false,
        },
    );
    if let Err(e) = &done
        && !redo
        && e.message.ends_with(wb::CLASHES)
    {
        term.next(
            "Have it done again with",
            &format!("formation refresh {} --redo", short(&run.id)),
        );
    }
    done
}

/// Bring every finished result along. The worker goes from one to the next.
fn refresh_all(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let project = project::choose(ctx.line.get("project"))?.project;
    let mut at = String::new();
    let work = Drive {
        first: vec![Action::RefreshAll {
            project,
            runs: vec![],
        }],
        run: None,
        team: None,
        again: false,
    };
    let (say, view) = hand_over(&work, &mut |event| {
        if let Event::Stage { run, .. } = event
            && at != *run
        {
            at.clone_from(run);
            term.line(&format!(
                "Run {0}. It goes on if you leave. Stop it with 'formation stop {0}'.",
                short(run)
            ));
        }
        project::progress(term, event);
    })?;
    let View::Followed { results, .. } = &view else {
        return project::unexpected();
    };
    term.line("");
    for r in results {
        let goal = brief(&r.goal, 60);
        let to = r.new.as_deref().map(short).unwrap_or_default();
        match r.became {
            wb::Became::Moved => term.mark("✓", &format!("{} is now {to}  {goal}", short(&r.run))),
            wb::Became::Held => term.mark(
                "✓",
                &format!("{} is in your project already  {goal}", short(&r.run)),
            ),
            wb::Became::Left => {
                term.mark("!", &format!("{}  {goal}\n{}", short(&r.run), r.why));
            }
        }
    }
    let left = results.iter().any(|r| r.became == wb::Became::Left);
    term.line(&say);
    term.view(&say, view);
    Ok(if left { 3 } else { 0 })
}

fn every(ctx: &Ctx) -> Res<Option<wb::Every>> {
    let Some(days) = ctx.line.get("every") else {
        return if ctx.line.has("at") {
            Err(Fail::usage("--at needs --every."))
        } else {
            Ok(None)
        };
    };
    let bad = || Fail::usage("Repeat every day, week or 1 to 30 days, at a time such as 02:00.");
    let days = match days {
        "day" => 1,
        "week" => 7,
        n => n.parse().map_err(|_| bad())?,
    };
    let (h, m) = ctx
        .line
        .get("at")
        .unwrap_or("02:00")
        .split_once(':')
        .ok_or_else(bad)?;
    let (h, m): (u32, u32) = (h.parse().map_err(|_| bad())?, m.parse().map_err(|_| bad())?);
    let every = wb::Every {
        days,
        at: h.min(24) * 60 + m,
    };
    if m > 59 || !every.valid() {
        return Err(bad());
    }
    Ok(Some(every))
}

pub fn shift(ctx: &Ctx) -> Res<u8> {
    let mut goal = goal(ctx)?;
    if goal.is_empty() {
        goal = LOOK_FOR.into();
    }
    if !wb::valid_goal(&goal) {
        return Err(Fail::usage("Say what to look for in plain words."));
    }
    let most = ctx.line.number("most")?.unwrap_or(6);
    let minutes = ctx.line.number("minutes")?.unwrap_or(120);
    let preapproved = ctx.line.has("alone");
    let policy = policy(
        ctx,
        wb::Policy {
            shift: Some(wb::Shift { most, minutes }),
            // Enough to look, make each improvement and correct some.
            consults: most
                .saturating_mul(8)
                .saturating_add(8)
                .min(wb::MAX_SHIFT_CONSULTS),
            preapproved,
            ..wb::Policy::default()
        },
    )?;
    let every = every(ctx)?;
    let p = chosen(ctx)?;
    if every.is_some() && ctx.line.has("start") {
        return Err(Fail::usage(
            "Use --at with --every, and --start for something done once.",
        ));
    }
    if let Some(every) = every {
        let team = Team::of(&ctx.line, None)?;
        alone(&policy, &team)?;
        let term = &ctx.term;
        term.heading(&format!("{}: {}", p.name, brief(&goal, 100)));
        term.confirm(&format!(
            "Repeat this {}, once the project has a new commit? Each time, {}",
            every.say(),
            team.says(policy.consults, &policy)?
        ))?;
        let done = queue::add(
            term,
            Action::Repeat {
                project: p.project,
                goal,
                policy,
                advisor: team.answers,
                reviewer: team.reviews,
                every,
            },
        )?;
        term.next(
            "Let it start by itself with",
            "formation queue background on",
        );
        return Ok(done);
    }
    let what = format!(
        "Formation looks for up to {}{}. {}",
        count(most as usize, "improvement", "improvements"),
        match minutes {
            0 => String::new(),
            n => format!(" and starts none after {n} minutes"),
        },
        if preapproved {
            "It starts what it finds without asking you."
        } else {
            "It waits for you to approve what it finds."
        }
    );
    begin(ctx, &p, (goal, None), policy, &what)
}

pub fn parts(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let line = &ctx.line;
    let run = latest(ctx)?;
    let proposed = match run.ask.as_deref() {
        Some(Ask::Approve { parts, .. }) => Some(parts.clone()),
        _ => None,
    };
    let ways = ["start", "set", "file", "end"]
        .iter()
        .filter(|o| line.has(o))
        .count();
    if ways > 1 {
        return Err(Fail::usage("Use one of --start, --set, --file and --end."));
    }
    if ways == 0 {
        if term.json {
            let (say, run) = view(&run.id)?;
            term.view(&say, View::Run { run: Box::new(run) });
            return Ok(0);
        }
        term.heading(&format!(
            "Run {}: {}",
            short(&run.id),
            brief(&run.goal, 100)
        ));
        portions(term, &run);
        if proposed.is_some() {
            term.next(
                "Start them as they stand with",
                &format!("formation parts {} --start", short(&run.id)),
            );
            term.next(
                "Or name your own with",
                &format!("formation parts {} --set GOAL --set GOAL", short(&run.id)),
            );
        }
        return Ok(0);
    }
    let goals: Option<Vec<String>> = if line.has("start") {
        if proposed.is_none() {
            return Err(Fail::new(
                "This run has no proposed parts that wait for you.",
            ));
        }
        None
    } else if line.has("end") {
        Some(vec![])
    } else {
        let text = match line.get("file") {
            Some("-") => {
                let mut text = String::new();
                let read = std::io::stdin()
                    .lock()
                    .take(64 * 1024)
                    .read_to_string(&mut text);
                read.map_err(|_| Fail::new("The parts could not be read."))?;
                text
            }
            Some(path) => std::fs::read_to_string(path)
                .map_err(|_| Fail::new(format!("{path} could not be read.")))?,
            None => line.all("set").join("\n"),
        };
        let goals: Vec<String> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect();
        if goals.is_empty() {
            return Err(Fail::usage("Name at least one part, or use --end."));
        }
        Some(goals)
    };
    let list = goals.clone().or(proposed).unwrap_or_default();
    for (i, goal) in list.iter().enumerate() {
        term.mark("·", &format!("{}  {goal}", i + 1));
    }
    let approve = Action::Approve {
        run: run.id.clone(),
        step: run.step,
        parts: goals,
        confirmed: true,
    };
    let what = if list.is_empty() {
        "Start no more and end with those that are done?"
    } else {
        "Start these, in this order?"
    };
    go_on(ctx, run, vec![approve], what)
}

/// Whether the owner knows that an interrupted request may have been counted.
/// Without that, nothing goes on after one.
pub fn certain(ctx: &Ctx, run: &RunView) -> Res<bool> {
    let again = ctx.line.has("ask-again");
    if let Some(who) = uncertain(run) {
        let known = format!(
            "A request to {who} was interrupted. Whether it was sent or counted is not known, so look at the provider's usage page first."
        );
        if !again {
            return Err(Fail::new(format!("{known} Then add --ask-again.")));
        }
        ctx.term.line(&known);
    }
    Ok(again)
}

/// The owner's next step in a run, and then whoever answers for it.
fn go_on(ctx: &Ctx, run: RunView, first: Vec<Action>, what: &str) -> Res<u8> {
    let term = &ctx.term;
    let again = certain(ctx, &run)?;
    let most = match first.first() {
        Some(Action::Allow { consults, .. }) => *consults,
        _ => run.policy.consults,
    }
    .saturating_sub(run.consults);
    let author = match front(&run).ask.as_deref() {
        Some(Ask::Review { author, .. }) => Some(author.clone()),
        _ => None,
    };
    let team = if run.simulated || most == 0 {
        term.confirm(what)?;
        None
    } else {
        let team = Team::of(&ctx.line, author.as_deref())?;
        if author.is_some() && team.reviews.is_none() {
            return Err(Fail::new(
                "The run waits for a review by another model than the one that wrote the change. Name one with --reviews.",
            ));
        }
        term.confirm(&format!("{what} {}", team.says(most, &run.policy)?))?;
        Some((team.answers, team.reviews))
    };
    drive(
        term,
        Drive {
            first,
            run: Some(run.id),
            team,
            again,
        },
    )
}

pub fn resume(ctx: &Ctx) -> Res<u8> {
    let run = pick(ctx, ctx.line.word(), "has no run that could go on.", &|r| {
        r.away.is_some() || !matches!(r.state, RunState::Verified | RunState::Unverified)
    })?;
    if run.away.is_some() {
        return follow(&ctx.term, run);
    }
    if matches!(run.state, RunState::Verified | RunState::Unverified) {
        return Err(Fail::new("This run has finished."));
    }
    if busy(&run) {
        ctx.term.line("It is already going on.");
        return follow(&ctx.term, run);
    }
    if matches!(run.ask.as_deref(), Some(Ask::Approve { .. })) && run.state == RunState::Waiting {
        return Err(Fail {
            code: 3,
            message: format!(
                "It waits for you to read the proposed parts. Run 'formation parts {}'.",
                short(&run.id)
            ),
        });
    }
    let mut first = vec![];
    if let Some(consults) = ctx.line.number("requests")? {
        first.push(Action::Allow {
            run: run.id.clone(),
            consults,
            confirmed: true,
        });
    }
    // A part whose worker was lost needs a resume, and then a reply.
    let lost = run.state == RunState::Waiting
        && (front(&run).state == RunState::Working
            || run
                .racers
                .iter()
                .any(|r| matches!(r.state, Some(RunState::Working | RunState::Stopped))));
    if lost || run.state != RunState::Waiting {
        first.push(Action::Resume {
            run: run.id.clone(),
        });
    } else if first.is_empty() && left(&run) == 0 {
        return Err(Fail {
            code: 3,
            message: if run.simulated {
                "Its replies come from a script that has no more. Reply through the worker, or remove the run.".into()
            } else {
                format!(
                    "It has used its {} model requests. Raise the ceiling with 'formation resume {} --requests N'.",
                    run.policy.consults,
                    short(&run.id)
                )
            },
        });
    }
    ctx.term.heading(&format!(
        "Run {}: {}",
        short(&run.id),
        brief(&run.goal, 100)
    ));
    go_on(ctx, run, first, "Go on from the last recorded step?")
}

pub fn stop(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    if ctx.line.has("queue") {
        return queue::stop(term);
    }
    if ctx.line.has("checks") {
        let p = project::choose(ctx.line.get("project"))?;
        let (say, view) = worker::ask(Action::StopChecks { project: p.project })?;
        term.line(&say);
        term.view(&say, view);
        return Ok(0);
    }
    let run = pick(ctx, ctx.line.word(), "has no run that is going on.", &|r| {
        busy(r) || matches!(r.state, RunState::Working | RunState::Waiting)
    })?;
    if let Some(n) = ctx.line.number("model")? {
        let racer = racer(&run, n)?;
        let (_, one) = view(&racer.run)?;
        if matches!(one.state, RunState::Verified | RunState::Unverified) {
            return Err(Fail::new(format!("{} has already finished.", racer.by)));
        }
        worker::ask(Action::Halt { run: one.id })?;
        let (say, run) = view(&run.id)?;
        term.line(&format!(
            "{} is out of the race once its running step has ended.",
            racer.by
        ));
        return Ok(match report(term, &say, run) {
            // Waiting for the others is not for the owner to answer.
            3 => 0,
            code => code,
        });
    }
    let id = run.id;
    worker::ask(Action::Halt { run: id.clone() })?;
    let since = Instant::now();
    let (say, run) = loop {
        let (say, run) = view(&id)?;
        // Nobody follows a run that is still away after a stop was asked.
        let here = run.away.is_none();
        let going = here && busy(&run) || (here && run.halting && run.state == RunState::Working);
        if !going || since.elapsed() > Duration::from_secs(120) {
            break (say, run);
        }
        term.live("Waiting for the running step to end");
        thread::sleep(Duration::from_millis(500));
    };
    let ended = !busy(&run) && run.away.is_none();
    term.line(&say);
    if let Some(away) = &run.away {
        term.line(&format!("{} has not confirmed the stop.", away.name));
        next(term, &run);
    } else if !ended {
        term.line("Asked to stop. It has not ended yet.");
    }
    term.view(&say, View::Run { run: Box::new(run) });
    Ok(u8::from(!ended))
}

// ---- Reading.

pub fn ago(at: i64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = (now.as_secs() as i64 - at).max(0) as usize;
    match seconds {
        0..60 => "just now".into(),
        60..3600 => format!("{} ago", count(seconds / 60, "minute", "minutes")),
        3600..86400 => format!("{} ago", count(seconds / 3600, "hour", "hours")),
        _ => format!("{} ago", count(seconds / 86400, "day", "days")),
    }
}

fn mark(state: RunState) -> &'static str {
    match state {
        RunState::Verified => "✓",
        RunState::Unverified => "✗",
        RunState::Waiting | RunState::Stopped => "!",
        RunState::Working => "·",
    }
}

/// Runs of several projects, each with why it is here.
fn listed(term: &Term, hits: &[wb::Hit]) {
    for h in hits {
        let branch = if h.branch.is_empty() {
            String::new()
        } else {
            format!(" On branch {}.", h.branch)
        };
        term.mark(
            mark(h.run.state),
            &format!(
                "{}  {}, {}. {}: {}\n{}{branch}",
                short(&h.run.id),
                h.run.state.code(),
                ago(h.run.updated),
                h.name,
                brief(&h.run.goal, 60),
                h.why
            ),
        );
    }
}

pub fn find(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let text = ctx.line.words.join(" ");
    if text.trim().is_empty() {
        return Err(Fail::usage(
            "Say what to look for, such as: formation find negative amount",
        ));
    }
    let project = (ctx.line.get("project").map(Some).map(project::choose))
        .transpose()?
        .map(|p| p.project);
    let (say, view) = worker::ask(Action::Find { project, text })?;
    let View::Found { hits, .. } = &view else {
        return project::unexpected();
    };
    listed(term, hits);
    term.line(&say);
    if !hits.is_empty() {
        term.next("Read one with", "formation show RUN");
    }
    term.view(&say, view);
    Ok(0)
}

pub fn clean(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let always = ctx.line.has("always");
    let days = match ctx.line.word() {
        Some("off") if always => return Err(Fail::usage("Say off or --always, not both.")),
        Some("off") => {
            let (say, view) = worker::ask(Action::SetClean {
                days: 0,
                confirmed: true,
            })?;
            term.line("Nothing is removed by itself any more.");
            term.view(&say, view);
            return Ok(0);
        }
        Some(days) => days.parse().map_err(|_| {
            Fail::usage("Name an age in days, such as: formation clean 14. Or say off.")
        })?,
        None => wb::CLEAN_DAYS,
    };
    let (say, view) = worker::ask(Action::Clean {
        days,
        runs: vec![],
        confirmed: false,
    })?;
    let View::Found { hits, .. } = &view else {
        return project::unexpected();
    };
    listed(term, hits);
    term.line(&say);
    // Without a yes, a program gets the list and nothing goes.
    if hits.is_empty() && !always || term.json && !term.yes {
        term.view(&say, view);
        return Ok(0);
    }
    let these: Vec<String> = hits.iter().map(|h| h.run.id.clone()).collect();
    let now = match these.len() {
        0 => String::new(),
        n => format!(
            "Remove {} for good, with their private copies and results? ",
            count(n, "run", "runs")
        ),
    };
    let later = if always {
        format!(
            "{now}From now on, remove finished runs older than {} once a day without asking again?",
            count(days as usize, "day", "days")
        )
    } else {
        now
    };
    term.confirm(later.trim_end())?;
    if always {
        worker::ask(Action::SetClean {
            days,
            confirmed: true,
        })?;
        term.line("The rule is set. End it with 'formation clean off'.");
        if !queue::attended() {
            term.next(
                "It is followed while Formation works. Let it go on by itself with",
                "formation queue background on",
            );
        }
    }
    let (say, view) = if these.is_empty() {
        (say, view)
    } else {
        worker::ask(Action::Clean {
            days,
            runs: these,
            confirmed: true,
        })?
    };
    term.line(&say);
    term.view(&say, view);
    Ok(0)
}

pub fn usage(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let days = ctx.line.number("days")?.unwrap_or(30);
    let (say, view) = worker::ask(Action::Used { days })?;
    let View::Used { rows, .. } = &view else {
        return project::unexpected();
    };
    let sums = |u: &wb::Use| {
        let cost = match u.micros {
            0 => String::new(),
            n => format!(", {:.2} USD", n as f64 / 1e6),
        };
        format!(
            "{}, {} in, {} out{cost}",
            count(u.requests as usize, "request", "requests"),
            wb::tokens(u.input_tokens),
            wb::tokens(u.output_tokens)
        )
    };
    let projects = wb::sum_use(rows, |u| u.project);
    for (project, all) in &projects {
        term.heading(&format!("{}: {}", all.name, sums(all)));
        let own: Vec<_> = (rows.iter().filter(|u| u.project == *project))
            .cloned()
            .collect();
        for (by, u) in wb::sum_use(&own, |u| u.by.clone()) {
            term.mark("·", &format!("{by}: {}", sums(&u)));
        }
    }
    if !rows.is_empty() {
        term.heading("By day");
        let mut by_day = wb::sum_use(rows, |u| u.day.clone());
        by_day.sort_by(|a, b| b.0.cmp(&a.0));
        for (day, u) in by_day {
            term.mark("·", &format!("{day}: {}", sums(&u)));
        }
    }
    term.line(&say);
    term.view(&say, view);
    Ok(0)
}

pub fn overview(term: &Term, only: Option<i64>) -> Res<u8> {
    let (say, projects, unlinked) = project::linked()?;
    let shown = projects.clone();
    term.view(&say, View::Projects { projects, unlinked });
    if shown.is_empty() {
        term.line(&say);
        term.next("Begin with", "formation setup");
    }
    // A list that cannot be read is not worth failing for.
    let away = if term.json {
        vec![]
    } else {
        computers::all().unwrap_or_default()
    };
    for p in shown.iter().filter(|p| only.is_none_or(|o| o == p.project)) {
        let (say, runs) = runs_of(p.project)?;
        let place = |id: &str| {
            let on = away.iter().find(|m| m.runs.iter().any(|r| r == id));
            on.map_or(String::new(), |m| format!(" on {}", m.reach.name))
        };
        term.heading(&format!(
            "{} (project {}, {})",
            p.name,
            p.project,
            count(p.checks, "check", "checks")
        ));
        let most = if only.is_some() { 20 } else { 5 };
        for r in runs.iter().take(most) {
            term.mark(
                mark(r.state),
                &format!(
                    "{}  {}{}, {}. {}{}",
                    short(&r.id),
                    r.state.code(),
                    place(&r.id),
                    ago(r.updated),
                    brief(&r.goal, 60),
                    if r.simulated { " (simulated)" } else { "" }
                ),
            );
        }
        if runs.is_empty() {
            term.mark("·", "No runs yet.");
        } else if runs.len() > most {
            term.mark("·", &format!("{} more.", runs.len() - most));
        }
        term.view(
            &say,
            View::Runs {
                project: p.project,
                runs,
                late: vec![],
            },
        );
    }
    term.heading("Queue");
    queue::summary(term)?;
    Ok(0)
}

pub fn status(ctx: &Ctx) -> Res<u8> {
    if ctx.line.has("follow") {
        return follow(&ctx.term, latest(ctx)?);
    }
    if ctx.line.word().is_none() {
        let only = match ctx.line.get("project") {
            Some(name) => Some(project::choose(Some(name))?.project),
            None => None,
        };
        return overview(&ctx.term, only);
    }
    let (say, run) = view(&latest(ctx)?.id)?;
    report(&ctx.term, &say, run);
    Ok(0)
}

/// Each new step of a run and of the part it is on, until nothing moves it.
fn follow(term: &Term, mut first: RunView) -> Res<u8> {
    let id = first.id.clone();
    if let Some(away) = &first.away {
        term.line(&format!("Looking for it on {}.", away.name));
        let (say, now) = carry(
            term,
            Drive {
                first: vec![Action::FollowRun { run: id.clone() }],
                run: Some(id.clone()),
                team: None,
                again: false,
            },
        )?;
        // Whoever follows it already brings it back, and this shows it.
        if !now.away.as_ref().is_some_and(|a| a.note.is_empty()) {
            return Ok(report(term, &say, now));
        }
        first = now;
    }
    let mut seen = HashSet::<(String, i64)>::new();
    // A few earlier steps give the first new one something to follow.
    for run in [Some(&first), first.current.as_deref()]
        .into_iter()
        .flatten()
    {
        let old = run.journal.len().saturating_sub(3);
        seen.extend(run.journal[..old].iter().map(|s| (run.id.clone(), s.seq)));
    }
    let mut run = first;
    let mut quiet = 0;
    let mut doing = vec![String::new(); run.racers.len()];
    loop {
        for (i, r) in run.racers.iter().enumerate() {
            // A second heat has the same models.
            if doing.get(i) != Some(&r.doing) {
                term.mark("·", &format!("{} {}", r.by, r.doing));
            }
        }
        doing = run.racers.iter().map(|r| r.doing.clone()).collect();
        let mut news = vec![];
        for r in [Some(&run), run.current.as_deref()].into_iter().flatten() {
            for step in &r.journal {
                if seen.insert((r.id.clone(), step.seq)) {
                    news.push((step.at, r.id.clone(), step.clone()));
                }
            }
        }
        news.sort_by_key(|(at, _, _)| *at);
        for (_, run, step) in news {
            term.mark("·", &step.summary);
            term.event(&Event::Stage {
                v: wb::VERSION,
                run,
                stage: step.stage,
                say: step.summary,
            });
        }
        // Between two requests nobody holds the run for a moment.
        quiet = if busy(&run) { 0 } else { quiet + 1 };
        let over = matches!(
            run.state,
            RunState::Verified | RunState::Unverified | RunState::Stopped
        );
        let lost = run.away.as_ref().is_some_and(|a| !a.note.is_empty());
        if over && !busy(&run) || quiet > 3 || lost {
            break;
        }
        let at = front(&run);
        term.live(&if at.asking.is_empty() {
            format!("Formation is {}", at.stage.doing())
        } else {
            let verb = if at.asking.contains(" and ") {
                "are"
            } else {
                "is"
            };
            format!("{} {verb} answering", at.asking)
        });
        thread::sleep(Duration::from_secs(1));
        run = view(&id)?.1;
    }
    let (say, run) = view(&id)?;
    Ok(report(term, &say, run))
}

fn portions(term: &Term, run: &RunView) {
    for (i, p) in run.parts.iter().enumerate() {
        let mark = if p.done {
            "✓"
        } else if p.left.is_empty() {
            "·"
        } else {
            "✗"
        };
        let mut text = format!("{}  {}", i + 1, p.goal);
        for (what, more) in [
            ("Why: ", &p.why),
            ("Did: ", &p.summary),
            ("Left out: ", &p.left),
        ] {
            if !more.is_empty() {
                text.push_str(&format!("\n{what}{more}"));
            }
        }
        term.mark(mark, &text);
    }
    // Before the owner answers, the list is only in the request.
    if run.parts.is_empty()
        && let Some(Ask::Approve { parts, .. }) = run.ask.as_deref()
    {
        for (i, goal) in parts.iter().enumerate() {
            term.mark("·", &format!("{}  {goal}", i + 1));
        }
    }
}

/// Each model in a race, how far its change got and which one is kept.
fn racers(term: &Term, run: &RunView) {
    for (i, r) in run.racers.iter().enumerate() {
        let mark = match r.state {
            _ if r.kept => "✓",
            Some(RunState::Unverified) => "✗",
            _ => "·",
        };
        let mut text = format!("{}  {} {}", i + 1, r.by, r.doing);
        if r.stands() {
            text.push_str(&format!(
                "\n{} in {}",
                count(r.lines as usize, "changed line", "changed lines"),
                count(r.files as usize, "file", "files")
            ));
            if !r.accepted.is_empty() {
                text.push_str(&format!(", accepted by {}", r.accepted));
            }
            for (n, one, more) in [
                (
                    r.worse,
                    "check outside the criteria may be worse",
                    "checks outside the criteria may be worse",
                ),
                (
                    r.altered,
                    "earlier test file is rewritten",
                    "earlier test files are rewritten",
                ),
            ] {
                if n > 0 {
                    text.push_str(&format!("\n{}", count(n as usize, one, more)));
                }
            }
        }
        if !r.summary.is_empty() {
            text.push_str(&format!("\nDid: {}", r.summary));
        }
        if r.kept {
            text.push_str(&format!("\nKept: {}", r.why));
        }
        term.mark(mark, &text);
    }
}

fn racer(run: &RunView, number: u32) -> Res<&wb::Racer> {
    let found = (number as usize)
        .checked_sub(1)
        .and_then(|i| run.racers.get(i))
        .filter(|r| !r.run.is_empty());
    found.ok_or(Fail::new(
        "There is no such model in this race, or it has not started.",
    ))
}

fn table(term: &Term, run: &RunView) {
    let said = |o: Option<Outcome>| o.map_or("not run", Outcome::said);
    for row in &run.table {
        term.mark(
            if row.after == Some(Outcome::Passed) {
                "✓"
            } else {
                "✗"
            },
            &format!(
                "Check {}: {} before and {} after",
                row.check,
                said(row.before),
                said(row.after)
            ),
        );
    }
    for a in run.beside.iter().filter(|a| a.worse()) {
        term.mark(
            "!",
            &format!(
                "Check {} is outside the criteria and may be worse: {} before and {} after",
                a.check,
                a.before.said(),
                a.after.said()
            ),
        );
    }
    if !run.altered.is_empty() {
        term.mark(
            "!",
            &format!(
                "It removes or rewrites lines in tests you already had: {}",
                run.altered.join(", ")
            ),
        );
    }
    if !run.searching.is_empty() {
        term.mark(
            "!",
            &format!(
                "These tests search the code and do not run it: {}",
                run.searching.join(", ")
            ),
        );
    }
}

/// How each page looked before and after, in words.
fn sights(term: &Term, all: &[wb::Sight]) {
    for s in all {
        let mark = match (s.fault.is_empty(), s.state) {
            (false, _) => "✗",
            (true, wb::Seeing::Same) => "✓",
            (true, _) => "!",
        };
        let why = if s.fault.is_empty() { "" } else { "\n" };
        term.mark(mark, &format!("{}{why}{}", s.say, s.fault));
    }
}

/// Put the pictures of a run in a folder, without replacing anything there.
fn save_pictures(term: &Term, run: &RunView, sights: &[wb::Sight], to: &str) -> Res<u8> {
    let to = std::path::Path::new(to);
    std::fs::create_dir_all(to).map_err(|_| Fail::new("That folder could not be made."))?;
    let mut saved = 0;
    for s in sights {
        for (side, sha) in [("before", &s.before), ("after", &s.after)] {
            if sha.is_empty() {
                continue;
            }
            let answer = worker::ask(Action::Picture {
                space: run.space.clone(),
                sha256: sha.clone(),
            });
            let Ok((_, View::Picture { png, .. })) = answer else {
                term.mark(
                    "!",
                    &format!("The picture {side} of {} is not kept any more.", s.page),
                );
                continue;
            };
            let png = base64::engine::general_purpose::STANDARD
                .decode(png)
                .map_err(|_| Fail::new("A picture could not be read."))?;
            let name = format!("{}-{}-{}x{}-{side}.png", s.check, s.page, s.width, s.height);
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(to.join(&name))
                .map_err(|_| {
                    Fail::new(format!(
                        "{name} is there already, or cannot be written. Name an empty folder."
                    ))
                })?;
            std::io::Write::write_all(&mut file, &png)
                .map_err(|_| Fail::new("A picture could not be written."))?;
            saved += 1;
        }
    }
    if saved == 0 {
        return Err(Fail::new("This run holds no pictures."));
    }
    term.line(&format!(
        "Saved {} in {}.",
        count(saved, "picture", "pictures"),
        to.display()
    ));
    Ok(0)
}

/// What the owner can do with a run now.
fn next(term: &Term, run: &RunView) {
    let id = short(&run.id);
    if run.away.is_some() {
        term.next(
            "Follow it and bring it back with",
            &format!("formation status {id} --follow"),
        );
        term.next(
            "If that computer will not answer again, go on here with",
            &format!("formation take-back {id}"),
        );
        return;
    }
    if busy(run) {
        term.next("Follow it with", &format!("formation status {id} --follow"));
        return;
    }
    if run.resumes.is_some() {
        if !queue::attended() {
            term.next(
                "Nothing works through the queue now. Let it go on with",
                "formation queue background on",
            );
        }
        term.next("Ask again now with", &format!("formation resume {id}"));
        term.next("Or stop it with", &format!("formation stop {id}"));
        return;
    }
    if let Some(cut) = &run.unfinished {
        term.mark("!", &cut.said());
        term.next(
            "Finish it with",
            &format!("formation deliver {id} --branch {}", cut.branch),
        );
        term.next("Or take it back with", &format!("formation undo {id}"));
        return;
    }
    match (run.state, run.ask.as_deref(), &run.delivered) {
        (RunState::Verified, _, Some(_)) if run.pull.is_some() => {
            term.next(
                "See its checks and remarks with",
                &format!("formation pull-request {id}"),
            );
            term.next(
                "Answer them with a new change with",
                &format!("formation pull-request {id} --revise"),
            );
        }
        (RunState::Verified, _, Some(there)) => {
            if there.places.len() > 1 {
                term.mark("✓", &format!("The branch is in {}", there.whereabouts()));
            } else {
                term.next(
                    "Open a pull request on GitHub with",
                    &format!("formation pull-request {id}"),
                );
            }
            term.next(
                if there.places.len() > 1 {
                    "Merge it in each of them with"
                } else {
                    "Merge it yourself with"
                },
                &format!("git merge {}", there.branch),
            );
            term.next(
                "Or take the branch back with",
                &format!("formation undo {id}"),
            );
        }
        (RunState::Verified, _, None) => {
            term.next(
                "Read the change with",
                &format!("formation show {id} --patch"),
            );
            if run.policy.shift.is_some() && run.parts.iter().filter(|p| p.done).count() > 1 {
                term.next("Leave one out with", &format!("formation leave-out {id} N"));
            }
            if run.racers.iter().any(|r| r.stands() && !r.kept) {
                term.next(
                    "Read another model's change with",
                    &format!("formation show {id} --model N --patch"),
                );
                term.next("Keep that one with", &format!("formation keep {id} N"));
            }
            term.next(
                "Ask for something different with",
                &format!("formation revise --run {id} WHAT"),
            );
            term.next(
                "Put it on a branch with",
                &format!("formation deliver {id}"),
            );
        }
        (RunState::Waiting, Some(Ask::Approve { .. }), _) => {
            term.next("Start them with", &format!("formation parts {id} --start"));
            term.next(
                "Or change them with",
                &format!("formation parts {id} --set GOAL"),
            );
        }
        (RunState::Unverified, ..) => {
            term.next("See what was tried with", &format!("formation show {id}"));
        }
        _ => term.next("Go on with", &format!("formation resume {id}")),
    }
}

/// A run as it stands. Returns what its state means for the shell.
fn report(term: &Term, say: &str, run: RunView) -> u8 {
    let code = code(&run);
    if !term.json {
        term.line("");
        term.heading(&format!(
            "Run {}: {}",
            short(&run.id),
            brief(&run.goal, 100)
        ));
        portions(term, &run);
        racers(term, &run);
        table(term, &run);
        if let Some(earlier) = &run.revises {
            let from = short(&earlier.run);
            term.line(&match earlier.how {
                wb::From::Change => {
                    format!("It changes the finished result of run {from} and holds both.")
                }
                wb::From::Move => format!("It makes run {from}'s change again on a newer commit."),
                wb::From::Redo => format!("It does run {from}'s goal again on a newer commit."),
            });
        }
        term.line(say);
        next(term, &run);
    }
    term.view(say, View::Run { run: Box::new(run) });
    code
}

pub fn evidence(run: &str) -> Res<(String, wb::Bundle)> {
    match worker::ask(Action::Evidence { run: run.into() })? {
        (say, View::Evidence { bundle }) => Ok((say, *bundle)),
        _ => project::unexpected(),
    }
}

pub fn show(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let mut run = latest(ctx)?;
    if let Some(n) = ctx.line.number("part")? {
        let part = (n as usize).checked_sub(1).and_then(|i| run.parts.get(i));
        let part = part.filter(|p| !p.run.is_empty());
        let part = part.ok_or(Fail::new("There is no such part, or it has not started."))?;
        run = view(&part.run)?.1;
    }
    if let Some(n) = ctx.line.number("model")? {
        run = view(&racer(&run, n)?.run)?.1;
    }
    let (say, bundle) = evidence(&run.id)?;
    if let Some(to) = ctx.line.get("pictures") {
        return save_pictures(term, &run, &bundle.sights, to);
    }
    if term.json {
        term.view(
            &say,
            View::Evidence {
                bundle: Box::new(bundle),
            },
        );
        return Ok(0);
    }
    if ctx.line.has("patch") {
        if bundle.patch.is_empty() {
            return Err(Fail::new("This run holds no change."));
        }
        term.raw(&bundle.patch);
        return Ok(0);
    }
    term.heading(&format!("Run {}", bundle.run));
    term.line(&run.goal);
    for file in &run.policy.attached {
        term.mark("+", &format!("{}, {}", file.name, file.told()));
    }
    term.line(&format!(
        "{}, {}{}",
        bundle.state.code(),
        ago(run.updated),
        if bundle.simulated {
            ". Its replies are simulated"
        } else {
            ""
        }
    ));
    for rule in &run.rules {
        term.mark(
            "·",
            &format!(
                "Follows {}{}",
                rule.path,
                if rule.changed {
                    ", in the words you approved before it changed"
                } else {
                    ""
                }
            ),
        );
    }
    if let Some(origin) = &run.origin {
        term.line(&format!("From {}: {}", origin.say(), origin.url()));
    }
    if let Some(earlier) = &run.revises {
        let from = short(&earlier.run);
        term.heading(&match earlier.how {
            wb::From::Change => format!("Changes run {from}"),
            wb::From::Move => format!("Brings run {from} up to date"),
            wb::From::Redo => format!("Does run {from} again"),
        });
        for goal in &earlier.goals {
            term.mark("·", goal);
        }
    }
    if !run.parts.is_empty() {
        term.heading("Parts");
        portions(term, &run);
    }
    if !run.racers.is_empty() {
        term.heading("Models");
        racers(term, &run);
    }
    if let Some(criteria) = &bundle.criteria {
        term.heading("What success means");
        term.line(&format!("  {}", criteria.statement.replace('\n', "\n  ")));
    }
    if !run.table.is_empty() {
        term.heading("Checks");
        table(term, &run);
        let mut places: Vec<&str> = vec![];
        for r in bundle.results.iter().filter(|r| !r.place.is_empty()) {
            if !places.contains(&r.place.as_str()) {
                places.push(&r.place);
            }
        }
        if !places.is_empty() {
            term.mark(
                "·",
                &format!(
                    "Some of these ran on {}, and are that computer's word.",
                    places.join(" and ")
                ),
            );
        }
    }
    if !bundle.sights.is_empty() {
        term.heading("Pages before and after");
        sights(term, &bundle.sights);
        term.next(
            "Save the pictures with",
            &format!("formation show {} --pictures FOLDER", short(&run.id)),
        );
    }
    if !bundle.attempts.is_empty() {
        term.heading("Changes tried");
        for a in &bundle.attempts {
            let (mark, state) = match a.standing {
                wb::Standing::Verified => ("✓", "verified"),
                wb::Standing::Refused => ("✗", "refused"),
                wb::Standing::Failed => ("✗", "failed"),
                wb::Standing::Rejected => ("✗", "rejected"),
            };
            term.mark(
                mark,
                &format!(
                    "{}, {state}, by {}. {}\n{}",
                    a.attempt, a.by, a.summary, a.reason
                ),
            );
        }
    }
    if !bundle.opinions.is_empty() {
        term.heading("Reviews");
        for o in &bundle.opinions {
            let (mark, verdict) = match o.verdict {
                wb::Verdict::Accept => ("✓", "accepted"),
                wb::Verdict::Reject => ("✗", "rejected"),
            };
            term.mark(
                mark,
                &format!(
                    "{} {verdict} change {}\n{}",
                    o.by,
                    o.attempt,
                    o.findings.join("\n")
                ),
            );
        }
    }
    let mut asked: Vec<&wb::Exchange> = bundle.exchanges.iter().collect();
    let mut pieces = vec![];
    for p in run.parts.iter().filter(|p| !p.run.is_empty()) {
        for id in p.failed.iter().chain([&p.run]) {
            pieces.push(evidence(id)?.1);
        }
    }
    for r in run.racers.iter().filter(|r| !r.run.is_empty()) {
        pieces.push(evidence(&r.run)?.1);
    }
    asked.extend(pieces.iter().flat_map(|b| &b.exchanges));
    requests(term, &asked);
    if !bundle.files.is_empty() {
        term.heading("Files");
        for f in &bundle.files {
            term.mark(&f.status, &f.path);
        }
    }
    if bundle.moved == Some(true) && run.delivered.is_none() {
        term.mark("!", "Your repository has moved on since this run started.");
        if run.state == RunState::Verified && run.whole.is_none() {
            term.next(
                "Bring it up to date with",
                &format!("formation refresh {}", short(&run.id)),
            );
        }
    }
    if ctx.line.has("journal") {
        term.heading("Journal");
        for step in &bundle.journal {
            term.mark("·", &format!("{}  {}", step.stage.code(), step.summary));
        }
    }
    term.line("");
    next(term, &run);
    Ok(0)
}

/// Requests and what they came to, for each model.
fn requests(term: &Term, asked: &[&wb::Exchange]) {
    let sent: Vec<_> = asked.iter().filter(|e| e.sent).collect();
    if sent.is_empty() {
        return;
    }
    term.heading("Requests");
    let mut names: Vec<&str> = vec![];
    for e in &sent {
        if !names.contains(&e.by.as_str()) {
            names.push(&e.by);
        }
    }
    for name in names {
        let mine: Vec<_> = sent.iter().filter(|e| e.by == name).collect();
        let sum = |of: &dyn Fn(&wb::Exchange) -> Option<u64>| -> u64 {
            mine.iter().filter_map(|e| of(e)).sum()
        };
        let mut text = format!(
            "{name}: {}, {} input and {} output tokens",
            count(mine.len(), "request", "requests"),
            sum(&|e| e.input_tokens),
            sum(&|e| e.output_tokens)
        );
        let unknown = mine.iter().filter(|e| e.output_tokens.is_none()).count();
        if unknown > 0 {
            text.push_str(&format!(
                ". The use of {} is not known",
                count(unknown, "request", "requests")
            ));
        }
        let mut files: Vec<&str> = vec![];
        for name in mine.iter().flat_map(|e| &e.attached) {
            if !files.contains(&name.as_str()) {
                files.push(name);
            }
        }
        if !files.is_empty() {
            text.push_str(&format!("\nWent along: {}", files.join(", ")));
        }
        for (what, of) in [("Cost", 0), ("Still held", 1)] {
            let all: Vec<_> = mine
                .iter()
                .filter_map(|e| {
                    if of == 0 {
                        e.cost.as_deref()
                    } else {
                        e.held.as_deref()
                    }
                })
                .map(|c| format!("${c}"))
                .collect();
            if !all.is_empty() {
                text.push_str(&format!("\n{what}: {}", all.join(" + ")));
            }
        }
        term.mark("·", &text);
    }
}

// ---- Deciding.

pub fn leave_out(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    // A run's name has at least 4 characters and a number at most 2.
    let (word, rest) = match ctx.line.words.split_first() {
        Some((w, rest)) if w.len() >= 4 => (Some(w.as_str()), rest),
        _ => (None, &ctx.line.words[..]),
    };
    let numbers: Result<Vec<u32>, _> = rest.iter().map(|n| n.parse()).collect();
    let numbers = numbers.ok().filter(|n| !n.is_empty());
    let numbers = numbers.ok_or(Fail::usage(
        "Name the improvements by number, such as: formation leave-out 2",
    ))?;
    let run = pick(
        ctx,
        word,
        "has no finished shift to leave something out of.",
        &|r| r.state == RunState::Verified && r.policy.shift.is_some() && r.delivered.is_none(),
    )?;
    for n in &numbers {
        let part = (*n as usize).checked_sub(1).and_then(|i| run.parts.get(i));
        let part = part.filter(|p| p.done);
        let part = part.ok_or(Fail::new(format!("The result holds no improvement {n}.")))?;
        term.mark("✗", &format!("{n}  {}", part.goal));
    }
    term.confirm(
        "Leave that out for good? Formation checks the others again without it and asks no model.",
    )?;
    drive(
        term,
        Drive {
            first: vec![Action::LeaveOut {
                run: run.id.clone(),
                numbers,
                confirmed: true,
            }],
            run: Some(run.id),
            team: None,
            again: false,
        },
    )
}

/// Keep another change of a race than the one Formation kept.
pub fn keep(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let (word, number) = match &ctx.line.words[..] {
        [n] => (None, n),
        [word, n] => (Some(word.as_str()), n),
        _ => (None, &String::new()),
    };
    let number: u32 = number.parse().map_err(|_| {
        Fail::usage("Name the model by its number in the race, such as: formation keep 2")
    })?;
    let run = pick(
        ctx,
        word,
        "has no race whose change could be chosen.",
        &|r| r.racers.iter().any(|one| one.stands() && !one.kept) && r.delivered.is_none(),
    )?;
    let chosen = racer(&run, number)?;
    if !chosen.stands() {
        return Err(Fail::new(format!(
            "{} {}. Only a change that passed can be kept.",
            chosen.by,
            chosen.doing.trim_end_matches('.')
        )));
    }
    racers(term, &run);
    let others = run.state != RunState::Verified;
    term.confirm(&format!(
        "Keep the change by {}?{}",
        chosen.by,
        if others {
            " This ends the race for the models that are still working."
        } else {
            " You can change your mind until it is on a branch."
        }
    ))?;
    drive(
        term,
        Drive {
            first: vec![Action::Keep {
                run: run.id.clone(),
                number,
                confirmed: true,
            }],
            run: Some(run.id),
            team: None,
            again: false,
        },
    )
}

pub fn deliver(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let run = pick(
        ctx,
        ctx.line.word(),
        "has no verified change that is not on a branch.",
        &|r| r.state == RunState::Verified && r.delivered.is_none(),
    )?;
    if run.state != RunState::Verified {
        return Err(Fail::new("Only a verified change can be put on a branch."));
    }
    if let Some(there) = &run.delivered {
        return Err(Fail::new(format!(
            "This change is already on branch {}.",
            there.branch
        )));
    }
    let branch = ctx.line.get("branch").unwrap_or_default().to_owned();
    if !branch.is_empty() && !wb::valid_branch(&branch) {
        return Err(Fail::usage(
            "Name the branch with letters, digits, dots, dashes and slashes.",
        ));
    }
    term.heading(&format!(
        "Run {}: {}",
        short(&run.id),
        brief(&run.goal, 100)
    ));
    portions(term, &run);
    racers(term, &run);
    table(term, &run);
    term.confirm(&format!(
        "Add branch {} to {}?{} Your files, current branch and other branches stay as they are, and nothing is pushed.",
        if branch.is_empty() { &run.branch } else { &branch },
        run.target(),
        wb::all_or_none(run.lands.len())
    ))?;
    settled(
        term,
        Action::Deliver {
            run: run.id,
            branch,
            confirmed: true,
        },
    )
}

/// Open a pull request from a result, see how it stands, or answer what was
/// said there.
pub fn pull_request(ctx: &Ctx) -> Res<u8> {
    let (term, line) = (&ctx.term, &ctx.line);
    let revise = line.has("revise");
    let run = if revise || line.has("status") {
        pick(ctx, line.word(), "has no pull request.", &|r| {
            r.pull.is_some()
        })?
    } else {
        pick(ctx, line.word(), "has no verified change.", &|r| {
            r.state == RunState::Verified
        })?
    };
    if revise || run.pull.is_some() {
        return stands(ctx, run, revise);
    }
    let ask = |seal: String| Action::PullRequest {
        run: run.id.clone(),
        base: line.get("base").unwrap_or_default().to_owned(),
        draft: line.has("draft"),
        confirmed: !seal.is_empty(),
        seal,
    };
    let (say, view) = worker::ask(ask(String::new()))?;
    let View::PullOffer { offer } = view else {
        return project::unexpected();
    };
    term.heading(&match offer.updates {
        Some(n) => format!("Move pull request {n} of {} on", offer.repository),
        None => format!("Pull request to {}", offer.repository),
    });
    term.line(&format!(
        "  {} on branch {}, to merge into {}",
        count(offer.commits, "commit", "commits"),
        offer.branch,
        offer.base
    ));
    if offer.updates.is_none() {
        term.line(&format!("  Title: {}\n", offer.title));
        term.line(&offer.body);
    }
    if term.json && !term.yes {
        term.view(&say, View::PullOffer { offer });
        return Ok(0);
    }
    term.confirm(&format!(
        "Send this to GitHub with the account that gh is signed in to? {} Your project's own Git hooks do not run.",
        if offer.public {
            "The repository is public, so anyone can read the change."
        } else {
            "People with access to the repository can read the change."
        }
    ))?;
    let (say, view) = worker::ask(ask(offer.seal))?;
    let View::Run { run } = view else {
        return project::unexpected();
    };
    if let Some(step) = run.journal.last() {
        term.line(&step.summary);
    }
    if let Some(pull) = &run.pull {
        term.line(&pull.url);
    }
    next(term, &run);
    term.view(&say, View::Run { run });
    Ok(0)
}

fn stands(ctx: &Ctx, run: RunView, revise: bool) -> Res<u8> {
    let term = &ctx.term;
    let (say, view) = worker::ask(Action::PullStatus {
        run: run.id.clone(),
    })?;
    let View::Pull { status } = view else {
        return project::unexpected();
    };
    term.heading(&say);
    term.line(&format!("  {}", status.pull.url));
    if status.moved {
        term.mark("!", "It holds commits that Formation did not put there.");
    }
    for check in &status.checks {
        let mark = match check.result {
            wb::PullResult::Passed => "✓",
            wb::PullResult::Failed => "✗",
            wb::PullResult::Running => "…",
        };
        term.mark(mark, &check.name);
    }
    for r in &status.remarks {
        let place = if r.place.is_empty() {
            String::new()
        } else {
            format!(" on {}", r.place)
        };
        let outside = if r.inside { "" } else { ", from outside" };
        term.line(&format!("\n  {} {}{place}{outside}", r.by, r.verdict));
        if !r.text.is_empty() {
            term.line(&format!("    {}", r.text.replace('\n', "\n    ")));
        }
    }
    if !revise {
        let failed = status
            .checks
            .iter()
            .any(|c| c.result == wb::PullResult::Failed);
        if status.note.is_some() {
            term.next(
                "Answer with a new change with",
                &format!("formation pull-request {} --revise", short(&run.id)),
            );
        }
        term.view(&say, View::Pull { status });
        return Ok(if failed { 3 } else { 0 });
    }
    if !matches!(status.state, wb::PullState::Open | wb::PullState::Draft) {
        return Err(Fail::new("That pull request is no longer open."));
    }
    let note = status.note.ok_or(Fail::new(
        "Nobody who belongs to the repository has said anything new there, and no check failed. To change something else, use formation revise.",
    ))?;
    term.line("");
    term.heading("This is what the model gets");
    term.line(&note);
    change(ctx, run, note, vec![])
}

/// Do one thing to a run and show how it stands.
pub fn settled(term: &Term, action: Action) -> Res<u8> {
    let (say, view) = worker::ask(action)?;
    let View::Run { run } = view else {
        return project::unexpected();
    };
    if let Some(step) = run.journal.last() {
        term.line(&step.summary);
    }
    next(term, &run);
    term.view(&say, View::Run { run });
    Ok(0)
}

pub fn undo(ctx: &Ctx) -> Res<u8> {
    let run = pick(ctx, ctx.line.word(), "has no change on a branch.", &|r| {
        r.placed().is_some()
    })?;
    let there = run
        .placed()
        .ok_or(Fail::new("This change is not on a branch."))?;
    ctx.term.heading(&format!(
        "Run {}: {}",
        short(&run.id),
        brief(&run.goal, 100)
    ));
    ctx.term.confirm(&format!(
        "Remove branch {there} from {}? The change is kept, so you can deliver it again.",
        run.target()
    ))?;
    settled(
        &ctx.term,
        Action::Undeliver {
            run: run.id,
            confirmed: true,
        },
    )
}

pub fn remove(ctx: &Ctx) -> Res<u8> {
    let word = ctx.line.word().ok_or(Fail::usage(
        "Name the run to remove. 'formation status' lists them.",
    ))?;
    let run = view(&named(word)?)?.1;
    ctx.term.heading(&format!(
        "Run {}: {}",
        short(&run.id),
        brief(&run.goal, 100)
    ));
    let kept = if run.state == RunState::Verified && run.delivered.is_none() {
        " Its verified change is on no branch and would be lost."
    } else {
        ""
    };
    ctx.term.confirm(&format!(
        "Remove this run, its private copy and its results for good?{kept}"
    ))?;
    let (say, view) = worker::ask(Action::Discard {
        run: run.id,
        confirmed: true,
    })?;
    ctx.term.line(&say);
    ctx.term.view(&say, view);
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(text: &str) -> Advisor {
        advisor(text).unwrap()
    }

    #[test]
    fn nobody_is_asked_for_money_unless_named() {
        let fill = |answers: Option<&str>, reviews: Option<Option<&str>>, ready| {
            Team::fill(
                answers.map(named),
                reviews.map(|r| r.map(named)),
                ready,
                None,
            )
            .map(|t| {
                let reviews = t.reviews.map(|r| r.label());
                (t.answers.label(), reviews.unwrap_or_default())
            })
            .map_err(|e| e.code)
        };
        let pair = |a: &str, b: &str| Ok((a.to_owned(), b.to_owned()));
        assert_eq!(
            fill(None, None, (true, true, false)),
            pair(
                "Claude Code claude-sonnet-5-6",
                "Claude Code claude-haiku-5-5"
            )
        );
        assert_eq!(fill(None, None, (false, true, false)), pair("Codex", ""));
        assert_eq!(fill(None, None, (false, false, false)), Err(1));
        // A model on this computer only stands in where nobody is connected.
        assert_eq!(fill(None, None, (false, false, true)), pair("Ollama", ""));
        assert_eq!(fill(None, None, (false, true, true)), pair("Codex", ""));
        assert_eq!(
            fill(
                Some("ollama:coder:7b"),
                Some(Some("ollama:other:7b")),
                (false, false, true)
            ),
            pair("Ollama coder:7b", "Ollama other:7b")
        );
        assert_eq!(
            fill(Some("openai-api:gpt-6-luna"), None, (false, false, false)),
            pair("OpenAI API gpt-6-luna", "")
        );
        assert_eq!(
            fill(Some("claude:claude-haiku-5-5"), None, (true, false, false)),
            pair(
                "Claude Code claude-haiku-5-5",
                "Claude Code claude-sonnet-5-6"
            )
        );
        // The client's own default could be any of its models.
        assert_eq!(
            fill(Some("claude"), None, (true, false, false)),
            pair("Claude Code", "")
        );
        assert_eq!(
            fill(Some("claude"), None, (true, true, false)),
            pair("Claude Code", "Codex")
        );
        assert_eq!(
            fill(Some("claude"), Some(Some("claude")), (true, true, false)),
            Err(2)
        );
        assert_eq!(
            fill(Some("claude"), Some(None), (true, true, false)),
            pair("Claude Code", "")
        );
        // A waiting review names its author, who may be somebody else.
        let team = Team::fill(
            None,
            None,
            (true, false, false),
            Some("Claude Code claude-haiku-5-5"),
        );
        assert!(team.ok().unwrap().reviews.is_none());
    }

    #[test]
    fn an_automatic_choice_names_every_paid_route_it_may_take() {
        let auto = named("auto");
        let mut policy = wb::Policy::default();
        assert_eq!(policy.reach(&auto), std::slice::from_ref(&auto));
        policy.choosing.among = vec![Client::Claude, Client::OpenaiApi];
        let names = policy.reach(&auto);
        assert!(names.iter().any(|a| a.client.metered().is_some()));
        assert_eq!(policy.reach(&named("codex")), [named("codex")]);
    }

    #[test]
    fn advisors_are_named_by_client_and_model() {
        assert_eq!(
            named("claude:claude-opus-5-6").label(),
            "Claude Code claude-opus-5-6"
        );
        assert_eq!(named("auto").client, Client::Auto);
        for bad in [
            "gpt",
            "auto:claude-opus-5-6",
            "auto:",
            "openai-api",
            "claude:a b",
            "",
            "anthropic-api:",
        ] {
            assert_eq!(advisor(bad).err().map(|e| e.code), Some(2), "{bad}");
        }
    }
}
