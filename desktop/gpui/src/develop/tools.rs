//! The tool picker checks only command names. The manual path reads a reply
//! on an explicit paste and never claims to have run a client.
use super::*;

pub(super) struct Picker {
    pub query: Entity<Editor>,
    pub found: Vec<Recipient>,
    pub loaded: bool,
    pub origin: Step,
    pub transfer: Option<Transfer>,
}

pub(super) struct Transfer {
    pub reviewed: Reviewed,
    pub reply: String,
}

impl Picker {
    pub(super) fn new(cx: &mut Context<Desktop>) -> Self {
        Self {
            query: input(
                "Find a tool",
                "Search name, command or access type…",
                1,
                96,
                cx,
            ),
            found: vec![],
            loaded: false,
            origin: Step::Draft,
            transfer: None,
        }
    }

    pub(super) fn matches(&self, cx: &App) -> Vec<Recipient> {
        let term = value(&self.query, cx).to_lowercase();
        Recipient::ALL
            .into_iter()
            .filter(|r| {
                let kind = if r.manual() {
                    "manual paste"
                } else if r.subscription().is_some() {
                    "subscription"
                } else {
                    "local"
                };
                let s = format!(
                    "{} {} {kind}",
                    r.label(),
                    r.command_name().unwrap_or_default()
                )
                .to_lowercase();
                term.split_whitespace().all(|q| s.contains(q))
            })
            .collect()
    }

    pub(super) fn paste(&mut self, cx: &mut Context<Desktop>) -> Result<(), &'static str> {
        let Some(t) = &mut self.transfer else {
            return Err("Copy the handoff first.");
        };
        let text = cx
            .read_from_clipboard()
            .and_then(|i| i.text())
            .unwrap_or_default();
        if text.trim() == t.reviewed.packet.text.trim() {
            return Err("That is the outgoing handoff. Copy the answer from your tool first.");
        }
        let text = reply_text(t.reviewed.draft.member.provider, text)?;
        if text.trim() == t.reviewed.packet.text.trim() {
            return Err("This reply repeats the outgoing handoff.");
        }
        t.reply = text;
        Ok(())
    }
    pub(super) fn recording(&self) -> Option<Operation> {
        let t = self.transfer.as_ref()?;
        let r = &t.reviewed;
        if !r.draft.member.provider.manual() || t.reply.trim().is_empty() {
            return None;
        }
        Some(Operation::RecordManual {
            draft: r.draft.clone(),
            ticket: r.packet.ticket.clone(),
            share_evidence_confirmed: r.evidence,
            confirmed_manual: true,
            reply: t.reply.clone(),
        })
    }
}

// Only the six result fields from alina-task are recognized. Do not retain
// a task ID, inferred spending, any transcript, grants or backend settings.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskResult {
    id: String,
    backend: String,
    status: String,
    answer: String,
    #[serde(rename = "turns")]
    _turns: u64,
    #[serde(rename = "tokens")]
    _tokens: u64,
}
fn reply_text(target: Recipient, raw: String) -> Result<String, &'static str> {
    if raw.len() > 256 * 1024 {
        return Err("The pasted result is too large.");
    }
    let text = if target == Recipient::Unharnessed && raw.trim_start().starts_with('{') {
        let result:TaskResult=serde_json::from_str(&raw)
            .map_err(|_|"Paste only the final alina-task result or plain answer text. Transcripts are excluded.")?;
        if !matches!(result.backend.as_str(), "api" | "claude-cli")
            || result.status != "done"
            || result.id.len() != 12
            || !result.id.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err(
                "Choose a completed alina-task result. This one is incomplete or unrecognized.",
            );
        }
        result.answer
    } else {
        raw
    };
    validate_manual_reply(&text)?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_completed_native_result_text_is_retained() {
        let r = Recipient::Unharnessed;
        let ok = r#"{"id":"abc123def456","backend":"claude-cli","turns":2,"tokens":125,"answer":"one\n\tline","status":"done"}"#;
        assert_eq!(reply_text(r, ok.into()).unwrap(), "one\n\tline");
        assert_eq!(reply_text(Recipient::Cursor, ok.into()).unwrap(), ok);
        for t in [
            ok.replace("done", "waiting"),
            ok.replace("125", "-1"),
            ok.replace("claude-cli", "unknown"),
            ok.replace("abc123def456", "x"),
            ok.replace("one", "sk-ant-test"),
            ok.replace("125", "1,\"transcript\":[]"),
            ok.replace("125", "1,\"answer\":\"second\""),
        ] {
            assert!(reply_text(r, t).is_err());
        }
    }
}
