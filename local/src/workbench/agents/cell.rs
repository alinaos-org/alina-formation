//! The sandbox an agent runs in.
//!
//! It holds the system's programs read-only, the agent's own program, its
//! private home folder and, for a request, one scratch copy. The rest of the
//! owner's files are not there. The network is the computer's own, so an
//! agent can also reach what listens on this computer's loopback address. The
//! kernel keeps it from the Unix sockets of programs outside, through which it
//! could otherwise reach the desktop, and from typing into a terminal.
use super::{gitbox, private, runner};
use crate::{Result, bench::*, tools::tools};
use std::{
    env, fs,
    io::{self, Read},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const NONE: &str = "This build has no Linux sandbox, so no agent can run.";
const FAILED: &str = "The agent's sandbox could not be started.";
const HOME: &str = "/home/agent";
pub(super) const WORK: &str = "/work";

/// Whether the owner can let an agent read a folder. It is never their whole
/// home folder, a place with keys or Formation's own data.
pub(super) fn shareable(folder: &Path) -> Result<()> {
    may_share(folder, env::home_dir(), private()?)
}

fn may_share(folder: &Path, home: Option<PathBuf>, data: PathBuf) -> Result<()> {
    let real = fs::canonicalize(folder).map_err(|_| "That folder is not there.")?;
    let inside = |a: &Path, b: &Path| a.starts_with(b);
    let real_of = |p: PathBuf| fs::canonicalize(&p).unwrap_or(p);
    let home = home.map(real_of);
    let data = real_of(data);
    let keys = [".ssh", ".gnupg", ".aws", ".config", ".local/share/keyrings"];
    let wide = home.as_deref().is_none_or(|h| {
        inside(h, &real)
            || keys
                .iter()
                .any(|k| inside(&real, &h.join(k)) || inside(&h.join(k), &real))
    });
    // Programs of the system and the desktop keep their sockets there.
    let live = ["/run", "/var/run", "/proc", "/sys", "/dev"]
        .iter()
        .any(|p| inside(&real, Path::new(p)) || inside(Path::new(p), &real));
    if !real.is_dir() || wide || live || inside(&data, &real) || inside(&real, &data) {
        return Err("An agent cannot read your whole home folder, a folder that holds keys, a folder of the running system or Formation's own data. Name a smaller folder.".into());
    }
    Ok(())
}

fn system(path: &Path) -> bool {
    path.starts_with("/nix/store") || path.starts_with("/usr")
}

/// Where a program really is, and what has to be shown for it to run: nothing
/// for one of the system's, the package folder for one installed with npm,
/// and otherwise the file itself.
pub(super) fn installed(program: &Path) -> Result<(PathBuf, Option<PathBuf>)> {
    placed(program, shareable)
}

fn placed(program: &Path, may: impl Fn(&Path) -> Result<()>) -> Result<(PathBuf, Option<PathBuf>)> {
    let real = fs::canonicalize(program).map_err(|_| "The agent's program is not there.")?;
    if system(&real) {
        return Ok((real, None));
    }
    let packages = real
        .ancestors()
        .filter(|p| p.file_name().is_some_and(|n| n == "node_modules"))
        .last()
        .map(Path::to_owned);
    if let Some(folder) = &packages {
        may(folder)?;
    }
    let shown = packages.unwrap_or_else(|| real.clone());
    Ok((real, Some(shown)))
}

/// Folders of the system that hold programs, by their real names.
fn search() -> Vec<String> {
    let mut all: Vec<String> = vec![];
    for dir in runner::search() {
        let Ok(real) = fs::canonicalize(dir) else {
            continue;
        };
        if let Some(text) = real.to_str().filter(|_| system(&real))
            && !text.contains(':')
            && !all.iter().any(|a| a == text)
        {
            all.push(text.into());
        }
    }
    all
}

/// Keeps a process and what it starts from abstract Unix sockets that were
/// opened outside, which belong to the shared network and not to the files.
/// Those in the file system are simply not shown to it. Nothing where the
/// kernel is older than 6.12 or has this turned off.
fn apart() -> Option<OwnedFd> {
    const VERSION: u32 = 1;
    const ABSTRACT_SOCKETS: u64 = 1;
    // Rules for files, for the network, and what stays in its own scope.
    let rules = [0u64, 0, ABSTRACT_SOCKETS];
    // SAFETY: plain calls. The first reads no memory and the second reads
    // `rules`. A success of the second is a new owned descriptor.
    unsafe {
        let none = std::ptr::null::<u64>();
        if libc::syscall(libc::SYS_landlock_create_ruleset, none, 0usize, VERSION) < 6 {
            return None;
        }
        let fd = libc::syscall(
            libc::SYS_landlock_create_ruleset,
            rules.as_ptr(),
            size_of_val(&rules),
            0u32,
        );
        (fd >= 0).then(|| OwnedFd::from_raw_fd(fd as i32))
    }
}

/// A classic BPF program for seccomp. Feeding input to a terminal and the ring
/// that could do so unseen are refused, and so is opening a Unix socket where
/// those outside cannot be told apart. Everything else is allowed, and a call
/// for another kind of processor is not known.
fn filter(apart: bool) -> Result<Vec<u8>> {
    #[cfg(target_arch = "x86_64")]
    const ARCH: u32 = 0xc000_003e;
    #[cfg(target_arch = "aarch64")]
    const ARCH: u32 = 0xc000_00b7;
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    return Err(NONE.into());
    const LOAD: u16 = 0x20;
    const SAME: u16 = 0x15;
    const LEAST: u16 = 0x35;
    const END: u16 = 0x06;
    const ALLOW: u32 = 0x7fff_0000;
    let refuse = |errno: i32| 0x0005_0000 | errno as u32;
    let socket = if apart { ALLOW } else { refuse(libc::EACCES) };
    // Offsets in seccomp_data: the call 0, the processor 4, arguments from 16.
    // A jump counts the instructions it passes over.
    let code: [(u16, u8, u8, u32); 17] = [
        (LOAD, 0, 0, 4),
        (SAME, 0, 14, ARCH),
        (LOAD, 0, 0, 0),
        // Calls of the 32-bit kind that share this processor's number.
        (LEAST, 12, 0, 0x4000_0000),
        (SAME, 11, 0, libc::SYS_io_uring_setup as u32),
        (SAME, 2, 0, libc::SYS_socket as u32),
        (SAME, 3, 0, libc::SYS_ioctl as u32),
        (END, 0, 0, ALLOW),
        (LOAD, 0, 0, 16),
        (SAME, 3, 5, libc::AF_UNIX as u32),
        (LOAD, 0, 0, 24),
        (SAME, 2, 0, libc::TIOCSTI as u32),
        (SAME, 1, 2, libc::TIOCLINUX as u32),
        (END, 0, 0, socket),
        (END, 0, 0, refuse(libc::EACCES)),
        (END, 0, 0, ALLOW),
        (END, 0, 0, refuse(libc::ENOSYS)),
    ];
    let mut out = vec![];
    for (op, yes, no, k) in code {
        out.extend(op.to_ne_bytes());
        out.extend([yes, no]);
        out.extend(k.to_ne_bytes());
    }
    Ok(out)
}

struct Cell {
    cmd: Command,
    /// Kept open until the sandbox has started.
    handles: Vec<OwnedFd>,
    apart: Option<OwnedFd>,
}

/// Everything but how its input and output are connected.
fn cell(agent: &Agent, home: &Path, work: Option<(&Path, bool)>, args: &[String]) -> Result<Cell> {
    let tools = tools().ok_or(NONE)?;
    let (real, shown) = installed(Path::new(&agent.program))?;
    let search = search();
    let mut cmd = Command::new(&tools.bwrap);
    let mut handles: Vec<OwnedFd> = vec![];
    cmd.env_clear().current_dir("/").args([
        "--unshare-user",
        "--unshare-pid",
        "--unshare-ipc",
        "--unshare-uts",
        "--unshare-cgroup-try",
        "--disable-userns",
        "--die-with-parent",
        "--clearenv",
        "--cap-drop",
        "ALL",
        "--uid",
        "1000",
        "--gid",
        "1000",
        "--hostname",
        "formation-agent",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
    ]);
    if Path::new("/nix/store").is_dir() {
        cmd.args(["--ro-bind", "/nix/store", "/nix/store"]);
    }
    let usr = ["/usr".to_owned()];
    let whole = super::super::system::present(&usr[0]);
    if whole {
        cmd.args(super::super::system::mounts(&usr));
        for (path, _) in super::super::system::settings(&usr) {
            cmd.args(["--ro-bind", path, path]);
        }
    } else {
        for (name, to) in [("sh", "/bin/sh"), ("env", "/usr/bin/env")] {
            if let Some(found) = runner::locate(&runner::search(), name) {
                cmd.arg("--symlink").arg(found).arg(to);
            }
        }
    }
    for path in shown
        .iter()
        .cloned()
        .chain(agent.folders.iter().map(PathBuf::from))
    {
        cmd.arg("--ro-bind").arg(&path).arg(&path);
    }
    let mut data = |bytes: &[u8]| -> Result<String> {
        let file = OwnedFd::from(gitbox::memory(bytes)?);
        let number = file.as_raw_fd().to_string();
        handles.push(file);
        Ok(number)
    };
    let names = fs::read("/etc/resolv.conf").unwrap_or_default();
    for (path, text) in [
        (
            "/etc/passwd",
            &b"agent:x:1000:1000:Formation agent:/home/agent:/bin/sh\n"[..],
        ),
        ("/etc/group", b"agent:x:1000:\n"),
        ("/etc/hosts", b"127.0.0.1 localhost\n::1 localhost\n"),
        (
            "/etc/nsswitch.conf",
            b"passwd: files\ngroup: files\nhosts: files dns\n",
        ),
        ("/etc/resolv.conf", &names),
    ] {
        cmd.args(["--ro-bind-data", &data(text)?, path]);
    }
    const TRUST: &str = "/etc/ssl/certs/ca-certificates.crt";
    let trusted = [
        TRUST,
        "/etc/ssl/certs/ca-bundle.crt",
        "/etc/pki/tls/certs/ca-bundle.crt",
    ]
    .iter()
    .find_map(|p| fs::canonicalize(p).ok());
    if let Some(found) = &trusted {
        cmd.arg("--ro-bind").arg(found).arg(TRUST);
    }
    let apart = apart();
    cmd.args(["--seccomp", &data(&filter(apart.is_some())?)?]);
    cmd.arg("--bind").arg(home).arg(HOME);
    let start = match work {
        Some((tree, writes)) => {
            cmd.arg(if writes { "--bind" } else { "--ro-bind" })
                .arg(tree)
                .arg(WORK);
            WORK
        }
        None => {
            cmd.args(["--dir", WORK]);
            WORK
        }
    };
    let path = search.join(":");
    for (key, value) in [
        ("HOME", HOME),
        ("USER", "agent"),
        ("LOGNAME", "agent"),
        ("SHELL", "/bin/sh"),
        ("LANG", "C.UTF-8"),
        ("TMPDIR", "/tmp"),
        ("PATH", &path),
        ("SSL_CERT_FILE", TRUST),
    ] {
        cmd.args(["--setenv", key, value]);
    }
    cmd.args(["--chdir", start, "--"]).arg(real).args(args);
    Ok(Cell {
        cmd,
        handles,
        apart,
    })
}

/// Let these descriptors through to the sandbox's own start, which closes
/// them, and no others. What starts is kept `apart` from sockets outside.
fn pass(cmd: &mut Command, fds: Vec<i32>, apart: Option<OwnedFd>) {
    // SAFETY: the descriptors stay open until spawn returns. Only
    // async-signal-safe calls run in the child.
    unsafe {
        cmd.pre_exec(move || {
            for &fd in &fds {
                if libc::fcntl(fd, libc::F_SETFD, 0) < 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            for (resource, cap) in [(libc::RLIMIT_CORE, 0), (libc::RLIMIT_FSIZE, 4u64 << 30)] {
                let limit = libc::rlimit {
                    rlim_cur: cap,
                    rlim_max: cap,
                };
                if libc::setrlimit(resource, &limit) < 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            if let Some(rules) = &apart
                && (libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) < 0
                    || libc::syscall(libc::SYS_landlock_restrict_self, rules.as_raw_fd(), 0u32) < 0)
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

/// A running agent. The first process inside is held by a descriptor, so that
/// its end, and with it the end of everything it started, can be confirmed.
pub(super) struct Running {
    pub child: Child,
    first: OwnedFd,
}

impl Running {
    pub fn start(agent: &Agent, home: &Path, work: Option<(&Path, bool)>) -> Result<Self> {
        let Cell {
            mut cmd,
            handles,
            apart,
        } = cell(agent, home, work, &agent.args)?;
        let (mut told, tell) = io::pipe()?;
        // The sandbox's own options have to come before the program.
        let mut whole = Command::new(cmd.get_program());
        whole
            .env_clear()
            .current_dir("/")
            .args(["--new-session", "--info-fd", &tell.as_raw_fd().to_string()])
            .args(cmd.get_args());
        cmd = whole;
        let mut fds: Vec<i32> = handles.iter().map(AsRawFd::as_raw_fd).collect();
        fds.push(tell.as_raw_fd());
        pass(&mut cmd, fds, apart);
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| FAILED)?;
        drop((tell, handles, cmd));
        let first = (|| {
            let mut text = vec![];
            let mut byte = [0];
            while !text.ends_with(b"}") && text.len() < 4096 {
                if told.read(&mut byte).ok()? == 0 {
                    break;
                }
                text.push(byte[0]);
            }
            let info: serde_json::Value = serde_json::from_slice(&text).ok()?;
            let pid = info["child-pid"].as_i64()?;
            // SAFETY: a plain call. A success is a new owned descriptor.
            let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
            (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd as i32) })
        })();
        match first {
            Some(first) => Ok(Self { child, first }),
            None => {
                let _ = child.kill();
                let _ = child.wait();
                Err(FAILED.into())
            }
        }
    }

    /// End everything in the sandbox. True once the kernel confirms it.
    pub fn end(&mut self) -> bool {
        // SAFETY: plain calls on an owned descriptor.
        unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                self.first.as_raw_fd(),
                libc::SIGKILL,
                0,
                0,
            );
        }
        let gone = self.gone(Duration::from_secs(10));
        let _ = self.child.kill();
        let _ = self.child.wait();
        gone
    }

    fn gone(&self, within: Duration) -> bool {
        let until = Instant::now() + within;
        loop {
            let mut poll = libc::pollfd {
                fd: self.first.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one valid entry for the length of the call.
            let n = unsafe { libc::poll(&mut poll, 1, 100) };
            if n > 0 {
                return poll.revents & libc::POLLIN != 0;
            }
            if Instant::now() > until {
                return false;
            }
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.end();
    }
}

/// The agent in the owner's own terminal, for its sign-in.
pub(super) fn terminal(agent: &Agent, home: &Path, args: &[String]) -> Result<()> {
    let Cell {
        mut cmd,
        handles,
        apart,
    } = cell(agent, home, None, args)?;
    let mut whole = Command::new(cmd.get_program());
    whole.env_clear().current_dir("/");
    if let Some(kind) = env::var_os("TERM") {
        // What the sandbox passes on is set before its program is named.
        whole.args(["--clearenv", "--setenv", "TERM"]).arg(kind);
    }
    // The one place where everything is cleared is above.
    whole.args(cmd.get_args().filter(|a| *a != "--clearenv"));
    cmd = whole;
    let fds = handles.iter().map(AsRawFd::as_raw_fd).collect();
    pass(&mut cmd, fds, apart);
    let exit = cmd.status().map_err(|_| FAILED)?;
    drop(handles);
    if exit.success() {
        Ok(())
    } else {
        Err("The agent's sign-in did not finish.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the filter answers, worked out as the kernel would.
    fn says(arch: u32, call: u32, args: [u32; 2]) -> u32 {
        answers(false, arch, call, args)
    }

    fn answers(apart: bool, arch: u32, call: u32, args: [u32; 2]) -> u32 {
        let code = filter(apart).unwrap();
        let all: Vec<(u16, u8, u8, u32)> = code
            .chunks(8)
            .map(|c| {
                (
                    u16::from_ne_bytes([c[0], c[1]]),
                    c[2],
                    c[3],
                    u32::from_ne_bytes([c[4], c[5], c[6], c[7]]),
                )
            })
            .collect();
        let (mut at, mut held) = (0, 0);
        loop {
            let (op, yes, no, k) = all[at];
            at += 1;
            let jump = match op {
                0x20 => {
                    held = match k {
                        0 => call,
                        4 => arch,
                        16 => args[0],
                        24 => args[1],
                        _ => panic!("{k}"),
                    };
                    continue;
                }
                0x15 => held == k,
                0x35 => held >= k,
                0x06 => return k,
                _ => panic!("{op}"),
            };
            at += usize::from(if jump { yes } else { no });
        }
    }

    #[test]
    fn the_filter_refuses_desktop_sockets_and_terminal_input_only() {
        let arch = if cfg!(target_arch = "x86_64") {
            0xc000_003e
        } else {
            0xc000_00b7
        };
        const ALLOW: u32 = 0x7fff_0000;
        let (socket, ioctl) = (libc::SYS_socket as u32, libc::SYS_ioctl as u32);
        assert_eq!(says(arch, libc::SYS_read as u32, [1, 0]), ALLOW);
        assert_eq!(says(arch, socket, [libc::AF_INET as u32, 0]), ALLOW);
        assert_eq!(says(arch, socket, [libc::AF_INET6 as u32, 0]), ALLOW);
        assert_eq!(says(arch, ioctl, [0, libc::TIOCGWINSZ as u32]), ALLOW);
        let refused = |errno: i32| 0x0005_0000 | errno as u32;
        assert_eq!(
            says(arch, socket, [libc::AF_UNIX as u32, 0]),
            refused(libc::EACCES)
        );
        assert_eq!(
            answers(true, arch, socket, [libc::AF_UNIX as u32, 0]),
            ALLOW
        );
        for request in [libc::TIOCSTI, libc::TIOCLINUX] {
            assert_eq!(
                answers(true, arch, ioctl, [0, request as u32]),
                refused(libc::EACCES)
            );
            assert_eq!(
                says(arch, ioctl, [0, request as u32]),
                refused(libc::EACCES)
            );
        }
        let ring = libc::SYS_io_uring_setup as u32;
        assert_eq!(says(arch, ring, [0, 0]), refused(libc::ENOSYS));
        assert_eq!(says(arch, 0x4000_0029, [1, 0]), refused(libc::ENOSYS));
        assert_eq!(says(0x4000_0003, 102, [1, 0]), refused(libc::ENOSYS));
    }

    #[test]
    fn a_program_shows_no_more_than_its_own_package() {
        let root = env::temp_dir().join(format!("formation-cell-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let package = root.join("lib/node_modules/demo/node_modules/inner");
        fs::create_dir_all(&package).unwrap();
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::write(package.join("main.js"), "").unwrap();
        fs::write(root.join("bin/one"), "").unwrap();
        std::os::unix::fs::symlink(package.join("main.js"), root.join("bin/demo")).unwrap();
        let root = fs::canonicalize(&root).unwrap();
        // A home and a data folder of the test's own, never the person's.
        let (home, data) = (root.join("home"), root.join("home/data"));
        for folder in [data.join("agents"), home.join(".ssh"), home.join("work")] {
            fs::create_dir_all(folder).unwrap();
        }
        let may = |folder: &Path| may_share(folder, Some(home.clone()), data.clone());
        let (real, shown) = placed(&root.join("bin/demo"), may).unwrap();
        assert!(real.ends_with("inner/main.js"));
        assert_eq!(shown, Some(root.join("lib/node_modules")));
        let (real, shown) = placed(&root.join("bin/one"), may).unwrap();
        assert_eq!(shown, Some(real));
        assert!(placed(&root.join("bin/none"), may).is_err());
        assert!(may(&home.join("work")).is_ok());
        for folder in [&home, &home.join(".ssh"), &data, &data.join("agents")] {
            assert!(may(folder).is_err(), "{folder:?}");
        }
        for folder in ["/", "/run", "/proc"] {
            assert!(may(Path::new(folder)).is_err(), "{folder}");
        }
        fs::remove_dir_all(&root).unwrap();
    }
}
