//! The local-only transport never accepts a host, URL, credentials or tools from chat content.
use crate::{
    Result,
    protocol::{Model, Turn},
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read},
    time::Duration,
};
use ureq::{Agent, Body};

pub struct Ollama {
    client: Agent,
    origin: String,
}
pub struct Stats {
    pub capped: bool,
    pub input: Option<i64>,
    pub output: Option<i64>,
    pub duration: Option<i64>,
}

fn local(v: &Value) -> bool {
    ["remote_host", "remote_model", "remoteHost", "remoteModel"]
        .iter()
        .all(|k| {
            v.get(k)
                .is_none_or(|x| x.is_null() || x.as_str() == Some(""))
        })
}
fn installed(v: &Value) -> Option<Model> {
    let name = v["name"].as_str()?;
    let digest = v["digest"].as_str()?;
    let hex = digest.strip_prefix("sha256:").unwrap_or(digest);
    if !local(v)
        || !local(&v["details"])
        || name.is_empty()
        || name.len() > 160
        || name.to_ascii_lowercase().contains("cloud")
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-/:".contains(&c))
        || name.contains("..")
        || name.starts_with('/')
        || name.contains("//")
        || hex.len() != 64
        || !hex.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return None;
    }
    Some(Model {
        name: name.to_owned(),
        digest: digest.to_owned(),
    })
}

pub fn payload(model: &Model, messages: &[Value]) -> Value {
    json!({"model":model.name,"messages":messages,"stream":true,"think":false,
            "options":{"num_ctx":8192,"num_predict":512}})
}

impl Ollama {
    pub fn loopback() -> Self {
        Self::within(Duration::from_secs(180), Duration::from_secs(60))
    }
    /// How long a whole request and each wait for more of it may take. Nothing
    /// arrives while a processor reads a long request.
    pub fn within(whole: Duration, read: Duration) -> Self {
        let client = Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(2)))
            .timeout_global(Some(whole))
            .timeout_per_read(Some(read))
            .build()
            .into();
        Self {
            client,
            origin: "http://127.0.0.1:11434".into(),
        }
    }
    fn request(&self, path: &str, data: Option<Value>) -> Result<Body> {
        let url = format!("{}/api/{path}", self.origin);
        let response = match data {
            Some(data) => self
                .client
                .post(&url)
                .header("content-type", "application/json")
                .send(data.to_string()),
            None => self.client.get(&url).call(),
        };
        let response = response.map_err(|_| match path {
            "status"=>"No verified local Ollama. Start a recent daemon with OLLAMA_NO_CLOUD=1 on 127.0.0.1:11434.",
            "chat"=>"Ollama could not finish the local request.",
            _=>"Ollama model inspection failed.",
        })?;
        if response.status() != 200 {
            return Err("Unexpected Ollama response. Redirects are disabled.".into());
        }
        Ok(response.into_body())
    }
    fn metadata(&self, path: &str, data: Option<Value>) -> Result<Value> {
        let mut body = self.request(path, data)?;
        let bytes = body.with_config().limit(4 * 1024 * 1024).read_to_vec()?;
        Ok(serde_json::from_slice(&bytes)?)
    }
    fn disabled(&self) -> Result<()> {
        let status = self.metadata("status", None)?;
        if status["cloud"]["disabled"] != true {
            return Err(
                "Cloud access is enabled or unknown. Restart Ollama with OLLAMA_NO_CLOUD=1.".into(),
            );
        }
        Ok(())
    }
    pub fn models(&self) -> Result<Vec<Model>> {
        self.disabled()?;
        let tags = self.metadata("tags", None)?;
        let entries = tags["models"]
            .as_array()
            .ok_or("Invalid installed model list")?;
        let models = entries.iter().filter_map(installed).collect::<Vec<_>>();
        if models.is_empty() {
            return Err(
                "No local models with a verified digest. Install a model in Ollama first.".into(),
            );
        }
        Ok(models)
    }
    pub fn verify(&self, model: &Model) -> Result<crate::budget::Cost> {
        self.context(model)?;
        Ok(crate::budget::Cost::Local)
    }
    /// Check a model as `verify` does. How many tokens it can hold at once.
    pub fn context(&self, model: &Model) -> Result<u64> {
        let models = self.models()?;
        if !models.contains(model) || models.iter().filter(|m| m.name == model.name).count() != 1 {
            return Err(
                "Local model missing or changed. Refresh models and start a new chat.".into(),
            );
        }
        let metadata = self.metadata("show", Some(json!({"model":model.name})))?;
        let info = &metadata["model_info"];
        let arch = info["general.architecture"]
            .as_str()
            .ok_or("Unknown local model architecture")?;
        let holds = info[format!("{arch}.context_length")]
            .as_u64()
            .unwrap_or_default();
        if !local(&metadata)
            || !local(&metadata["details"])
            || !metadata["capabilities"]
                .as_array()
                .is_some_and(|c| c.iter().any(|v| v == "completion"))
            || holds < 8192
        {
            return Err(
                "Requires an installed local text model with at least 8192 context tokens.".into(),
            );
        }
        self.disabled()?;
        Ok(holds)
    }
    /// Whether the model says that it can read pictures.
    pub fn sees(&self, model: &Model) -> Result<bool> {
        let metadata = self.metadata("show", Some(json!({"model":model.name})))?;
        let able = metadata["capabilities"].as_array();
        Ok(able.is_some_and(|c| c.iter().any(|v| v == "vision")))
    }
    pub fn chat(
        &self,
        model: &Model,
        payload: Value,
        mut append: impl FnMut(&str) -> Result<()>,
    ) -> Result<Stats> {
        let body = self.request("chat", Some(payload))?;
        let mut stream = BufReader::new(body.into_reader().take(4 * 1024 * 1024));
        let mut size = 0;
        loop {
            let mut line = String::new();
            stream.by_ref().take(65537).read_line(&mut line)?;
            if line.is_empty() || line.len() > 65536 {
                return Err("Stream incomplete or oversized".into());
            }
            let chunk: Value = serde_json::from_str(&line)?;
            let message = &chunk["message"];
            if chunk.get("error").is_some()
                || chunk["model"] != model.name
                || !local(&chunk)
                || message["role"] != "assistant"
                || message.get("tool_calls").is_some()
            {
                return Err("Unexpected response from local model".into());
            }
            let text = message["content"].as_str().ok_or("Missing chat content")?;
            size += text.len();
            if size > 65536 {
                return Err("Local answer exceeded size limit".into());
            }
            if !text.is_empty() {
                append(text)?
            }
            if chunk["done"].as_bool().ok_or("Invalid stream status")? {
                let capped = match chunk["done_reason"].as_str() {
                    Some("stop") if size > 0 => false,
                    Some("length") => true,
                    _ => return Err("No confirmed completion from local model".into()),
                };
                return Ok(Stats {
                    capped,
                    input: chunk["prompt_eval_count"].as_i64(),
                    output: chunk["eval_count"].as_i64(),
                    duration: chunk["total_duration"].as_i64(),
                });
            }
        }
    }
}

pub fn messages(history: Vec<Turn>, prompt: &str) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    let mut bytes = prompt.len();
    for turn in history.into_iter().filter(|t| t.state == "complete") {
        bytes += turn.prompt.len() + turn.answer.len() + 128;
        out.push(json!({"role":"user","content":turn.prompt}));
        out.push(json!({"role":"assistant","content":turn.answer}));
    }
    if bytes > 6144 {
        return Err("Conversation exceeds the local context budget. Start a new chat.".into());
    }
    out.push(json!({"role":"user","content":prompt}));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_models_with_digests() {
        let name = "qwen3:0.6b";
        let digest = "f".repeat(64);
        let good = json!({"name":name,"digest":digest});
        assert!(installed(&good).is_some());
        for bad in [
            json!({"name":"qwen3:cloud","digest":digest}),
            json!({"name":name,"digest":"unknown"}),
            json!({"name":name,"digest":digest,"remote_host":"example.invalid"}),
            json!({"name":name,"digest":digest,"details":{"remote_model":"x"}}),
        ] {
            assert!(installed(&bad).is_none());
        }
    }

    #[test]
    fn context_excludes_incomplete_pairs_and_rejects_overflow() {
        let turns = ["complete", "interrupted", "length"].map(|state| Turn {
            id: 1,
            lane: 0,
            duration_ns: None,
            problem: None,
            serial: false,
            wait_ms: None,
            prompt: format!("prompt-{state}"),
            answer: format!("answer-{state}"),
            state: state.into(),
            input_tokens: None,
            output_tokens: None,
        });
        assert_eq!(
            messages(turns.into(), "new").unwrap(),
            vec![
                json!({"role":"user","content":"prompt-complete"}),
                json!({"role":"assistant","content":"answer-complete"}),
                json!({"role":"user","content":"new"})
            ]
        );
        assert!(messages(vec![], &"x".repeat(6145)).is_err())
    }
}
