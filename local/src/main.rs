//! A fresh process owns one operation. The main thread is the sole SQLite writer.
mod advise;
mod api;
mod archive_check;
mod attempts;
mod backup;
#[path = "../workbench.rs"]
mod bench;
mod blind;
mod budget;
mod claude;
mod cleanup;
mod cloud;
mod comparisons;
#[path = "../interaction.rs"]
mod control;
#[path = "../control_socket.rs"]
mod control_socket;
mod decisions;
mod develop;
#[path = "../cloud.rs"]
mod environment;
mod followup;
mod interaction;
mod learning;
mod live;
mod local_queue;
mod meter;
mod native;
mod ollama;
#[path = "../protocol.rs"]
mod protocol;
mod report;
mod route_notes;
mod routing;
mod scores;
mod snapshot;
mod store;
mod stream;
mod subscriptions;
mod support;
mod synthesis;
mod tools;
mod workbench;

use ollama::Ollama;
use protocol::{Command, Event, Model, Request, StopLane, Turn};
use std::{
    io::{self, BufRead, Read, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};
use store::Store;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn emit(event: Event) -> Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &event)?;
    out.write_all(b"\n")?;
    out.flush()?;
    Ok(())
}

const HELP: &str = "Usage: formation-local OPTION
  --workbench            Answer one workbench request read from stdin.
  --support [FILE.json]  Print a support summary, or save it to FILE.json.
  --backup FILE          Save a verified copy of your chat database to FILE.
  --restore FILE         Restore a backup into an empty profile.
  --help, -h             Show this list.
  --version, -V          Show the version.
";

fn run() -> Result<()> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args == ["--help"] || args == ["-h"] {
        io::stdout().lock().write_all(HELP.as_bytes())?;
        return Ok(());
    }
    if args == ["--version"] || args == ["-V"] {
        writeln!(
            io::stdout(),
            "formation-local {}",
            env!("CARGO_PKG_VERSION")
        )?;
        return Ok(());
    }
    if args == ["--interaction"] {
        // Descriptor 1 is an input-only adapter channel here. Never emit a
        // general worker error (or any other data) to that descriptor.
        if interaction::serve().is_err() {
            std::process::exit(1);
        }
        return Ok(());
    }
    if args == ["--workbench"] {
        return workbench::run();
    }
    if args.first().is_some_and(|arg| {
        arg.to_str()
            .is_some_and(|a| matches!(a, "--remote-host" | "--remote-keep" | "--remote-drive"))
    }) {
        return workbench::remote(&args);
    }
    if let [flag, dir] = &args[..]
        && flag == "--workbench-guard"
    {
        return workbench::guard(dir);
    }
    if let [flag, name] = &args[..]
        && flag == "--agent-sign-in"
    {
        return workbench::sign_in(name);
    }
    if args == ["--mac-lab"] || args == ["--grok-status"] {
        return cloud::run(args[0] == "--grok-status");
    }
    if args.first().is_some_and(|arg| arg == "--simulate-quote") {
        if args.len() != 1 {
            return Err("Use --simulate-quote with one synthetic example on stdin".into());
        }
        return budget::quote::run();
    }
    if args.first().is_some_and(|arg| arg == "--support") {
        if args.len() > 2 {
            return Err("Use --support [FILE.json]".into());
        }
        return support::run(args.get(1).map(std::path::Path::new));
    }
    if args
        .first()
        .is_some_and(|arg| arg == "--backup" || arg == "--restore")
    {
        return backup::run(&args);
    }
    if !args.is_empty() {
        return Err("Unknown option. Run formation-local --help.".into());
    }
    let mut line = String::new();
    io::stdin().lock().take(1048577).read_line(&mut line)?;
    if line.len() > 1048576 {
        return Err("Request too large".into());
    }
    let req: Request = serde_json::from_str(&line).map_err(|_| "Invalid local request")?;
    let tracked = req.command.inference();
    let valid_id = req.request_id.as_ref().is_some_and(|s| {
        (16..=64).contains(&s.len())
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
    });
    if !matches!((req.v,req.request_id.is_some()), (1,false) | (2,true) if req.v==1 || (tracked && valid_id))
        || (req.v == 1
            && matches!(
                req.command,
                Command::FollowUp(_)
                    | Command::AskSubscriptions { .. }
                    | Command::RunRole { .. }
                    | Command::Source { proof: Some(_), .. }
            ))
    {
        return Err("Unsupported local protocol version".into());
    }
    if matches!(req.command, Command::Models) {
        return emit(Event::Models {
            models: Ollama::loopback().models()?,
        });
    }
    if let Command::CheckUsage {
        codex,
        claude,
        gemini,
    } = req.command
    {
        Store::private_root()?;
        return live::check_usage(codex, claude, gemini);
    }
    let mut db = Store::open()?;
    let active = db.active()?;
    let intent = store::Intent {
        route: route_notes::validate(&req)?,
        serial: match &req.command {
            Command::Compare { serial, .. } => *serial,
            Command::Source { selection, .. } => selection.serial,
            _ => false,
        },
        task: match &req.command {
            Command::Send { task, .. } | Command::Ask { task, .. } => *task,
            Command::RunRole { delivery } => {
                Some(protocol::TaskKind::detect(&delivery.draft.brief.objective))
            }
            Command::Source { selection, .. } => {
                Some(protocol::TaskKind::detect(&selection.prompt))
            }
            _ => None,
        },
        key: if tracked {
            req.request_id.map_or_else(protocol::nonce, Ok)?
        } else {
            String::new()
        },
        hash: if tracked {
            snapshot::hash(&serde_json::to_vec(&req.command)?)
        } else {
            String::new()
        },
    };
    if tracked && let Some(receipt) = db.replay(&intent)? {
        return emit(receipt);
    }
    let selected = match req.command {
        Command::Models | Command::CheckUsage { .. } => unreachable!(),
        Command::Develop { request } => {
            return emit(Event::Development {
                view: Box::new(develop::handle(&mut db, *request)?),
            });
        }
        Command::RunRole { delivery } => return develop::run(&mut db, *delivery, &intent),
        Command::PreviewCleanup { project, scope } => {
            return emit(Event::CleanupPlanned {
                plan: Box::new(db.preview_cleanup(project, scope)?),
            });
        }
        Command::ApplyCleanup {
            ticket,
            confirmation,
        } => {
            emit(db.apply_cleanup(ticket, &confirmation)?)?;
            None
        }
        Command::ReplayHistory { project } => {
            if project != active {
                return Err("Select the active project.".into());
            }
            return emit(Event::ReplayReady {
                report: Box::new(learning::local::replay::inspect(&db.db, project)?),
            });
        }
        Command::Scores {
            project,
            task,
            period,
        } => {
            if project != active {
                return Err("The selected project changed".into());
            }
            return emit(Event::Scores {
                report: Box::new(db.scores(project, task, period)?),
            });
        }
        Command::Rate {
            project,
            id,
            turn,
            revision,
            preference,
        } => {
            if project != active {
                return Err("The selected project changed".into());
            }
            let rating = db.rate(project, id, turn, revision, preference)?;
            return emit(Event::Rated { id, rating });
        }
        Command::RecommendRoute {
            project,
            model,
            enabled,
            task,
            mode,
            gemini,
        } => {
            let gemini = gemini.as_deref().unwrap_or(protocol::GEMINI_MODELS[1]);
            let preview = advise::check(&db, project, task, mode, enabled, Some(&model), gemini)?;
            return emit(Event::RouteRecommended { preview });
        }
        Command::Subscriptions => return emit(native::settings(&mut db.db, None)?),
        Command::SetSubscriptions {
            revision,
            settings,
            clear_blocks,
        } => {
            return emit(native::settings(
                &mut db.db,
                Some((revision, settings, clear_blocks)),
            )?);
        }
        Command::CompareAttempts { project, id, turns } => {
            if project != active {
                return Err("The selected project changed".into());
            }
            return emit(db.compare_attempts(id, turns)?);
        }
        Command::FollowUp(request) => return db.follow(request, &intent),
        Command::RetryLive {
            project,
            id,
            turn,
            included_only_confirmed,
        } => {
            if project != active || !included_only_confirmed {
                return Err("Confirm this single retry in the selected project first.".into());
            }
            return live::retry(&mut db, project, id, turn, &intent);
        }
        Command::Ask {
            task: _,
            route: _,
            project,
            model,
            prompt,
            codex,
            claude,
            gemini,
            included_only_confirmed,
        } => {
            if project != active || !included_only_confirmed {
                return Err("Confirm subscription-only use in the selected project first.".into());
            }
            return live::ask(
                &mut db,
                project,
                Some(model),
                prompt,
                [codex, claude],
                gemini,
                &intent,
            );
        }
        Command::AskSubscriptions {
            project,
            prompt,
            codex,
            claude,
            gemini,
            included_only_confirmed,
        } => {
            if project != active || !included_only_confirmed {
                return Err("Confirm subscription-only use in the selected project first.".into());
            }
            return live::ask(
                &mut db,
                project,
                None,
                prompt,
                [codex, claude],
                gemini,
                &intent,
            );
        }
        Command::ComparisonChoices { project } => {
            return emit(Event::ComparisonChoices {
                choices: db.choices(project)?,
            });
        }
        Command::CompareRoles {
            project,
            turns,
            ticket,
            accept_different,
        } => Some(develop::compare_roles(
            &mut db,
            project,
            &turns,
            ticket,
            accept_different,
        )?),
        Command::SaveComparison {
            project,
            turns,
            allow_different_prompts,
        } => Some(db.save_comparison(project, turns, allow_different_prompts)?),
        Command::CheckClaude => {
            claude::check()?;
            return emit(Event::ClaudeStatus);
        }
        Command::CheckCodex => return emit(subscriptions::check_codex()?),
        Command::Limits { project } => return emit(budget::limits(&mut db.db, project, None)?),
        Command::SetLimits {
            project,
            revision,
            caps,
        } => return emit(budget::limits(&mut db.db, project, Some((revision, caps)))?),
        Command::PreviewCost {
            project,
            revision,
            lanes,
        } => return emit(budget::preview(&mut db.db, project, revision, lanes)?),
        Command::History { id } => id,
        Command::BlindReview {
            project,
            id,
            turns,
            reviewers,
            combiner,
            included_only_confirmed,
        } => {
            if active != project || !included_only_confirmed {
                return Err(
                    "Confirm included usage and paid extras off for all selected reviewers".into(),
                );
            }
            db.blind_review(id, turns, reviewers, combiner)?;
            Some(id)
        }
        Command::ResolveReview {
            project,
            id,
            turns,
            synthesis,
            reviewer,
            reply,
            included_only_confirmed,
        } => {
            if active != project || !included_only_confirmed {
                return Err("Confirm included usage and paid extras off for this follow-up".into());
            }
            db.resolve_review(id, turns, synthesis, reviewer, reply)?;
            Some(id)
        }
        Command::Synthesize {
            project,
            id,
            turns,
            reviewer,
            model,
            included_only_confirmed,
        } => {
            if active != project || !included_only_confirmed {
                return Err("Confirm included usage and paid extras off in this project".into());
            }
            db.synthesize(id, turns, reviewer, &model)?;
            Some(id)
        }
        Command::DiscardSynthesis {
            project,
            id,
            synthesis,
        } => {
            if active != project {
                return Err("The selected project changed".into());
            }
            db.discard_synthesis(id, synthesis)?;
            Some(id)
        }
        Command::ApproveSynthesis {
            project,
            id,
            synthesis,
            decision,
        } => {
            if active != project {
                return Err("The selected project changed".into());
            }
            db.save_decision(id, decision, Some(synthesis))?;
            Some(id)
        }
        Command::SaveDeliberation { project, id, notes } => {
            if project != active {
                return Err("The selected project changed".into());
            }
            db.save_deliberation(id, notes)?;
            Some(id)
        }
        Command::SaveDecision { id, decision } => {
            db.save_decision(id, decision, None)?;
            Some(id)
        }
        Command::DeleteDecision { id, revision } => {
            db.delete_decision(id, revision)?;
            Some(id)
        }
        Command::PreviewReport { options } => {
            return emit(Event::ReportReady {
                preview: Box::new(db.preview_report(options)?),
            });
        }
        Command::SaveReport { ticket, filename } => {
            return emit(Event::Exported {
                path: db.save_report(ticket, &filename)?,
            });
        }
        Command::ExportDecision {
            id,
            revision,
            format,
        } => {
            return emit(Event::Exported {
                path: db.export_decision(id, revision, format)?,
            });
        }
        Command::ImportAnswer { id, turn, source } => Some(db.import_answer(id, turn, source)?),

        Command::Search { query } => return emit(db.history(None, &query)?),
        Command::Delete { id } => {
            db.delete(id)?;
            None
        }
        Command::Rename { id, title } => {
            db.rename(id, &title)?;
            Some(id)
        }
        Command::Source { selection, proof } => {
            if selection.project != active {
                return Err("Select the current project".into());
            }
            if selection.serial && selection.second.is_none() {
                return Err("One at a time requires two local models.".into());
            }
            if let Some(second) = &selection.second
                && (second.name == selection.model.name || second.digest == selection.model.digest)
            {
                return Err("Choose two distinct local models".into());
            }
            let prior = if let Some(id) = selection.id {
                let t = db.thread(id)?;
                if t.unified()
                    || t.imported.is_some()
                    || t.second != selection.second
                    || t.model != selection.model
                {
                    return Err(
                        "Choose the original model or pair for this local conversation".into(),
                    );
                }
                db.turns(id)?
            } else {
                vec![]
            };
            let frozen = snapshot::freeze(&selection, prior, snapshot::revision(&db.db)?)?;
            let Some(proof) = proof else {
                return emit(Event::Snapshot {
                    selection,
                    snapshot: Box::new(frozen),
                });
            };
            if proof != frozen.proof {
                return Err("Source or conversation changed. Preview again.".into());
            }
            let mut routes = vec![(0, selection.model)];
            if let Some(second) = selection.second {
                routes.push((1, second));
            }
            let spans: Vec<_> = frozen.span.into_iter().chain(frozen.additional).collect();
            return dispatch(
                &mut db,
                selection.id,
                None,
                routes,
                frozen.prompt,
                intent,
                Some(&spans),
            );
        }
        Command::Send {
            task: _,
            route: _,
            project,
            id,
            lane,
            model,
            prompt,
        } => {
            if project.is_some_and(|p| p != active) || lane > 1 || (id.is_none() && lane != 0) {
                return Err("Select the project and model again".into());
            }
            return dispatch(
                &mut db,
                id,
                None,
                vec![(lane, model)],
                prompt.trim().to_owned(),
                intent,
                None,
            );
        }
        Command::Fork { id, turn, edit } => {
            let source = db.thread(id)?;
            let point = db
                .turns(id)?
                .into_iter()
                .find(|t| t.id == turn)
                .ok_or("Unknown branch point")?;
            if source.unified() || (source.imported.is_some() && point.lane == 1) {
                return Err("Imported answers are read-only".into());
            }
            let model = source.route(point.lane).ok_or("Unknown model")?;
            if let Some(prompt) = edit {
                return dispatch(
                    &mut db,
                    None,
                    Some((id, point)),
                    vec![(0, model.clone())],
                    prompt,
                    intent,
                    None,
                );
            }
            Some(db.fork(id, &point, model)?)
        }
        Command::Compare {
            serial: _,
            project,
            id,
            models,
            prompt,
        } => {
            let [left, right] = models;
            if project != active || left.name == right.name || left.digest == right.digest {
                return Err("Select two distinct models in the current project".into());
            }
            return dispatch(
                &mut db,
                id,
                None,
                vec![(0, left), (1, right)],
                prompt.trim().to_owned(),
                intent,
                None,
            );
        }
        cmd => {
            // A linked repository and its private copies belong to the
            // project. Remove them first, as with tasks, teams and goals.
            if let Command::DeleteProject { id } = &cmd
                && workbench::occupied(*id)?
            {
                return Err("Unlink this project's repository before deleting it".into());
            }
            db.project(cmd)?;
            None
        }
    };
    emit(db.history(selected, "")?)
}

enum Update {
    LocalChecked(usize, std::result::Result<(), String>),
    Plan(usize, protocol::Origin, protocol::PlanStatus),
    Model(usize, String),
    Text(usize, String),
    Finished(usize, std::result::Result<ollama::Stats, String>),
    Stop(usize),
}

fn dispatch(
    db: &mut Store,
    id: Option<i64>,
    edit: Option<(i64, Turn)>,
    routes: Vec<(usize, Model)>,
    prompt: String,
    intent: store::Intent,
    spans: Option<&[protocol::Span]>,
) -> Result<()> {
    let prompt = prompt.as_str();
    if prompt.trim().is_empty() {
        return Err("Enter a message".into());
    }
    let history = if let Some(id) = id {
        let current = db.thread(id)?;
        if current.unified() {
            return Err("Saved comparisons are read-only. Open a source chat to continue.".into());
        }
        if current.imported.is_some() {
            return Err("Branch from the local answer to continue".into());
        }
        for (lane, model) in &routes {
            if current.route(*lane) != Some(model) {
                return Err("Model does not match this conversation".into());
            }
        }
        db.turns(id)?
    } else if let Some((parent, point)) = &edit {
        db.turns(*parent)?
            .into_iter()
            .filter(|t| t.lane == point.lane && t.id < point.id)
            .map(|mut t| {
                t.lane = 0;
                t
            })
            .collect()
    } else {
        vec![]
    };
    // Freeze each lane's input before either can generate. Reject the whole pair on preflight failure.
    let mut requests = vec![];
    let mut costs = vec![];
    for (lane, model) in &routes {
        let prior = history
            .iter()
            .filter(|t| t.lane == *lane)
            .cloned()
            .collect();
        let messages = ollama::messages(prior, prompt)?;
        let client = Ollama::loopback();
        costs.push(client.verify(model)?);
        requests.push((*lane, model.clone(), client, messages));
    }
    let project = db.active()?;
    budget::authorize_local(&mut db.db, project, &costs)?;
    let thread = db.begin(
        id,
        edit.as_ref().map(|(id, t)| (*id, t)),
        &requests,
        &intent,
        spans.unwrap_or_default(),
        prompt,
    )?;
    stream(db, thread, requests, vec![])
}
// Dropping the update receiver first releases senders blocked by a full queue.
// Native routes poll cancellation and own the CLI children and temporary files.
struct NativeWorkers {
    cancelled: Arc<[AtomicBool; 4]>,
    handles: Vec<std::thread::JoinHandle<()>>,
}
impl Drop for NativeWorkers {
    fn drop(&mut self) {
        for flag in self.cancelled.iter() {
            flag.store(true, Ordering::Release);
        }
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}

type LocalRequest = (usize, Model, Ollama, Vec<serde_json::Value>);
fn stream(
    db: &Store,
    thread: i64,
    requests: Vec<LocalRequest>,
    remote: Vec<(usize, live::Route)>,
) -> Result<()> {
    let live = !remote.is_empty() || db.thread(thread)?.live;
    let reply = if live {
        db.turn_rows(thread, true)?
            .into_iter()
            .find(|t| t.state == "streaming")
    } else {
        None
    };
    let following = reply.is_some();
    let turns = if let Some(t) = reply {
        vec![t]
    } else {
        db.turns(thread)?
    };
    let serial = turns.iter().any(|t| t.serial && t.state == "streaming");
    let mut pending = [None; 4];
    for t in &turns {
        if t.state == "streaming" {
            pending[t.lane] = Some(t.id)
        }
    }
    if following {
        emit(Event::FollowStarted {
            turn: turns[0].clone(),
        })?;
    } else {
        emit(Event::Started {
            subscriptions: live
                .then(|| native::read(&db.db).map(Box::new))
                .transpose()?,
            id: thread,
            turns,
            live: if live {
                Some(Box::new(db.thread(thread)?))
            } else {
                None
            },
        })?;
    }

    let selected: Vec<_> = remote.iter().map(|(_, route)| route.origin).collect();
    let (slots, order) = native::schedule(&db.db, &selected)?;
    let mut queue = std::collections::VecDeque::from(remote);
    queue
        .make_contiguous()
        .sort_by_key(|(_, route)| order.iter().position(|o| *o == route.origin));
    let cancelled = Arc::new([const { AtomicBool::new(false) }; 4]);
    let mut native = NativeWorkers {
        cancelled: cancelled.clone(),
        handles: vec![],
    };
    let (tx, rx) = mpsc::sync_channel(64);
    // Keep stdin cancellation available on hosts without the optional local
    // control endpoint. A missing endpoint never implies successful shutdown.
    let _signal = interaction::stop::Signal::listen(db, thread, cancelled.clone(), tx.clone()).ok();
    {
        let flags = cancelled.clone();
        let control = tx.clone();
        std::thread::spawn(move || {
            let mut input = io::stdin().lock().take(1024);
            loop {
                let mut line = String::new();
                if !matches!(input.read_line(&mut line),Ok(n) if n>0) {
                    break;
                }
                #[derive(serde::Deserialize)]
                #[serde(deny_unknown_fields)]
                struct StopAll {
                    stop_all: bool,
                }
                if let Ok(StopAll { stop_all: true }) = serde_json::from_str(&line) {
                    for flag in flags.iter() {
                        flag.store(true, Ordering::Release);
                    }
                    let _ = control.try_send(Update::Stop(0));
                    break;
                }
                if let Ok(StopLane { stop: lane }) = serde_json::from_str(&line)
                    && lane < 4
                {
                    flags[lane].store(true, Ordering::Release);
                    // The queue is only a wakeup. A full queue must never delay the stop.
                    let _ = control.try_send(Update::Stop(lane));
                }
            }
        });
    }
    // Measure active lane time on the same clock for all routes. Queue wait
    // ends when a slot opens. Never substitute a provider's generation time.
    let mut began = [None; 4];
    let sender = local_queue::Sender {
        db,
        live,
        events: &tx,
        cancelled: &cancelled,
    };
    let mut deferred = sender.stage(serial, requests, &pending, &mut began)?;
    // A stop before the first dispatch leaves no client to release the slot.
    if let Some(job) = &deferred
        && began[0].is_none()
        && !cancelled[1].load(Ordering::Acquire)
    {
        job.recheck(&tx);
    }
    // A native slot belongs to its client until the process has been reaped.
    // The local model runs independently, even if every subscription is denied.

    let mut running = [false; 4];
    let mut waiting = vec![];
    let mut errors = vec![];
    let mut lookahead = None;
    while pending.iter().any(Option::is_some) {
        queue.retain(|(i, _)| pending[*i].is_some() && !cancelled[*i].load(Ordering::Acquire));
        while running.iter().filter(|v| **v).count() < slots
            && let Some((lane, route)) = queue.pop_front()
        {
            let turn = pending[lane].ok_or("Missing queued turn")?;
            running[lane] = true;
            began[lane] = Some(std::time::Instant::now());
            let tx = tx.clone();
            let cancelled = cancelled.clone();
            native.handles.push(std::thread::spawn(move || {
                let result = route
                    .run(lane, turn, &tx, &cancelled[lane])
                    .map_err(|e| e.to_string());
                let _ = tx.send(Update::Finished(lane, result));
            }));
        }
        let mut next = queue.iter().map(|(i, _)| *i).collect::<Vec<_>>();
        if deferred.is_some() && pending[1].is_some() {
            next.push(1);
        }
        if next != waiting {
            waiting = next;
            emit(Event::Queue {
                waiting: waiting.clone(),
            })?;
        }
        let update = if let Some(i) =
            (0..4).find(|&i| pending[i].is_some() && cancelled[i].load(Ordering::Acquire))
        {
            Update::Stop(i)
        } else if let Some(next) = lookahead.take() {
            next
        } else {
            rx.recv_timeout(std::time::Duration::from_secs(185))?
        };
        let lane = match &update {
            Update::LocalChecked(i, _)
            | Update::Plan(i, _, _)
            | Update::Model(i, _)
            | Update::Text(i, _)
            | Update::Finished(i, _)
            | Update::Stop(i) => *i,
        };
        if matches!(update, Update::Finished(..)) {
            running[lane] = false;
            if lane == 0
                && let Some(job) = &deferred
                && pending[1].is_some()
                && !cancelled[1].load(Ordering::Acquire)
            {
                job.recheck(&tx);
            }
        }
        let Some(turn) = pending[lane] else { continue };
        let stopping = matches!(update, Update::Stop(_));
        let (stats, mut problem) = match update {
            Update::LocalChecked(_, result) => {
                let job = deferred.take().ok_or("Missing queued local request.")?;
                match result {
                    Ok(()) => {
                        began[lane] = job.admit(&sender, turn)?;
                        continue;
                    }
                    Err(reason) => {
                        let message = format!("B was not sent. {reason}");
                        errors.push(message.clone());
                        (None, Some(message))
                    }
                }
            }
            Update::Plan(_, origin, status) => {
                emit(Event::Plan { origin, status })?;
                continue;
            }
            Update::Model(_, name) => {
                db.db.execute(
                    "UPDATE live_routes SET model=? WHERE turn=?",
                    rusqlite::params![name, turn],
                )?;
                emit(Event::ModelIdentified { lane, name })?;
                continue;
            }
            Update::Text(_, text) => {
                let burst = stream::ready((lane, text), &rx, &cancelled, &mut lookahead);
                stream::commit(&db.db, &pending, &burst)?;
                for (lane, text) in burst {
                    if pending[lane].is_some() {
                        emit(Event::Delta { lane, text })?;
                    }
                }
                continue;
            }
            Update::Stop(_) => {
                cancelled[lane].store(true, Ordering::Release);
                (
                    None,
                    Some(
                        if live {
                            "Stop requested. Provider shutdown and usage unconfirmed."
                        } else {
                            if began[lane].is_none() {
                                "Stopped before dispatch. No prompt sent."
                            } else {
                                "Stopped locally. Daemon shutdown unconfirmed."
                            }
                        }
                        .to_owned(),
                    ),
                )
            }
            Update::Finished(_, Err(reason)) => {
                if !live {
                    errors.push(format!("{} · {reason}", if lane == 0 { "A" } else { "B" }));
                }
                (None, Some(reason))
            }
            Update::Finished(_, Ok(stats)) => (Some(stats), None),
        };
        let state = match &stats {
            Some(s) if s.capped => "length",
            Some(_) => "complete",
            None => "interrupted",
        };
        // Settle under the same write lock as admission so a concurrent
        // provider cannot start after we classify its prompt as unsent.
        let tx = db.db.unchecked_transaction()?;
        db.finish(turn, stats)?;
        if !following {
            let elapsed = began[lane].map(|start| start.elapsed().as_millis() as i64);
            tx.execute(
                "UPDATE turn_metrics SET elapsed_ms=?,stopped=? WHERE turn=?",
                rusqlite::params![elapsed, stopping, turn],
            )?;
        }
        if live
            && stopping
            && tx.query_row(
                if following {
                    "SELECT dispatch='queued' FROM followups WHERE turn=?"
                } else {
                    "SELECT dispatch='queued' FROM live_routes WHERE turn=?"
                },
                [turn],
                |r| r.get::<_, bool>(0),
            )?
        {
            problem = Some("Stopped before dispatch. No prompt sent.".into());
        }
        if live && let Some(reason) = &problem {
            db.db.execute(
                if following {
                    "UPDATE followups SET problem=? WHERE turn=?"
                } else {
                    "UPDATE live_routes SET problem=? WHERE turn=?"
                },
                rusqlite::params![reason, turn],
            )?;
        }
        tx.commit()?;
        pending[lane] = None;
        emit(Event::Settled {
            lane,
            state: state.into(),
            problem,
        })?;
    }
    drop(rx);
    drop(native);
    emit(db.history(Some(thread), "")?)?;
    if !errors.is_empty() {
        return Err(errors.join(" · ").into());
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        let _ = emit(Event::Error {
            message: e.to_string(),
        });
        std::process::exit(1)
    }
}
