//! Requests to the headless worker beside this program. This file is the only
//! way the command reaches a library, a repository or a model.
use crate::wb;
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Child, ChildStdout, Command, Stdio},
};

const UNAVAILABLE: &str = "The local worker is unavailable. Check the installation.";
const UNREADABLE: &str = "The worker sent an answer this command cannot read.";

/// Why a command ended without doing what was asked.
#[derive(Debug)]
pub struct Fail {
    pub code: u8,
    pub message: String,
}

pub type Res<T> = Result<T, Fail>;

impl Fail {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            code: 1,
            message: message.into(),
        }
    }
    pub fn usage(message: impl Into<String>) -> Self {
        Self {
            code: 2,
            message: message.into(),
        }
    }
}

/// A program installed beside this one.
pub fn beside(name: &str) -> Res<PathBuf> {
    let own = std::env::current_exe().map_err(|_| Fail::new(UNAVAILABLE))?;
    Ok(own.with_file_name(name))
}

/// Start the worker. It gets its own process group, so an interrupt or a lost
/// connection here does not end what it is doing.
fn start(args: &[&str], body: &[u8]) -> Res<(Child, BufReader<ChildStdout>)> {
    let mut child = Command::new(beside("formation-local")?)
        .args(args)
        .env_clear()
        .envs(
            [
                "HOME",
                "XDG_DATA_HOME",
                "XDG_CONFIG_HOME",
                "PATH",
                // Another computer may take a key that only the agent holds.
                "SSH_AUTH_SOCK",
                // Stand-ins that Formation's own checks use.
                "FORMATION_SYNTHETIC_SERVICES",
                "FORMATION_SYNTHETIC_ROOM",
            ]
            .into_iter()
            .chain(wb::TOOL_FOLDERS)
            .chain(wb::MIRRORS)
            .filter_map(|k| std::env::var_os(k).map(|v| (k, v))),
        )
        .current_dir("/")
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Fail::new(UNAVAILABLE))?;
    if let Some(mut stdin) = child.stdin.take() {
        // A worker that refuses early says why on its output.
        let _ = stdin.write_all(body);
    }
    let out = child.stdout.take().ok_or(Fail::new(UNAVAILABLE))?;
    Ok((child, BufReader::new(out)))
}

fn body(action: wb::Action) -> Vec<u8> {
    let request = wb::Request {
        v: wb::VERSION,
        action,
    };
    serde_json::to_vec(&request).unwrap_or_default()
}

/// Read events to the end. Everything but the last answer goes to `on`.
pub fn read(out: impl BufRead, on: &mut dyn FnMut(&wb::Event)) -> Res<(String, wb::View)> {
    let mut answer = None;
    let mut refused = None;
    for line in out.lines().map_while(Result::ok) {
        match serde_json::from_str(&line) {
            Ok(wb::Event::View { say, view, .. }) => answer = Some((say, *view)),
            Ok(wb::Event::Error { message }) => refused = Some(message),
            Ok(event) => on(&event),
            Err(_) => refused = Some(UNREADABLE.into()),
        }
    }
    if let Some(message) = refused {
        return Err(Fail::new(message));
    }
    answer.ok_or(Fail::new(UNAVAILABLE))
}

/// One request, with the steps it reports while it works.
pub fn follow(action: wb::Action, on: &mut dyn FnMut(&wb::Event)) -> Res<(String, wb::View)> {
    let (mut child, out) = start(&["--workbench"], &body(action))?;
    let answer = read(out, on);
    let _ = child.wait();
    answer
}

/// One request that is answered at once.
pub fn ask(action: wb::Action) -> Res<(String, wb::View)> {
    follow(action, &mut |_| {})
}

/// Start work that goes on after this command ends.
pub fn launch(action: wb::Action) -> Res<(Child, BufReader<ChildStdout>)> {
    start(&["--workbench"], &body(action))
}

/// One request to the conversation side of the worker, which holds the limits
/// of the subscription clients.
pub fn library(command: serde_json::Value) -> Res<serde_json::Value> {
    let request = serde_json::json!({"v": 1, "command": command});
    let (mut child, out) = start(&[], format!("{request}\n").as_bytes())?;
    let last = out.lines().map_while(Result::ok).last();
    let _ = child.wait();
    let event: serde_json::Value = last
        .and_then(|l| serde_json::from_str(&l).ok())
        .ok_or(Fail::new(UNAVAILABLE))?;
    match event["message"].as_str() {
        Some(message) if event["event"] == "error" => Err(Fail::new(message)),
        _ => Ok(event),
    }
}
