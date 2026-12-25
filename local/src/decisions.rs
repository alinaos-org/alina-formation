//! Decisions reference exact UTF-8 ranges in immutable completed answers.
//! Only the user's own fields and the cited ranges leave the profile on export.
use crate::{
    Result, Store,
    protocol::{Citation, DecisionDetails, Deliberation, Format, Origin, Record, Turn},
};
use rusqlite::{OptionalExtension, params};
use serde_json::json;
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt};

pub(crate) fn valid_details(d: &DecisionDetails) -> bool {
    d.sections().iter().all(|(_, v)| {
        v.chars().count() <= DecisionDetails::LIMIT
            && !v
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    })
}

impl Store {
    pub fn decision(&self, id: i64) -> Result<Option<Record>> {
        let found = self
            .db
            .query_row(
                "SELECT revision,d.title,conclusion,dissent,deliberation,reviewer,blind,decision_details FROM decisions d JOIN threads t
             ON d.thread=t.id WHERE d.thread=? AND t.project=?",
                [id, self.active()?],
                |r| {
                    Ok((Record {
                        revision: r.get(0)?,
                        title: r.get(1)?,
                        conclusion: r.get(2)?,
                        dissent: r.get(3)?,
                        citations: vec![], deliberation:None,reviewer:r.get(5)?,blind:None,details:None,
                    },r.get::<_,Option<String>>(4)?,r.get::<_,Option<String>>(6)?,r.get::<_,Option<String>>(7)?))
                },
            )
            .optional()?;
        let Some((mut record, notes, blind, details)) = found else {
            return Ok(None);
        };
        record.details = details.map(|s| serde_json::from_str(&s)).transpose()?;
        record.blind = blind.map(|s| serde_json::from_str(&s)).transpose()?;
        record.deliberation = notes.map(|s| serde_json::from_str(&s)).transpose()?;
        let mut q = self.db.prepare(
            "SELECT e.turn,t.answer,e.start_byte,e.end_byte FROM evidence e JOIN turns t
             ON t.thread=e.thread AND t.id=e.turn WHERE e.thread=? AND t.state='complete'
             ORDER BY e.position",
        )?;
        let mut rows = q.query([id])?;
        while let Some(r) = rows.next()? {
            let answer: String = r.get(1)?;
            let range = r.get::<_, i64>(2)? as usize..r.get::<_, i64>(3)? as usize;
            let quote = answer
                .get(range)
                .ok_or("Invalid citation range")?
                .to_owned();
            record.citations.push(Citation {
                turn: r.get(0)?,
                quote,
            });
        }
        Ok(Some(record))
    }
    pub fn save_decision(&mut self, id: i64, record: Record, approval: Option<i64>) -> Result<()> {
        self.thread(id)?;
        let title = record.title.trim();
        if title.is_empty()
            || title.chars().count() > 80
            || title.chars().any(char::is_control)
            || record.conclusion.trim().is_empty()
            || record.conclusion.chars().count() > 8000
            || record.dissent.chars().count() > 4000
            || !(1..=8).contains(&record.citations.len())
        {
            return Err("Enter a title, a conclusion and one to eight citations".into());
        }
        let prior = self.decision(id)?;
        if prior.as_ref().map_or(0, |d| d.revision) != record.revision {
            return Err("Decision changed. Reopen the conversation before saving.".into());
        }
        // Older clients omit details. Only an explicitly empty set erases them.
        let details = record
            .details
            .as_deref()
            .or_else(|| prior.as_ref()?.details.as_deref())
            .filter(|d| d.sections().iter().any(|(_, v)| !v.trim().is_empty()));
        if details.is_some_and(|d| !valid_details(d)) {
            return Err("Use up to 2,000 text characters for each decision detail.".into());
        }
        let details = details.map(serde_json::to_string).transpose()?;
        let turns = self.turns(id)?;
        if record.blind.is_some() {
            return Err("Blind review history is managed by Formation".into());
        }
        let mut blind = prior
            .as_ref()
            .and_then(|d| d.blind.as_ref())
            .map(serde_json::to_string)
            .transpose()?;
        if let Some(expected) = approval {
            let pending = self
                .synthesis(id)?
                .filter(|s| s.id == expected && s.proposal.is_some())
                .ok_or("Reopen the pending proposal")?;
            blind = pending
                .blind
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?;
            if record.reviewer != Some(pending.reviewer)
                || turns.len() != 4
                || record.citations.len() != 4
                || !turns
                    .iter()
                    .zip(&record.citations)
                    .all(|(t, c)| t.id == c.turn)
            {
                return Err("Keep the selected reviewer and four citations for approval".into());
            }
        } else if record.reviewer != prior.as_ref().and_then(|d| d.reviewer) {
            return Err("Use explicit proposal approval to attribute a reviewer".into());
        }
        let snapshot = if let Some(notes) = record.deliberation.as_deref() {
            if prior.as_ref().and_then(|d| d.deliberation.as_deref()) != Some(notes)
                && self.deliberation(id)?.as_ref() != Some(notes)
            {
                return Err("Workspace changed. Reopen it before attaching notes.".into());
            }
            validate(notes, &turns)?;
            for p in notes.points.iter().flat_map(|point| &point.positions) {
                let turn = turns
                    .iter()
                    .find(|t| t.id == p.turn)
                    .ok_or("Missing workspace quote")?;
                // Match the same occurrence that the citation writer records below.
                if !record.citations.iter().any(|c| {
                    c.turn == p.turn
                        && turn.answer.find(&c.quote).is_some_and(|start| {
                            start <= p.start_byte && p.end_byte <= start + c.quote.len()
                        })
                }) {
                    return Err(
                        "Include every workspace excerpt in the citations or detach the workspace."
                            .into(),
                    );
                }
            }
            Some(serde_json::to_string(notes)?)
        } else {
            None
        };
        let tx = self.db.transaction()?;
        let revision: i64 = tx.query_row(
            "UPDATE decision_clock SET revision=revision+1 RETURNING revision",
            [],
            |r| r.get(0),
        )?;
        tx.execute("DELETE FROM decisions WHERE thread=?", [id])?;
        tx.execute(
            "INSERT INTO decisions(thread,revision,title,conclusion,dissent,deliberation,reviewer,blind,decision_details) VALUES(?,?,?,?,?,?,?,?,?)",
            params![id, revision, title, record.conclusion, record.dissent,snapshot,record.reviewer,blind,details],
        )?;
        for (i, c) in record.citations.iter().enumerate() {
            let t = turns
                .iter()
                .find(|t| t.id == c.turn && t.state == "complete")
                .ok_or("Select a completed answer in this conversation")?;
            if c.quote.trim().is_empty() {
                return Err("Empty excerpt".into());
            }
            let start = t
                .answer
                .find(&c.quote)
                .ok_or("Keep an exact, continuous excerpt from the original answer")?;
            tx.execute(
                "INSERT INTO evidence(thread,position,turn,start_byte,end_byte) VALUES(?,?,?,?,?)",
                params![
                    id,
                    i as i64,
                    t.id,
                    start as i64,
                    (start + c.quote.len()) as i64
                ],
            )?;
        }
        if let Some(expected) = approval
            && tx.execute(
                "DELETE FROM syntheses WHERE thread=? AND id=?",
                [id, expected],
            )? != 1
        {
            return Err("Proposal changed".into());
        }
        tx.commit()?;
        Ok(())
    }
    pub fn delete_decision(&self, id: i64, revision: i64) -> Result<()> {
        self.thread(id)?;
        if self.db.execute(
            "DELETE FROM decisions WHERE thread=? AND revision=?",
            [id, revision],
        )? != 1
        {
            return Err("Decision changed or missing".into());
        }
        Ok(())
    }
    pub fn export_decision(&self, id: i64, revision: i64, format: Format) -> Result<String> {
        let content = self.decision_document(id, revision, format)?;
        let suffix = format.extension();
        let dir = std::env::home_dir()
            .ok_or("No home directory")?
            .join("Downloads");
        fs::create_dir_all(&dir)?;
        for i in 0..1000 {
            let path = dir.join(format!("formation-review-{revision}-{i}.{suffix}"));
            match fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(&path)
            {
                Ok(mut file) => {
                    if let Err(e) = file
                        .write_all(content.as_bytes())
                        .and_then(|_| file.sync_all())
                    {
                        let _ = fs::remove_file(&path);
                        return Err(e.into());
                    }
                    return Ok(path.display().to_string());
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Err("No unused export name".into())
    }
    pub(crate) fn decision_document(
        &self,
        id: i64,
        revision: i64,
        format: Format,
    ) -> Result<String> {
        let thread = self.thread(id)?;
        let d = self
            .decision(id)?
            .filter(|d| d.revision == revision)
            .ok_or("Reopen the saved decision before exporting")?;
        let turns = self.turns(id)?;
        // Indent untrusted content as literal Markdown, including headings, links and HTML.
        let mut md = format!(
            "# Formation decision\n\n{}\n\n## Conclusion\n\n{}\n\n## Disagreement\n\n{}\n\n## Evidence\n",
            literal(&d.title),
            literal(&d.conclusion),
            literal(&d.dissent)
        );
        let different = thread.unified() && turns.windows(2).any(|ts| ts[0].prompt != ts[1].prompt);
        if different {
            md.push_str("\nThese answers came from differently worded questions.\n");
        }
        let mut reviewer = None;
        if let Some(turn) = d.reviewer {
            let t = turns
                .iter()
                .find(|t| t.id == turn)
                .ok_or("Missing reviewer")?;
            let model = &thread.route(t.lane).ok_or("Missing reviewer model")?.name;
            reviewer = Some(json!({"turn":turn,"model":model,"provider":thread.origin(t.lane)}));
            md.push_str(&format!(
                "\nApproved synthesis · reviewer from turn {turn}\n\n{}\n",
                literal(model)
            ));
        }
        let mut panel = Vec::new();
        if let Some(blind) = &d.blind {
            md.push_str("\nBlind review participants (the reviewer above combined the findings)\n");
            for member in &blind.members {
                let lane = turns
                    .iter()
                    .position(|t| t.id == member.turn)
                    .ok_or("Missing panel participant")?;
                let name = &thread.route(lane).ok_or("Missing panel model")?.name;
                md.push_str(&format!("\n{}\n", literal(name)));
                panel.push(json!({"turn":member.turn,"model":name,"provider":thread.origin(lane)}));
            }
        }
        let mut evidence = vec![];
        for c in d.citations {
            let t = turns
                .iter()
                .find(|t| t.id == c.turn)
                .ok_or("Missing answer")?;
            let model = thread.route(t.lane).ok_or("Missing source model")?;
            let start = t.answer.find(&c.quote).ok_or("Missing excerpt")?;
            let end = start + c.quote.len();
            let via = match thread.origin(t.lane) {
                Origin::Gemini => "Google Gemini · Antigravity CLI",
                Origin::Codex if thread.live || thread.role_run => "Codex · ChatGPT sign-in",
                Origin::ClaudeCode if thread.live || thread.role_run => {
                    "Claude Code · native client"
                }
                Origin::ClaudeCode => "Claude Code session import",
                Origin::Codex => "Codex session import",
                Origin::Claude => "Claude · manually supplied",
                Origin::Chatgpt => "ChatGPT · manually supplied",
                Origin::Ollama => "Ollama · local",
                Origin::Manual => "External tool · pasted reply, unverified",
            };
            let lane = ["A", "B", "C", "D"]
                .get(t.lane)
                .ok_or("Missing source position")?;
            let digest = (!model.digest.is_empty()).then_some(&model.digest);
            let source = format!(
                "{via} · {} {}\nChat {id} · turn {} · {lane} · bytes {start}..{end}",
                model.name, model.digest, t.id
            );
            let mut item = json!({"turn":t.id,"lane":lane,"source":via,"model":model.name,"digest":digest,"start_byte":start,"end_byte":end,"quote":c.quote});
            let mut source = source;
            if let Some(original) = thread.sources.get(t.lane)
                && (!thread.live || original.chat != id)
            {
                item["source_thread"] = json!(original.chat);
                item["source_turn"] = json!(original.turn);
                source.push_str(&format!(
                    "\nOriginal chat {} · turn {}",
                    original.chat, original.turn
                ));
            }
            md.push_str(&format!(
                "\n{}\n\n{}\n",
                literal(&source),
                literal(&c.quote)
            ));
            evidence.push(item);
        }
        if let Some(notes) = d.deliberation.as_deref() {
            md.push_str(&format!(
                "\n## Consensus and disagreement\n\n### Priorities\n\n{}\n",
                literal(&notes.priorities)
            ));
            for point in &notes.points {
                md.push_str(&format!(
                    "\n### {} · {}\n\n{}\n",
                    point.status(turns.len()),
                    point.kind.label(),
                    literal(&point.claim)
                ));
                for p in &point.positions {
                    md.push_str(&format!(
                        "\nTurn {} · {}\n\n{}\n",
                        p.turn,
                        p.stance.label(),
                        literal(p.excerpt(&turns).ok_or("Missing workspace quote")?)
                    ));
                }
                if !point.check.is_empty() {
                    md.push_str(&format!(
                        "\n{}\n\n{}\n",
                        if point.resolved {
                            "Checked"
                        } else {
                            "To verify"
                        },
                        literal(&point.check)
                    ));
                }
            }
        }
        let content = match format {
            Format::Markdown => md,
            Format::Json => {
                let mut document = json!({"version":1,"thread":id,"revision":revision,"title":d.title,"conclusion":d.conclusion,"dissent":d.dissent,"evidence":evidence});
                if !panel.is_empty() {
                    document["blind_reviewers"] = json!(panel);
                }
                if let Some(reviewer) = reviewer {
                    document["reviewer"] = reviewer;
                }
                if let Some(notes) = d.deliberation {
                    document["deliberation"] = json!(notes);
                }
                if thread.unified() {
                    document["questions_differ"] = json!(different);
                }
                serde_json::to_string_pretty(&document)?
            }
        };
        Ok(content)
    }
}
pub(crate) fn literal(s: &str) -> String {
    format!(
        "    {}",
        s.replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\n', "\n    ")
    )
}

impl Store {
    // Callers resolve the thread in the active project before reading its notes.
    pub fn deliberation(&self, id: i64) -> Result<Option<Deliberation>> {
        let raw: Option<String> = self
            .db
            .query_row(
                "SELECT notes FROM deliberations WHERE thread=?",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(raw.map(|s| serde_json::from_str(&s)).transpose()?)
    }

    pub fn save_deliberation(&mut self, id: i64, mut notes: Deliberation) -> Result<()> {
        if !self.thread(id)?.unified() {
            return Err("Select a saved comparison".into());
        }
        if self.deliberation(id)?.map_or(0, |n| n.revision) != notes.revision {
            return Err("Workspace changed. Reopen the comparison before saving.".into());
        }
        validate(&notes, &self.turns(id)?)?;
        let tx = self.db.transaction()?;
        notes.revision = tx.query_row(
            "UPDATE decision_clock SET revision=revision+1 RETURNING revision",
            [],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO deliberations(thread, revision, notes) VALUES(?,?,?)
            ON CONFLICT(thread) DO UPDATE SET revision=excluded.revision, notes=excluded.notes",
            params![id, notes.revision, serde_json::to_string(&notes)?],
        )?;
        tx.commit()?;
        Ok(())
    }
}

fn validate(notes: &Deliberation, turns: &[Turn]) -> Result<()> {
    if notes.priorities.chars().count() > 1000 || notes.points.len() > 16 {
        return Err("Keep up to 16 points and 1000 characters of priorities".into());
    }
    for point in &notes.points {
        if point.claim.trim().is_empty()
            || point.claim.chars().count() > 240
            || point.check.chars().count() > 500
            || (point.resolved && point.check.trim().is_empty())
            || point.positions.is_empty()
        {
            return Err("Give each point a claim and evidence. Name any completed check.".into());
        }
        let mut seen = std::collections::HashSet::new();
        for p in &point.positions {
            if !seen.insert(p.turn) || p.excerpt(turns).is_none() {
                return Err("Choose one exact excerpt per completed answer for each point".into());
            }
        }
    }
    Ok(())
}
