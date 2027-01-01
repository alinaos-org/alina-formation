//! Requests to the headless worker beside this program. It is the only way
//! this host reaches a library, a repository or a model.
use crate::{Res, wb};
use serde::Serialize;
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

const UNAVAILABLE: &str = "Formation's worker is unavailable. Check the installation.";

/// What `formation --drive` takes: the owner's steps in order, and then the
/// people who answer for the run. It goes on without this host.
#[derive(Serialize)]
pub struct Drive {
    pub first: Vec<wb::Action>,
    pub run: Option<String>,
    pub team: Option<(wb::Advisor, Option<wb::Advisor>)>,
    pub again: bool,
}

/// Start a program beside this one in a process group of its own, and hand
/// over its events. It outlives this host, which only stops listening.
fn start(program: &str, flag: &str, body: Vec<u8>) -> Res<mpsc::Receiver<wb::Event>> {
    let own = std::env::current_exe().map_err(|_| UNAVAILABLE)?;
    let mut child = Command::new(own.with_file_name(program))
        .arg(flag)
        .env_clear()
        .envs(
            [
                "HOME",
                "XDG_DATA_HOME",
                "XDG_CONFIG_HOME",
                "PATH",
                "SSH_AUTH_SOCK",
                "FORMATION_SYNTHETIC_SERVICES",
                "FORMATION_SYNTHETIC_ROOM",
            ]
            .into_iter()
            .chain(wb::TOOL_FOLDERS)
            .filter_map(|k| std::env::var_os(k).map(|v| (k, v))),
        )
        .current_dir("/")
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| UNAVAILABLE)?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&body);
    }
    let out = child.stdout.take().ok_or(UNAVAILABLE)?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        // Read to the end whether or not anybody listens, then collect it.
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Ok(event) = serde_json::from_str(&line) {
                let _ = tx.send(event);
            }
        }
        let _ = child.wait();
    });
    Ok(rx)
}

fn bench(action: wb::Action) -> Res<mpsc::Receiver<wb::Event>> {
    let request = wb::Request {
        v: wb::VERSION,
        action,
    };
    let body = serde_json::to_vec(&request).map_err(|_| UNAVAILABLE)?;
    start("formation-local", "--workbench", body)
}

/// One request that is answered soon.
pub fn ask(action: wb::Action) -> Res<(String, wb::View)> {
    let rx = bench(action)?;
    let mut answer = None;
    loop {
        match rx.recv_timeout(Duration::from_secs(60)) {
            Ok(wb::Event::View { say, view, .. }) => answer = Some((say, *view)),
            Ok(wb::Event::Error { message }) => return Err(message),
            Ok(_) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return answer.ok_or(UNAVAILABLE.into()),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                return Err("Formation is busy and has not answered yet. Look again soon.".into());
            }
        }
    }
}

/// How work that goes on by itself began.
#[derive(Debug, PartialEq, Eq)]
pub enum Began {
    /// It took the work, and reports in the run's own journal from now on.
    Going,
    Ended,
    /// Not known yet. It is never asked a second time.
    Unknown,
}

fn began(rx: &mpsc::Receiver<wb::Event>) -> Res<Began> {
    loop {
        match rx.recv_timeout(Duration::from_secs(12)) {
            Ok(wb::Event::Error { message }) => return Err(message),
            Ok(wb::Event::View { .. }) => {}
            Ok(_) => return Ok(Began::Going),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(Began::Ended),
            Err(mpsc::RecvTimeoutError::Timeout) => return Ok(Began::Unknown),
        }
    }
}

/// Start one request that goes on after this answer.
pub fn launch(action: wb::Action) -> Res<Began> {
    began(&bench(action)?)
}

pub fn drive(work: &Drive) -> Res<Began> {
    let body = serde_json::to_vec(work).map_err(|_| UNAVAILABLE)?;
    began(&start("formation", "--drive", body)?)
}
