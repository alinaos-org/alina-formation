//! Optional portable evidence. Rebuild the reviewed bytes on save. Raw local
//! payloads, file paths, unquoted answers and the rating table stay private.
use crate::{Result, Store, decisions::literal, protocol::*, snapshot::hash};
use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt};

const STALE: &str = "The decision changed or this preview expired. Review the report again.";
const MAX_BYTES: usize = 128 * 1024;

fn question(prompt: &str, linked: bool, direct: usize) -> Option<&str> {
    if direct == 0 {
        return (!linked).then_some(prompt);
    }
    // Only a directly staged request has a known boundary. Ambiguity may
    // arise when either the message or a document contains a marker itself.
    let delimiter = if direct == 1 {
        "\n\nSelected text\n"
    } else {
        "\n\nSelected text 1\n"
    };
    let (typed, tail) = prompt.split_once(delimiter)?;
    (!typed.is_empty() && !tail.contains(delimiter)).then_some(typed)
}

impl Store {
    fn report_entry(&self, turn: &Turn, linked: bool, questions: bool) -> Result<Value> {
        let mut details=self.db.prepare("SELECT s.first_line,s.last_line,s.sha256 FROM source_spans s WHERE s.turn=? ORDER BY s.slot")?;
        let spans=details.query_map([turn.id],|r| Ok(json!({
            "first_line":r.get::<_,i64>(0)?,"last_line":r.get::<_,i64>(1)?,"file_sha256":r.get::<_,String>(2)?
        })))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let local = self
            .db
            .query_row(
                "SELECT payload,source_hash FROM local_outbox WHERE turn=?",
                [turn.id],
                |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .optional()?;
        let mut typed = None;
        let mut snapshot = None;
        if let Some((payload, primary)) = local {
            if primary.as_deref() != spans.first().and_then(|s| s["file_sha256"].as_str()) {
                return Err("Missing file selection metadata".into());
            }
            let body: Value = serde_json::from_slice(&payload)?;
            if body["messages"]
                .as_array()
                .and_then(|m| m.last())
                .and_then(|v| v["content"].as_str())
                != Some(turn.prompt.as_str())
            {
                return Err("Saved request no longer matches the original message.".into());
            }
            snapshot = Some(hash(&payload));
            // A private follow-up to one model of a pair is never a shared question.
            if questions
                && self
                    .db
                    .prepare("SELECT 1 FROM project_scores WHERE turn=?")?
                    .exists([turn.id])?
            {
                typed = question(&turn.prompt, linked, spans.len());
            }
        }
        let stats = self
            .db
            .query_row(
                "SELECT elapsed_ms,retry FROM score_inputs WHERE turn=? AND project=?",
                [turn.id, self.active()?],
                |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, bool>(1)?)),
            )
            .optional()?;
        let basis = if snapshot.is_some() {
            "local runtime"
        } else if stats.is_some() {
            "native client"
        } else {
            "saved copy or import"
        };
        Ok(json!({
            "turn":turn.id, "answer_sha256":hash(turn.answer.as_bytes()),
            "question":typed,"question_omitted":typed.is_none(),
            "staged_request_sha256":snapshot, "direct_file_ranges":spans,
            "file_contents_omitted":true,"answer_excerpts_only":true,
            "usage":{"source":basis,"input_tokens":turn.input_tokens,"output_tokens":turn.output_tokens,
                "duration_ns":turn.duration_ns,"active_ms":stats.and_then(|s|s.0),
                "serial":turn.serial,"wait_ms":turn.wait_ms,
                "retry":stats.map(|s|s.1)}
        }))
    }

    fn prepare_report(&self, options: ReportOptions, issued: i64) -> Result<ReportPreview> {
        let ReportOptions {
            project,
            id,
            revision,
            format,
            questions,
            include_details,
        } = options;
        if self.active()? != project {
            return Err(STALE.into());
        }
        let record = self
            .decision(id)?
            .filter(|d| d.revision == revision)
            .ok_or(STALE)?;
        let turns = self.turns(id)?;
        let linked = !self.file_references(id)?.is_empty();
        let mut details = vec![];
        for cite in &record.citations {
            let turn = turns
                .iter()
                .find(|t| t.id == cite.turn && t.state == "complete")
                .ok_or(STALE)?;
            details.push(self.report_entry(turn, linked, questions)?);
        }
        let stamp: String = self.db.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%SZ',?,'unixepoch')",
            [issued],
            |r| r.get(0),
        )?;
        let description = "Only cited turns are indexed. Ranges describe direct selections. Earlier history, imported context and file contents are omitted. Hashes identify content. They cannot establish accuracy. Missing timings or counts are unknown. No billing estimate.";
        let original = self.decision_document(id, revision, format)?;
        let notes = if include_details {
            Some(
                record
                    .details
                    .as_deref()
                    .ok_or("No saved decision details to include.")?,
            )
        } else {
            None
        };
        let text = match format {
            Format::Json => {
                let mut doc: Value = serde_json::from_str(&original)?;
                doc["version"] = json!(2);
                doc["prepared_utc"] = json!(stamp);
                doc["coverage"] = json!(description);
                doc["attempts"] = json!(details);
                if let Some(extra) = notes {
                    doc["decision_details"] = json!(extra);
                }
                serde_json::to_string_pretty(&doc)? + "\n"
            }
            Format::Markdown => {
                let mut md = original;
                if let Some(extra) = notes {
                    for (heading, text) in extra.sections() {
                        if !text.trim().is_empty() {
                            md.push_str(&format!("\n## {heading}\n\n{}\n", literal(text)));
                        }
                    }
                }
                md.push_str(&format!(
                    "\n## Evidence index\n\nFormation v2 · Chat {id} · Revision {revision} · Prepared {stamp}\n\n{description}\n"
                ));
                for entry in &details {
                    let turn = entry["turn"].as_i64().ok_or(STALE)?;
                    md.push_str(&format!(
                        "\n### Turn {turn}\n\n{}\n",
                        literal(&serde_json::to_string_pretty(entry)?)
                    ));
                }
                md
            }
        };
        if text.len() > MAX_BYTES {
            return Err("Report exceeds 128 KiB. Shorten quotes or use the brief export.".into());
        }
        let sha256 = hash(text.as_bytes());
        let proof = hash(&serde_json::to_vec(&(
            "formation-report/v2",
            options,
            issued,
            &sha256,
        ))?);
        Ok(ReportPreview {
            ticket: ReportTicket {
                options,
                issued,
                proof,
            },
            text,
            sha256,
            name: format!("formation-evidence-{revision}-{issued}"),
        })
    }

    pub fn preview_report(&self, options: ReportOptions) -> Result<ReportPreview> {
        self.prepare_report(
            options,
            self.db.query_row("SELECT unixepoch()", [], |r| r.get(0))?,
        )
    }

    pub fn save_report(&self, ticket: ReportTicket, filename: &str) -> Result<String> {
        let now: i64 = self.db.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
        let age = now.checked_sub(ticket.issued).ok_or(STALE)?;
        if !matches!(u64::try_from(age), Ok(0..=REPORT_SECONDS)) {
            return Err(STALE.into());
        }
        let preview = self.prepare_report(ticket.options, ticket.issued)?;
        if ticket.proof != preview.ticket.proof {
            return Err(STALE.into());
        }
        Self::export_text(filename, ticket.options.format.extension(), &preview.text)
    }

    pub(crate) fn export_text(filename: &str, extension: &str, text: &str) -> Result<String> {
        if !extension.bytes().all(|b| b.is_ascii_alphanumeric()) || extension.is_empty() {
            return Err("Invalid export format.".into());
        }
        if filename.is_empty()
            || filename.len() > 96
            || !filename
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        {
            return Err(
                "Use 1–96 letters, numbers, dashes or underscores without a file extension.".into(),
            );
        }
        let dir = std::env::home_dir()
            .ok_or("Missing home directory")?
            .join("Downloads");
        fs::create_dir_all(&dir)?;
        if !fs::symlink_metadata(&dir)?.is_dir() {
            return Err("Choose a local Downloads directory without a symlink.".into());
        }
        let path = dir.join(format!("{filename}.{extension}"));
        // Publish the exact preview only after the complete file is durable.
        let stage = dir.join(format!(".formation-{}", nonce()?));
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&stage)?;
        let result = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
            .and_then(|()| fs::hard_link(&stage, &path));
        let removed = fs::remove_file(&stage);
        match result {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err("That file exists. Choose a different name.".into());
            }
            Err(e) => return Err(e.into()),
            Ok(()) => {}
        }
        if removed.is_err() || fs::File::open(&dir).and_then(|d| d.sync_all()).is_err() {
            return Err("File written. Directory sync or temporary cleanup failed. Check Downloads before saving again.".into());
        }
        Ok(path.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_local_question_boundaries() {
        assert_eq!(question("hello", false, 0), Some("hello"));
        assert_eq!(question("hello", true, 0), None);
        assert_eq!(question("α\n\nSelected text\nβ", true, 1), Some("α"));
        assert_eq!(
            question("α\n\nSelected text 1\nβ\n\nSelected text 2\nγ", true, 2),
            Some("α")
        );
        assert_eq!(
            question("α\n\nSelected text\nβ\n\nSelected text\nγ", true, 1),
            None
        );
        assert_eq!(question("missing", true, 1), None);
    }
}
