//! One SSH connection to a computer the owner confirmed.
//!
//! SSH runs with Formation's own settings only: one address, one key and one
//! host key that the owner compared. It reads no SSH configuration, asks
//! nothing, forwards nothing and starts one fixed command.
use super::{
    super::space,
    Place,
    wire::{self, Answer, Ask, OTHER_VERSION},
};
use crate::{Result, bench::*};
use base64::Engine;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{BufReader, Read, Write},
    os::unix::{fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Stdio},
    sync::{Arc, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// The other side speaks every two seconds. SSH itself notices a dead
/// connection sooner. This is for a program there that hangs.
const SILENCE: Duration = Duration::from_secs(45);

fn program(name: &str) -> Result<PathBuf> {
    option_env!("FORMATION_SSH")
        .into_iter()
        .chain(["/run/current-system/sw/bin", "/usr/bin"])
        .map(|dir| Path::new(dir).join(name))
        .find(|p| p.is_file())
        .ok_or_else(|| "This needs OpenSSH, and none was found on this computer.".into())
}

pub(super) type Tried<T> = std::result::Result<T, Fault>;

/// Why there is no answer.
pub(super) enum Fault {
    /// Formation's program never started there, and trying again will not
    /// change that.
    Shut(String),
    /// The computer was not reached, so nothing started there.
    Unreached(String),
    /// The connection ended after it was made. What happened is not known.
    Lost(String),
    /// Formation there says why it did not do it.
    Said(String),
}

impl Fault {
    pub(super) fn text(&self) -> &str {
        match self {
            Self::Shut(t) | Self::Unreached(t) | Self::Lost(t) | Self::Said(t) => t,
        }
    }
    pub(super) fn passing(&self) -> bool {
        matches!(self, Self::Unreached(_) | Self::Lost(_))
    }
}

pub(super) enum Feed {
    Blob(Arc<Vec<u8>>),
    /// Everything this program writes, after the request.
    Stream(ChildStdout),
}

pub(super) fn nothing() -> Feed {
    Feed::Blob(Arc::default())
}

pub(super) struct Link {
    child: Child,
    answers: mpsc::Receiver<std::result::Result<(Answer, Vec<u8>), String>>,
    errors: Option<JoinHandle<String>>,
    spoke: Instant,
    heard: bool,
    name: String,
}

fn alias(place: &Place) -> String {
    format!("formation-machine-{}", place.id)
}

/// The one host key SSH may accept, in a file of Formation's own.
fn known_hosts(place: &Place) -> Result<PathBuf> {
    let path = space::home()?.join(format!("{}.known_hosts", alias(place)));
    let text = format!("{} {}\n", alias(place), place.host_key);
    if fs::read_to_string(&path).is_ok_and(|t| t == text) {
        return Ok(path);
    }
    let next = path.with_extension(format!("{}.new", std::process::id()));
    let _ = fs::remove_file(&next);
    File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&next)?
        .write_all(text.as_bytes())?;
    fs::rename(&next, &path)?;
    Ok(path)
}

pub(super) fn forget_key(id: i64) {
    if let Ok(home) = space::home() {
        let _ = fs::remove_file(home.join(format!("formation-machine-{id}.known_hosts")));
    }
}

/// SSH ends with the worker that started it.
fn leashed(cmd: &mut Command) -> &mut Command {
    // SAFETY: only an async-signal-safe call runs in the child.
    unsafe {
        cmd.pre_exec(|| {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        })
    }
}

fn arguments(place: &Place, known: &Path) -> Vec<String> {
    let reach = &place.reach;
    let mut args: Vec<String> = ["-F", "/dev/null", "-T"].map(String::from).to_vec();
    for option in [
        "BatchMode=yes",
        "StrictHostKeyChecking=yes",
        "GlobalKnownHostsFile=/dev/null",
        "UpdateHostKeys=no",
        "CheckHostIP=no",
        "PreferredAuthentications=publickey",
        "PubkeyAuthentication=yes",
        "PasswordAuthentication=no",
        "KbdInteractiveAuthentication=no",
        "ForwardAgent=no",
        "ForwardX11=no",
        "ClearAllForwardings=yes",
        "PermitLocalCommand=no",
        "ControlMaster=no",
        "ControlPath=none",
        "ConnectTimeout=10",
        "ServerAliveInterval=5",
        "ServerAliveCountMax=3",
        "LogLevel=ERROR",
    ] {
        args.extend(["-o".into(), option.into()]);
    }
    args.extend([
        "-o".into(),
        format!("HostKeyAlias={}", alias(place)),
        "-o".into(),
        // Quoted, because SSH reads several names from one value.
        format!("UserKnownHostsFile=\"{}\"", known.display()),
    ]);
    if reach.key_file.is_empty() {
        args.extend(["-o".into(), "IdentityFile=none".into()]);
    } else {
        args.extend([
            "-o".into(),
            "IdentitiesOnly=yes".into(),
            "-i".into(),
            reach.key_file.clone(),
        ]);
    }
    args.extend([
        "-l".into(),
        reach.user.clone(),
        "-p".into(),
        reach.port.to_string(),
        "--".into(),
        reach.host.clone(),
        format!("{} --remote-host", reach.program),
    ]);
    args
}

/// Send one request.
pub(super) fn open(place: &Place, ask: &Ask, feed: Feed) -> Tried<Link> {
    let shut = |e: Box<dyn std::error::Error>| Fault::Shut(e.to_string());
    let known = known_hosts(place).map_err(shut)?;
    let ssh = program("ssh").map_err(shut)?;
    let mut cmd = Command::new(ssh);
    cmd.env_clear()
        .args(arguments(place, &known))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if place.reach.key_file.is_empty()
        && let Some(agent) = std::env::var_os("SSH_AUTH_SOCK")
    {
        cmd.env("SSH_AUTH_SOCK", agent);
    }
    let mut child = leashed(&mut cmd)
        .spawn()
        .map_err(|_| Fault::Shut("SSH could not start on this computer.".into()))?;
    let (Some(mut to), Some(from), Some(errors)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        return Err(Fault::Shut("SSH could not start on this computer.".into()));
    };
    let mut head = vec![];
    let blob = match &feed {
        Feed::Blob(blob) => blob.clone(),
        Feed::Stream(_) => Arc::default(),
    };
    wire::write_frame(&mut head, &(&place.sender, ask), &blob)
        .map_err(|_| Fault::Shut("The request could not be written.".into()))?;
    drop(blob);
    // Writing waits for the other side, so it never holds up a stop.
    thread::spawn(move || {
        if to.write_all(&head).is_ok()
            && let Feed::Stream(mut from) = feed
        {
            let _ = std::io::copy(&mut from, &mut to);
        }
        let _ = to.flush();
    });
    let (tx, answers) = mpsc::sync_channel(4);
    thread::spawn(move || {
        let mut from = BufReader::new(from);
        loop {
            let next = wire::read_frame::<Answer>(&mut from).map_err(|e| e.to_string());
            let last = next.is_err();
            if tx.send(next).is_err() || last {
                break;
            }
        }
    });
    let errors = thread::spawn(move || {
        let mut text = vec![];
        let _ = errors.take(64 * 1024).read_to_end(&mut text);
        String::from_utf8_lossy(&text).into_owned()
    });
    Ok(Link {
        child,
        answers,
        errors: Some(errors),
        spoke: Instant::now(),
        heard: false,
        name: place.name.clone(),
    })
}

impl Link {
    /// The next answer, or none within this wait.
    pub(super) fn next(&mut self, wait: Duration) -> Tried<Option<(Answer, Vec<u8>)>> {
        match self.answers.recv_timeout(wait) {
            Ok(Ok((answer, blob))) => {
                self.heard = true;
                self.spoke = Instant::now();
                match answer {
                    Answer::Wait => Ok(None),
                    Answer::Refused { reason } => Err(Fault::Said(sentence(&reason))),
                    answer => Ok(Some((answer, blob))),
                }
            }
            Ok(Err(why)) => Err(self.fault(&why)),
            Err(mpsc::RecvTimeoutError::Timeout) if self.spoke.elapsed() < SILENCE => Ok(None),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                Err(Fault::Lost(format!("{} stopped answering.", self.name)))
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(self.fault("")),
        }
    }

    /// The one answer to a request that has one.
    pub(super) fn answer(&mut self, within: Duration) -> Tried<(Answer, Vec<u8>)> {
        let deadline = Instant::now() + within;
        loop {
            if let Some(found) = self.next(Duration::from_millis(500))? {
                return Ok(found);
            }
            if Instant::now() > deadline {
                return Err(Fault::Lost(format!(
                    "{} took too long to answer.",
                    self.name
                )));
            }
        }
    }

    fn fault(&mut self, why: &str) -> Fault {
        let name = &self.name;
        if why == OTHER_VERSION {
            return Fault::Shut(format!(
                "Formation on {name} {OTHER_VERSION}. Use the same version of Formation on both computers."
            ));
        }
        // SSH ends by itself once the other side has. Give it a moment.
        let deadline = Instant::now() + Duration::from_secs(3);
        let code = loop {
            match self.child.try_wait() {
                Ok(Some(status)) => break status.code(),
                _ if Instant::now() > deadline => {
                    let _ = self.child.kill();
                    break None;
                }
                _ => thread::sleep(Duration::from_millis(20)),
            }
        };
        let errors = self
            .errors
            .take()
            .and_then(|e| e.join().ok())
            .unwrap_or_default();
        classify(name, code, &errors, self.heard)
    }
}

/// What SSH's end means. Its own words are not repeated, because the other
/// side can write some of them.
fn classify(name: &str, code: Option<i32>, errors: &str, heard: bool) -> Fault {
    if heard {
        return Fault::Lost(format!("The connection to {name} was lost."));
    }
    let says = |text: &str| errors.contains(text);
    if code == Some(255) {
        if says("Host key verification failed") || says("HOST IDENTIFICATION HAS CHANGED") {
            return Fault::Shut(format!(
                "{name} did not present the key you confirmed, so nothing was sent to it. If you know why its key changed, add it again and compare the new fingerprint."
            ));
        }
        if says("Permission denied") || says("Too many authentication failures") {
            return Fault::Shut(format!(
                "{name} did not accept the sign-in. Check the user and the key, and that a key with a passphrase is in your SSH agent."
            ));
        }
        if says("connect to host") || says("resolve hostname") {
            return Fault::Unreached(format!("{name} does not answer."));
        }
    }
    if matches!(code, Some(126 | 127)) {
        return Fault::Shut(format!(
            "There is no formation-local at the path you gave on {name}."
        ));
    }
    Fault::Lost(format!(
        "The connection to {name} ended before Formation there answered."
    ))
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A reason from the other computer, made safe to show and read aloud.
pub(super) fn sentence(text: &str) -> String {
    let text: String = text.chars().filter(|c| !hidden(*c)).take(300).collect();
    if text.trim().is_empty() {
        "It gave no reason.".into()
    } else {
        text
    }
}

/// One request with one answer.
pub(super) fn ask(place: &Place, ask: &Ask, within: Duration) -> Tried<(Answer, Vec<u8>)> {
    open(place, ask, nothing())?.answer(within)
}

/// The key a computer presents now. Nothing is sent to it but the question.
/// Each kind takes a connection that never signs in, and a server refuses
/// whoever makes many of those. So the usual kind is asked for alone first.
pub(super) fn host_key(reach: &Reach) -> Result<String> {
    for kinds in ["ed25519", "ecdsa,rsa"] {
        let mut cmd = Command::new(program("ssh-keyscan")?);
        cmd.env_clear()
            .args(["-T", "10", "-p", &reach.port.to_string()])
            .args(["-t", kinds, "--", &reach.host])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let child = leashed(&mut cmd).spawn()?;
        let (_, out) = super::super::gitbox::collect(child, 64 * 1024, 40)?;
        if let Some(key) = strongest(&String::from_utf8_lossy(&out)) {
            return Ok(key);
        }
    }
    Err(format!("{} did not present a key over SSH.", reach.name).into())
}

const KINDS: [&str; 5] = [
    "ssh-ed25519",
    "ecdsa-sha2-nistp256",
    "ecdsa-sha2-nistp384",
    "ecdsa-sha2-nistp521",
    "ssh-rsa",
];

fn strongest(scan: &str) -> Option<String> {
    let keys: Vec<(&str, &str)> = scan
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut words = l.split_ascii_whitespace().skip(1);
            Some((words.next()?, words.next()?))
        })
        .collect();
    KINDS.iter().find_map(|kind| {
        keys.iter()
            .find(|(k, blob)| k == kind && blob_of(blob).is_some())
            .map(|(k, blob)| format!("{k} {blob}"))
    })
}

fn blob_of(text: &str) -> Option<Vec<u8>> {
    let blob = base64::engine::general_purpose::STANDARD
        .decode(text)
        .ok()?;
    (32..=8192).contains(&blob.len()).then_some(blob)
}

/// The digest `ssh-keygen -l` prints for a key.
pub(super) fn fingerprint(key: &str) -> String {
    let blob = key.split(' ').nth(1).and_then(blob_of).unwrap_or_default();
    format!(
        "SHA256:{}",
        base64::engine::general_purpose::STANDARD_NO_PAD.encode(Sha256::digest(&blob))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl";

    #[test]
    fn the_strongest_whole_key_is_pinned() {
        let scan = format!(
            "# tower:22 SSH-2.0\ntower ssh-rsa {KEY}\ntower ssh-ed25519 {KEY}\ntower ssh-dss {KEY}\n"
        );
        let key = strongest(&scan).unwrap();
        assert_eq!(key, format!("ssh-ed25519 {KEY}"));
        // The published fingerprint of this well-known example key.
        assert_eq!(
            fingerprint(&key),
            "SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU"
        );
        assert_eq!(strongest("tower ssh-ed25519 not*base64\n"), None);
        assert_eq!(strongest("tower ssh-ed25519\n"), None);
    }

    #[test]
    fn only_what_ssh_itself_settled_counts_as_nothing_started() {
        let of = |code, errors: &str, heard| classify("tower", code, errors, heard);
        assert!(matches!(
            of(Some(255), "Host key verification failed.", false),
            Fault::Shut(_)
        ));
        assert!(matches!(
            of(Some(255), "me@tower: Permission denied (publickey).", false),
            Fault::Shut(_)
        ));
        assert!(matches!(
            of(
                Some(255),
                "ssh: connect to host tower port 22: refused",
                false
            ),
            Fault::Unreached(_)
        ));
        assert!(matches!(of(Some(127), "", false), Fault::Shut(_)));
        assert!(matches!(
            of(Some(255), "Broken pipe", false),
            Fault::Lost(_)
        ));
        // Once Formation there spoke, no message can say it did not start.
        for errors in ["Permission denied", "connect to host"] {
            assert!(matches!(of(Some(255), errors, true), Fault::Lost(_)));
        }
        assert!(matches!(of(None, "", false), Fault::Lost(_)));
    }

    #[test]
    fn ssh_gets_one_key_one_host_and_one_command() {
        let place = Place {
            id: 3,
            name: "Tower".into(),
            reach: Reach {
                name: "Tower".into(),
                host: "tower.lan".into(),
                user: "me".into(),
                port: 2222,
                key_file: "/keys/id one".into(),
                program: "/opt/formation-local".into(),
            },
            host_key: format!("ssh-ed25519 {KEY}"),
            sender: "a".repeat(32),
        };
        let args = arguments(&place, Path::new("/data/known"));
        let at = args.iter().position(|a| a == "--").unwrap();
        assert_eq!(
            args[at + 1..],
            ["tower.lan", "/opt/formation-local --remote-host"]
        );
        let has = |a: &str| args.iter().any(|x| x == a);
        assert!(has("/keys/id one") && has("IdentitiesOnly=yes"));
        assert!(has("StrictHostKeyChecking=yes") && has("ForwardAgent=no"));
        assert!(args[..2] == ["-F", "/dev/null"]);
    }
}
