//! User-initiated comparisons with answers produced in the provider's own client.
//! No generation, credentials, entitlement inference or API fallback here.
use crate::{Result, Store, protocol::Import};
use rusqlite::params;
use serde_json::{Value, json};
use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
};

impl Store {
    pub fn import_answer(&mut self, id: i64, turn: i64, source: Import) -> Result<i64> {
        let original = self.thread(id)?;
        let t = self
            .turns(id)?
            .into_iter()
            .find(|t| t.id == turn && t.state == "complete")
            .ok_or("Select a completed local answer")?;
        if original.unified() || (t.lane == 1 && original.imported.is_some()) {
            return Err("Choose a local answer".into());
        }
        let local = original.route(t.lane).ok_or("Missing local model")?;
        let native_claude = matches!(source, Import::ClaudeCode { .. });
        let (provider, model, answer) = match source {
            Import::Chatgpt { model, answer } => {
                ("chatgpt", format!("ChatGPT · {}", model.trim()), answer)
            }
            Import::Claude { model, answer } => {
                ("claude", format!("Claude · {}", model.trim()), answer)
            }
            Import::ClaudeCode { session_id } => {
                let (name, answer) = crate::claude::read(&session_id, &t.prompt)?;
                ("claude", format!("Claude Code · {name}"), answer)
            }
            Import::Codex { thread_id } => {
                let (name, answer) = read_codex(&thread_id, &t.prompt)?;
                ("codex", format!("Codex · {name}"), answer)
            }
        };
        if model.ends_with(' ')
            || model.chars().count() > 96
            || model.chars().any(char::is_control)
            || answer.trim().is_empty()
            || answer.len() > 65536
        {
            return Err("Supply a model name and a nonempty answer up to 64 KiB".into());
        }
        let project = self.active()?;
        let tx = self.db.transaction()?;
        let title = format!("{} · {}", provider, original.title)
            .chars()
            .take(80)
            .collect::<String>();
        tx.execute("INSERT INTO threads(project,parent,title,model,digest,second_model,second_digest,imported,claude_session)
                    VALUES(?,?,?,?,?,?,'',?,?)",params![project,id,title,local.name,local.digest,model,provider,native_claude])?;
        let comparison = tx.last_insert_rowid();
        tx.execute("INSERT INTO turns(thread,lane,prompt,answer,state,input_tokens,output_tokens,duration_ns,created)
            SELECT ?,0,prompt,answer,state,input_tokens,output_tokens,duration_ns,created FROM turns WHERE id=?",[comparison,turn])?;
        tx.execute(
            "INSERT INTO turns(thread,lane,prompt,answer,state) VALUES(?,1,?,?,'complete')",
            params![comparison, t.prompt, answer],
        )?;
        tx.commit()?;
        Ok(comparison)
    }
}

fn extract(thread: &Value, id: &str, prompt: &str) -> Result<(String, String)> {
    let bad = "Choose a completed, single-turn OpenAI thread with exactly this prompt and no tool actions";
    if thread["id"] != id || thread["modelProvider"] != "openai" {
        return Err(bad.into());
    }
    let [turn] = thread["turns"].as_array().ok_or(bad)?.as_slice() else {
        return Err(bad.into());
    };
    if turn["status"] != "completed" || !turn["error"].is_null() {
        return Err(bad.into());
    }
    let mut asked = false;
    let mut answer = None;
    for item in turn["items"].as_array().ok_or(bad)? {
        match item["type"].as_str() {
            Some("userMessage") if !asked => {
                let [input] = item["content"].as_array().ok_or(bad)?.as_slice() else {
                    return Err(bad.into());
                };
                if input["type"] != "text" || input["text"] != prompt {
                    return Err("The Codex question differs from this local turn. Select a local answer with the exact same question.".into());
                }
                asked = true;
            }
            Some("reasoning") => (),
            Some("agentMessage") if asked && item["phase"] == "commentary" => (),
            Some("agentMessage")
                if asked && item["phase"] == "final_answer" && answer.is_none() =>
            {
                answer = Some(item["text"].as_str().ok_or(bad)?.to_owned())
            }
            _ => return Err(bad.into()),
        }
    }
    Ok((
        thread["model"].as_str().unwrap_or("model unknown").into(),
        answer.ok_or(bad)?,
    ))
}

pub fn valid_uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

fn read_codex(id: &str, prompt: &str) -> Result<(String, String)> {
    if !valid_uuid(id) {
        return Err("Enter the Codex thread UUID".into());
    }
    codex_session(false, |rpc| {
        let result = rpc(3, "thread/read", json!({"threadId":id,"includeTurns":true}))?;
        extract(&result["thread"], id, prompt)
    })
}

pub fn check_codex() -> Result<crate::protocol::Event> {
    codex_session(true, |rpc| {
        let result = rpc(3, "account/rateLimits/read", Value::Null)
            .map_err(|_| "ChatGPT sign-in found. Could not check quota. Check connectivity or sign in again.")?;
        quota(&result)
    })
}

// Never return a balance. Either view can veto a subscription request.
fn credits(snapshot: &Value) -> Option<bool> {
    let credits = &snapshot["credits"];
    match (
        credits["hasCredits"].as_bool(),
        credits["unlimited"].as_bool(),
    ) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => match &credits["balance"] {
            Value::Null => Some(false),
            Value::String(s)
                if s.split('.').count() <= 2
                    && s.split('.')
                        .all(|n| !n.is_empty() && n.bytes().all(|b| b == b'0')) =>
            {
                Some(false)
            }
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn quota(result: &Value) -> Result<crate::protocol::Event> {
    let limits = match &result["rateLimitsByLimitId"] {
        Value::Null => &result["rateLimits"],
        Value::Object(map) => map.get("codex").ok_or("Codex quota unavailable")?,
        _ => return Err("Invalid Codex quota report".into()),
    };
    if !limits.is_object()
        || limits
            .get("limitId")
            .is_some_and(|v| !v.is_null() && v != "codex")
    {
        return Err("Codex quota unavailable".into());
    }
    let percent = |key: &str| limits[key]["usedPercent"].as_u64().filter(|p| *p <= 100);
    let primary = percent("primary");
    let secondary = percent("secondary");
    let aggregate = &result["rateLimits"];
    let credits_available = match (credits(limits), credits(aggregate)) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        (Some(false), None) if aggregate.is_null() => Some(false),
        _ => None,
    };
    // Never infer permission from a reset time or percentage alone.
    let included = if !limits["rateLimitReachedType"].is_null()
        || limits["spendControlReached"] == true
        || aggregate["spendControlReached"] == true
        || !aggregate["rateLimitReachedType"].is_null()
        || primary == Some(100)
        || secondary == Some(100)
    {
        Some(false)
    } else if (!limits["spendControlReached"].is_null()
        && !limits["spendControlReached"].is_boolean())
        || credits_available != Some(false)
        || primary.is_none() && secondary.is_none()
        || !limits["primary"].is_null() && primary.is_none()
        || !limits["secondary"].is_null() && secondary.is_none()
    {
        None
    } else {
        result["ordinaryUsageAllowed"].as_bool()
    };
    Ok(crate::protocol::Event::CodexStatus {
        credits_available,
        included,
        primary,
        secondary,
    })
}

type Rpc<'a> = dyn FnMut(u8, &str, Value) -> Result<Value> + 'a;

fn codex_session<T>(online: bool, read: impl FnOnce(&mut Rpc<'_>) -> Result<T>) -> Result<T> {
    // Only an explicit quota check can use the network. Imports stay offline.
    let home = crate::store::ProfileHandle::Codex.directory()?;
    let path = env::var_os("PATH").ok_or("Missing executable search path")?;
    let path = env::join_paths(env::split_paths(&path).filter(|p| p.is_absolute()))?;
    let launch = || {
        let mut command = Command::new(crate::native::TIMEOUT);
        command.args(["-k", "2", "15"]);
        if !online {
            command.args([
                crate::native::unshare(),
                "-Un",
                "--map-current-user",
                "--keep-caps",
            ]);
        }
        command
            .args(["codex", "-c", "cli_auth_credentials_store=\"file\""])
            .env_clear()
            .env("PATH", &path)
            .env("HOME", &home)
            .env("CODEX_HOME", &home)
            .current_dir("/");
        command
    };
    const LOGIN: &str =
        "Sign into the dedicated Formation Codex profile with ChatGPT first, or use manual paste.";
    if !online {
        // account/read may need online workspace discovery even with refresh disabled.
        // Use the CLI's local sign-in type only. Never expose arbitrary status text.
        let mut status = launch()
            .args(["login", "status"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut line = Vec::new();
        let result = status
            .stderr
            .take()
            .unwrap()
            .take(1024)
            .read_to_end(&mut line);
        let exit = status.wait()?;
        if !exit.success() || result.is_err() || line.trim_ascii() != b"Logged in using ChatGPT" {
            return Err(LOGIN.into());
        }
    }
    let mut child = launch()
        .args(["app-server", "--listen", "stdio://"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let result = (|| -> Result<_> {
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap().take(4 * 1024 * 1024));
        let mut rpc = |n: u8, method: &str, params: Value| -> Result<Value> {
            writeln!(input, "{}", json!({"id":n,"method":method,"params":params}))?;
            if n == 1 {
                input.flush()?;
            }
            loop {
                let mut line = String::new();
                if output.read_line(&mut line)? == 0 {
                    return Err("Codex unavailable. Check CLI installation, private profile and network namespaces.".into());
                }
                let msg: Value =
                    serde_json::from_str(&line).map_err(|_| "Invalid Codex response")?;
                if msg.get("id").is_none() {
                    continue;
                }
                if msg["id"] != n || msg.get("method").is_some() || msg.get("error").is_some() {
                    return Err("Codex request denied or thread unavailable".into());
                }
                if n == 1 {
                    writeln!(input, "{}", json!({"method":"initialized","params":{}}))?;
                }
                return Ok(msg["result"].clone());
            }
        };
        rpc(
            1,
            "initialize",
            json!({"clientInfo":{"name":"formation","title":"Formation","version":"0.1.0"}}),
        )?;
        if online {
            let account = rpc(2, "account/read", json!({"refreshToken":false}))?;
            if account["account"]["type"] != "chatgpt" {
                return Err(LOGIN.into());
            }
        }
        read(&mut rpc)
    })();
    // Closing stdin ends the stdio session. timeout bounds a nonresponsive runtime.
    let _ = child.wait();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn import_only_exact_final_text() {
        let mut t = json!({"id":"one","modelProvider":"openai","model":"test","turns":[{"status":"completed","items":[
            {"type":"userMessage","content":[{"type":"text","text":"Question"}]},
            {"type":"reasoning","text":"private"},{"type":"agentMessage","phase":"final_answer","text":"Final"}]}]});
        assert_eq!(extract(&t, "one", "Question").unwrap().1, "Final");
        assert!(extract(&t, "two", "Question").is_err());
        assert!(extract(&t, "one", "Different").is_err());
        t["turns"][0]["items"][1]["type"] = json!("commandExecution");
        assert!(extract(&t, "one", "Question").is_err());
    }
}
