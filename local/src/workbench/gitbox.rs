//! Git for the workbench, always inside a short-lived Linux namespace holding
//! only the pinned Git closure. A source checkout contributes its objects and
//! refs read-only. Its configuration, hooks, index and worktree stay outside.
//! A private copy keeps its Git directory apart from the tree that checks may
//! later write, so nothing a build leaves behind can steer these commands.
use crate::{Result, develop::source};
use std::{
    fs::File,
    io::{Read, Seek, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::process::CommandExt,
    },
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

pub(super) const UNAVAILABLE: &str = "The workbench needs the packaged Linux sandbox and an ordinary checkout with its own .git directory.";
const SLOW: &str = "A helper took too long or produced too much output for the workbench.";

pub(super) struct Call<'a> {
    /// Checkout root. Mounted as a read-only object store at /source.
    pub source: Option<&'a Path>,
    /// Let this one command add objects and refs to the checkout. Its HEAD,
    /// index, configuration and files stay out of reach.
    pub add: bool,
    /// Private copy. Its `git` and `tree` folders appear at /git and /tree.
    pub space: Option<&'a Path>,
    /// Another private copy. Its `git` folder is read-only at /beside.
    pub beside: Option<&'a Path>,
    pub args: &'a [&'a str],
    pub env: &'a [(&'a str, &'a str)],
    pub input: Option<&'a [u8]>,
    pub limit: usize,
    pub seconds: u64,
}

impl<'a> Call<'a> {
    pub fn new(args: &'a [&'a str]) -> Self {
        Self {
            source: None,
            add: false,
            space: None,
            beside: None,
            args,
            env: &[],
            input: None,
            limit: 64 * 1024,
            seconds: 20,
        }
    }
    pub fn source(mut self, root: &'a Path) -> Self {
        self.source = Some(root);
        self
    }
    pub fn adding(mut self) -> Self {
        self.add = true;
        self
    }
    pub fn space(mut self, dir: &'a Path) -> Self {
        self.space = Some(dir);
        self
    }
    pub fn beside(mut self, dir: &'a Path) -> Self {
        self.beside = Some(dir);
        self
    }
    pub fn env(mut self, env: &'a [(&'a str, &'a str)]) -> Self {
        self.env = env;
        self
    }
    pub fn input(mut self, bytes: &'a [u8]) -> Self {
        self.input = Some(bytes);
        self
    }
    pub fn limit(mut self, bytes: usize) -> Self {
        self.limit = bytes;
        self
    }
    pub fn seconds(mut self, seconds: u64) -> Self {
        self.seconds = seconds;
        self
    }
    /// Standard output of a successful command.
    pub fn run(self) -> Result<Vec<u8>> {
        let (ok, bytes) = self.status()?;
        if !ok {
            return Err("Git refused a workbench operation.".into());
        }
        Ok(bytes)
    }
    /// One trimmed line of text from a successful command.
    pub fn line(self) -> Result<String> {
        Ok(String::from_utf8(self.run()?)?.trim().to_owned())
    }
    /// Exit success and standard output. Used where refusal is an answer.
    pub fn status(self) -> Result<(bool, Vec<u8>)> {
        git(self)
    }
}

pub(super) const SOURCE: &[(&str, &str)] = &[("GIT_DIR", "/source")];
pub(super) const COPY: &[(&str, &str)] = &[("GIT_DIR", "/git"), ("GIT_WORK_TREE", "/tree")];

pub(super) fn available() -> bool {
    option_env!("FORMATION_REPO_BWRAP").is_some()
        && option_env!("FORMATION_REPO_GIT").is_some()
        && option_env!("FORMATION_REPO_ROOTS").is_some()
}

fn memory(bytes: &[u8]) -> Result<File> {
    // SAFETY: a successful memfd_create returns a new owned descriptor.
    let id = unsafe { libc::memfd_create(c"formation-workbench".as_ptr(), libc::MFD_CLOEXEC) };
    if id < 0 {
        return Err(UNAVAILABLE.into());
    }
    let mut f = unsafe { File::from_raw_fd(id) };
    f.write_all(bytes)?;
    f.rewind()?;
    Ok(f)
}

fn git(call: Call<'_>) -> Result<(bool, Vec<u8>)> {
    let (Some(bwrap), Some(git), Some(roots)) = (
        option_env!("FORMATION_REPO_BWRAP"),
        option_env!("FORMATION_REPO_GIT"),
        option_env!("FORMATION_REPO_ROOTS"),
    ) else {
        return Err(UNAVAILABLE.into());
    };
    let mut cmd = Command::new(bwrap);
    cmd.env_clear()
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    cmd.args([
        "--unshare-all",
        "--unshare-user",
        "--disable-userns",
        "--die-with-parent",
        "--new-session",
        "--clearenv",
        "--cap-drop",
        "ALL",
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
    ]);
    for path in std::fs::read_to_string(roots)
        .map_err(|_| UNAVAILABLE)?
        .lines()
    {
        if !path.starts_with("/nix/store/") || path[11..].contains('/') {
            return Err(UNAVAILABLE.into());
        }
        cmd.args(["--ro-bind", path, path]);
    }
    let mut handles = vec![];
    if let Some(root) = call.source {
        let gitdir = root.join(".git");
        source::pinned(&gitdir, true).map_err(|_| UNAVAILABLE)?;
        cmd.args(["--dir", "/source"]);
        for (key, dir) in [
            ("HEAD", false),
            ("objects", true),
            ("refs", true),
            ("packed-refs", false),
        ] {
            let path = gitdir.join(key);
            if key == "packed-refs" && !path.try_exists()? {
                continue;
            }
            let f = source::pinned(&path, dir).map_err(|_| UNAVAILABLE)?;
            cmd.args([
                if call.add && dir {
                    "--bind-fd"
                } else {
                    "--ro-bind-fd"
                },
                &f.as_raw_fd().to_string(),
                &format!("/source/{key}"),
            ]);
            handles.push(f);
        }
    }
    if let Some(space) = call.space {
        cmd.arg("--bind").arg(space.join("git")).arg("/git");
        cmd.arg("--bind").arg(space.join("tree")).arg("/tree");
    }
    if let Some(beside) = call.beside {
        cmd.arg("--ro-bind").arg(beside.join("git")).arg("/beside");
    }
    if let Some(bytes) = call.input {
        cmd.stdin(memory(bytes)?);
    }
    for (key, value) in [
        ("HOME", "/tmp"),
        ("LANG", "C"),
        ("PATH", "/no-programs"),
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_ATTR_NOSYSTEM", "1"),
        ("GIT_ALLOW_PROTOCOL", ""),
        ("GIT_NO_LAZY_FETCH", "1"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_LITERAL_PATHSPECS", "1"),
        ("GIT_NO_REPLACE_OBJECTS", "1"),
        ("GIT_AUTHOR_NAME", "Formation"),
        ("GIT_AUTHOR_EMAIL", "formation@localhost"),
        ("GIT_COMMITTER_NAME", "Formation"),
        ("GIT_COMMITTER_EMAIL", "formation@localhost"),
    ]
    .iter()
    .chain(call.env)
    {
        cmd.args(["--setenv", key, value]);
    }
    cmd.args([
        "--chdir",
        if call.space.is_some() { "/tree" } else { "/" },
        "--",
        git,
        "--no-pager",
    ]);
    for setting in [
        "safe.directory=*",
        "core.hooksPath=/dev/null",
        "core.fsmonitor=false",
        "core.untrackedCache=false",
        "core.autocrlf=false",
        "core.attributesFile=/dev/null",
        "core.excludesFile=/dev/null",
        "core.pager=",
        "gc.auto=0",
        "maintenance.auto=false",
        "advice.detachedHead=false",
        "init.defaultBranch=formation",
        "protocol.allow=never",
        "pack.threads=1",
        "index.threads=1",
    ] {
        cmd.args(["-c", setting]);
    }
    cmd.args(call.args);
    let fds: Vec<_> = handles.iter().map(AsRawFd::as_raw_fd).collect();
    let cpu = call.seconds + 5;
    // SAFETY: descriptors remain live until spawn returns. Only async-signal-
    // safe syscalls run in the child, never changing the parent process.
    unsafe {
        cmd.pre_exec(move || {
            for &fd in &fds {
                if libc::fcntl(fd, libc::F_SETFD, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            for (resource, cap) in [
                (libc::RLIMIT_AS, 4u64 << 30),
                (libc::RLIMIT_CPU, cpu),
                (libc::RLIMIT_CORE, 0),
                (libc::RLIMIT_FSIZE, 512 << 20),
            ] {
                let limit = libc::rlimit {
                    rlim_cur: cap,
                    rlim_max: cap,
                };
                if libc::setrlimit(resource, &limit) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    let child = cmd.spawn().map_err(|_| UNAVAILABLE)?;
    drop(handles);
    collect(child, call.limit, call.seconds)
}

/// Standard output and exit success of a child, within a byte and time bound.
/// A child that exceeds either is killed and reported as too slow.
pub(super) fn collect(mut child: Child, limit: usize, seconds: u64) -> Result<(bool, Vec<u8>)> {
    let pipe = child.stdout.take().ok_or(UNAVAILABLE)?;
    let (tx, rx) = mpsc::sync_channel(1);
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let r = pipe.take((limit + 1) as u64).read_to_end(&mut bytes);
        let _ = tx.send(r.map(|_| bytes));
    });
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let result = (|| -> Result<(bool, Vec<u8>)> {
        let bytes = rx
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| SLOW)??;
        if bytes.len() > limit {
            return Err(SLOW.into());
        }
        loop {
            if let Some(exit) = child.try_wait()? {
                return Ok((exit.success(), bytes));
            }
            if Instant::now() > deadline {
                return Err(SLOW.into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let _ = reader.join();
    result
}
