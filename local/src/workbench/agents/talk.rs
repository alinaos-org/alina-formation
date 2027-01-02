//! One conversation with an agent over the Agent Client Protocol, version 1:
//! newline-delimited JSON-RPC on its standard input and output.
//! https://agentclientprotocol.com/protocol/v1/overview
//!
//! Formation is the client. It offers the agent neither files nor a terminal
//! of its own, because the sandbox already holds all that the agent may use.
use super::cell::{self, Running};
use crate::{Result, bench::*, live::Picture};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

const PROTOCOL: i64 = 1;
/// What the agent may write in one line and in all.
const LINE: u64 = 8 * 1024 * 1024;
const WHOLE: u64 = 512 * 1024 * 1024;
const SAID: usize = 1024 * 1024;
/// How long a stopped agent has to say that it ended.
const PARTING: Duration = Duration::from_secs(8);
const SIGN_IN: i64 = -32000;
const NO_METHOD: i64 = -32601;
const UNREADABLE: &str = "The agent wrote something that is not the Agent Client Protocol.";
const ENDED: &str = "The agent ended by itself. Look at it with 'formation agent test'.";

/// What the agent says about itself.
pub(super) struct Who {
    pub title: String,
    pub version: String,
    /// What starts its sign-in in a terminal, after its usual arguments.
    pub sign_in: Option<Vec<String>>,
    /// It says that it can be given pictures.
    pub sees: bool,
}

/// The models a session offers.
#[derive(Default)]
pub(super) struct Offer {
    /// The setting that holds the model. Empty when there is none.
    setting: String,
    pub current: String,
    pub models: Vec<String>,
}

pub(super) enum Turn {
    Said(String),
    Capped,
}

pub(super) struct Talk<'a> {
    running: Running,
    input: Option<Sender<Vec<u8>>>,
    lines: Receiver<Option<Vec<u8>>>,
    stop: &'a AtomicBool,
    until: Instant,
    next: i64,
    name: String,
    session: String,
    /// The agent's last message. One before a tool call was only on the way.
    said: String,
    message: String,
    cost: String,
    /// What the agent may do without a person: change the copy, or only read.
    works: bool,
    leaving: bool,
}

/// Plain text of at most this many characters, as a label.
fn label(value: &Value, most: usize) -> String {
    let text = value.as_str().unwrap_or_default();
    text.chars().filter(|c| !hidden(*c)).take(most).collect()
}

/// An error an agent answered with.
struct No {
    code: i64,
    /// Its own words, on one short line. They are shown and never acted on.
    why: String,
}

impl No {
    fn read(error: &Value) -> Self {
        let data = &error["data"];
        // The message is often only the name of the code.
        let why = [&data["message"], &data["details"], data, &error["message"]]
            .into_iter()
            .filter_map(Value::as_str)
            .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
            .map(|t| {
                t.chars()
                    .filter(|c| !hidden(*c))
                    .take(120)
                    .collect::<String>()
            })
            .find(|t| !t.is_empty())
            .unwrap_or_default();
        Self {
            code: error["code"].as_i64().unwrap_or_default(),
            why,
        }
    }
}

impl<'a> Talk<'a> {
    pub fn open(
        agent: &Agent,
        home: &Path,
        work: Option<(&Path, bool)>,
        stop: &'a AtomicBool,
        most: Duration,
    ) -> Result<Self> {
        if stop.load(Ordering::Acquire) {
            return Err("Stopped.".into());
        }
        let mut running = Running::start(agent, home, work)?;
        let mut stdin = running.child.stdin.take().ok_or(ENDED)?;
        let stdout = running.child.stdout.take().ok_or(ENDED)?;
        // Both ends can block on an agent that does not read or write. They
        // end with the sandbox, which the caller always ends.
        let (input, queued) = mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            for line in queued {
                if stdin.write_all(&line).and_then(|()| stdin.flush()).is_err() {
                    break;
                }
            }
        });
        let (tx, lines) = mpsc::sync_channel(64);
        std::thread::spawn(move || {
            let mut out = BufReader::new(stdout.take(WHOLE));
            loop {
                let mut line = vec![];
                match (&mut out).take(LINE).read_until(b'\n', &mut line) {
                    Ok(0) => break,
                    Ok(_) if line.last() == Some(&b'\n') => {
                        if tx.send(Some(line)).is_err() {
                            break;
                        }
                    }
                    // Too long, or cut off when the agent ended.
                    _ => {
                        let _ = tx.send(None);
                        break;
                    }
                }
            }
        });
        Ok(Self {
            running,
            input: Some(input),
            lines,
            stop,
            until: Instant::now() + most,
            next: 0,
            name: agent.name.clone(),
            session: String::new(),
            said: String::new(),
            message: String::new(),
            cost: String::new(),
            works: false,
            leaving: false,
        })
    }

    fn send(&self, mut message: Value) -> Result<()> {
        message["jsonrpc"] = json!("2.0");
        let mut line = serde_json::to_vec(&message)?;
        line.push(b'\n');
        let input = self.input.as_ref().ok_or(ENDED)?;
        input.send(line).map_err(|_| ENDED.into())
    }

    /// Ask the agent something and serve what it asks meanwhile.
    fn call(&mut self, method: &str, params: Value) -> Result<std::result::Result<Value, No>> {
        self.next += 1;
        let id = self.next;
        self.send(json!({"id": id, "method": method, "params": params}))?;
        loop {
            if self.stop.load(Ordering::Acquire) && !self.leaving {
                if method != "session/prompt" {
                    return Err("Stopped.".into());
                }
                // The agent ends its own requests, and says so.
                self.leaving = true;
                self.until = self.until.min(Instant::now() + PARTING);
                self.send(json!({
                    "method": "session/cancel",
                    "params": {"sessionId": self.session},
                }))?;
            }
            if Instant::now() > self.until {
                return Err(if self.leaving {
                    "Stopped.".into()
                } else {
                    format!("{} took too long and was ended.", self.name).into()
                });
            }
            let line = match self.lines.recv_timeout(Duration::from_millis(100)) {
                Ok(Some(line)) => line,
                Ok(None) => return Err(UNREADABLE.into()),
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Err(ENDED.into()),
            };
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let message: Value = serde_json::from_slice(&line).map_err(|_| UNREADABLE)?;
            if !message.is_object() {
                return Err(UNREADABLE.into());
            }
            match message["method"].as_str() {
                Some(asked) => {
                    let asked = asked.to_owned();
                    self.serve(&asked, &message)?;
                }
                None if message["id"] == id => {
                    return Ok(match message.get("error").filter(|e| !e.is_null()) {
                        Some(error) => Err(No::read(error)),
                        None => Ok(message["result"].clone()),
                    });
                }
                None => {}
            }
        }
    }

    fn serve(&mut self, method: &str, message: &Value) -> Result<()> {
        let params = &message["params"];
        let id = message.get("id").filter(|i| !i.is_null());
        match (method, id) {
            ("session/update", None) => {
                if params["sessionId"] == self.session.as_str() {
                    self.update(&params["update"]);
                }
                Ok(())
            }
            ("session/request_permission", Some(id)) => {
                let outcome = match allow(params, self.works).filter(|_| !self.leaving) {
                    Some(option) => json!({"outcome": "selected", "optionId": option}),
                    None => json!({"outcome": "cancelled"}),
                };
                self.send(json!({"id": id, "result": {"outcome": outcome}}))
            }
            (_, Some(id)) => self.send(json!({
                "id": id,
                "error": {"code": NO_METHOD, "message": "Formation does not offer this."},
            })),
            (_, None) => Ok(()),
        }
    }

    fn update(&mut self, update: &Value) {
        match update["sessionUpdate"].as_str().unwrap_or_default() {
            "agent_message_chunk" => {
                let message = update["messageId"].as_str().unwrap_or_default();
                if message != self.message {
                    self.message = message.into();
                    self.said.clear();
                }
                let text = update["content"]["text"].as_str().unwrap_or_default();
                // One more than fits says that it did not fit.
                if self.said.len() <= SAID {
                    self.said.push_str(text);
                }
            }
            "tool_call" => self.said.clear(),
            "usage_update" => {
                let cost = &update["cost"];
                if let Some(amount) = cost["amount"].as_f64().filter(|a| a.is_finite()) {
                    self.cost = format!("{amount} {}", label(&cost["currency"], 12));
                }
            }
            _ => {}
        }
    }

    fn sign_in(&self) -> String {
        format!(
            "{0} is not signed in for Formation. Run 'formation agent sign-in {0}'.",
            self.name
        )
    }

    fn refused(&self, no: &No) -> String {
        if no.code == SIGN_IN {
            self.sign_in()
        } else if no.why.is_empty() {
            format!("{} refused the request with error {}.", self.name, no.code)
        } else {
            format!("{} refused the request and said: {}", self.name, no.why)
        }
    }

    pub fn greet(&mut self) -> Result<Who> {
        let said = self
            .call(
                "initialize",
                json!({
                    "protocolVersion": PROTOCOL,
                    "clientCapabilities": {"auth": {"terminal": true}},
                    "clientInfo": {
                        "name": "formation",
                        "title": "Formation",
                        "version": env!("CARGO_PKG_VERSION"),
                    },
                }),
            )?
            .map_err(|no| self.refused(&no))?;
        if said["protocolVersion"] != PROTOCOL {
            return Err(format!(
                "{} does not speak version {PROTOCOL} of the Agent Client Protocol.",
                self.name
            )
            .into());
        }
        let info = &said["agentInfo"];
        let title = match label(&info["title"], 60) {
            title if title.is_empty() => label(&info["name"], 60),
            title => title,
        };
        let methods = said["authMethods"].as_array();
        let sign_in = methods.into_iter().flatten().find_map(|m| {
            (m["type"] == "terminal").then(|| {
                let args = m["args"].as_array();
                args.into_iter()
                    .flatten()
                    .filter_map(|a| a.as_str().map(str::to_owned))
                    .collect()
            })
        });
        Ok(Who {
            title,
            version: label(&info["version"], 40),
            sign_in,
            sees: said["agentCapabilities"]["promptCapabilities"]["image"] == true,
        })
    }

    /// Open a session in the sandbox's working folder, with no other tools.
    pub fn begin(&mut self, agent: &Agent) -> Result<Offer> {
        let made = self
            .call("session/new", json!({"cwd": cell::WORK, "mcpServers": []}))?
            .map_err(|no| self.refused(&no))?;
        self.session = made["sessionId"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 1024)
            .ok_or(UNREADABLE)?
            .into();
        let mut offer = offered(&made["configOptions"]);
        if offer.models.is_empty() && offer.current.is_empty() {
            offer.current.clone_from(&agent.model);
        }
        Ok(offer)
    }

    /// Have the session use one model. `own` is what the owner said the agent
    /// uses by itself, which it need not offer. Returns who will answer.
    pub fn choose(&mut self, offer: Offer, model: &str, own: &str) -> Result<String> {
        let named = |m: &str| m == model || m.rsplit('/').next() == Some(model);
        if model.is_empty() || named(&offer.current) {
            return Ok(offer.current);
        }
        let mut found = offer.models.iter().filter(|m| named(m));
        let Some(value) = found.next().filter(|_| !offer.setting.is_empty()) else {
            if model == own {
                return Ok(offer.current);
            }
            return Err(format!(
                "{0} does not offer {model}. 'formation agent test {0}' lists its models.",
                self.name
            )
            .into());
        };
        if found.next().is_some() && !offer.models.iter().any(|m| m == model) {
            return Err(format!(
                "{} offers more than one {model}. Name it in full.",
                self.name
            )
            .into());
        }
        let set = self
            .call(
                "session/set_config_option",
                json!({"sessionId": self.session, "configId": offer.setting, "value": value}),
            )?
            .map_err(|no| self.refused(&no))?;
        let now = offered(&set["configOptions"]).current;
        if now != *value {
            return Err(format!("{} did not change to {model}.", self.name).into());
        }
        Ok(now)
    }

    pub fn prompt(&mut self, text: &str, pictures: &[Picture], works: bool) -> Result<Turn> {
        let pictures = pictures
            .iter()
            .map(|p| json!({"type": "image", "mimeType": p.media, "data": p.data}));
        let words = json!({"type": "text", "text": text});
        let prompt: Vec<_> = pictures.chain([words]).collect();
        self.works = works;
        self.said.clear();
        let done = self
            .call(
                "session/prompt",
                json!({
                    "sessionId": self.session,
                    "prompt": prompt,
                }),
            )?
            .map_err(|no| self.refused(&no))?;
        match done["stopReason"].as_str().unwrap_or_default() {
            _ if self.leaving => Err("Stopped.".into()),
            "end_turn" if self.said.len() > SAID => {
                Err(format!("{} wrote more than 1 MiB.", self.name).into())
            }
            "end_turn" => Ok(Turn::Said(std::mem::take(&mut self.said))),
            "max_tokens" => Ok(Turn::Capped),
            "max_turn_requests" => Err(format!(
                "{} reached its own limit of steps before it was done.",
                self.name
            )
            .into()),
            "refusal" => Err(format!("{} refused to go on.", self.name).into()),
            _ => Err(format!("{} ended without an answer.", self.name).into()),
        }
    }

    /// What the agent said the session cost.
    pub fn claimed(&self) -> String {
        self.cost.clone()
    }

    /// End the agent and everything it started.
    pub fn close(mut self) -> Result<()> {
        self.input = None;
        if self.running.end() {
            Ok(())
        } else {
            Err(
                "The agent could not be confirmed to have ended, so nothing it wrote is used."
                    .into(),
            )
        }
    }
}

/// The answer to a request for permission. The sandbox is the boundary, so an
/// agent that makes a change may do what it asks there, once. Otherwise it may
/// only look. Without an option for that, nothing is chosen.
fn allow(params: &Value, works: bool) -> Option<&str> {
    let kind = params["toolCall"]["kind"].as_str().unwrap_or("other");
    let yes = works && kind != "switch_mode" || ["read", "search", "think"].contains(&kind);
    let wanted = if yes { "allow_once" } else { "reject_once" };
    params["options"]
        .as_array()?
        .iter()
        .find(|o| o["kind"] == wanted)?["optionId"]
        .as_str()
}

/// The setting that selects a model, with its values. They can be in groups.
fn offered(settings: &Value) -> Offer {
    let all = settings.as_array();
    let select = |s: &&Value| s["type"] == "select";
    let Some(setting) = all
        .into_iter()
        .flatten()
        .filter(select)
        .find(|s| s["category"] == "model")
        .or_else(|| {
            all.into_iter()
                .flatten()
                .filter(select)
                .find(|s| s["id"] == "model")
        })
    else {
        return Offer::default();
    };
    let mut models = vec![];
    for entry in setting["options"].as_array().into_iter().flatten() {
        let group = entry["options"].as_array();
        for option in group.map_or(std::slice::from_ref(entry), |g| &g[..]) {
            if let Some(value) = option["value"].as_str().filter(|v| valid_agent_model(v))
                && models.len() < 500
            {
                models.push(value.to_owned());
            }
        }
    }
    Offer {
        setting: setting["id"].as_str().unwrap_or_default().into(),
        current: label(&setting["currentValue"], 96),
        models,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_read_from_a_list_or_from_groups() {
        let flat = json!([
            {"id": "mode", "category": "mode", "type": "select", "currentValue": "ask", "options": []},
            {"id": "m", "category": "model", "type": "select", "currentValue": "a/one",
             "options": [{"value": "a/one"}, {"value": "b/two"}, {"value": "--bad"}]},
        ]);
        let offer = offered(&flat);
        assert_eq!((&offer.setting[..], &offer.current[..]), ("m", "a/one"));
        assert_eq!(offer.models, ["a/one", "b/two"]);
        let groups = json!([{"id": "model", "type": "select", "currentValue": "x",
            "options": [{"group": "g", "options": [{"value": "x"}]}, {"group": "h", "options": [{"value": "y"}]}]}]);
        assert_eq!(offered(&groups).models, ["x", "y"]);
        for none in [
            Value::Null,
            json!([]),
            json!([{"id": "model", "type": "boolean"}]),
        ] {
            assert!(offered(&none).setting.is_empty());
        }
    }

    #[test]
    fn permission_is_for_one_time_and_only_for_what_was_asked() {
        let ask = |kind: &str| {
            json!({"toolCall": {"kind": kind}, "options": [
                {"optionId": "always", "kind": "allow_always"},
                {"optionId": "once", "kind": "allow_once"},
                {"optionId": "no", "kind": "reject_once"},
            ]})
        };
        assert_eq!(allow(&ask("execute"), true), Some("once"));
        assert_eq!(allow(&ask("execute"), false), Some("no"));
        assert_eq!(allow(&ask("edit"), false), Some("no"));
        assert_eq!(allow(&ask("read"), false), Some("once"));
        assert_eq!(allow(&ask("switch_mode"), true), Some("no"));
        let lasting = json!({"toolCall": {"kind": "edit"}, "options": [{"optionId": "a", "kind": "allow_always"}]});
        assert_eq!(allow(&lasting, true), None);
        assert_eq!(allow(&json!({}), true), None);
    }
}
