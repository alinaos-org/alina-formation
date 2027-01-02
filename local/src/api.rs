//! Direct, metered requests to a provider's own API. One adapter for each
//! provider, one request at a time, text only, no tools and no retry. A
//! subscription never falls back to this. The key is read for one request
//! and is never logged, stored or put in an error.
use crate::{
    Result,
    bench::{Provider, View, plain_model},
    live::Picture,
    meter::{self, End, Listed, Tokens},
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(600);
/// A provider sends events or pings well within this.
const QUIET: Duration = Duration::from_secs(120);
const MAX_LINE: u64 = 4 * 1024 * 1024;
const MAX_TEXT: usize = 1024 * 1024;
const LOST: &str = "The connection ended before the answer did. The full amount stays held, because its cost is not known.";
/// A chat stream's last line, which is not JSON.
const ENDED: Value = Value::Bool(true);
const STOPPED: &str = "The request was stopped.";

/// What the provider reported, whether or not the answer was usable.
#[derive(Debug, Default)]
pub struct Bill {
    pub sent: bool,
    pub served: String,
    pub tokens: Option<Tokens>,
    /// Settled micro-dollars.
    pub cost: Option<i64>,
    /// Micro-dollars still held because the outcome is not known.
    pub held: Option<i64>,
}

/// A failure, what it means for the money and whether to pause the account.
struct Failure {
    say: String,
    end: End,
    block: Option<&'static str>,
}

impl Failure {
    fn lost(say: &str) -> Self {
        Self {
            say: say.into(),
            end: End::Unknown,
            block: None,
        }
    }
}

/// The most tokens one attached picture can come to. Its size is bounded
/// where it is kept, and every provider that says how it counts stays well
/// below this at that size.
pub(crate) const PICTURE_TOKENS: usize = 10_000;

/// What the user says: words alone, or the pictures first and then the words.
fn content(provider: Provider, prompt: &str, pictures: &[Picture]) -> Value {
    if pictures.is_empty() {
        return json!(prompt);
    }
    let url = |p: &Picture| format!("data:{};base64,{}", p.media, p.data);
    let form = form(provider);
    let mut all: Vec<Value> = pictures
        .iter()
        .map(|p| match form {
            Form::Messages => json!({"type": "image",
                "source": {"type": "base64", "media_type": p.media, "data": p.data}}),
            Form::Responses => {
                json!({"type": "input_image", "image_url": url(p), "detail": "high"})
            }
            Form::Chat => json!({"type": "image_url", "image_url": {"url": url(p)}}),
        })
        .collect();
    let kind = match form {
        Form::Responses => "input_text",
        _ => "text",
    };
    all.push(json!({"type": kind, "text": prompt}));
    json!(all)
}

fn body(provider: Provider, model: &str, prompt: &str, pictures: &[Picture]) -> Value {
    let content = content(provider, prompt, pictures);
    // The responses form takes words alone, or a list of messages.
    let input = match content.is_string() {
        true => content.clone(),
        false => json!([{"role": "user", "content": content}]),
    };
    match provider {
        Provider::Anthropic => json!({
            "model": model,
            "max_tokens": meter::MAX_OUTPUT,
            "messages": [{"role": "user", "content": content}],
            // Standard price only, whatever the account's default is.
            "service_tier": "standard_only",
            "stream": true,
        }),
        Provider::Openai => json!({
            "model": model,
            "max_output_tokens": meter::MAX_OUTPUT,
            "input": input,
            "service_tier": "default",
            "store": false,
            "stream": true,
        }),
        Provider::Xai => json!({
            "model": model,
            "max_output_tokens": meter::MAX_OUTPUT,
            "input": input,
            "store": false,
            "stream": true,
        }),
        // The chat request that the others all take.
        Provider::Google | Provider::Orcarouter | Provider::Abliteration | Provider::Explabs => {
            json!({
                "model": model,
                "max_tokens": meter::MAX_OUTPUT,
                "messages": [{"role": "user", "content": content}],
                "stream": true,
                "stream_options": {"include_usage": true},
            })
        }
    }
}

/// How a provider's answer arrives.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Messages,
    Responses,
    Chat,
}

fn form(provider: Provider) -> Form {
    match provider {
        Provider::Anthropic => Form::Messages,
        Provider::Openai | Provider::Xai => Form::Responses,
        Provider::Google | Provider::Orcarouter | Provider::Abliteration | Provider::Explabs => {
            Form::Chat
        }
    }
}

/// Where a provider keeps its requests, and its list of models.
fn paths(provider: Provider) -> (&'static str, &'static str) {
    match (provider, form(provider)) {
        (Provider::Google, _) => ("/v1beta/openai/chat/completions", "/v1beta/openai/models"),
        (Provider::Anthropic, _) => ("/v1/messages", "/v1/models?limit=1000"),
        (_, Form::Chat) => ("/v1/chat/completions", "/v1/models"),
        _ => ("/v1/responses", "/v1/models"),
    }
}

/// Dollars as a number or as text, in whole units of which `units` make one.
/// Rounded up, apart from what a fraction loses in a computer's numbers.
fn dollars(v: &Value, units: f64) -> Option<u64> {
    let n = v
        .as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))?;
    let n = (n * units - 1e-3).ceil().max(0.);
    (n.is_finite() && n < 1e12).then_some(n as u64)
}

/// Where requests go and how long one may take. A check may point at its own
/// computer with a port and a number of seconds, and then only a key that says
/// it is synthetic is sent.
fn origin(provider: Provider, key: &str) -> Result<(String, Duration)> {
    let Some(check) = std::env::var_os("FORMATION_SYNTHETIC_API") else {
        let origin = match provider {
            Provider::Anthropic => "https://api.anthropic.com",
            Provider::Openai => "https://api.openai.com",
            Provider::Xai => "https://api.grok.com",
            Provider::Google => "https://generativelanguage.googleapis.com",
            Provider::Orcarouter => "https://api.orcarouter.ai",
            Provider::Abliteration => "https://api.abliteration.ai",
            Provider::Explabs => "https://api.experientiallabs.ai",
        };
        return Ok((origin.into(), TIMEOUT));
    };
    check
        .to_str()
        .and_then(|check| {
            let (port, seconds) = check.split_once(':')?;
            Some((port.parse::<u16>().ok()?, seconds.parse::<u8>().ok()?))
        })
        .filter(|_| key.starts_with("synthetic-"))
        .map(|(port, seconds)| {
            (
                format!("http://127.0.0.1:{port}"),
                Duration::from_secs(seconds.into()),
            )
        })
        .ok_or_else(|| "A synthetic check may only use a synthetic key. Nothing was sent.".into())
}

/// Follows one provider's event stream to its end.
#[derive(Default)]
struct Reader {
    text: String,
    served: String,
    tokens: Tokens,
    /// What the provider says it charged, in micro-dollars.
    charged: Option<i64>,
    counted: bool,
    finished: Option<std::result::Result<(), &'static str>>,
}

pub(crate) const CAPPED: &str = "The answer reached the output limit before it was complete.";
const DECLINED: &str = "The provider did not complete the answer.";

impl Reader {
    fn count(v: &Value) -> Option<u64> {
        v.as_u64()
    }

    fn push(&mut self, delta: &Value) -> Option<()> {
        self.text.push_str(delta.as_str()?);
        (self.text.len() <= MAX_TEXT).then_some(())
    }

    /// Take one event. None means it is not one this reader can trust.
    fn take(&mut self, provider: Provider, v: &Value) -> Option<()> {
        let form = form(provider);
        if form == Form::Chat {
            return self.chat(provider, v);
        }
        let kind = v["type"].as_str()?;
        match (form, kind) {
            (Form::Messages, "message_start") => {
                let m = &v["message"];
                self.served = m["model"].as_str()?.into();
                let u = &m["usage"];
                self.tokens.cached = Self::count(&u["cache_read_input_tokens"]).unwrap_or(0);
                self.tokens.written = Self::count(&u["cache_creation_input_tokens"]).unwrap_or(0);
                self.tokens.input = Self::count(&u["input_tokens"])?
                    .checked_add(self.tokens.cached)?
                    .checked_add(self.tokens.written)?;
            }
            (Form::Messages, "content_block_delta") if v["delta"]["type"] == "text_delta" => {
                self.push(&v["delta"]["text"])?;
            }
            (Form::Messages, "message_delta") => {
                // Cumulative, so the last one is the total.
                self.tokens.output = Self::count(&v["usage"]["output_tokens"])?;
                self.finished = Some(match v["delta"]["stop_reason"].as_str() {
                    Some("end_turn") => Ok(()),
                    Some("max_tokens") => Err(CAPPED),
                    _ => Err(DECLINED),
                });
            }
            (Form::Messages, "message_stop") => {
                self.counted = !self.served.is_empty() && self.finished.is_some();
            }
            (Form::Responses, "response.output_text.delta") => self.push(&v["delta"])?,
            (Form::Responses, "response.completed" | "response.incomplete" | "response.failed") => {
                let r = &v["response"];
                self.finished = Some(match kind {
                    "response.completed" => Ok(()),
                    "response.incomplete"
                        if r["incomplete_details"]["reason"] == "max_output_tokens" =>
                    {
                        Err(CAPPED)
                    }
                    _ => Err(DECLINED),
                });
                self.served = r["model"].as_str().unwrap_or_default().into();
                let u = &r["usage"];
                if let (Some(input), Some(output)) = (
                    Self::count(&u["input_tokens"]),
                    Self::count(&u["output_tokens"]),
                ) {
                    self.total(input, output, u, &u["input_tokens_details"]);
                    // A ten-thousandth of a micro-dollar.
                    self.charged = (provider == Provider::Xai)
                        .then(|| Self::count(&u["cost_in_usd_ticks"]))
                        .flatten()
                        .and_then(|ticks| i64::try_from(ticks.div_ceil(10_000)).ok());
                    self.counted = true;
                }
            }
            (_, "error") => return None,
            _ => {}
        }
        Some(())
    }

    /// Some providers leave thinking out of the output and only in the total.
    fn total(&mut self, input: u64, output: u64, usage: &Value, details: &Value) {
        let rest = Self::count(&usage["total_tokens"]).map_or(0, |all| all.saturating_sub(input));
        self.tokens = Tokens {
            input,
            cached: Self::count(&details["cached_tokens"]).unwrap_or(0),
            written: Self::count(&details["cache_write_tokens"]).unwrap_or(0),
            output: output.max(rest),
        };
    }

    /// One piece of a chat answer. Usage may come with every piece and is
    /// cumulative, so only the end of the stream makes the last one count.
    fn chat(&mut self, provider: Provider, v: &Value) -> Option<()> {
        if *v == ENDED {
            // An end without a reason or a count is not one to trust.
            self.counted = self.finished.is_some() && self.tokens != Tokens::default();
            return self.counted.then_some(());
        }
        if !v["error"].is_null() {
            return None;
        }
        if let Some(model) = v["model"].as_str().filter(|m| !m.is_empty()) {
            self.served = model.into();
        }
        for choice in v["choices"].as_array().into_iter().flatten() {
            if !choice["delta"]["content"].is_null() {
                self.push(&choice["delta"]["content"])?;
            }
            match choice["finish_reason"].as_str() {
                None | Some("") => {}
                Some("stop") => self.finished = Some(Ok(())),
                Some("length") => self.finished = Some(Err(CAPPED)),
                Some(_) => self.finished = Some(Err(DECLINED)),
            }
        }
        let u = &v["usage"];
        if let (Some(input), Some(output)) = (
            Self::count(&u["prompt_tokens"]),
            Self::count(&u["completion_tokens"]),
        ) {
            self.total(input, output, u, &u["prompt_tokens_details"]);
            let said = match provider {
                Provider::Orcarouter => &u["cost_usd"],
                Provider::Explabs => &u["cost"],
                _ => &Value::Null,
            };
            self.charged = dollars(said, 1e6).and_then(|c| i64::try_from(c).ok());
        }
        Some(())
    }

    fn done(&self) -> bool {
        self.counted
            || self
                .finished
                .is_some_and(|f| f.is_err() && self.served.is_empty())
    }
}

/// What an HTTP refusal means. The provider's own words are not repeated.
fn refusal(provider: Provider, status: u16, body: &Value) -> Failure {
    let error = &body["error"];
    let code = error["code"].as_str().unwrap_or_default();
    let kind = error["type"].as_str().unwrap_or_default();
    let words = error["message"].as_str().unwrap_or_default().to_lowercase();
    let details = error["details"]["error_code"].as_str().unwrap_or_default();
    let broke = status == 402
        || kind == "billing_error"
        || kind == "insufficient_quota"
        || code == "insufficient_quota"
        || [code, details]
            .iter()
            .any(|c| c.contains("credit") || c.contains("spend") || c.contains("usage_limit"))
        || (provider == Provider::Anthropic
            && (words.contains("credit balance")
                || words.contains("usage limit")
                || words.contains("spend")));
    let (say, block): (&str, Option<&'static str>) = match status {
        _ if broke => (
            "It reported no credit or quota left. The account is paused and nothing else was tried.",
            Some("It reported no credit or quota left."),
        ),
        // A router also answers so for one model or one text.
        403 if provider.routes() => ("It does not allow this request.", None),
        401 | 403 => (
            "It refused the key. The account is paused.",
            Some("It refused the key."),
        ),
        429 | 529 | 503 => ("It is busy or rate limited. Nothing was retried.", None),
        400..=499 => ("It refused the request.", None),
        _ => {
            return Failure::lost(
                "It failed while answering. The full amount stays held, because its cost is not known.",
            );
        }
    };
    Failure {
        say: say.into(),
        end: End::Unbilled,
        block,
    }
}

fn agent(url: &str, limit: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .https_only(url.starts_with("https://"))
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(limit + Duration::from_secs(5)))
        .timeout_per_read(Some(QUIET))
        .build()
        .into()
}

fn signed(provider: Provider, key: &str) -> Vec<(&'static str, String)> {
    match provider {
        Provider::Anthropic => vec![
            ("x-api-key", key.into()),
            ("anthropic-version", "2023-06-01".into()),
        ],
        Provider::Orcarouter => vec![
            ("authorization", format!("Bearer {key}")),
            ("x-orcarouter-include-cost", "true".into()),
        ],
        _ => vec![("authorization", format!("Bearer {key}"))],
    }
}

/// A router's price for one of its models, when it can bound a request.
fn listed(m: &Value) -> Option<Listed> {
    let p = &m["pricing"];
    // Each router has its own names and units. A million tokens, one token,
    // and a billionth of a dollar for a million tokens.
    let at = |million: &str, token: &str, nano: &str| {
        dollars(&p[million], 1e6)
            .or_else(|| dollars(&p[token], 1e12))
            .or_else(|| dollars(&p[nano], 1e-3))
    };
    let listed = Listed {
        model: m["id"].as_str()?.into(),
        input: at(
            "prompt_per_million",
            "prompt",
            "input_nano_usd_per_million_tokens",
        )?,
        write: at(
            "cache_write_per_million",
            "input_cache_write",
            "cache_write_input_nano_usd_per_million_tokens",
        ),
        cached: at(
            "cache_read_per_million",
            "input_cache_read",
            "cached_input_nano_usd_per_million_tokens",
        ),
        output: at(
            "completion_per_million",
            "completion",
            "output_nano_usd_per_million_tokens",
        )?,
    };
    (listed.input > 0 && listed.output > 0).then_some(listed)
}

/// The models an account's key may use, as the provider lists them. It
/// carries no text and asks no model, so nothing is held for it. A router's
/// prices come with it and are kept.
pub fn models(provider: Provider, key_file: &str) -> Result<Vec<String>> {
    const FAILED: &str = "The provider's list of models could not be read.";
    let key = meter::key(key_file)?;
    let (origin, limit) = origin(provider, &key)?;
    let url = format!("{origin}{}", paths(provider).1);
    let mut request = agent(&url, limit.min(Duration::from_secs(15))).get(url);
    for (name, value) in signed(provider, &key) {
        request = request.header(name, value);
    }
    let response = request.call().map_err(|_| FAILED)?;
    if matches!(response.status().as_u16(), 401 | 403) {
        return Err("The provider refused the key.".into());
    }
    if response.status().as_u16() != 200 {
        return Err(FAILED.into());
    }
    let body = response.into_body().into_reader().take(MAX_LINE);
    let list: Value = serde_json::from_reader(body).map_err(|_| FAILED)?;
    let all = list["data"].as_array().ok_or(FAILED)?;
    if provider.routes() {
        let priced: Vec<Listed> = all
            .iter()
            .filter_map(listed)
            .filter(|l| meter::known(provider, &l.model).is_ok())
            .collect();
        if priced.is_empty() {
            return Err("The provider listed no model with a price.".into());
        }
        meter::learn(provider, &priced)?;
        return Ok(priced.into_iter().map(|l| l.model).collect());
    }
    Ok(all
        .iter()
        .filter_map(|m| m["id"].as_str())
        .map(|id| id.strip_prefix("models/").unwrap_or(id).to_owned())
        .collect())
}

enum Heard {
    Refused(u16, Value),
    Event(Value),
    Lost,
}

/// Send on a thread of its own, so a stop never waits for the network.
fn send(
    url: String,
    provider: Provider,
    key: String,
    body: Vec<u8>,
    limit: Duration,
) -> mpsc::Receiver<Heard> {
    let (tx, rx) = mpsc::sync_channel(64);
    std::thread::spawn(move || {
        let mut request = agent(&url, limit)
            .post(url)
            .header("content-type", "application/json");
        for (name, value) in signed(provider, &key) {
            request = request.header(name, value);
        }
        let Ok(response) = request.send(&body[..]) else {
            let _ = tx.send(Heard::Lost);
            return;
        };
        let status = response.status().as_u16();
        let mut reader = BufReader::new(response.into_body().into_reader());
        if status != 200 {
            let mut text = vec![];
            let _ = reader.take(64 * 1024).read_to_end(&mut text);
            let said = serde_json::from_slice(&text).unwrap_or(Value::Null);
            let _ = tx.send(Heard::Refused(status, said));
            return;
        }
        loop {
            let mut line = vec![];
            match reader.by_ref().take(MAX_LINE).read_until(b'\n', &mut line) {
                Ok(n) if n > 0 && line.ends_with(b"\n") => {}
                _ => break,
            }
            let Some(data) = line.strip_prefix(b"data:") else {
                continue;
            };
            let event = if data.trim_ascii() == b"[DONE]" {
                Ok(ENDED)
            } else {
                serde_json::from_slice(data)
            };
            let Ok(event) = event else {
                break;
            };
            // Nobody is listening after a stop. Hanging up ends the stream.
            if tx.send(Heard::Event(event)).is_err() {
                return;
            }
        }
        let _ = tx.send(Heard::Lost);
    });
    rx
}

fn listen(
    provider: Provider,
    model: &str,
    heard: &mpsc::Receiver<Heard>,
    limit: Duration,
    stop: &AtomicBool,
    reader: &mut Reader,
) -> std::result::Result<(), Failure> {
    let start = Instant::now();
    while !reader.done() {
        if stop.load(Ordering::Acquire) {
            return Err(Failure::lost(STOPPED));
        }
        if start.elapsed() > limit {
            return Err(Failure::lost(
                "It took too long. The full amount stays held, because its cost is not known.",
            ));
        }
        match heard.recv_timeout(Duration::from_millis(100)) {
            Ok(Heard::Event(event)) => reader
                .take(provider, &event)
                .ok_or_else(|| Failure::lost(LOST))?,
            Ok(Heard::Refused(status, body)) => return Err(refusal(provider, status, &body)),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Ok(Heard::Lost) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(Failure::lost(LOST));
            }
        }
    }
    let end = if reader.counted {
        End::Used(reader.tokens, reader.charged)
    } else {
        End::Unknown
    };
    let fail = |say: &str, end, block| {
        Err(Failure {
            say: say.into(),
            end,
            block,
        })
    };
    // A dated snapshot of the same model is that model.
    let same = plain_model(&reader.served)
        .strip_prefix(&plain_model(model))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with("-20"));
    if !same && !reader.served.is_empty() {
        return fail(
            "Another model answered. The account is paused and the full amount stays held.",
            End::Unknown,
            Some("Another model answered than the one asked for."),
        );
    }
    match reader.finished {
        Some(Ok(())) => Ok(()),
        Some(Err(why)) => fail(why, end, None),
        None => fail(DECLINED, end, None),
    }
}

/// One request for one reply, held against the owner's ceilings first.
pub fn ask(
    provider: Provider,
    model: &str,
    project: i64,
    prompt: &str,
    pictures: &[Picture],
    stop: &AtomicBool,
) -> (Result<String>, Bill) {
    let mut bill = Bill::default();
    let text = attempt(
        provider,
        model,
        project,
        (prompt, pictures),
        stop,
        &mut bill,
    );
    (text, bill)
}

/// The price a request is held at. A router's is read again when it is not
/// from today or yesterday.
fn priced(provider: Provider, model: &str) -> Result<meter::Price> {
    let kept = meter::price(provider, model);
    if !provider.routes() || kept.as_ref().is_ok_and(meter::recent) {
        return kept;
    }
    meter::known(provider, model)?;
    let View::Accounts { accounts, .. } = meter::accounts()? else {
        return kept;
    };
    if let Some(a) = accounts
        .iter()
        .find(|a| a.provider == provider && a.enabled)
    {
        models(provider, &a.key_file)?;
    }
    meter::price(provider, model)
}

fn attempt(
    provider: Provider,
    model: &str,
    project: i64,
    (prompt, pictures): (&str, &[Picture]),
    stop: &AtomicBool,
    bill: &mut Bill,
) -> Result<String> {
    let price = priced(provider, model)?;
    let body = serde_json::to_vec(&body(provider, model, prompt, pictures))?;
    // A token is at least a byte of text. A picture's own bytes say nothing
    // about its tokens, so it counts as the most it can come to.
    let data: usize = pictures.iter().map(|p| p.data.len()).sum();
    let counted = body.len() - data + pictures.len() * PICTURE_TOKENS;
    if stop.load(Ordering::Acquire) {
        return Err(STOPPED.into());
    }
    let hold = meter::hold(project, &price, counted)?;
    // Everything from here on closes the hold.
    let ready = meter::key(&hold.key_file).and_then(|key| Ok((origin(provider, &key)?, key)));
    let ((origin, limit), key) = match ready {
        Ok(ready) => ready,
        Err(e) => {
            meter::close(&hold, &price, End::Unbilled, None)?;
            return Err(e);
        }
    };
    let path = paths(provider).0;
    bill.sent = true;
    let heard = send(format!("{origin}{path}"), provider, key, body, limit);
    let mut reader = Reader::default();
    let done = listen(provider, model, &heard, limit, stop, &mut reader);
    drop(heard);
    let (end, block) = match &done {
        Ok(()) => (End::Used(reader.tokens, reader.charged), None),
        Err(f) => (f.end, f.block),
    };
    bill.served = reader.served;
    bill.tokens = reader.counted.then_some(reader.tokens);
    bill.held = Some(hold.maximum);
    let settled = meter::close(&hold, &price, end, block)?;
    bill.cost = settled;
    if settled.is_some() {
        bill.held = None;
    }
    match done {
        Ok(()) => Ok(reader.text),
        Err(f) => Err(f.say.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(provider: Provider, events: &[Value]) -> (Reader, bool) {
        let mut r = Reader::default();
        let ok = events.iter().all(|e| r.take(provider, e).is_some());
        (r, ok)
    }

    #[test]
    fn both_streams_give_text_the_model_and_every_kind_of_token() {
        let (a, ok) = read(
            Provider::Anthropic,
            &[
                json!({"type":"message_start","message":{"model":"claude-haiku-5-5","usage":{"input_tokens":10,"cache_read_input_tokens":3,"cache_creation_input_tokens":2,"output_tokens":1}}}),
                json!({"type":"ping"}),
                json!({"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"private"}}),
                json!({"type":"content_block_delta","delta":{"type":"text_delta","text":"yes"}}),
                json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":9}}),
                json!({"type":"message_stop"}),
            ],
        );
        let used = Tokens {
            input: 15,
            cached: 3,
            written: 2,
            output: 9,
        };
        assert!(ok && a.done() && a.text == "yes" && a.tokens == used);
        let (o, ok) = read(
            Provider::Openai,
            &[
                json!({"type":"response.created","response":{}}),
                json!({"type":"response.output_text.delta","delta":"yes"}),
                json!({"type":"response.completed","response":{"model":"gpt-6-luna","usage":{"input_tokens":15,"output_tokens":9,"input_tokens_details":{"cached_tokens":3,"cache_write_tokens":2}}}}),
            ],
        );
        assert!(ok && o.done() && o.text == "yes" && o.tokens == used);
        // An answer cut off at the limit still reports what it used.
        let (cut, ok) = read(
            Provider::Openai,
            &[
                json!({"type":"response.incomplete","response":{"model":"gpt-6-luna","incomplete_details":{"reason":"max_output_tokens"},"usage":{"input_tokens":1,"output_tokens":2}}}),
            ],
        );
        assert!(ok && cut.counted && cut.finished == Some(Err(CAPPED)));
        assert!(!read(Provider::Anthropic, &[json!({"type":"error"})]).1);
        assert!(!read(Provider::Openai, &[json!({"no":"type"})]).1);
    }

    #[test]
    fn a_chat_stream_counts_once_it_has_ended() {
        let piece = |text: &str, done: Value, usage: Value| json!({"model":"grok-4.7","choices":[{"delta":{"content":text},"finish_reason":done}],"usage":usage});
        let usage = json!({"prompt_tokens":15,"completion_tokens":4,"total_tokens":24,"prompt_tokens_details":{"cached_tokens":3},"cost_usd":0.0000121,"cost":"0.5"});
        // Google sends usage with every piece. Only the last one is whole.
        let events = [
            piece(
                "y",
                Value::Null,
                json!({"prompt_tokens":15,"completion_tokens":1}),
            ),
            piece("es", json!("stop"), Value::Null),
            json!({"model":"grok-4.7","choices":[],"usage":usage}),
        ];
        let (early, ok) = read(Provider::Google, &events);
        assert!(ok && !early.done());
        let whole = [&events[..], &[ENDED]].concat();
        let (r, ok) = read(Provider::Orcarouter, &whole);
        assert!(ok && r.done() && r.text == "yes" && r.finished == Some(Ok(())));
        // Thinking that is only in the total is paid for as output.
        assert_eq!(
            (r.tokens.input, r.tokens.cached, r.tokens.output),
            (15, 3, 9)
        );
        assert_eq!(r.charged, Some(13));
        assert_eq!(read(Provider::Explabs, &whole).0.charged, Some(500_000));
        assert_eq!(read(Provider::Google, &whole).0.charged, None);
        // An end that says nothing about use is not trusted.
        assert!(
            !read(
                Provider::Google,
                &[piece("y", json!("stop"), Value::Null), ENDED]
            )
            .1
        );
        assert!(!read(Provider::Google, &[json!({"error":{"code":500}})]).1);
        let (x, ok) = read(
            Provider::Xai,
            &[
                json!({"type":"response.completed","response":{"model":"grok-4.7","usage":{"input_tokens":15,"output_tokens":9,"cost_in_usd_ticks":120_001}}}),
            ],
        );
        assert!(ok && x.counted && x.charged == Some(13));
    }

    #[test]
    fn each_routers_prices_are_read_in_its_own_unit() {
        let price = |pricing: Value| {
            listed(&json!({"id":"m","pricing":pricing}))
                .map(|l| (l.input, l.cached, l.write, l.output))
        };
        let want = Some((2_000_000, Some(200_000), None, 10_000_000));
        for pricing in [
            json!({"prompt":"0.000002","completion":0.00001,"input_cache_read":"0.0000002"}),
            json!({"input_nano_usd_per_million_tokens":2_000_000_000u64,"cached_input_nano_usd_per_million_tokens":200_000_000u64,"output_nano_usd_per_million_tokens":10_000_000_000u64}),
        ] {
            assert_eq!(price(pricing), want);
        }
        assert_eq!(
            price(json!({"prompt_per_million":2,"completion_per_million":"10"})),
            Some((2_000_000, None, None, 10_000_000))
        );
        for bad in [
            Value::Null,
            json!({"prompt":"0","completion":"0"}),
            json!({"prompt":"-1","completion":"1"}),
            json!({"prompt":"0.000002"}),
        ] {
            assert_eq!(price(bad), None);
        }
    }

    #[test]
    fn a_refusal_is_unbilled_and_only_money_or_a_key_pauses_the_account() {
        let at = |provider, status, body: Value| {
            let f = refusal(provider, status, &body);
            (f.end, f.block.is_some())
        };
        use Provider::*;
        for (provider, status, body, paused) in [
            (
                Openai,
                429,
                json!({"error":{"code":"credit_balance_exhausted","type":"insufficient_quota"}}),
                true,
            ),
            (
                Openai,
                429,
                json!({"error":{"code":"project_spend_limit_exceeded"}}),
                true,
            ),
            (
                Openai,
                429,
                json!({"error":{"code":"organization_usage_limit_exceeded"}}),
                true,
            ),
            (
                Openai,
                429,
                json!({"error":{"code":"slow_down","type":"rate_limit_error"}}),
                false,
            ),
            (Openai, 401, Value::Null, true),
            (
                Anthropic,
                402,
                json!({"error":{"type":"billing_error"}}),
                true,
            ),
            (
                Anthropic,
                400,
                json!({"error":{"type":"invalid_request_error","message":"Your credit balance is too low"}}),
                true,
            ),
            (
                Anthropic,
                400,
                json!({"error":{"type":"invalid_request_error","message":"max_tokens"}}),
                false,
            ),
            (
                Anthropic,
                529,
                json!({"error":{"type":"overloaded_error"}}),
                false,
            ),
        ] {
            assert_eq!(
                at(provider, status, body.clone()),
                (End::Unbilled, paused),
                "{status} {body}"
            );
        }
        // A server that failed part way may have charged for it.
        assert_eq!(at(Openai, 500, Value::Null), (End::Unknown, false));
        assert_eq!(at(Anthropic, 504, Value::Null), (End::Unknown, false));
    }
}
