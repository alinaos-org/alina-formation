//! Checks: exact commands the owner granted, run inside a private copy.
//!
//! Each check runs in its own systemd user scope, so the kernel enforces one
//! memory, task and processor ceiling over every process it starts. Inside the
//! scope a small supervisor from this same program confirms those ceilings
//! before anything untrusted starts. The command then runs in a Linux
//! namespace that holds only the runner's read-only roots, the copy's tree, a
//! cache and a scratch home. It has no network, no host home and no devices.
//! When the ceilings or the namespace cannot be confirmed, nothing runs.
//!
//! A change can alter the tree a check reads. It can never alter the command,
//! the programs, the settings or the ceilings. Those belong to the owner.
use super::{
    gitbox::{self, COPY, Call},
    looks, now, remote, repos, space, system,
};
use crate::{Result, bench::*, protocol::nonce, snapshot, tools::tools};
use base64::Engine;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    ffi::{CString, OsStr},
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{
            ffi::OsStrExt,
            fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, symlink},
            process::{CommandExt, ExitStatusExt},
        },
    },
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

/// The service manager's own client. It must match the running manager, so it
/// comes from the computer and never from Formation's package.
pub(super) const SCOPE: &[&str] = &[
    "/run/current-system/sw/bin/systemd-run",
    "/usr/bin/systemd-run",
    "/bin/systemd-run",
];
const NIX_STORE: &[&str] = &[
    "/run/current-system/sw/bin/nix-store",
    "/nix/var/nix/profiles/default/bin/nix-store",
    "/usr/bin/nix-store",
];

/// Whether a service manager for this user is there to hold a check.
pub(super) fn contained() -> bool {
    // SAFETY: getuid cannot fail and touches no memory.
    let user = unsafe { libc::getuid() };
    SCOPE.iter().any(|p| Path::new(p).exists())
        && Path::new(&format!("/run/user/{user}/systemd/private")).exists()
}

const CGROUPS: &str = "/sys/fs/cgroup";
/// The supervisor, the sandbox monitor and the sandbox's first process count
/// toward the scope's task ceiling beside the check itself.
const SUPERVISORS: u64 = 3;
const SETUP: &str = "Formation could not set up this check, so nothing ran.";
const NO_LIMITS: &str =
    "This computer did not place the check under enforced limits, so nothing ran.";
/// How long to wait before each new try of a check that got no scope.
const UNPLACED: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(4),
    Duration::from_secs(10),
];
const NO_SANDBOX: &str = "The Linux sandbox could not start, so nothing ran.";
pub(super) const UNCONFIRMED: &str =
    "A check in this copy may still be running. Its processes could not be confirmed ended.";

// ---------------------------------------------------------------- the grant

pub(super) struct Saved {
    revision: i64,
    digest: String,
    pub runner: Runner,
}

impl Saved {
    /// The grant with one of its checks alone, in the form that writes files.
    pub(super) fn writer(&self, name: &str, argv: Vec<String>) -> Self {
        let mut runner = self.runner.clone();
        runner.checks.retain(|c| c.name == name);
        for check in &mut runner.checks {
            check.name = format!("{name} (writing)");
            check.argv = argv.clone();
        }
        Self {
            revision: self.revision,
            digest: self.digest.clone(),
            runner,
        }
    }

    /// The pages this check opens, when it opens any.
    pub(super) fn look(&self, name: &str) -> Option<&Look> {
        let check = self.runner.checks.iter().find(|c| c.name == name)?;
        check.look.as_deref()
    }

    /// The grant with the pages the criteria add to one of its checks.
    pub(super) fn looking(&self, views: &[Views]) -> Result<Self> {
        let mut runner = self.runner.clone();
        for views in views {
            let check = runner.checks.iter_mut().find(|c| c.name == views.check);
            let look = check
                .and_then(|c| c.look.as_mut())
                .ok_or_else(|| format!("The check {} does not look at any pages.", views.check))?;
            **look = looking(look, views)?;
        }
        Ok(Self {
            revision: self.revision,
            digest: self.digest.clone(),
            runner,
        })
    }
}

pub(super) fn saved(db: &Connection, project: i64) -> Result<Option<Saved>> {
    let row = db
        .query_row(
            "SELECT revision,digest,body FROM runners WHERE project=?",
            [project],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?;
    let Some((revision, digest, body)) = row else {
        return Ok(None);
    };
    Ok(Some(Saved {
        revision,
        digest,
        runner: serde_json::from_str(&body)?,
    }))
}

/// The ceilings of a project's granted checks. Empty without a grant.
pub(super) fn limits(db: &Connection, project: i64) -> Result<Vec<Limits>> {
    Ok(saved(db, project)?.map_or_else(Vec::new, |s| {
        s.runner.checks.into_iter().map(|c| c.limits).collect()
    }))
}

/// The grant's digest and the checks it names, for a development run.
pub(super) fn grant(db: &Connection, project: i64) -> Result<Option<(String, Vec<Granted>)>> {
    Ok(saved(db, project)?.map(|s| {
        let checks = s.runner.checks.into_iter();
        (
            s.digest,
            checks
                .map(|c| Granted {
                    name: c.name,
                    argv: c.argv,
                    folder: c.folder,
                    now: None,
                    output: String::new(),
                    must: false,
                    look: c.look,
                })
                .collect(),
        )
    }))
}

pub(super) fn view(db: &Connection, project: i64) -> Result<View> {
    Ok(match saved(db, project)? {
        Some(s) => View::Runner {
            project,
            revision: s.revision,
            digest: s.digest,
            runner: Some(Box::new(s.runner)),
        },
        None => View::Runner {
            project,
            revision: 0,
            digest: String::new(),
            runner: None,
        },
    })
}

/// The absolute program a bare name selects on the runner's search path.
fn resolve(runner: &Runner, name: &str) -> Option<String> {
    runner
        .path
        .iter()
        .map(|dir| format!("{dir}/{name}"))
        .find(|p| fs::metadata(p).is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0))
}

pub(super) fn save(
    db: &mut Connection,
    project: i64,
    previous: i64,
    runner: &Runner,
) -> Result<View> {
    validate_runner(runner)?;
    if !runner.roots.iter().all(|root| system::present(root)) {
        return Err(
            "A folder this runner lists is not on this computer, or a check cannot use it.".into(),
        );
    }
    if let Some(check) = runner.checks.iter().find(|c| {
        resolve(runner, &c.argv[0]).is_none()
            || (c.look.as_ref()).is_some_and(|l| {
                resolve(runner, "sh").is_none() || resolve(runner, &l.browser).is_none()
            })
    }) {
        return Err(format!(
            "The runner's search path has no program for the check named {}.",
            check.name
        )
        .into());
    }
    let body = serde_json::to_string(runner)?;
    let digest = snapshot::hash(body.as_bytes());
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !tx
        .prepare("SELECT 1 FROM links WHERE project=?")?
        .exists([project])?
    {
        return Err("Link a repository to this project first.".into());
    }
    let current: i64 = tx.query_row(
        "SELECT coalesce((SELECT revision FROM runners WHERE project=?),0)",
        [project],
        |r| r.get(0),
    )?;
    if current != previous {
        return Err("The runner changed since it was read. Read it again.".into());
    }
    tx.execute(
        "INSERT INTO runners(project,revision,digest,body,saved) VALUES(?1,?2,?3,?4,?5)
         ON CONFLICT(project) DO UPDATE SET revision=?2,digest=?3,body=?4,saved=?5",
        params![project, current + 1, digest, body, now()],
    )?;
    tx.commit()?;
    view(db, project)
}

/// Follow a program name from a search folder into the Nix store, keeping the
/// folder that still holds an entry of that name. A folder that does not lead
/// there may hold the system's own program.
pub(super) fn locate(search: &[PathBuf], name: &str) -> Option<PathBuf> {
    for dir in search {
        let mut at = dir.join(name);
        for _ in 0..40 {
            let plain = at
                .components()
                .all(|c| matches!(c, Component::RootDir | Component::Normal(_)));
            if plain && at.starts_with("/nix/store") && at.file_name() == Some(OsStr::new(name)) {
                if fs::metadata(&at).is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0) {
                    return Some(at);
                }
                break;
            }
            match (fs::read_link(&at), at.parent()) {
                (Ok(next), Some(parent)) => at = parent.join(next),
                // The file is no link, but a folder above it can be one. A
                // profile that holds one package links its whole bin folder.
                (Err(_), Some(parent)) => match fs::canonicalize(parent) {
                    Ok(real) if real != parent => at = real.join(name),
                    _ => break,
                },
                _ => break,
            }
        }
        if let Some(at) = system::locate(dir, name) {
            return Some(at);
        }
    }
    None
}

/// Store paths, system folders and search folders for named programs. Asks the computer's own
/// Nix which paths each program needs. Nothing is saved and nothing runs in a
/// project.
pub(super) fn toolchain(programs: &[String], extra: &[String]) -> Result<View> {
    toolchain_in(&search(), programs, extra)
}

/// The worker's own search path.
pub(super) fn search() -> Vec<PathBuf> {
    std::env::var_os("PATH")
        .map(|p| {
            std::env::split_paths(&p)
                .filter(|d| d.is_absolute())
                .collect()
        })
        .unwrap_or_default()
}

/// The computer's own Nix store program.
pub(super) fn nix_store() -> Result<&'static str> {
    NIX_STORE
        .iter()
        .find(|p| Path::new(p).is_file())
        .copied()
        .ok_or_else(|| "This needs Nix. No store query program was found.".into())
}

pub(super) fn toolchain_in(
    search: &[PathBuf],
    programs: &[String],
    extra: &[String],
) -> Result<View> {
    if programs.is_empty() || programs.len() > 64 || extra.len() > 1024 {
        return Err("Name between 1 and 64 programs.".into());
    }
    if programs.iter().any(|n| {
        n.is_empty() || n.len() > 255 || n.contains('/') || n.starts_with('-') || !n.is_ascii()
    }) {
        return Err("Name each program without a folder.".into());
    }
    if !extra.iter().all(|p| store_path(p)) {
        return Err("Extra entries must be whole Nix store paths.".into());
    }
    let (mut wanted, mut path, mut missing): (Vec<String>, Vec<String>, Vec<String>) =
        (extra.to_vec(), vec![], vec![]);
    for name in programs {
        let found = locate(search, name).and_then(|at| {
            let folder = at.parent()?.to_str()?.to_owned();
            let root = match folder.strip_prefix("/nix/store/") {
                Some(rest) => format!("/nix/store/{}", rest.split('/').next()?),
                None => system::root_of(&at)?,
            };
            Some((root, folder))
        });
        match found {
            Some((root, folder)) => {
                wanted.push(root);
                if !path.contains(&folder) {
                    path.push(folder);
                }
            }
            None => missing.push(name.clone()),
        }
    }
    wanted.sort_unstable();
    wanted.dedup();
    let (wanted, mut own): (Vec<_>, Vec<_>) = wanted.into_iter().partition(|p| store_path(p));
    let mut roots = vec![];
    if !wanted.is_empty() {
        let child = Command::new(nix_store()?)
            .env_clear()
            .env("HOME", "/var/empty")
            .args(["--query", "--requisites", "--"])
            .args(&wanted)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        let (ok, out) = gitbox::collect(child, 4 * 1024 * 1024, 60)?;
        if !ok {
            return Err("Nix could not list what these programs need.".into());
        }
        roots = String::from_utf8(out)?
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        if !roots.iter().all(|r| store_path(r)) {
            return Err("Nix returned an unexpected store path.".into());
        }
    }
    roots.append(&mut own);
    roots.sort_unstable();
    roots.dedup();
    Ok(View::Toolchain {
        roots,
        path,
        missing,
    })
}

// ----------------------------------------------------------- the supervisor

/// What the worker tells the supervisor. Written to a file only the host can
/// reach, never passed through the sandbox.
#[derive(Serialize, Deserialize)]
struct Spec {
    parent: u32,
    unit: String,
    memory: u64,
    tasks: u64,
    cpus: u64,
    file_bytes: u64,
    argv: Vec<String>,
    /// A browser in the sandbox is driven over two pipes.
    #[serde(default)]
    driven: bool,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "state", rename_all = "snake_case")]
enum Report {
    Refused {
        reason: String,
    },
    Ready {
        cgroup: String,
    },
    Done {
        started: bool,
        exit: Option<i32>,
        signal: Option<i32>,
        oom_kills: u64,
        task_hits: u64,
        peak: Option<u64>,
        alone: bool,
    },
}

fn number(text: &str, key: &str) -> u64 {
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(' ')?.trim().parse().ok())
        .unwrap_or(0)
}

fn scope_path(text: &str, unit: &str) -> Option<String> {
    let path = text.lines().find_map(|l| l.strip_prefix("0::"))?.trim();
    (path.starts_with('/') && !path.contains("..") && path.ends_with(&format!("/{unit}.scope")))
        .then(|| path.to_owned())
}

/// True when the scope's ceilings are exactly the ones asked for.
fn ceilings(read: &dyn Fn(&str) -> Option<String>, spec: &Spec) -> bool {
    let cpu = read("cpu.max").unwrap_or_default();
    let mut cpu = cpu.split(' ').map(str::parse::<u64>);
    read("memory.max") == Some(spec.memory.to_string())
        && read("memory.swap.max").as_deref() == Some("0")
        && read("pids.max") == Some(spec.tasks.to_string())
        && matches!((cpu.next(), cpu.next()), (Some(Ok(quota)), Some(Ok(period)))
            if period > 0 && quota == spec.cpus * period)
}

fn sysfs(cgroup: &str) -> PathBuf {
    Path::new(CGROUPS).join(cgroup.trim_start_matches('/'))
}

/// Runs inside the limited scope and outside the sandbox. It confirms the
/// ceilings before anything untrusted starts, starts the sandbox, and reports
/// what the kernel recorded once the sandbox's last process is gone.
pub fn guard(dir: &Path) -> Result<()> {
    // SAFETY: plain calls on this process. Losing the worker ends the check.
    unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) };
    let run = dir.join("run");
    let mut text = String::new();
    File::open(run.join("spec.json"))?
        .take(8 * 1024 * 1024)
        .read_to_string(&mut text)?;
    let spec: Spec = serde_json::from_str(&text)?;
    if unsafe { libc::getppid() } as u32 != spec.parent || spec.argv.is_empty() {
        std::process::exit(125);
    }
    let mut status = File::options()
        .write(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(run.join("status"))?;
    let mut tell = |report: &Report| -> Result<()> {
        let mut line = serde_json::to_vec(report)?;
        line.push(b'\n');
        status.write_all(&line)?;
        Ok(())
    };
    let refuse = |tell: &mut dyn FnMut(&Report) -> Result<()>, reason: &str| -> ! {
        let _ = tell(&Report::Refused {
            reason: reason.into(),
        });
        std::process::exit(125)
    };
    let cgroup = fs::read_to_string("/proc/self/cgroup")
        .ok()
        .and_then(|t| scope_path(&t, &spec.unit));
    let Some(cgroup) = cgroup else {
        refuse(&mut tell, NO_LIMITS)
    };
    let base = sysfs(&cgroup);
    let read = |name: &str| {
        fs::read_to_string(base.join(name))
            .ok()
            .map(|t| t.trim().to_owned())
    };
    if !ceilings(&read, &spec) {
        refuse(&mut tell, NO_LIMITS);
    }
    tell(&Report::Ready { cgroup })?;

    // The sandbox's shell knows the two pipes by these numbers.
    let mut pipes = vec![];
    if spec.driven {
        for (name, write, want) in [("ask", false, looks::ASK), ("say", true, looks::SAY)] {
            let file = File::options()
                .read(!write)
                .write(write)
                .custom_flags(libc::O_NOFOLLOW)
                .open(run.join(name))?;
            // SAFETY: duplicates an owned descriptor to a number that is free.
            let at = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_DUPFD_CLOEXEC, want) };
            if at != want {
                refuse(&mut tell, SETUP);
            }
            // SAFETY: the new descriptor has no other owner.
            pipes.push(unsafe { OwnedFd::from_raw_fd(at) });
        }
    }
    let driven = spec.driven;
    let (seen, started) = io::pipe()?;
    let fd = started.as_raw_fd();
    let file_bytes = spec.file_bytes;
    let mut cmd = Command::new(&spec.argv[0]);
    cmd.arg("--json-status-fd")
        .arg(fd.to_string())
        .args(&spec.argv[1..])
        .env_clear()
        .stdin(Stdio::null());
    // SAFETY: only async-signal-safe calls run between fork and exec.
    unsafe {
        cmd.pre_exec(move || {
            if libc::fcntl(fd, libc::F_SETFD, 0) < 0 {
                return Err(io::Error::last_os_error());
            }
            for pipe in [looks::ASK, looks::SAY] {
                if driven && libc::fcntl(pipe, libc::F_SETFD, 0) < 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            for (resource, cap) in [(libc::RLIMIT_CORE, 0), (libc::RLIMIT_FSIZE, file_bytes)] {
                let limit = libc::rlimit {
                    rlim_cur: cap,
                    rlim_max: cap,
                };
                if libc::setrlimit(resource, &limit) < 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            // When the kernel must free memory, prefer the check over this
            // supervisor. Failure here only loses that preference.
            let f = libc::open(
                c"/proc/self/oom_score_adj".as_ptr(),
                libc::O_WRONLY | libc::O_CLOEXEC,
            );
            if f >= 0 {
                libc::write(f, b"1000".as_ptr().cast(), 4);
                libc::close(f);
            }
            Ok(())
        });
    }
    let Ok(mut child) = cmd.spawn() else {
        refuse(&mut tell, NO_SANDBOX)
    };
    drop(cmd);
    drop(started);
    drop(pipes);
    let exit = child.wait()?;
    // The sandbox reports its first process on this pipe once every namespace
    // is in place. Silence means the command never started.
    let mut note = [0u8; 4096];
    // SAFETY: a non-blocking read into a local buffer from an owned pipe.
    let n = unsafe {
        libc::fcntl(seen.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK);
        libc::read(seen.as_raw_fd(), note.as_mut_ptr().cast(), note.len())
    };
    let started = n > 0 && String::from_utf8_lossy(&note[..n as usize]).contains("\"child-pid\"");
    // The sandbox's process namespace ends with its first process, which ends
    // everything else in it. Wait until only this supervisor is left.
    let deadline = Instant::now() + Duration::from_secs(5);
    let alone = loop {
        let members = read("cgroup.procs").map(|t| t.lines().count());
        if members == Some(1) {
            break true;
        }
        if Instant::now() >= deadline {
            break false;
        }
        thread::sleep(Duration::from_millis(5));
    };
    tell(&Report::Done {
        started,
        exit: exit.code(),
        signal: exit.signal(),
        oom_kills: number(&read("memory.events").unwrap_or_default(), "oom_kill"),
        task_hits: number(&read("pids.events").unwrap_or_default(), "max"),
        peak: read("memory.peak").and_then(|t| t.parse().ok()),
        alone,
    })?;
    Ok(())
}

// --------------------------------------------------------------- host files

/// Remove a folder a check could write. Links are never followed. Folders the
/// check made unreadable are given back to their owner first.
pub(super) fn wipe(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
        Ok(meta) if !meta.is_dir() => return fs::remove_file(path),
        Ok(_) => {}
    }
    if fs::remove_dir_all(path).is_ok() {
        return Ok(());
    }
    space::unlock(path);
    fs::remove_dir_all(path)
}

/// Bytes a folder holds, never following a link. A file counts at its full
/// length even when the filesystem compresses it or has not yet allocated it,
/// so the ceiling means the same on every filesystem. `None` when a folder
/// cannot be listed, which a check could use to hide what it wrote.
pub(super) fn usage(root: &Path, enough: u64) -> Option<u64> {
    let mut total = 0u64;
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => return None,
        };
        for entry in entries {
            let Ok(entry) = entry else { return None };
            // An entry can vanish between listing and reading. That is fine.
            let Ok(meta) = entry.metadata() else { continue };
            let held = meta.blocks().saturating_mul(512);
            total = total.saturating_add(if meta.is_file() {
                held.max(meta.len())
            } else {
                held
            });
            if total > enough {
                return Some(total);
            }
            if meta.is_dir() {
                stack.push(entry.path());
            }
        }
    }
    Some(total)
}

/// Let the owner write every folder and file in a kept cache. A build that
/// copied a read-only file out of the store could not replace it otherwise.
/// Links are never followed.
fn loosen(root: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let want = match (meta.is_dir(), meta.is_file()) {
                (true, _) => 0o700,
                (_, true) => 0o200,
                _ => continue,
            };
            if meta.mode() & want != want {
                let open = fs::Permissions::from_mode(meta.mode() & 0o7777 | want);
                let _ = fs::set_permissions(entry.path(), open);
            }
            if meta.is_dir() {
                stack.push(entry.path());
            }
        }
    }
}

fn folder(path: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}

fn put(path: &Path, text: &str, mode: u32) -> io::Result<()> {
    File::options()
        .write(true)
        .create_new(true)
        .mode(mode)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?
        .write_all(text.as_bytes())
}

struct Stage {
    scope: &'static str,
    run: PathBuf,
    kept: Option<PathBuf>,
    argv: Vec<String>,
}

/// Everything the sandbox needs, prepared before any untrusted process
/// exists. An error is the plain reason nothing ran.
fn stage(dir: &Path, runner: &Runner, check: &Check) -> std::result::Result<Stage, &'static str> {
    let bwrap = &*tools()
        .ok_or("This build has no Linux sandbox, so nothing ran.")?
        .bwrap;
    let scope = SCOPE
        .iter()
        .find(|p| Path::new(p).is_file())
        .ok_or("This computer has no service manager to enforce limits, so nothing ran.")?;
    if !runner.roots.iter().all(|root| system::present(root)) {
        return Err("A folder this runner lists is no longer on this computer, so nothing ran.");
    }
    let program = resolve(runner, &check.argv[0])
        .ok_or("The runner's search path no longer has this check's program, so nothing ran.")?;
    let shown = match &check.look {
        None => None,
        Some(look) => Some((
            resolve(runner, "sh")
                .ok_or("The runner's search path has no shell for a check of pages, so nothing ran.")?,
            resolve(runner, &look.browser).ok_or(
                "The runner's search path no longer has the browser this check uses, so nothing ran.",
            )?,
        )),
    };
    let tree = dir.join("tree");
    let mut at = tree.clone();
    for part in check.folder.split('/').filter(|p| !p.is_empty()) {
        at.push(part);
        if !fs::symlink_metadata(&at).is_ok_and(|m| m.is_dir()) {
            return Err(
                "This check's folder is not in the copy at this checkpoint, so nothing ran.",
            );
        }
    }
    let run = dir.join("run");
    let kept = matches!(check.cache, Cache::Kept).then(|| dir.join("cache/kept"));
    let cache = kept.clone().unwrap_or_else(|| run.join("cache"));
    (|| -> io::Result<()> {
        wipe(&run)?;
        for part in ["home", "tmp", "etc"] {
            folder(&run.join(part))?;
        }
        for (path, whole) in system::settings(&runner.roots) {
            let at = run.join(path.trim_start_matches('/'));
            if whole {
                folder(&at)?;
            } else {
                put(&at, "", 0o444)?;
            }
        }
        if !runner.modules.is_empty() {
            // Tools such as Vite write beside the packages. Each check gets a
            // folder of its own for that, and the packages stay read-only.
            let own = run.join("modules");
            folder(&own)?;
            for entry in fs::read_dir(&runner.modules)? {
                let entry = entry?;
                symlink(entry.path(), own.join(entry.file_name()))?;
            }
        }
        folder(&cache)?;
        if let Some(kept) = &kept {
            loosen(kept);
        }
        let etc = run.join("etc");
        put(
            &etc.join("passwd"),
            "check:x:1000:1000:Formation check:/home/check:/bin/sh\n",
            0o444,
        )?;
        put(&etc.join("group"), "check:x:1000:\n", 0o444)?;
        put(
            &etc.join("hosts"),
            "127.0.0.1 localhost\n::1 localhost\n",
            0o444,
        )?;
        put(
            &etc.join("nsswitch.conf"),
            "passwd: files\ngroup: files\nhosts: files\n",
            0o444,
        )?;
        for (path, text) in &runner.files {
            let to = run.join("home").join(path);
            if let Some(parent) = to.parent() {
                folder(parent)?;
            }
            put(&to, text, 0o444)?;
        }
        if shown.is_some() && !system::whole(&runner.roots) {
            put(&etc.join("fonts.conf"), &looks::fonts(&runner.roots), 0o444)?;
        }
        let pipes: &[&str] = match shown {
            Some(_) => &["status", "ask", "say"],
            None => &["status"],
        };
        for name in pipes {
            let fifo = CString::new(run.join(name).as_os_str().as_bytes())
                .map_err(|_| io::ErrorKind::InvalidInput)?;
            // SAFETY: a valid NUL-terminated path.
            if unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) } != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    })()
    .map_err(|_| SETUP)?;

    let text = |p: &Path| p.to_str().map(str::to_owned).ok_or(SETUP);
    let mut argv: Vec<String> = [
        bwrap,
        "--unshare-all",
        "--unshare-user",
        "--disable-userns",
        "--die-with-parent",
        "--new-session",
        "--clearenv",
        "--cap-drop",
        "ALL",
        "--uid",
        "1000",
        "--gid",
        "1000",
        "--hostname",
        "formation-check",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
    ]
    .map(String::from)
    .to_vec();
    let mut add = |items: &[&str]| argv.extend(items.iter().map(|i| (*i).to_owned()));
    let whole = system::whole(&runner.roots);
    if !whole {
        add(&["--dir", "/bin", "--dir", "/usr/bin"]);
    }
    for item in system::mounts(&runner.roots) {
        add(&[&item]);
    }
    add(&["--ro-bind", &text(&run.join("etc"))?, "/etc"]);
    for (path, _) in system::settings(&runner.roots) {
        add(&["--ro-bind", path, path]);
    }
    add(&["--bind", &text(&run.join("tmp"))?, "/tmp"]);
    add(&["--bind", &text(&run.join("home"))?, "/home/check"]);
    add(&["--bind", &text(&cache)?, "/cache"]);
    add(&["--bind", &text(&tree)?, "/work"]);
    // Build tools and tests expect these names. They exist only when the
    // owner's search path provides them.
    for (name, to) in [
        ("sh", "/bin/sh"),
        ("bash", "/bin/bash"),
        ("env", "/usr/bin/env"),
    ] {
        if let Some(found) = resolve(runner, name).filter(|_| !whole) {
            add(&["--symlink", &found, to]);
        }
    }
    if !runner.modules.is_empty() {
        add(&["--bind", &text(&run.join("modules"))?, "/node_modules"]);
    }
    let path = runner.path.join(":");
    for (key, value) in [
        ("HOME", "/home/check"),
        ("USER", "check"),
        ("LOGNAME", "check"),
        ("LANG", "C.UTF-8"),
        ("TMPDIR", "/tmp"),
        ("PATH", &path),
    ] {
        add(&["--setenv", key, value]);
    }
    for (key, value) in &runner.env {
        add(&["--setenv", key, value]);
    }
    if let Some(look) = &check.look {
        add(&["--setenv", "PORT", &look.port.to_string()]);
        if !whole {
            add(&["--setenv", "FONTCONFIG_FILE", "/etc/fonts.conf"]);
        }
    }
    let start = if check.folder.is_empty() {
        "/work".to_owned()
    } else {
        format!("/work/{}", check.folder)
    };
    add(&["--chdir", &start, "--"]);
    let mut server = vec![program];
    server.extend(check.argv[1..].iter().cloned());
    argv.extend(match &shown {
        Some((shell, browser)) => looks::command(shell, browser, server),
        None => server,
    });
    Ok(Stage {
        scope,
        run,
        kept,
        argv,
    })
}

// ------------------------------------------------------------------ running

struct Tail {
    total: AtomicU64,
    bytes: Mutex<VecDeque<u8>>,
}

enum Cause {
    Time,
    Stop,
    Output,
    Disk,
    Hidden,
    Setup,
    /// Every page was looked at, so the browser and the server may go.
    Shown,
}

/// The supervisor's last report.
struct Ended {
    started: bool,
    exit: Option<i32>,
    signal: Option<i32>,
    oom_kills: u64,
    task_hits: u64,
    peak: Option<u64>,
}

/// How a check ended, before the ledger has it.
#[derive(Serialize, Deserialize)]
pub(super) struct Finish {
    pub outcome: Outcome,
    pub detail: Detail,
    pub output: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<Shot>,
    /// The pictures by digest, in base64, until they are kept.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pictures: BTreeMap<String, String>,
    #[serde(skip)]
    pub cgroup: Option<String>,
    /// The service manager gave no scope, so nothing of the check started.
    /// It does that for a moment while the system is being upgraded.
    #[serde(skip)]
    pub unplaced: bool,
}

pub(super) fn refused(reason: &str) -> Finish {
    Finish {
        outcome: Outcome::Refused,
        detail: Detail {
            reason: reason.into(),
            ended: true,
            ..Default::default()
        },
        output: String::new(),
        looks: vec![],
        pictures: BTreeMap::new(),
        cgroup: None,
        unplaced: false,
    }
}

/// True once the scope holds no process or no longer exists.
fn gone(cgroup: &Path, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    loop {
        match fs::read_to_string(cgroup.join("cgroup.procs")) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return true,
            Ok(text) if text.trim().is_empty() => return true,
            _ => {}
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// End every process in the scope at once, then confirm none is left.
pub(super) fn end(cgroup: &Path) -> bool {
    if gone(cgroup, Duration::ZERO) {
        return true;
    }
    let _ = fs::write(cgroup.join("cgroup.kill"), "1");
    gone(cgroup, Duration::from_secs(10))
}

/// Where the service manager places a scope started for this user.
pub(super) fn usual(unit: &str) -> PathBuf {
    // SAFETY: getuid cannot fail.
    let uid = unsafe { libc::getuid() };
    PathBuf::from(format!(
        "{CGROUPS}/user.slice/user-{uid}.slice/user@{uid}.service/app.slice/{unit}.scope"
    ))
}

fn span(millis: u64) -> String {
    match millis / 1000 {
        0 => "under a second".into(),
        1 => "1 second".into(),
        n => format!("{n} seconds"),
    }
}

/// The readable tail of a check's output. Control and direction characters
/// are dropped so the text cannot steer a terminal or reorder a line, and
/// colour codes go as a whole, because their remains hide the words.
pub(super) fn readable(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_ref();
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if c == '\u{1b}' && rest.starts_with('[') {
            let end = 1 + rest[1..]
                .bytes()
                .take_while(|b| (0x20..0x40).contains(b))
                .count();
            if rest
                .as_bytes()
                .get(end)
                .is_some_and(|b| (0x40..0x7f).contains(b))
            {
                rest = &rest[end + 1..];
            }
        } else if matches!(c, '\n' | '\t') || !hidden(c) {
            out.push(c);
        }
    }
    out
}

fn run(
    dir: &Path,
    unit: &str,
    runner: &Runner,
    check: &Check,
    progress: &mut dyn FnMut(u64, u64),
) -> Finish {
    let stage = match stage(dir, runner, check) {
        Ok(stage) => stage,
        Err(reason) => return refused(reason),
    };
    let limits = &check.limits;
    let spec = Spec {
        parent: std::process::id(),
        unit: unit.into(),
        memory: limits.memory_mib as u64 * 1024 * 1024,
        tasks: limits.tasks as u64 + SUPERVISORS,
        cpus: limits.cpus as u64,
        file_bytes: limits.disk_mib as u64 * 1024 * 1024,
        argv: stage.argv,
        driven: check.look.is_some(),
    };
    // Everything that can fail before a process exists.
    let prepared = (|| -> io::Result<_> {
        put(
            &stage.run.join("spec.json"),
            &serde_json::to_string(&spec)?,
            0o600,
        )?;
        let fifo = stage.run.join("status");
        let reports = File::options()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
            .open(&fifo)?;
        // Holding a writer keeps the reader from seeing an early end.
        let keep = File::options()
            .write(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&fifo)?;
        // SAFETY: clears O_NONBLOCK on an owned descriptor.
        if unsafe { libc::fcntl(reports.as_raw_fd(), libc::F_SETFL, 0) } < 0 {
            return Err(io::Error::last_os_error());
        }
        // Opened here first, so the supervisor never waits for this side.
        let driver = if spec.driven {
            let open = |name: &str, write: bool| {
                File::options()
                    .read(true)
                    .write(write)
                    .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
                    .open(stage.run.join(name))
            };
            Some((open("ask", true)?, open("say", false)?))
        } else {
            None
        };
        let (output, sink) = io::pipe()?;
        // SAFETY: getuid cannot fail.
        let uid = unsafe { libc::getuid() };
        let mut cmd = Command::new(stage.scope);
        // The user manager's address is fixed by the system, so the caller's
        // environment is not consulted.
        cmd.env_clear()
            .env("XDG_RUNTIME_DIR", format!("/run/user/{uid}"))
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path=/run/user/{uid}/bus"),
            )
            .args(["--user", "--scope", "--quiet", "--collect", "--unit", unit])
            .args(["-p", &format!("MemoryMax={}", spec.memory)])
            .args(["-p", "MemorySwapMax=0"])
            .args(["-p", &format!("TasksMax={}", spec.tasks)])
            .args(["-p", &format!("CPUQuota={}%", spec.cpus * 100)])
            .args(["-p", "OOMPolicy=continue", "--"])
            // An upgrade can replace this program's file while it works. This
            // name stays the program that is running.
            .arg(format!("/proc/{}/exe", std::process::id()))
            .arg("--workbench-guard")
            .arg(dir)
            .stdin(Stdio::null())
            .stdout(sink.try_clone()?)
            .stderr(sink);
        let child = cmd.spawn()?;
        Ok((child, reports, keep, output, driver))
    })();
    let Ok((mut child, reports, keep, mut output, driver)) = prepared else {
        let _ = wipe(&stage.run);
        return refused(SETUP);
    };

    let tail = Arc::new(Tail {
        total: AtomicU64::new(0),
        bytes: Mutex::new(VecDeque::new()),
    });
    let reader = thread::spawn({
        let tail = tail.clone();
        move || {
            let mut chunk = vec![0u8; 64 * 1024];
            loop {
                match output.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        tail.total.fetch_add(n as u64, Ordering::Relaxed);
                        let mut kept = tail.bytes.lock().unwrap_or_else(|e| e.into_inner());
                        kept.extend(&chunk[..n]);
                        let extra = kept.len().saturating_sub(OUTPUT_TAIL);
                        kept.drain(..extra);
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
        }
    });
    let (tx, rx) = mpsc::channel::<Report>();
    let listener = thread::spawn(move || {
        for line in BufReader::new(reports).lines() {
            let Ok(line) = line else { break };
            if let Ok(report) = serde_json::from_str(&line)
                && tx.send(report).is_err()
            {
                break;
            }
        }
    });

    let quit = Arc::new(AtomicBool::new(false));
    let mut driver = check.look.as_ref().zip(driver).map(|(look, (ask, say))| {
        let (look, quit) = (look.clone(), quit.clone());
        let ended = stage.run.join("tmp").join(looks::ENDED);
        thread::spawn(move || looks::drive(&look, ask, say, &quit, ended))
    });

    let begun = Instant::now();
    let tree = dir.join("tree");
    let disk_cap = spec.file_bytes;
    let tree_before = usage(&tree, u64::MAX).unwrap_or(0);
    let measure = || -> Option<u64> {
        let enough = disk_cap.saturating_add(tree_before);
        let mut used = usage(&stage.run, enough)?;
        if let Some(kept) = &stage.kept {
            used = used.saturating_add(usage(kept, enough)?);
        }
        let grown = usage(&tree, enough)?.saturating_sub(tree_before);
        Some(used.saturating_add(grown))
    };
    let (mut cgroup, mut name): (Option<PathBuf>, Option<String>) = (None, None);
    let (mut done, mut refusal, mut cause) = (None, None, None);
    let (mut oom, mut hits, mut peak) = (0u64, 0u64, None::<u64>);
    let mut exited = false;
    let mut spoke = Instant::now();
    let (mut measured, mut every) = (Instant::now(), Duration::from_millis(500));
    let take = |report: Report,
                cgroup: &mut Option<PathBuf>,
                name: &mut Option<String>,
                done: &mut Option<Ended>,
                refusal: &mut Option<String>| match report {
        Report::Ready { cgroup: path } => {
            if scope_path(&format!("0::{path}"), unit).is_some() {
                *cgroup = Some(sysfs(&path));
                *name = Some(path);
            }
        }
        Report::Refused { reason } => *refusal = Some(reason),
        Report::Done {
            started,
            exit,
            signal,
            oom_kills,
            task_hits,
            peak,
            ..
        } => {
            *done = Some(Ended {
                started,
                exit,
                signal,
                oom_kills,
                task_hits,
                peak,
            })
        }
    };
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(report) => take(report, &mut cgroup, &mut name, &mut done, &mut refusal),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => thread::sleep(Duration::from_millis(50)),
        }
        if !matches!(child.try_wait(), Ok(None)) {
            exited = true;
            // The supervisor writes its last report before it exits.
            while let Ok(report) = rx.recv_timeout(Duration::from_millis(100)) {
                take(report, &mut cgroup, &mut name, &mut done, &mut refusal);
            }
            break;
        }
        let elapsed = begun.elapsed();
        let Some(scope) = &cgroup else {
            if elapsed > Duration::from_secs(30) {
                cause = Some(Cause::Setup);
                break;
            }
            continue;
        };
        let read = |name: &str| fs::read_to_string(scope.join(name)).unwrap_or_default();
        oom = oom.max(number(&read("memory.events"), "oom_kill"));
        hits = hits.max(number(&read("pids.events"), "max"));
        peak = read("memory.peak").trim().parse().ok().or(peak);
        let written = tail.total.load(Ordering::Relaxed);
        if elapsed >= Duration::from_secs(limits.seconds as u64) {
            cause = Some(Cause::Time);
        } else if fs::symlink_metadata(dir.join("stop")).is_ok() {
            cause = Some(Cause::Stop);
        } else if driver.as_ref().is_some_and(|d| d.is_finished()) {
            cause = Some(Cause::Shown);
        } else if written > limits.output_kib as u64 * 1024 {
            cause = Some(Cause::Output);
        } else if measured.elapsed() >= every {
            let before = Instant::now();
            match measure() {
                None => cause = Some(Cause::Hidden),
                Some(used) if used > disk_cap => cause = Some(Cause::Disk),
                Some(_) => {}
            }
            every = (before.elapsed() * 20).max(Duration::from_millis(500));
            measured = Instant::now();
        }
        if cause.is_some() {
            break;
        }
        if spoke.elapsed() >= Duration::from_secs(2) {
            progress(elapsed.as_secs(), written);
            spoke = Instant::now();
        }
    }

    // Find the scope even when the supervisor never reported it.
    if cgroup.is_none() {
        let seen = fs::read_to_string(format!("/proc/{}/cgroup", child.id()))
            .ok()
            .and_then(|t| scope_path(&t, unit))
            .map(|path| sysfs(&path));
        cgroup = seen.or_else(|| Some(usual(unit)).filter(|p| p.exists()));
    }
    let ended = match &cgroup {
        Some(scope) => {
            let cleared = end(scope);
            if !exited {
                let _ = child.kill();
            }
            cleared
        }
        None => {
            if !exited {
                let _ = child.kill();
            }
            true
        }
    };
    if ended {
        let _ = child.wait();
    }
    drop(keep);
    quit.store(true, Ordering::Relaxed);
    let looked = driver
        .take()
        .map(|d| d.join().unwrap_or_default())
        .unwrap_or_default();
    let (told, fault) = looks::told(&looked.shots);
    if ended {
        // Every writer is gone, so both threads reach the end of their pipe.
        let _ = reader.join();
        let _ = listener.join();
    }

    let millis = begun.elapsed().as_millis() as u64;
    let took = span(millis);
    let mut exit = None;
    if let Some(last) = &done {
        oom = oom.max(last.oom_kills);
        hits = hits.max(last.task_hits);
        peak = last.peak.or(peak);
    }
    let memory = format!(
        "A process was ended at the {} MiB memory ceiling.",
        limits.memory_mib
    );
    let unplaced =
        ended && name.is_none() && cause.is_none() && refusal.is_none() && done.is_none();
    let (outcome, mut reason) = match (cause, refusal, &done) {
        (Some(Cause::Time), ..) => (
            Outcome::TimedOut,
            format!(
                "Ran past its {} second limit and was ended.",
                limits.seconds
            ),
        ),
        (Some(Cause::Stop), ..) => (
            Outcome::Stopped,
            format!("Stopped on request after {took}."),
        ),
        (Some(Cause::Output), ..) => (
            Outcome::Limit,
            format!(
                "Wrote more than {} KiB of output and was ended.",
                limits.output_kib
            ),
        ),
        (Some(Cause::Disk), ..) => (
            Outcome::Limit,
            format!(
                "Used more than {} MiB of disk and was ended.",
                limits.disk_mib
            ),
        ),
        (Some(Cause::Hidden), ..) => (
            Outcome::Limit,
            "Made a folder that cannot be measured and was ended.".into(),
        ),
        (Some(Cause::Setup), ..) => (Outcome::Refused, NO_LIMITS.into()),
        (Some(Cause::Shown), ..) if oom > 0 => (Outcome::Limit, memory),
        (Some(Cause::Shown), ..) => match (&looked.lost, fault) {
            (Some(why), _) => (Outcome::Interrupted, why.clone()),
            (None, Some(fault)) => (Outcome::Failed, fault),
            (None, None) => (
                Outcome::Passed,
                format!(
                    "Took {} in {took}.",
                    super::cycle::count(looked.shots.len(), "picture", "pictures")
                ),
            ),
        },
        (None, Some(reason), _) => (Outcome::Refused, reason),
        (None, None, Some(Ended { started: false, .. })) => (Outcome::Refused, NO_SANDBOX.into()),
        (None, None, _) if name.is_none() => (Outcome::Refused, NO_LIMITS.into()),
        (None, None, _) if oom > 0 => (Outcome::Limit, memory),
        // The browser itself ended. What the server did says nothing.
        (None, None, _) if check.look.is_some() => (
            Outcome::Interrupted,
            "The browser ended before it showed every page, so there is no result.".into(),
        ),
        (None, None, Some(Ended { exit: Some(0), .. })) => {
            exit = Some(0);
            (Outcome::Passed, format!("Passed in {took}."))
        }
        (
            None,
            None,
            Some(Ended {
                exit: Some(code), ..
            }),
        ) => {
            exit = Some(*code);
            (
                Outcome::Failed,
                format!("Failed with exit code {code} after {took}."),
            )
        }
        (None, None, Some(Ended { signal, .. })) => (
            Outcome::Failed,
            format!("Ended by signal {} after {took}.", signal.unwrap_or(0)),
        ),
        (None, None, None) => (
            Outcome::Failed,
            "Ended without a result because its supervisor was lost.".into(),
        ),
    };
    if hits > 0 && outcome == Outcome::Failed {
        reason.push_str(" It reached its task ceiling.");
    }
    if !ended {
        reason.push_str(" Formation could not confirm that every process ended.");
    }
    let bytes: Vec<u8> = tail
        .bytes
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .copied()
        .collect();
    let mut output = readable(&bytes);
    if check.look.is_some() {
        if !output.is_empty() && !output.ends_with('\n') {
            output.push('\n');
        }
        if outcome == Outcome::Interrupted {
            output.push_str(&looks::log(&stage.run));
        }
        output.push_str(&told);
    }
    Finish {
        outcome,
        looks: looked.shots,
        pictures: looked
            .pictures
            .iter()
            .map(|(sha, png)| {
                let text = base64::engine::general_purpose::STANDARD.encode(png);
                (sha.clone(), text)
            })
            .collect(),
        detail: Detail {
            reason,
            exit,
            millis,
            output_bytes: tail.total.load(Ordering::Relaxed),
            peak_memory: peak,
            left_behind: None,
            ended,
        },
        output,
        cgroup: name,
        unplaced,
    }
}

/// Entries the check changed or created in the tree, counted by sandboxed Git.
fn leftovers(dir: &Path) -> Option<usize> {
    space::unlock(&dir.join("tree"));
    let out = Call::new(&[
        "status",
        "--porcelain=v1",
        "-z",
        "--no-renames",
        "--untracked-files=normal",
        "--ignored=traditional",
    ])
    .space(dir)
    .env(COPY)
    .limit(1024 * 1024)
    .seconds(60)
    .run()
    .ok()?;
    Some(out.split(|c| *c == 0).filter(|i| !i.is_empty()).count())
}

/// The newest finished result of this check at the copy's current checkpoint
/// under the current grant, if it ran to an end of its own. A stopped,
/// interrupted or refused check measured nothing and is never reused.
pub(super) fn known(db: &Connection, id: &str, name: &str) -> Result<Option<Record>> {
    let space = space::load(db, id)?;
    match saved(db, space.project)? {
        Some(saved) => known_with(db, id, &saved, name),
        None => Ok(None),
    }
}

/// The same under this grant, or under the variation on it that is used.
pub(super) fn known_with(
    db: &Connection,
    id: &str,
    saved: &Saved,
    name: &str,
) -> Result<Option<Record>> {
    let space = space::load(db, id)?;
    let Some(check) = saved.runner.checks.iter().find(|c| c.name == name) else {
        return Ok(None);
    };
    let command = snapshot::hash(&serde_json::to_vec(&(&saved.digest, check, &space.head))?);
    // A result says something only about the computer that measured it.
    let place = remote::place(db, space.project)?.map_or_else(String::new, |p| p.name);
    let row: Option<i64> = db
        .query_row(
            "SELECT id FROM checks WHERE space=? AND command=? AND settled=1 AND placed=?
             AND outcome IN ('passed','failed','timed_out','limit') ORDER BY id DESC LIMIT 1",
            params![id, command, place],
            |r| r.get(0),
        )
        .optional()?;
    row.map(|row| record(db, row)).transpose()
}

pub(super) fn record(db: &Connection, row: i64) -> Result<Record> {
    let mut found = records(db, "id=?", row.to_string())?;
    found
        .pop()
        .ok_or_else(|| "That result no longer exists.".into())
}

fn records(db: &Connection, filter: &str, value: String) -> Result<Vec<Record>> {
    let mut q = db.prepare(&format!(
        "SELECT id,space,checkpoint,name,command,outcome,detail,output,started,finished,placed,looks
         FROM checks WHERE {filter} ORDER BY id DESC LIMIT 50"
    ))?;
    let rows = q
        .query_map([value], |r| {
            Ok((
                Record {
                    id: r.get(0)?,
                    space: r.get(1)?,
                    checkpoint: r.get(2)?,
                    name: r.get(3)?,
                    command: r.get(4)?,
                    outcome: Outcome::Running,
                    detail: Detail::default(),
                    output: r.get(7)?,
                    started: r.get(8)?,
                    finished: r.get(9)?,
                    place: r.get(10)?,
                    looks: vec![],
                },
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(11)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(mut record, outcome, detail, looks)| {
            record.outcome = Outcome::parse(&outcome).ok_or("Unknown check outcome.")?;
            record.detail = serde_json::from_str(&detail)?;
            record.looks = serde_json::from_str(&looks)?;
            Ok(record)
        })
        .collect()
}

/// Newest first, at most fifty.
pub(super) fn results(db: &Connection, id: &str) -> Result<Vec<Record>> {
    space::load(db, id)?;
    let mut found = records(db, "space=?", id.to_owned())?;
    // A list says which pictures there are. One result says what is on them.
    for shot in found.iter_mut().flat_map(|r| &mut r.looks) {
        shot.seen.clear();
    }
    Ok(found)
}

/// Run one granted check at the copy's current checkpoint. The copy stays
/// locked for the whole run. `progress` receives elapsed seconds and output
/// bytes about every two seconds.
pub(super) fn check(
    db: &mut Connection,
    id: &str,
    name: &str,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Record> {
    let project = space::load(db, id)?.project;
    let saved =
        saved(db, project)?.ok_or("Save a runner for this project before running checks.")?;
    check_with(db, id, &saved, name, progress)
}

/// Run one check of a grant, or of the variation on it that is being tried.
pub(super) fn check_with(
    db: &mut Connection,
    id: &str,
    saved: &Saved,
    name: &str,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Record> {
    check_then(db, id, saved, name, progress, &mut |_| {})
}

/// The same, with a look at the copy's files as the check left them. Every
/// process has ended by then. A check on another computer shows none.
pub(super) fn check_then(
    db: &mut Connection,
    id: &str,
    saved: &Saved,
    name: &str,
    progress: &mut dyn FnMut(u64, u64),
    after: &mut dyn FnMut(&Path),
) -> Result<Record> {
    let dir = space::dir(id)?;
    let _writer = space::lock(&dir)?;
    let space = space::load(db, id)?;
    let check = saved
        .runner
        .checks
        .iter()
        .find(|c| c.name == name)
        .ok_or("This project's runner has no check with that name.")?;
    repos::current(db, &space)?;
    let command = snapshot::hash(&serde_json::to_vec(&(&saved.digest, check, &space.head))?);
    let place = remote::place(db, space.project)?;
    // Another computer may hold the end of an earlier start of this check.
    if let Some(place) = &place
        && let Some(row) = remote::reclaim(db, place, &dir, id, &command, progress)?
    {
        return record(db, row);
    }
    let unit = format!("formation-check-{}", nonce()?);
    // A stop request left from an earlier run must not end this one. It is
    // cleared before the result row exists, so a later request is never lost.
    let _ = fs::remove_file(dir.join("stop"));
    if place.is_none() {
        space::restore(&dir, &space.head)?;
    }
    let waiting = serde_json::to_string(&Detail {
        reason: "Running.".into(),
        ..Default::default()
    })?;
    db.execute(
        "INSERT INTO checks(space,checkpoint,name,command,outcome,detail,output,started,unit,settled,
            place,placed)
         VALUES(?,?,?,?,'running',?,'',?,?,0,?,?)",
        params![
            id,
            space.head,
            name,
            command,
            waiting,
            now(),
            unit,
            place.as_ref().map(|p| p.id),
            place.as_ref().map_or("", |p| &p.name)
        ],
    )?;
    let row = db.last_insert_rowid();
    let finish = match &place {
        Some(place) => {
            let job = remote::Job::new(&unit, &space, &saved.runner, check);
            remote::check(db, place, &dir, &job, progress)?
        }
        None => execute_then(
            &dir,
            &unit,
            &saved.runner,
            check,
            &space.head,
            progress,
            after,
        ),
    };
    conclude(db, row, &unit, finish)?;
    let _ = fs::remove_file(dir.join("stop"));
    record(db, row)
}

/// Write down how a check ended.
pub(super) fn conclude(db: &Connection, row: i64, unit: &str, finish: Finish) -> Result<()> {
    let mut shots = looks::safe(finish.looks);
    if !shots.is_empty() {
        let space: String =
            db.query_row("SELECT space FROM checks WHERE id=?", [row], |r| r.get(0))?;
        let pictures = finish
            .pictures
            .iter()
            .filter_map(|(sha, text)| {
                let png = base64::engine::general_purpose::STANDARD
                    .decode(text)
                    .ok()?;
                Some((sha.clone(), png))
            })
            .collect();
        let kept = looks::keep(&space::dir(&space)?, &pictures);
        for shot in &mut shots {
            if !kept.contains(&shot.sha256) {
                shot.sha256.clear();
            }
        }
    }
    db.execute(
        "UPDATE checks SET outcome=?,detail=?,output=?,finished=?,unit=?,settled=?,looks=? WHERE id=?",
        params![
            finish.outcome.code(),
            serde_json::to_string(&finish.detail)?,
            finish.output,
            now(),
            finish.cgroup.as_deref().unwrap_or(unit),
            finish.detail.ended as i64,
            serde_json::to_string(&shots)?,
            row
        ],
    )?;
    Ok(())
}

/// Run one check in a copy that stands at `head`, and leave it as it was.
/// The caller holds the copy's lock.
pub(super) fn execute(
    dir: &Path,
    unit: &str,
    runner: &Runner,
    check: &Check,
    head: &str,
    progress: &mut dyn FnMut(u64, u64),
) -> Finish {
    execute_then(dir, unit, runner, check, head, progress, &mut |_| {})
}

fn execute_then(
    dir: &Path,
    unit: &str,
    runner: &Runner,
    check: &Check,
    head: &str,
    progress: &mut dyn FnMut(u64, u64),
    after: &mut dyn FnMut(&Path),
) -> Finish {
    let mut finish = run(dir, unit, runner, check, progress);
    for wait in UNPLACED {
        if !finish.unplaced {
            break;
        }
        let since = Instant::now();
        while since.elapsed() < wait && !dir.join("stop").exists() {
            thread::sleep(Duration::from_millis(100));
        }
        if wipe(&dir.join("run")).is_err() {
            break;
        }
        // A stop left meanwhile ends this one as it would end any other.
        finish = run(dir, unit, runner, check, progress);
    }
    if finish.detail.ended {
        if finish.outcome != Outcome::Refused {
            finish.detail.left_behind = leftovers(dir);
        }
        after(&dir.join("tree"));
        // Best effort. Every later operation restores the tree again first.
        let _ = space::restore(dir, head);
        let _ = wipe(&dir.join("run"));
        // A check Formation had to end was killed in the middle of its
        // writing, so the cache it kept is not carried forward.
        if matches!(check.cache, Cache::Kept)
            && matches!(
                finish.outcome,
                Outcome::Stopped | Outcome::TimedOut | Outcome::Limit
            )
        {
            let _ = wipe(&dir.join("cache/kept"));
        }
    }
    finish
}

/// Leave a stop request for the check running in this copy. True means the
/// request was left. It never means anything has ended yet.
pub(super) fn stop(db: &Connection, id: &str) -> Result<bool> {
    let dir = space::dir(id)?;
    space::load(db, id)?;
    let running = db
        .prepare("SELECT 1 FROM checks WHERE space=? AND outcome='running'")?
        .exists([id])?;
    // A held lock with a running row is the check itself.
    if !running || matches!(space::try_lock(&dir), Ok(Some(_))) {
        return Ok(false);
    }
    File::options()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(dir.join("stop"))?;
    Ok(true)
}

/// Close out checks whose worker was lost and re-confirm any whose end was
/// uncertain. False means processes may still be alive in this copy. A check
/// on another computer never touches this copy. The next check there asks for
/// its result.
pub(super) fn settle(db: &Connection, id: &str) -> Result<bool> {
    let far = db
        .prepare(
            "SELECT 1 FROM checks WHERE space=? AND settled=0 AND place IS NOT NULL
             AND outcome='running'",
        )?
        .exists([id])?;
    if far
        && let Ok(dir) = space::dir(id)
        && let Ok(Some(_writer)) = space::try_lock(&dir)
    {
        let detail = Detail {
            reason: "Formation stopped following this check. It may still be running on the other computer, within its time limit. The next check there asks for its result.".into(),
            ..Detail::default()
        };
        db.execute(
            "UPDATE checks SET outcome='interrupted',detail=?,finished=?
             WHERE space=? AND settled=0 AND place IS NOT NULL AND outcome='running'",
            params![serde_json::to_string(&detail)?, now(), id],
        )?;
    }
    let open: Vec<(i64, String, String, String)> = db
        .prepare(
            "SELECT id,unit,outcome,detail FROM checks
             WHERE space=? AND settled=0 AND place IS NULL",
        )?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if open.is_empty() {
        return Ok(true);
    }
    // A held lock means a live worker owns these rows.
    let Ok(dir) = space::dir(id) else {
        return Ok(true);
    };
    let Ok(Some(_writer)) = space::try_lock(&dir) else {
        return Ok(true);
    };
    let mut clear = true;
    for (row, unit, outcome, detail) in open {
        let scope = if unit.starts_with('/') {
            sysfs(&unit)
        } else {
            usual(&unit)
        };
        let ended = end(&scope);
        clear &= ended;
        let mut detail: Detail = serde_json::from_str(&detail).unwrap_or_default();
        detail.ended = ended;
        if outcome == "running" {
            detail.reason = if ended {
                "Formation stopped while this check was running. There is no result.".into()
            } else {
                format!(
                    "Formation stopped while this check was running. There is no result. {}",
                    "Formation could not confirm that every process ended."
                )
            };
            db.execute(
                "UPDATE checks SET outcome='interrupted',detail=?,finished=?,settled=? WHERE id=?",
                params![serde_json::to_string(&detail)?, now(), ended as i64, row],
            )?;
        } else if ended {
            detail.reason = detail
                .reason
                .replace(" Formation could not confirm that every process ended.", "");
            db.execute(
                "UPDATE checks SET detail=?,settled=1 WHERE id=?",
                params![serde_json::to_string(&detail)?, row],
            )?;
        }
    }
    if clear {
        let _ = wipe(&dir.join("run"));
        let _ = fs::remove_file(dir.join("stop"));
        // Each of these checks lost its worker or its end was uncertain. A
        // kept cache may hold half-written files, so it starts again.
        let _ = wipe(&dir.join("cache/kept"));
    }
    Ok(clear)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> Spec {
        Spec {
            driven: false,
            parent: 1,
            unit: "formation-check-abc".into(),
            memory: 268_435_456,
            tasks: 67,
            cpus: 2,
            file_bytes: 1,
            argv: vec![],
        }
    }

    #[test]
    fn a_program_is_found_through_a_linked_folder() {
        let own = locate(&search(), "cargo").filter(|p| p.starts_with("/nix/store"));
        let Some(own) = own else {
            return; // Rust on this computer does not come from Nix.
        };
        let temp = std::env::temp_dir().join(format!("formation-locate-{}", std::process::id()));
        fs::create_dir(&temp).unwrap();
        let link = temp.join("bin");
        std::os::unix::fs::symlink(own.parent().unwrap(), &link).unwrap();
        let found = locate(std::slice::from_ref(&link), "cargo");
        let absent = locate(&[link], "no-such-program");
        fs::remove_dir_all(&temp).unwrap();
        assert!(found.is_some_and(|p| p.starts_with("/nix/store") && p.ends_with("cargo")));
        assert_eq!(absent, None);
    }

    #[test]
    fn only_the_exact_ceilings_are_accepted() {
        let files =
            |memory: &'static str, swap: &'static str, pids: &'static str, cpu: &'static str| {
                move |name: &str| -> Option<String> {
                    Some(
                        match name {
                            "memory.max" => memory,
                            "memory.swap.max" => swap,
                            "pids.max" => pids,
                            "cpu.max" => cpu,
                            _ => return None,
                        }
                        .to_owned(),
                    )
                }
            };
        assert!(ceilings(
            &files("268435456", "0", "67", "200000 100000"),
            &spec()
        ));
        assert!(ceilings(
            &files("268435456", "0", "67", "100000 50000"),
            &spec()
        ));
        for (memory, swap, pids, cpu) in [
            ("max", "0", "67", "200000 100000"),
            ("268435457", "0", "67", "200000 100000"),
            ("268435456", "max", "67", "200000 100000"),
            ("268435456", "0", "max", "200000 100000"),
            ("268435456", "0", "68", "200000 100000"),
            ("268435456", "0", "67", "max 100000"),
            ("268435456", "0", "67", "300000 100000"),
            ("268435456", "0", "67", "0 0"),
            ("268435456", "0", "67", ""),
        ] {
            assert!(
                !ceilings(&files(memory, swap, pids, cpu), &spec()),
                "{memory} {swap} {pids} {cpu}"
            );
        }
        assert!(!ceilings(&|_| None, &spec()));
    }

    #[test]
    fn a_scope_is_recognised_by_its_exact_unit() {
        let own = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/formation-check-abc.scope\n";
        assert_eq!(
            scope_path(own, "formation-check-abc").as_deref(),
            Some(
                "/user.slice/user-1000.slice/user@1000.service/app.slice/formation-check-abc.scope"
            )
        );
        for text in [
            "0::/user.slice/app.slice/other.scope\n",
            "0::/user.slice/formation-check-abc.scope/child\n",
            "0::/user.slice/../formation-check-abc.scope\n",
            "0::/user.slice/xformation-check-abc.scope\n",
            "1:name=systemd:/formation-check-abc.scope\n",
            "",
        ] {
            assert_eq!(scope_path(text, "formation-check-abc"), None, "{text}");
        }
    }

    #[test]
    fn kernel_counters_are_read_by_exact_name() {
        let events = "low 0\nhigh 0\nmax 4\noom 2\noom_kill 3\noom_group_kill 9\n";
        assert_eq!(number(events, "oom_kill"), 3);
        assert_eq!(number(events, "oom"), 2);
        assert_eq!(number(events, "max"), 4);
        assert_eq!(number(events, "absent"), 0);
        assert_eq!(number("max notanumber\n", "max"), 0);
    }

    #[test]
    fn output_keeps_text_and_drops_control_characters() {
        let raw = b"ok\tline\n\x1b[31mred\x1b[0m\r\n\xff\xfeend\xe2\x80\xae!";
        assert_eq!(readable(raw), "ok\tline\nred\n\u{fffd}\u{fffd}end!");
        assert_eq!(
            readable(b"\x1b[1;38;5;9mx\x1b[?25l\x1b[ \n\x1b[31"),
            "x[ \n[31"
        );
        assert_eq!(span(999), "under a second");
        assert_eq!(span(1999), "1 second");
        assert_eq!(span(41_000), "41 seconds");
    }

    #[test]
    fn disk_use_never_follows_links_and_notices_hidden_folders() {
        let root = std::env::temp_dir().join(format!("formation-usage-{}", nonce().unwrap()));
        folder(&root.join("a/b")).unwrap();
        fs::write(root.join("a/b/data"), vec![7u8; 256 * 1024]).unwrap();
        std::os::unix::fs::symlink("/", root.join("a/out")).unwrap();
        let used = usage(&root, u64::MAX).unwrap();
        assert!((256 * 1024..2 * 1024 * 1024).contains(&used), "{used}");
        // Stops counting once it has seen enough.
        assert!(usage(&root, 1).unwrap() > 1);
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(root.join("a/b"), fs::Permissions::from_mode(0o000)).unwrap();
        assert_eq!(usage(&root, u64::MAX), None);
        // Removal gives the folder back to its owner and leaves the link's target alone.
        wipe(&root).unwrap();
        assert!(!root.exists());
        assert!(Path::new("/proc").exists());
        wipe(&root).unwrap();
    }

    #[test]
    fn a_kept_cache_becomes_writable_without_following_links() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| fs::symlink_metadata(path).unwrap().mode() & 0o777;
        let root = std::env::temp_dir().join(format!("formation-loosen-{}", nonce().unwrap()));
        let outside = root.join("outside");
        let cache = root.join("cache");
        folder(&cache.join("build/out")).unwrap();
        fs::write(&outside, "store file").unwrap();
        fs::write(cache.join("build/out/bindings.rs"), "copied").unwrap();
        std::os::unix::fs::symlink(&outside, cache.join("build/link")).unwrap();
        for (path, bits) in [
            (&outside, 0o444),
            (&cache.join("build/out/bindings.rs"), 0o444),
            (&cache.join("build/out"), 0o555),
            (&cache.join("build"), 0o000),
        ] {
            fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap();
        }
        loosen(&cache);
        assert_eq!(mode(&cache.join("build")), 0o700);
        assert_eq!(mode(&cache.join("build/out")), 0o755);
        assert_eq!(mode(&cache.join("build/out/bindings.rs")), 0o644);
        assert_eq!(mode(&outside), 0o444);
        fs::write(cache.join("build/out/bindings.rs"), "replaced").unwrap();
        wipe(&root).unwrap();
    }
}
