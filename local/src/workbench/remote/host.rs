//! The other computer's half.
//!
//! SSH starts this program for one request, with the rights of the user the
//! owner named and no more. It keeps what it receives in a folder of its own
//! for each sender, so it never opens this computer's conversations, linked
//! repositories or runs. A check or a run is held by a separate service of
//! this user's service manager, so it does not end with the connection.
use super::{
    super::{
        BASE, MIGRATIONS, consult, cycle, gitbox, ledger, runner,
        runner::{Finish, readable},
        space,
    },
    moved,
    wire::{self, Answer, Ask, Job, Parcel},
};
use crate::{Result, Store, bench::*};
use rusqlite::Connection;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, Write},
    os::{
        fd::FromRawFd,
        unix::fs::{DirBuilderExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

/// How long a service may take to start before it counts as lost.
const START: Duration = Duration::from_secs(20);
const TICK: Duration = Duration::from_millis(200);

pub(in super::super) fn run(args: &[OsString]) -> Result<()> {
    let words: Vec<&str> = args.iter().filter_map(|a| a.to_str()).collect();
    match words[..] {
        ["--remote-host"] => serve(),
        ["--remote-keep", sender, space, job] => {
            enter(sender)?;
            keep(space, job)
        }
        ["--remote-drive", sender, run, trip] => {
            enter(sender)?;
            drive(run, trip)
        }
        _ => Err("Unknown request.".into()),
    }
}

/// Work only in this sender's own folder from here on.
fn enter(sender: &str) -> Result<()> {
    if !hex(sender, &[32]) {
        return Err("Unknown sender.".into());
    }
    let house = Store::private_root()?.join("remote").join(sender);
    folder(&house)?;
    BASE.set(house)
        .map_err(|_| "This process already has a folder.".into())
}

fn folder(path: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}

static OUT: Mutex<()> = Mutex::new(());

/// Send one answer. With nobody left to hear it, this process has no more to
/// do. What it started goes on by itself.
fn say(answer: &Answer, blob: &[u8]) {
    let _one = OUT.lock().unwrap_or_else(|e| e.into_inner());
    if wire::write_frame(&mut io::stdout().lock(), answer, blob).is_err() {
        std::process::exit(0);
    }
}

fn serve() -> Result<()> {
    // SAFETY: nothing else in this process uses its standard input.
    let mut input = unsafe { File::from_raw_fd(0) };
    thread::spawn(|| {
        loop {
            say(&Answer::Wait, b"");
            thread::sleep(Duration::from_secs(2));
        }
    });
    let done = (|| -> Result<()> {
        let ((sender, ask), blob) = wire::read_frame::<(String, Ask)>(&mut input)?;
        enter(&sender)?;
        answer(&sender, ask, blob, input)
    })();
    if let Err(e) = done {
        let reason = e.to_string();
        say(&Answer::Refused { reason }, b"");
    }
    Ok(())
}

fn answer(sender: &str, ask: Ask, blob: Vec<u8>, input: File) -> Result<()> {
    let found = match ask {
        Ask::Hello { roots } => Answer::Hello {
            facts: facts(),
            missing: missing(roots)?,
            schema: MIGRATIONS.len() as i64,
        },
        Ask::Check { job, known } => return check(sender, *job, &known, &blob),
        Ask::Follow { space, job } => return follow(&space, &job),
        Ask::Stop { space, job } => Answer::Done {
            finish: stop(&space, &job)?,
        },
        Ask::Forget {
            spaces,
            runs,
            tools,
        } => {
            if tools {
                release()?;
            }
            forget(spaces, runs)?
        }
        Ask::Fetch { roots } => fetch(roots)?,
        Ask::Import => import(input)?,
        Ask::RunPut {
            parcel,
            advisor,
            reviewer,
        } => {
            let (run, trip) = (parcel.run.clone(), parcel.trip.clone());
            put_run(sender, *parcel, advisor, reviewer, &blob)?;
            return follow_run(&run, &trip);
        }
        Ask::RunFollow { run, trip } => return follow_run(&run, &trip),
        Ask::RunStop { run, trip } => stop_run(&run, &trip)?,
        Ask::RunTake { run, trip, known } => {
            let Some(_) = trip_of(&run, &trip)? else {
                say(&Answer::Absent, b"");
                return Ok(());
            };
            let Some(_held) = grab(&runs()?.join(format!("{run}.lock")))? else {
                return Err("The run is still working there.".into());
            };
            let (parcel, packs) = moved::pack(&ledger()?, &run, &trip, &known, false)?;
            let parcel = Box::new(parcel);
            say(&Answer::Parcel { parcel }, &packs);
            return Ok(());
        }
    };
    say(&found, b"");
    Ok(())
}

// ----------------------------------------------------------- this computer

fn stays() -> bool {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .is_ok_and(|user| {
            !user.is_empty()
                && !user.contains('/')
                && Path::new("/var/lib/systemd/linger").join(user).exists()
        })
}

fn facts() -> Facts {
    let mut needs = vec![];
    if !gitbox::available() || gitbox::Call::new(&["version"]).run().is_err() {
        needs.push("It needs Formation's packaged build and Linux user namespaces.".to_owned());
    }
    if !runner::contained() {
        needs.push("It needs a systemd user manager to enforce limits.".to_owned());
    }
    if runner::nix_store().is_err() {
        needs.push("It needs Nix to hold a project's tools.".to_owned());
    }
    let memory = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    Facts {
        version: env!("CARGO_PKG_VERSION").into(),
        cpus: thread::available_parallelism().map_or(1, |n| n.get() as u32),
        memory_mib: memory
            .lines()
            .find_map(|l| l.strip_prefix("MemTotal:"))
            .and_then(|l| l.split_ascii_whitespace().next()?.parse::<u64>().ok())
            .unwrap_or(0)
            / 1024,
        stays: stays(),
        needs,
        missing: 0,
    }
}

fn missing(roots: Vec<String>) -> Result<Vec<String>> {
    if !roots.iter().all(|r| store_path(r)) {
        return Err("Name whole Nix store paths.".into());
    }
    Ok(roots
        .into_iter()
        .filter(|r| fs::symlink_metadata(r).is_err())
        .collect())
}

fn quiet(cmd: &mut Command) -> &mut Command {
    cmd.stdout(Stdio::null()).stderr(Stdio::null())
}

fn fetch(roots: Vec<String>) -> Result<Answer> {
    let lacking = missing(roots.clone())?;
    let nix = runner::nix_store()?;
    if !lacking.is_empty() {
        let _ = quiet(Command::new(nix).args(["--realise", "--keep-going"]))
            .args(&lacking)
            .stdin(Stdio::null())
            .status()?;
    }
    let left = missing(roots.clone())?;
    if left.is_empty() && !roots.is_empty() {
        // Keep them when this computer cleans its store.
        let kept = super::super::base()?.join("roots");
        folder(&kept)?;
        let name = crate::snapshot::hash(roots.join("\n").as_bytes());
        let _ = quiet(Command::new(nix).args(["--realise", "--add-root"]))
            .arg(kept.join(&name[..16]))
            .args(&roots)
            .stdin(Stdio::null())
            .status()?;
    }
    Ok(Answer::Missing { roots: left })
}

/// Nothing holds the fetched tools any more once these links are gone.
fn release() -> Result<()> {
    match fs::remove_dir_all(super::super::base()?.join("roots")) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

fn import(input: File) -> Result<Answer> {
    let done = quiet(Command::new(runner::nix_store()?).arg("--import"))
        .stdin(Stdio::from(input))
        .status()?;
    if !done.success() {
        return Err("Nix there refused store paths that no cache it trusts has signed. Allow this user in trusted-users of its Nix settings, or use tools from a public cache.".into());
    }
    Ok(Answer::Imported)
}

// ------------------------------------------------------------------- files

fn put(path: &Path, value: &impl Serialize) -> Result<()> {
    let next = path.with_extension(format!("{}.new", std::process::id()));
    let _ = fs::remove_file(&next);
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&next)?;
    file.write_all(&serde_json::to_vec(value)?)?;
    file.sync_all()?;
    Ok(fs::rename(&next, path)?)
}

fn get<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn mark(path: &Path) -> io::Result<()> {
    File::options()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map(drop)
}

/// The first to ask gets it, once and for good.
fn first(path: &Path) -> bool {
    File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .is_ok()
}

/// A lock that ends with its process. `None` while someone holds it.
fn grab(path: &Path) -> Result<Option<File>> {
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(e.into()),
    }
}

/// The same, for the process that is meant to hold it. Others hold it only
/// for an instant, to see whether anyone does.
fn hold(path: &Path) -> Result<Option<File>> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(lock) = grab(path)? {
            return Ok(Some(lock));
        }
        if Instant::now() > deadline {
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn age(path: &Path) -> Duration {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .unwrap_or_default()
}

/// Start this program as a service of this user's own manager.
fn service(unit: &str, args: &[&str]) -> Result<()> {
    let run = runner::SCOPE
        .iter()
        .find(|p| Path::new(p).is_file())
        .ok_or("This computer has no service manager to hold the work.")?;
    // SAFETY: getuid cannot fail.
    let uid = unsafe { libc::getuid() };
    let mut cmd = Command::new(run);
    cmd.env_clear()
        .env("XDG_RUNTIME_DIR", format!("/run/user/{uid}"))
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path=/run/user/{uid}/bus"),
        )
        .args(["--user", "--quiet", "--collect"])
        .arg(format!("--unit={unit}"));
    // The service manager has its own environment. These say where this
    // user's files are.
    for key in ["HOME", "XDG_DATA_HOME", "PATH", "USER", "LOGNAME"]
        .into_iter()
        .chain(TOOL_FOLDERS)
    {
        if let Ok(value) = std::env::var(key) {
            cmd.arg(format!("--setenv={key}={value}"));
        }
    }
    let done = cmd
        .arg("--")
        .arg(std::env::current_exe()?)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !done.success() {
        return Err("The service manager there did not start the work.".into());
    }
    Ok(())
}

// ------------------------------------------------------------------ checks

const JOB: &str = "formation-check-";

/// The copy's folder and the job's own, after both names were checked.
fn places(space: &str, job: &str) -> Result<(PathBuf, PathBuf)> {
    if !job.strip_prefix(JOB).is_some_and(|id| hex(id, &[32])) {
        return Err("Unknown check.".into());
    }
    let dir = space::dir(space)?;
    let at = dir.join("jobs").join(job);
    Ok((dir, at))
}

fn finish(outcome: Outcome, ended: bool, reason: &str) -> Finish {
    let mut finish = runner::refused(reason);
    finish.outcome = outcome;
    finish.detail.ended = ended;
    finish
}

fn check(sender: &str, job: Job, known: &[String], blob: &[u8]) -> Result<()> {
    let (dir, at) = places(&job.space, &job.id)?;
    if !at.join("request.json").exists() && !at.join("result.json").exists() {
        validate_runner(&job.runner)?;
        super::portable(&job.runner)?;
        if job.runner.checks.len() != 1 || !hex(&job.head, &[40, 64]) {
            return Err("Send one check and its checkpoint.".into());
        }
        folder(&at)?;
        {
            let _writer = space::lock(&dir)?;
            if blob.is_empty() && space::holds(&dir, std::slice::from_ref(&job.head)).is_empty() {
                let have = space::holds(&dir, known);
                say(&Answer::Need { have }, b"");
                return Ok(());
            }
            space::receive(&dir, &job.head, blob)?;
        }
        tidy(&dir);
        put(&at.join("request.json"), &job)?;
        let unit = format!("{}-keeper", job.id);
        if let Err(e) = service(&unit, &["--remote-keep", sender, &job.space, &job.id]) {
            let _ = fs::remove_file(at.join("request.json"));
            return Err(e);
        }
    }
    follow(&job.space, &job.id)
}

/// Results are asked for again only until the other side has them.
fn tidy(dir: &Path) {
    for entry in fs::read_dir(dir.join("jobs"))
        .into_iter()
        .flatten()
        .flatten()
    {
        if age(&entry.path().join("result.json")) > Duration::from_secs(86400) {
            let _ = runner::wipe(&entry.path());
        }
    }
}

fn follow(space: &str, job: &str) -> Result<()> {
    let (dir, at) = places(space, job)?;
    let mut last = (0, 0);
    loop {
        if let Some(finish) = get::<Finish>(&at.join("result.json")) {
            say(&Answer::Done { finish }, b"");
            return Ok(());
        }
        if !at.join("request.json").exists() {
            say(&Answer::Absent, b"");
            return Ok(());
        }
        if let Some(seen) = get::<(u64, u64)>(&at.join("progress"))
            && seen != last
        {
            last = seen;
            say(
                &Answer::Progress {
                    seconds: seen.0,
                    output_bytes: seen.1,
                },
                b"",
            );
        }
        if (at.join("begun").exists() || age(&at.join("request.json")) > START)
            && let Some(_mine) = grab(&at.join("lock"))?
        {
            lost(&dir, &at, job)?;
            continue;
        }
        thread::sleep(TICK);
    }
}

/// Nobody holds this check any more. End what is left of it. The caller has
/// the job's lock.
fn lost(dir: &Path, at: &Path, job: &str) -> Result<()> {
    let result = at.join("result.json");
    if result.exists() {
        return Ok(());
    }
    let begun = at.join("begun").exists();
    let ended = runner::end(&runner::usual(job));
    if begun
        && ended
        && let Ok(Some(_writer)) = space::try_lock(dir)
    {
        let _ = runner::wipe(&dir.join("run"));
        let _ = runner::wipe(&dir.join("cache/kept"));
    }
    let reason = match (begun, ended) {
        (_, false) => {
            "Formation there was lost while this check ran, and not every process could be confirmed ended."
        }
        (true, true) => "Formation there was lost while this check ran. There is no result.",
        (false, true) => "The check could not start there.",
    };
    put(&result, &finish(Outcome::Interrupted, ended, reason))
}

fn keep(space: &str, job: &str) -> Result<()> {
    let (dir, at) = places(space, job)?;
    let Some(_mine) = hold(&at.join("lock"))? else {
        return Ok(());
    };
    let result = at.join("result.json");
    if result.exists() {
        return Ok(());
    }
    let deadline = Instant::now() + Duration::from_secs(15);
    let _writer = loop {
        match space::lock(&dir) {
            Ok(lock) => break lock,
            Err(e) if Instant::now() > deadline => {
                return put(&result, &runner::refused(&e.to_string()));
            }
            Err(_) => {}
        }
    };
    // A stop first leaves its mark and then this file. Clearing the file
    // before looking for the mark cannot lose a stop.
    let _ = fs::remove_file(dir.join("stop"));
    if at.join("cancelled").exists() {
        return put(&result, &unstarted(job));
    }
    let request: Job = get(&at.join("request.json")).ok_or("The request is gone.")?;
    let check = request.runner.checks.first().ok_or("No check was named.")?;
    if !first(&at.join("begun")) {
        return Ok(());
    }
    if request.fresh {
        let _ = runner::wipe(&dir.join("cache/kept"));
    }
    if space::restore(&dir, &request.head).is_err() {
        let reason = "The files could not be prepared there, so nothing ran.";
        return put(&result, &runner::refused(reason));
    }
    let progress = at.join("progress");
    let finish = runner::execute(
        &dir,
        job,
        &request.runner,
        check,
        &request.head,
        &mut |seconds, bytes| {
            let _ = put(&progress, &(seconds, bytes));
        },
    );
    put(&result, &finish)
}

fn unstarted(job: &str) -> Finish {
    let ended = runner::end(&runner::usual(job));
    finish(Outcome::Stopped, ended, "Stopped before it started.")
}

/// End a check and say so only once it has ended. A check this computer never
/// saw is refused from now on, should its request still arrive.
fn stop(space: &str, job: &str) -> Result<Finish> {
    let (dir, at) = places(space, job)?;
    folder(&at)?;
    mark(&at.join("cancelled"))?;
    let result = at.join("result.json");
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        if let Some(mut finish) = get::<Finish>(&result) {
            if finish.detail.ended {
                return Ok(finish);
            }
            finish.detail.ended = runner::end(&runner::usual(job));
            put(&result, &finish)?;
        } else if let Some(_mine) = grab(&at.join("lock"))? {
            if at.join("begun").exists() {
                lost(&dir, &at, job)?;
            } else {
                put(&result, &unstarted(job))?;
            }
            continue;
        } else {
            mark(&dir.join("stop"))?;
        }
        if Instant::now() > deadline {
            return Err("The check there was asked to stop, and its end is not confirmed.".into());
        }
        thread::sleep(TICK);
    }
}

fn forget(spaces: Vec<String>, runs: Vec<String>) -> Result<Answer> {
    let mut db = ledger()?;
    let mut done = (vec![], vec![]);
    for run in runs {
        if drop_run(&mut db, &run).is_ok() {
            done.1.push(run);
        }
    }
    for id in spaces {
        let dir = space::dir(&id)?;
        if space::load(&db, &id).is_ok() {
            continue;
        }
        let mut ended = true;
        for job in fs::read_dir(dir.join("jobs"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if let Some(job) = job.file_name().to_str() {
                ended &= stop(&id, job).is_ok();
            }
        }
        if ended && dir.exists() {
            let _writer = space::lock(&dir)?;
            space::unlock(&dir);
            let _ = runner::wipe(&dir);
        }
        if !dir.exists() {
            done.0.push(id);
        }
    }
    Ok(Answer::Forgotten {
        spaces: done.0,
        runs: done.1,
    })
}

// -------------------------------------------------------------- whole runs

/// What came with a run, beside its rows.
#[derive(Serialize, Deserialize)]
struct Trip {
    trip: String,
    advisor: Option<Advisor>,
    reviewer: Option<Advisor>,
}

fn runs() -> Result<PathBuf> {
    let path = super::super::base()?.join("runs");
    folder(&path)?;
    Ok(path)
}

/// The run's trip if it is here on that one.
fn trip_of(run: &str, trip: &str) -> Result<Option<Trip>> {
    if !hex(run, &[32]) || !hex(trip, &[32]) {
        return Err("Unknown run.".into());
    }
    Ok(get::<Trip>(&runs()?.join(format!("{run}.json"))).filter(|t| t.trip == trip))
}

fn put_run(
    sender: &str,
    parcel: Parcel,
    advisor: Option<Advisor>,
    reviewer: Option<Advisor>,
    packs: &[u8],
) -> Result<()> {
    let (run, trip) = (parcel.run.clone(), parcel.trip.clone());
    let here = trip_of(&run, &trip)?.is_some();
    let at = runs()?;
    if !here {
        let mut db = ledger()?;
        // An earlier trip of the same run ended without this side hearing.
        if cycle::load(&db, &run).is_ok() {
            drop_run(&mut db, &run)?;
        }
        moved::settle_in(&mut db, parcel, packs)?;
        let policy = cycle::load(&db, &run)?.policy;
        let fit = |who| super::fits(&policy, who);
        if let Err(e) = advisor.iter().chain(&reviewer).try_for_each(fit) {
            drop_run(&mut db, &run)?;
            return Err(e);
        }
        let came = Trip {
            trip: trip.clone(),
            advisor,
            reviewer,
        };
        put(&at.join(format!("{run}.json")), &came)?;
    }
    if !at.join(format!("{run}.{trip}.begun")).exists() {
        let unit = format!("formation-run-{run}-{}", &trip[..8]);
        let started = service(&unit, &["--remote-drive", sender, &run, &trip]);
        // The same unit may already be on its way.
        if !here && let Err(e) = started {
            drop_run(&mut ledger()?, &run)?;
            return Err(e);
        }
    }
    Ok(())
}

/// Whether a process works on the run, or is about to.
fn held(run: &str, trip: &str) -> Result<bool> {
    let at = runs()?;
    if grab(&at.join(format!("{run}.lock")))?.is_none() {
        return Ok(true);
    }
    Ok(!at.join(format!("{run}.{trip}.begun")).exists()
        && !at.join(format!("{run}.{trip}.cancelled")).exists()
        && age(&at.join(format!("{run}.json"))) < START)
}

fn told(run: &str, trip: &str) -> String {
    runs()
        .ok()
        .and_then(|at| get(&at.join(format!("{run}.{trip}.note"))))
        .unwrap_or_default()
}

fn follow_run(run: &str, trip: &str) -> Result<()> {
    if trip_of(run, trip)?.is_none() {
        say(&Answer::Absent, b"");
        return Ok(());
    }
    let db = ledger()?;
    let mut last = String::new();
    loop {
        // Looked at first, so the last view is from after the work ended.
        let held = held(run, trip)?;
        let view = Box::new(cycle::view(&db, run)?);
        let text = serde_json::to_string(&view)?;
        if text != last || !held {
            last = text;
            let note = told(run, trip);
            say(&Answer::Run { view, held, note }, b"");
        }
        if !held {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(700));
    }
}

fn stop_run(run: &str, trip: &str) -> Result<Answer> {
    if trip_of(run, trip)?.is_none() {
        return Ok(Answer::Absent);
    }
    let mut db = ledger()?;
    let ended = quell(&mut db, run, trip)?;
    Ok(Answer::Run {
        view: Box::new(cycle::view(&db, run)?),
        held: !ended,
        note: told(run, trip),
    })
}

/// Stop a run and wait until its process has ended.
fn quell(db: &mut Connection, run: &str, trip: &str) -> Result<bool> {
    let at = runs()?;
    mark(&at.join(format!("{run}.{trip}.cancelled")))?;
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        // Asked again each time, because a run that just starts to work
        // clears requests from before.
        cycle::halt(db, run, &mut |_| {})?;
        if let Some(_free) = grab(&at.join(format!("{run}.lock")))? {
            // Its process ended. One more request parks what it left.
            cycle::halt(db, run, &mut |_| {})?;
            return Ok(true);
        }
        if Instant::now() > deadline {
            return Ok(false);
        }
        thread::sleep(TICK);
    }
}

/// Remove a run, once nothing works on it.
fn drop_run(db: &mut Connection, run: &str) -> Result<()> {
    if !hex(run, &[32]) {
        return Err("Unknown run.".into());
    }
    let at = runs()?;
    let trip = get::<Trip>(&at.join(format!("{run}.json"))).map(|t| t.trip);
    if cycle::load(db, run).is_ok() {
        if let Some(trip) = &trip
            && !quell(db, run, trip)?
        {
            return Err("That run is still ending there.".into());
        }
        cycle::discard(db, run, true)?;
    }
    for entry in fs::read_dir(&at)?.flatten() {
        if entry
            .file_name()
            .to_str()
            .is_some_and(|n| n.starts_with(run))
        {
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok(())
}

/// The owner's limits for a subscription are in this computer's library, which
/// is not there yet when Formation only ever worked for another one. One that
/// exists is left as it is.
fn library() -> Result<()> {
    if !Store::private_root()?.join("chats.sqlite3").exists() {
        Store::open()?;
    }
    Ok(())
}

/// Go on with a run until it ends or needs its owner.
fn drive(run: &str, trip: &str) -> Result<()> {
    let Some(came) = trip_of(run, trip)? else {
        return Ok(());
    };
    let at = runs()?;
    let Some(_mine) = hold(&at.join(format!("{run}.lock")))? else {
        return Ok(());
    };
    let cancelled = at.join(format!("{run}.{trip}.cancelled"));
    if !first(&at.join(format!("{run}.{trip}.begun"))) || cancelled.exists() {
        return Ok(());
    }
    let done = (|| -> Result<()> {
        let mut db = ledger()?;
        let view = cycle::view(&db, run)?;
        let view = if view.state == RunState::Working && view.journal.len() <= 1 {
            // Opened for this trip and never worked on, so nothing resumes.
            cycle::drive(&mut db, run, &mut |_| {})?;
            cycle::view(&db, run)?
        } else {
            cycle::resume(&mut db, run, &mut |_| {})?
        };
        let left = view.policy.consults.saturating_sub(view.consults);
        let Some(advisor) = came.advisor else {
            return Ok(());
        };
        if view.state != RunState::Waiting || left == 0 || cancelled.exists() {
            return Ok(());
        }
        library()?;
        let most = if view.policy.shift.is_some() {
            MAX_SHIFT_CONSULTS
        } else {
            MAX_CONSULTS
        };
        consult::run(
            &mut db,
            run,
            view.step,
            &advisor,
            came.reviewer.as_ref(),
            left.min(most),
            &mut || true,
            &mut |_| {},
        )?;
        Ok(())
    })();
    if let Err(e) = done {
        let text: String = readable(e.to_string().as_bytes())
            .chars()
            .take(300)
            .collect();
        put(&at.join(format!("{run}.{trip}.note")), &text)?;
    }
    Ok(())
}
