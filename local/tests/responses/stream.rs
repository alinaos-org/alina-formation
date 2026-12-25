//! Offline, reduced Responses stream contract. See ADR 048. These structures
//! describe a synthetic projection, never a general SSE or provider client.
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    model: String,
    input: String,
    stream: bool,
    store: bool,
    max_output_tokens: u32,
    tool_choice: String,
    tools: [(); 0],
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Answer(String),
    Refusal(String),
    Failed,
    Incomplete,
    Error,
    Disconnected,
    Cancelled,
    Invalid,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    input_tokens: u32,
    input_tokens_details: InputDetails,
    output_tokens: u32,
    output_tokens_details: OutputDetails,
    total_tokens: u32,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct InputDetails {
    cached_tokens: u32,
    cache_write_tokens: u32,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OutputDetails {
    reasoning_tokens: u32,
}

impl Usage {
    // Bound to lane 0 of this fictitious test, without a live tariff.
    fn receipt(self, limit: u32) -> Option<Value> {
        let cached = self.input_tokens_details.cached_tokens;
        let reasoning = self.output_tokens_details.reasoning_tokens;
        let input = self.input_tokens;
        let output = self.output_tokens;
        (input > 0
            && input <= 128
            && output > 0
            && output <= limit
            && cached <= input
            && self.input_tokens_details.cache_write_tokens == 0
            && reasoning <= output
            && input.checked_add(output) == Some(self.total_tokens))
        .then(|| {
            json!({"state":"metered","lane":0,"revision":1,
                "input":input,"cached":cached,"output":output,"reasoning":reasoning})
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Response {
    id: String,
    model: String,
    status: String,
    output: Vec<Item>,
    usage: Option<Usage>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Item {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    role: String,
    status: String,
    content: Vec<Part>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, tag = "type", rename_all = "snake_case")]
enum Part {
    OutputText { text: String, annotations: [(); 0] },
    Refusal { refusal: String },
}

#[derive(Deserialize)]
struct Packet {
    sequence_number: usize,
    #[serde(flatten)]
    body: Body,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, tag = "type")]
enum Body {
    #[serde(rename = "response.created")]
    Created { response: Response },
    #[serde(rename = "response.in_progress")]
    Progress { response: Response },
    #[serde(rename = "response.output_item.added")]
    Add { output_index: usize, item: Item },
    #[serde(rename = "response.content_part.added")]
    Begin {
        output_index: usize,
        content_index: usize,
        item_id: String,
        part: Part,
    },
    #[serde(rename = "response.output_text.delta")]
    Text {
        output_index: usize,
        content_index: usize,
        item_id: String,
        delta: String,
        logprobs: [(); 0],
    },
    #[serde(rename = "response.refusal.delta")]
    Refuse {
        output_index: usize,
        content_index: usize,
        item_id: String,
        delta: String,
    },
    #[serde(rename = "response.output_text.done")]
    TextDone {
        output_index: usize,
        content_index: usize,
        item_id: String,
        text: String,
        logprobs: [(); 0],
    },
    #[serde(rename = "response.refusal.done")]
    RefuseDone {
        output_index: usize,
        content_index: usize,
        item_id: String,
        refusal: String,
    },
    #[serde(rename = "response.content_part.done")]
    End {
        output_index: usize,
        content_index: usize,
        item_id: String,
        part: Part,
    },
    #[serde(rename = "response.output_item.done")]
    Done { output_index: usize, item: Item },
    #[serde(rename = "response.completed")]
    Complete { response: Response },
    #[serde(rename = "response.failed")]
    Failed { response: Response },
    #[serde(rename = "response.incomplete")]
    Incomplete { response: Response },
    #[serde(rename = "error")]
    Error {
        message: String,
        code: Option<String>,
        param: Option<String>,
    },
}

pub fn replay(request: &str, bytes: &[u8], cancelled: bool) -> (Outcome, Option<Value>) {
    if cancelled {
        return (Outcome::Cancelled, None);
    }
    parse(request, bytes).unwrap_or((Outcome::Invalid, None))
}

#[derive(PartialEq)]
enum Stage {
    Start,
    Created,
    Ready,
    Item,
    Text,
    Refusal,
    Sealed,
    PartDone,
    ItemDone,
}

fn parse(request: &str, bytes: &[u8]) -> Option<(Outcome, Option<Value>)> {
    use Body::*;
    use Stage as S;
    if bytes.len() > 65536 || request.len() > 4096 {
        return None;
    }
    let req: Request = serde_json::from_str(request).ok()?;
    let [] = req.tools;
    if req.model != "synthetic-fixture"
        || req.input.trim().is_empty()
        || !req.stream
        || req.store
        || req.max_output_tokens != 64
        || req.tool_choice != "none"
    {
        return None;
    }
    let wire = std::str::from_utf8(bytes).ok()?.replace("\r\n", "\n");
    if wire.contains('\r') {
        return None;
    }
    let Some(wire) = wire.strip_suffix("\n\n") else {
        return Some((Outcome::Disconnected, None));
    };
    let mut id = String::new();
    let mut item = String::new();
    let mut content = Part::OutputText {
        text: String::new(),
        annotations: [],
    };
    let mut stage = S::Start;
    let mut frames = wire.split("\n\n").enumerate().peekable();
    while let Some((n, line)) = frames.next() {
        if n >= 256 || line.contains('\n') || line.len() > 8192 {
            return None;
        }
        let event: Packet = serde_json::from_str(line.strip_prefix("data: ")?).ok()?;
        if event.sequence_number != n {
            return None;
        }
        let last = frames.peek().is_none();
        let valid =
            |r: &Response, status: &str| r.id == id && r.model == req.model && r.status == status;
        let pending = |r: &Response| {
            r.model == req.model
                && r.status == "in_progress"
                && r.output.is_empty()
                && r.usage.is_none()
        };
        let message = |i: &Item| i.role == "assistant" && i.kind == "message";
        match event.body {
            Created { response: r } if stage == S::Start && !r.id.is_empty() && pending(&r) => {
                id = r.id;
                stage = S::Created;
            }
            Progress { response: r } if stage == S::Created && r.id == id && pending(&r) => {
                stage = S::Ready
            }
            Add {
                output_index: 0,
                item: i,
            } if matches!(stage, S::Created | S::Ready)
                && message(&i)
                && !i.id.is_empty()
                && i.status == "in_progress"
                && i.content.is_empty() =>
            {
                item = i.id;
                stage = S::Item;
            }
            Begin {
                output_index: 0,
                content_index: 0,
                item_id,
                part,
            } if stage == S::Item && item_id == item => {
                stage = match &part {
                    Part::OutputText { text, .. } if text.is_empty() => S::Text,
                    Part::Refusal { refusal } if refusal.is_empty() => S::Refusal,
                    _ => return None,
                };
                content = part;
            }
            Text {
                output_index: 0,
                content_index: 0,
                item_id,
                delta,
                logprobs: [],
            } if stage == S::Text && item_id == item => {
                let Part::OutputText { text, .. } = &mut content else {
                    return None;
                };
                text.push_str(&delta);
            }
            Refuse {
                output_index: 0,
                content_index: 0,
                item_id,
                delta,
            } if stage == S::Refusal && item_id == item => {
                let Part::Refusal { refusal } = &mut content else {
                    return None;
                };
                refusal.push_str(&delta);
            }
            TextDone {
                output_index: 0,
                content_index: 0,
                item_id,
                text,
                logprobs: [],
            } if stage == S::Text
                && item_id == item
                && !text.is_empty()
                && matches!(&content, Part::OutputText{text: expected, ..} if expected==&text) =>
            {
                stage = S::Sealed
            }
            RefuseDone {
                output_index: 0,
                content_index: 0,
                item_id,
                refusal,
            } if stage == S::Refusal
                && item_id == item
                && !refusal.is_empty()
                && matches!(&content, Part::Refusal{refusal: expected} if expected==&refusal) =>
            {
                stage = S::Sealed
            }
            End {
                output_index: 0,
                content_index: 0,
                item_id,
                part,
            } if stage == S::Sealed && item_id == item && part == content => stage = S::PartDone,
            Done {
                output_index: 0,
                item: i,
            } if stage == S::PartDone
                && message(&i)
                && i.id == item
                && i.status == "completed"
                && i.content.as_slice() == std::slice::from_ref(&content) =>
            {
                stage = S::ItemDone
            }
            Complete { response: mut r }
                if last
                    && stage == S::ItemDone
                    && valid(&r, "completed")
                    && r.output.len() == 1 =>
            {
                let i = r.output.pop()?;
                if !message(&i)
                    || i.status != "completed"
                    || i.id != item
                    || i.content.as_slice() != std::slice::from_ref(&content)
                {
                    return None;
                }
                let result = match content {
                    Part::OutputText { text, .. } => Outcome::Answer(text),
                    Part::Refusal { refusal } => Outcome::Refusal(refusal),
                };
                return Some((
                    result,
                    r.usage.and_then(|u| u.receipt(req.max_output_tokens)),
                ));
            }
            Failed { response: r } if last && stage != S::Start && valid(&r, "failed") => {
                return Some((Outcome::Failed, None));
            }
            Incomplete { response: r } if last && stage != S::Start && valid(&r, "incomplete") => {
                return Some((Outcome::Incomplete, None));
            }
            Error {
                message,
                code,
                param,
            } if last && !message.is_empty() => {
                drop((code, param));
                return Some((Outcome::Error, None));
            }
            _ => return None,
        }
    }
    Some((Outcome::Disconnected, None))
}
