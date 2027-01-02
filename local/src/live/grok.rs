//! Questions to Grok Build, the owner's own client and sign-in. One plan
//! reaches models of several makers, so the model is always named.
//!
//! A plan can go on into pay-as-you-go without asking. The client reports its
//! plan before every question, and none is sent once the included part is
//! nearly used, once anything extra was billed in this period, or when the
//! report cannot be read. The client is an agent: every tool is denied, it
//! works in an empty folder and has one turn. An answer that took more is
//! refused. What the question leaves in the profile is removed.
use super::{Client, Output, Receipt, Session, Workspace, launch, quiet};
use crate::{Result, native, store::ProfileHandle};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::AtomicBool,
        mpsc::{self},
    },
    time::Duration,
};

/// With pay-as-you-go on, one large question must still fit in the plan.
const SPARE: f64 = 90.;
const SIGN_IN: &str = "Grok Build is not signed in for Formation. Use formation-grok connect.";
const FULL: &str = "Grok Build's plan is used up until it resets. Nothing was sent.";
const NEARLY: &str = "Grok Build's plan is nearly used, and its pay-as-you-go is on. Formation stops before that could cost money. Nothing was sent.";
const UNKNOWN: &str = "Grok Build did not say how much of its plan is left. Nothing was sent.";
/// The agent's helpers, taken out of what the model is offered. The rule that
/// denies every tool holds for any that this list does not name.
const HELPERS: &str = "CallMcpTool,GetMcpTools,FetchMcpResource,ListMcpResources,Agent,Execute,SwitchMode,AskQuestion,CreatePlan,SendFeedback";

fn client(home: &Path) -> Result<Command> {
    let config = home.join("config");
    if !config.join("auth.json").is_file() {
        return Err(SIGN_IN.into());
    }
    let mut c = launch(home, Path::new("grok"))?;
    c.arg("--no-auto-update").env("GROK_HOME", config);
    for off in [
        "GROK_CLAUDE_AGENTS_ENABLED",
        "GROK_CLAUDE_HOOKS_ENABLED",
        "GROK_CLAUDE_MCPS_ENABLED",
        "GROK_CLAUDE_RULES_ENABLED",
        "GROK_CLAUDE_SKILLS_ENABLED",
        "GROK_CURSOR_HOOKS_ENABLED",
        "GROK_CURSOR_MCPS_ENABLED",
        "GROK_CURSOR_RULES_ENABLED",
        "GROK_CURSOR_SKILLS_ENABLED",
        "GROK_MEMORY",
        "GROK_SUBAGENTS",
        "GROK_WORKFLOWS",
        "GROK_TELEMETRY_ENABLED",
    ] {
        c.env(off, "0");
    }
    c.env("DISABLE_TELEMETRY", "1");
    Ok(c)
}

/// Everything the client writes until it ends, and whether it ended well.
fn whole(mut c: Client, s: &Session) -> Result<(String, bool)> {
    drop(c.child.stdin.take());
    let mut text = String::new();
    loop {
        s.active()?;
        match c.lines.recv_timeout(Duration::from_millis(100)) {
            Ok(Some(line)) if text.len() + line.len() < 4 * 1024 * 1024 => {
                text.push_str(&line);
                text.push('\n');
            }
            Ok(_) => return Err("Grok Build's answer could not be read.".into()),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    loop {
        s.active()?;
        if let Some(exit) = c.child.try_wait()? {
            return Ok((text, exit.success()));
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

/// How much of the plan is used, or why nothing may be sent.
fn room(report: &Value) -> std::result::Result<u8, &'static str> {
    if report["status"] != "ok" {
        return Err(
            "Grok Build does not use a plan of its own here, so a question could cost money. Nothing was sent.",
        );
    }
    let used = report["usedPercent"]
        .as_f64()
        .filter(|u| *u >= 0. && report["partialFailure"].is_null())
        .ok_or(UNKNOWN)?;
    let extra = &report["payAsYouGo"];
    let may_bill = match extra["mode"].as_str() {
        Some("disabled") => false,
        Some("limited" | "unlimited" | "noPersonalLimit") => {
            if extra["usedCents"].as_f64().ok_or(UNKNOWN)? > 0. {
                return Err(
                    "Grok Build has billed extra usage in this period. Formation waits for the next one. Nothing was sent.",
                );
            }
            true
        }
        _ => return Err(UNKNOWN),
    };
    if used >= 100. {
        return Err(FULL);
    }
    if may_bill && used >= SPARE {
        return Err(NEARLY);
    }
    Ok(used.ceil() as u8)
}

fn plan(s: &Session, home: &Path) -> Result<()> {
    let mut c = client(home)?;
    c.args(["usage", "--json"]);
    let (text, _) = whole(Client::open(&mut c, s)?, s)?;
    let report: Value = serde_json::from_str(&text).map_err(|_| UNKNOWN)?;
    let room = room(&report);
    // Only a plan that fills up empties again by itself. Extra usage that was
    // billed, and a report that cannot be read, are for the owner to look at.
    native::rest_grok(matches!(room, Err(FULL | NEARLY)))?;
    s.allowance.set(Some(room?));
    Ok(())
}

/// The names in the client's printed list.
fn names(text: &str) -> Vec<String> {
    text.lines()
        .skip_while(|l| l.trim() != "Available models:")
        .skip(1)
        .filter_map(|l| {
            l.trim()
                .strip_prefix(['-', '*'])?
                .split_whitespace()
                .next()
                .filter(|name| *name != "default")
                .map(str::to_owned)
        })
        .collect()
}

pub(crate) fn models() -> Result<Vec<String>> {
    let stop = AtomicBool::new(false);
    let mut found = vec![];
    quiet(
        &[],
        &stop,
        Duration::from_secs(30),
        Output::List,
        || None,
        |s| {
            let home = ProfileHandle::Grok.directory()?;
            let mut c = client(&home)?;
            c.arg("models");
            let (text, well) = whole(Client::open(&mut c, s)?, s)?;
            found = names(&text);
            if !well || found.is_empty() {
                return Err("Grok Build gave no list of models.".into());
            }
            Ok(())
        },
    )
    .0?;
    Ok(found)
}

/// What one question leaves in the profile. Removed however it ends.
struct Traces {
    config: PathBuf,
    id: String,
    folder: String,
}

impl Drop for Traces {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.config.join("agent-host/sessions").join(&self.id));
        // The client keeps history by folder, with the path's marks encoded.
        let ours = format!("%2F{}", self.folder);
        for entry in fs::read_dir(self.config.join("sessions"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if entry.file_name().to_string_lossy().ends_with(&ours) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

/// Remove what a lost worker, or the client's own helper, left behind. Only
/// Formation uses this profile, and no question takes an hour.
fn sweep(config: &Path) {
    for folder in ["agent-host/sessions", "sessions"] {
        for entry in fs::read_dir(config.join(folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|at| at.elapsed().is_ok_and(|age| age.as_secs() > 3600));
            if old {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

/// Read the one result a question ends with.
fn result(s: &mut Session, name: &str, text: &str) -> Result<()> {
    let said: Value =
        serde_json::from_str(text).map_err(|_| "Grok Build's answer could not be read.")?;
    let usage = &said["usage"];
    let count = |key: &str| usage[key].as_u64();
    let cached = count("cache_read_input_tokens");
    s.receipt.cached = cached;
    s.receipt.input = count("input_tokens").map(|n| {
        n.saturating_add(cached.unwrap_or(0))
            .saturating_add(count("cache_creation_input_tokens").unwrap_or(0))
    });
    s.receipt.output = count("output_tokens");
    if said["type"] != "result" {
        return Err("Grok Build did not answer. Check its sign-in and plan.".into());
    }
    let served: Vec<&String> = said["modelUsage"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(model, _)| model)
        .collect();
    let [served] = served[..] else {
        return Err("Grok Build did not say which model answered.".into());
    };
    s.identify(&Value::String(served.clone()))?;
    if served != name {
        return Err("Grok Build let another model answer than the one asked for.".into());
    }
    if said["subtype"] != "success"
        || said["is_error"] != false
        || said["stopReason"] != "end_turn"
        || said["num_turns"] != 1
    {
        return Err("Grok Build did not finish its answer in one turn.".into());
    }
    s.finish(&said["text"])
}

fn question(s: &mut Session, name: &str, prompt: &str) -> Result<()> {
    let home = ProfileHandle::Grok.directory()?;
    sweep(&home.join("config"));
    plan(s, &home)?;
    let id = fs::read_to_string("/proc/sys/kernel/random/uuid")?
        .trim()
        .to_owned();
    let folder = Workspace::new(&home)?;
    let _traces = Traces {
        config: home.join("config"),
        id: id.clone(),
        folder: format!("question-{}", folder.tag()),
    };
    let mut c = client(&home)?;
    c.current_dir(&folder.0).args([
        "-p",
        "--output-format",
        "json",
        "--model",
        name,
        "--session-id",
        &id,
        "--tools",
        "TodoWrite",
        "--disallowed-tools",
        HELPERS,
        "--deny",
        "*",
        "--permission-mode",
        "dontAsk",
        "--max-turns",
        "1",
        "--no-subagents",
        "--no-memory",
        "--no-plan",
        "--disable-web-search",
        "--verbatim",
    ]);
    let mut client = Client::open(&mut c, s)?;
    s.active()?;
    // From here the question may have left.
    s.receipt.sent = true;
    client.write_input(s, prompt.as_bytes())?;
    let (text, _) = whole(client, s)?;
    result(s, name, &text)
}

/// One reply for a development run from a model of the owner's Grok plan.
pub(crate) fn consult(name: &str, prompt: &str, stop: &AtomicBool) -> (Result<String>, Receipt) {
    let until = || native::grok_rests().ok()?;
    quiet(
        &[],
        stop,
        Duration::from_secs(600),
        Output::Quiet,
        until,
        |s| question(s, name, prompt),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn report(used: f64, mode: &str, cents: u32) -> Value {
        json!({"status":"ok","plan":"Premium","period":"weekly","usedPercent":used,
            "payAsYouGo":{"mode":mode,"usedCents":cents},"partialFailure":null})
    }

    #[test]
    fn nothing_is_sent_that_could_cost_extra() {
        assert_eq!(room(&report(0.28, "unlimited", 0)), Ok(1));
        assert_eq!(room(&report(99.5, "disabled", 0)), Ok(100));
        for (bad, said) in [
            (report(90., "unlimited", 0), "nearly used"),
            (report(95., "limited", 0), "nearly used"),
            (report(100., "disabled", 0), "used up"),
            (report(3., "noPersonalLimit", 1), "billed extra"),
            (report(3., "unknown", 0), "did not say"),
            (json!({"status":"apiKey"}), "cost money"),
            (json!({"status":"ok"}), "did not say"),
            (
                json!({"status":"ok","usedPercent":3,"payAsYouGo":{"mode":"unlimited"}}),
                "did not say",
            ),
            (
                json!({"status":"ok","usedPercent":3,"payAsYouGo":{"mode":"disabled"},"partialFailure":"x"}),
                "did not say",
            ),
        ] {
            let why = room(&bad).unwrap_err();
            assert!(why.contains(said), "{bad} {why}");
            assert!(
                why.contains("Nothing was sent") && why.len() <= 160,
                "{why}"
            );
        }
    }

    #[test]
    fn the_printed_list_gives_plain_names() {
        let text = "You are logged in.\n\nDefault model: grok-4.7\n\nAvailable models:\n  - default\n  * grok-4.7 (default)\n  - claude-opus-5-6\n";
        assert_eq!(names(text), ["grok-4.7", "claude-opus-5-6"]);
        assert!(names("You are not authenticated.").is_empty());
    }
}
