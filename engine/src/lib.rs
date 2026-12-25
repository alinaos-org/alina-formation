//! Portable, pull-driven demo protocol. No desktop, filesystem, clock or network dependency.
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;

pub const CATALOG: &str = include_str!("../../examples/workspace.json");
pub const MAX_FRAME: usize = 32768;

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Input {
    app: String,
    #[serde(default)]
    direct: bool,
    prompt: String,
    sources: Vec<String>,
    models: Vec<String>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Operation {
    Prepare { input: Input },
    Start { input: Input },
    Read { lane: usize, offset: usize },
    Cancel { lane: usize },
}

#[derive(Deserialize)]
struct Request {
    v: u32,
    run: String,
    #[serde(flatten)]
    op: Operation,
}

struct Lane {
    text: String,
    cursor: usize,
    cancelled: bool,
}

struct Run {
    input: Input,
    lanes: Vec<Lane>,
}

pub struct Session {
    catalog: Value,
    runs: HashMap<String, Run>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            catalog: serde_json::from_str(CATALOG).expect("embedded demo catalog"),
            runs: HashMap::new(),
        }
    }
}

impl Session {
    pub fn handle(&mut self, raw: &str) -> Value {
        let result = if raw.len() > MAX_FRAME {
            Err("frame_limit")
        } else {
            serde_json::from_str(raw)
                .map_err(|_| "invalid_request")
                .and_then(|r| self.apply(r))
        };
        match result {
            Ok(data) => json!({"v":1, "data":data}),
            Err(code) => json!({"v":1,"error":code}),
        }
    }

    fn apply(&mut self, request: Request) -> Result<Value, &'static str> {
        let Request { v, run, op } = request;
        if v != 1 {
            return Err("version");
        }
        if run.is_empty() || run.len() > 80 {
            return Err("run_id");
        }
        let prepare = matches!(op, Operation::Prepare { .. });
        if let Operation::Start { input } | Operation::Prepare { input } = op {
            if !prepare && let Some(old) = self.runs.get(&run) {
                if old.input != input {
                    return Err("conflict");
                }
                return Ok(json!({"accepted":true}));
            }
            if !prepare && self.runs.len() >= 256 {
                return Err("session_limit");
            }
            let known = |group: &str, ids: &[String]| {
                ids.iter().enumerate().all(|(i, id)| {
                    !ids[..i].contains(id)
                        && self.catalog[group]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|entry| entry["id"] == *id)
                })
            };
            if !(1..=2).contains(&input.models.len())
                || !known("models", &input.models)
                || input.sources.len() > 3
                || !known("sources", &input.sources)
                || input.prompt.trim().is_empty()
                || input.prompt.len() > 8192
            {
                return Err("invalid_input");
            }
            let app = self.catalog["apps"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["id"] == input.app)
                .ok_or("unknown_app")?;
            if prepare {
                // No model-specific wrapper or implicit history. Bind the route separately.
                let sources: Vec<_> = input
                    .sources
                    .iter()
                    .map(|id| {
                        self.catalog["sources"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|s| s["id"] == *id)
                            .expect("validated source")
                    })
                    .collect();
                let mut packet = json!({"prompt":input.prompt,"sources":sources});
                if !input.direct {
                    packet["instruction"] = app["instruction"].clone();
                }
                return Ok(json!({"packet":packet}));
            }
            // This adapter intentionally replays illustrative text, independent of model identity.
            let lanes = input
                .models
                .iter()
                .enumerate()
                .map(|(i, _)| Lane {
                    text: app["answers"][i]["text"].as_str().unwrap().to_owned(),
                    cursor: 0,
                    cancelled: false,
                })
                .collect();
            self.runs.insert(run, Run { input, lanes });
            return Ok(json!({"accepted":true}));
        }
        let (index, offset) = match op {
            Operation::Cancel { lane } => (lane, None),
            Operation::Read { lane, offset } => (lane, Some(offset)),
            _ => unreachable!(),
        };
        let lane = self
            .runs
            .get_mut(&run)
            .ok_or("missing_run")?
            .lanes
            .get_mut(index)
            .ok_or("missing_lane")?;
        let length = lane.text.chars().count();
        let mut delta = String::new();
        if let Some(offset) = offset {
            if offset > lane.cursor {
                return Err("out_of_order");
            }
            if !lane.cancelled {
                delta = lane.text.chars().skip(offset).take(6).collect();
                lane.cursor = lane.cursor.max(offset + delta.chars().count());
            }
        } else if lane.cursor < length {
            lane.cancelled = true;
        }
        let status = if lane.cancelled {
            "cancelled"
        } else if offset.is_some_and(|start| start + delta.chars().count() >= length)
            || (offset.is_none() && lane.cursor == length)
        {
            "complete"
        } else {
            "streaming"
        };
        Ok(json!({"status":status,"delta":delta}))
    }
}
