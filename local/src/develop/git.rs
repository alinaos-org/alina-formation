//! Read-only Git queries in a short-lived Linux namespace. No inherited
//! environment, user config, repository config, external helpers or network.
//! Diff receives only the worker's frozen bytes in a synthetic worktree.
use super::*;
use std::{
    fs::{self, File},
    io::{Read, Seek, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::process::CommandExt,
    },
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

const UNAVAILABLE: &str = "Git needs an ordinary checkout with its own .git directory and the packaged Linux sandbox. Browse files instead.";
const TOO_LARGE: &str =
    "Git output too large or slow. Select a smaller repository or browse a file.";
const LIMIT: usize = 1024 * 1024;

fn frozen(text: &str) -> Result<File> {
    // SAFETY: a successful memfd_create returns a new owned descriptor.
    let id = unsafe { libc::memfd_create(c"formation-source".as_ptr(), libc::MFD_CLOEXEC) };
    if id < 0 {
        return Err(UNAVAILABLE.into());
    }
    let mut f = unsafe { File::from_raw_fd(id) };
    f.write_all(text.as_bytes())?;
    f.rewind()?;
    Ok(f)
}

enum Query<'a> {
    Status(&'a Path),
    Diff(&'a Path, &'a str, &'a str),
    Check(&'a str, &'a str, &'a str),
}

fn run(query: Query<'_>) -> Result<Vec<u8>> {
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
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
        "--dir",
        "/repo",
        "--dir",
        "/work",
    ]);
    for path in fs::read_to_string(roots).map_err(|_| UNAVAILABLE)?.lines() {
        if !path.starts_with("/nix/store/") || path[11..].contains('/') {
            return Err(UNAVAILABLE.into());
        }
        cmd.args(["--ro-bind", path, path]);
    }
    let mut handles = vec![];
    let mut mount = |f: File, name: &str| {
        cmd.args(["--ro-bind-fd", &f.as_raw_fd().to_string(), name]);
        handles.push(f);
    };
    if let Query::Status(base) | Query::Diff(base, _, _) = query {
        let gitdir = base.join(".git");
        let _checkout = source::pinned(&gitdir, true).map_err(|_| UNAVAILABLE)?;
        for (key, dir) in [
            ("HEAD", false),
            ("objects", true),
            ("refs", true),
            ("index", false),
            ("packed-refs", false),
        ] {
            let path = gitdir.join(key);
            if key == "packed-refs" && !path.try_exists()? {
                continue;
            }
            mount(
                source::pinned(&path, dir).map_err(|_| UNAVAILABLE)?,
                &format!("/repo/{key}"),
            );
        }
    }
    if let Query::Status(base) = query {
        mount(source::pinned(base, true)?, "/work");
        // Hide repository config, hooks, local credentials and worktree metadata.
        cmd.args(["--tmpfs", "/work/.git", "--remount-ro", "/work/.git"]);
    } else if let Query::Diff(_, rel, body) | Query::Check(rel, body, _) = query {
        cmd.stdin(frozen(body)?)
            .args(["--ro-bind-data", "0", &format!("/work/{rel}")]);
    }
    if let Query::Check(_, _, patch) = query {
        let file = frozen(patch)?;
        cmd.args([
            "--ro-bind-data",
            &file.as_raw_fd().to_string(),
            "/proposal.diff",
        ]);
        handles.push(file);
    } else {
        cmd.args([
            "--setenv",
            "GIT_DIR",
            "/repo",
            "--setenv",
            "GIT_WORK_TREE",
            "/work",
        ]);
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
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_LITERAL_PATHSPECS", "1"),
        ("GIT_NO_REPLACE_OBJECTS", "1"),
    ] {
        cmd.args(["--setenv", key, value]);
    }
    cmd.args([
        "--chdir",
        "/work",
        "--",
        git,
        "--no-pager",
        "--no-optional-locks",
        "-c",
        "safe.directory=/work",
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.untrackedCache=false",
        "-c",
        "core.autocrlf=false",
        "-c",
        "core.ignorestat=false",
        "-c",
        "core.attributesFile=/dev/null",
        "-c",
        "core.excludesFile=/dev/null",
        "-c",
        "pack.threads=1",
        "-c",
        "core.preloadIndex=false",
        "-c",
        "index.threads=1",
    ]);
    if matches!(query, Query::Check(_, _, _)) {
        cmd.args(["apply", "--check", "--whitespace=nowarn", "/proposal.diff"]);
    } else if let Query::Diff(_, name, _) = query {
        cmd.args([
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--no-relative",
            "--ignore-submodules=all",
            "--unified=3",
            "HEAD",
            "--",
            name,
        ]);
    } else {
        cmd.args([
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=normal",
            "--no-renames",
            "--ignore-submodules=all",
        ]);
    }
    let fds: Vec<_> = handles.iter().map(AsRawFd::as_raw_fd).collect();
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
                (libc::RLIMIT_AS, 768 * 1024 * 1024),
                (libc::RLIMIT_CPU, 4),
                (libc::RLIMIT_CORE, 0),
                (libc::RLIMIT_FSIZE, 4 * 1024 * 1024),
            ] {
                if libc::setrlimit(
                    resource,
                    &libc::rlimit {
                        rlim_cur: cap,
                        rlim_max: cap,
                    },
                ) < 0
                {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    let mut child = cmd.spawn().map_err(|_| UNAVAILABLE)?;
    drop(handles);
    let pipe = child.stdout.take().ok_or(UNAVAILABLE)?;
    let (tx, rx) = mpsc::sync_channel(1);
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let r = pipe.take((LIMIT + 1) as u64).read_to_end(&mut bytes);
        let _ = tx.send(r.map(|_| bytes));
    });
    let deadline = Instant::now() + Duration::from_secs(6);
    let result = (|| -> Result<Vec<u8>> {
        let bytes = rx
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| TOO_LARGE)??;
        if bytes.len() > LIMIT {
            return Err(TOO_LARGE.into());
        }
        loop {
            if let Some(exit) = child.try_wait()? {
                if !exit.success() {
                    return Err(UNAVAILABLE.into());
                }
                return Ok(bytes);
            }
            if Instant::now() > deadline {
                return Err(TOO_LARGE.into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let _ = reader.join();
    result
}

pub(crate) fn changes(base: &Path) -> Result<Vec<(String, String)>> {
    let output = run(Query::Status(base))?;
    let mut entries = Vec::new();
    for item in output.split(|c| *c == 0).filter(|i| !i.is_empty()) {
        if item.len() < 4 || item[2] != b' ' || !item[..2].iter().all(|c| b" MTADU?!".contains(c)) {
            return Err("Unsupported Git status format.".into());
        }
        let Ok(name) = std::str::from_utf8(&item[3..]) else {
            continue;
        };
        let status = std::str::from_utf8(&item[..2])?;
        entries.push((name.trim_end_matches('/').to_owned(), status.into()));
    }
    Ok(entries)
}

pub(super) fn diff(base: &Path, name: &str, text: &str) -> Result<String> {
    let output = run(Query::Diff(base, name, text))?;
    let patch = std::str::from_utf8(&output).map_err(|_| "Both versions must be UTF-8 text.")?;
    let Some((_, body)) = patch.split_once("\n@@ ") else {
        return Err(
            "No text diff against HEAD. For new, unchanged or binary files, view the current text."
                .into(),
        );
    };
    let patch = format!("@@ {body}");
    // No preamble, file labels, Git messages or second diff can enter the
    // selected evidence. Every non-removed line must match the frozen source.
    let lines: Vec<_> = text.lines().collect();
    let mut position = 0;
    for line in patch.lines() {
        if line.starts_with("@@ ") {
            let n = line
                .split_whitespace()
                .nth(2)
                .and_then(|f| f.strip_prefix('+'))
                .and_then(|f| f.split(',').next())
                .and_then(|f| f.parse::<usize>().ok())
                .ok_or(UNAVAILABLE)?;
            position = n.saturating_sub(1);
        } else if let Some(s) = line.strip_prefix([' ', '+']) {
            if lines.get(position) != Some(&s) {
                return Err("The patch and current text differ. Review the file again.".into());
            }
            position += 1;
        } else if !line.starts_with('-') && line != "\\ No newline at end of file" {
            return Err("Unsupported Git diff.".into());
        }
    }
    Ok(patch)
}

pub(super) fn verify(relative: &str, body: &str, patch: &str) -> Result<()> {
    run(Query::Check(relative,body,patch))
        .map_err(|_|"Git could not confirm this patch against the current file. Check the selection and the packaged sandbox.")?;
    Ok(())
}
