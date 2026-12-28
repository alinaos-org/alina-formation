//! Direct, metered requests to a provider's own API. One adapter for each
//! provider, one request at a time, text only, no tools and no retry. A
//! subscription never falls back to this. The key is read for one request
//! and is never logged, stored or put in an error.
use crate::{
    Result,
    bench::Provider,
    meter::{self, End, Tokens},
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

fn body(provider: Provider, model: &str, prompt: &str) -> Value {
    match provider {
        Provider::Anthropic => json!({
            "model": model,
            "max_tokens": meter::MAX_OUTPUT,
            "messages": [{"role": "user", "content": prompt}],
            // Standard price only, whatever the account's default is.
            "service_tier": "standard_only",
            "stream": true,
        }),
        Provider::Openai => json!({
            "model": model,
            "max_output_tokens": meter::MAX_OUTPUT,
            "input": prompt,
            "service_tier": "default",
            "store": false,
            "stream": true,
        }),
    }
}

/// Where requests go and how long one may take. A check may point at its own
/// computer with a port and a number of seconds, and then only a key that says
/// it is synthetic is sent.
fn origin(provider: Provider, key: &str) -> Result<(String, Duration)> {
    let Some(check) = std::env::var_os("FORMATION_SYNTHETIC_API") else {
        let origin = match provider {
            Provider::Anthropic => "https://api.anthropic.com",
            Provider::Openai => "https://api.openai.com",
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
        let kind = v["type"].as_str()?;
        match (provider, kind) {
            (Provider::Anthropic, "message_start") => {
                let m = &v["message"];
                self.served = m["model"].as_str()?.into();
                let u = &m["usage"];
                self.tokens.cached = Self::count(&u["cache_read_input_tokens"]).unwrap_or(0);
                self.tokens.written = Self::count(&u["cache_creation_input_tokens"]).unwrap_or(0);
                self.tokens.input = Self::count(&u["input_tokens"])?
                    .checked_add(self.tokens.cached)?
                    .checked_add(self.tokens.written)?;
            }
            (Provider::Anthropic, "content_block_delta") if v["delta"]["type"] == "text_delta" => {
                self.push(&v["delta"]["text"])?;
            }
            (Provider::Anthropic, "message_delta") => {
                // Cumulative, so the last one is the total.
                self.tokens.output = Self::count(&v["usage"]["output_tokens"])?;
                self.finished = Some(match v["delta"]["stop_reason"].as_str() {
                    Some("end_turn") => Ok(()),
                    Some("max_tokens") => Err(CAPPED),
                    _ => Err(DECLINED),
                });
            }
            (Provider::Anthropic, "message_stop") => {
                self.counted = !self.served.is_empty() && self.finished.is_some();
            }
            (Provider::Openai, "response.output_text.delta") => self.push(&v["delta"])?,
            (
                Provider::Openai,
                "response.completed" | "response.incomplete" | "response.failed",
            ) => {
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
                    let details = &u["input_tokens_details"];
                    self.tokens = Tokens {
                        input,
                        cached: Self::count(&details["cached_tokens"]).unwrap_or(0),
                        written: Self::count(&details["cache_write_tokens"]).unwrap_or(0),
                        output,
                    };
                    self.counted = true;
                }
            }
            (_, "error") => return None,
            _ => {}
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
        Provider::Openai => vec![("authorization", format!("Bearer {key}"))],
    }
}

/// The models an account's key may use, as the provider lists them. It
/// carries no text and asks no model, so nothing is held for it.
pub fn models(provider: Provider, key_file: &str) -> Result<Vec<String>> {
    const FAILED: &str = "The provider's list of models could not be read.";
    let key = meter::key(key_file)?;
    let (origin, limit) = origin(provider, &key)?;
    let url = match provider {
        Provider::Anthropic => format!("{origin}/v1/models?limit=1000"),
        Provider::Openai => format!("{origin}/v1/models"),
    };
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
    Ok(list["data"]
        .as_array()
        .ok_or(FAILED)?
        .iter()
        .filter_map(|m| m["id"].as_str())
        .map(str::to_owned)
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
            let Ok(event) = serde_json::from_slice(data) else {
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
        End::Used(reader.tokens)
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
    let same = reader
        .served
        .strip_prefix(model)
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
    stop: &AtomicBool,
) -> (Result<String>, Bill) {
    let mut bill = Bill::default();
    let text = attempt(provider, model, project, prompt, stop, &mut bill);
    (text, bill)
}

fn attempt(
    provider: Provider,
    model: &str,
    project: i64,
    prompt: &str,
    stop: &AtomicBool,
    bill: &mut Bill,
) -> Result<String> {
    let price = meter::price(provider, model)?;
    let body = serde_json::to_vec(&body(provider, model, prompt))?;
    if stop.load(Ordering::Acquire) {
        return Err(STOPPED.into());
    }
    let hold = meter::hold(project, price, body.len())?;
    // Everything from here on closes the hold.
    let ready = meter::key(&hold.key_file).and_then(|key| Ok((origin(provider, &key)?, key)));
    let ((origin, limit), key) = match ready {
        Ok(ready) => ready,
        Err(e) => {
            meter::close(&hold, price, End::Unbilled, None)?;
            return Err(e);
        }
    };
    let path = match provider {
        Provider::Anthropic => "/v1/messages",
        Provider::Openai => "/v1/responses",
    };
    bill.sent = true;
    let heard = send(format!("{origin}{path}"), provider, key, body, limit);
    let mut reader = Reader::default();
    let done = listen(provider, model, &heard, limit, stop, &mut reader);
    drop(heard);
    let (end, block) = match &done {
        Ok(()) => (End::Used(reader.tokens), None),
        Err(f) => (f.end, f.block),
    };
    bill.served = reader.served;
    bill.tokens = reader.counted.then_some(reader.tokens);
    bill.held = Some(hold.maximum);
    let settled = meter::close(&hold, price, end, block)?;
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
