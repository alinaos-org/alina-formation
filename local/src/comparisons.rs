//! An offline review of existing answers. All provenance comes from the active
//! project, never from caller-provided text, model labels or prices.
use crate::{
    Result, Store,
    protocol::{Choice, Model, Origin, Source},
    store::auto_title,
};
use rusqlite::{
    params,
    types::{FromSql, FromSqlError, FromSqlResult, ValueRef},
};
use std::collections::HashMap;

impl Origin {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Ollama => "ollama",
            Self::Gemini => "gemini",
            Self::Codex => "codex",
            Self::ClaudeCode => "claude_code",
            Self::Chatgpt => "chatgpt",
            Self::Claude => "claude",
            Self::Manual => "manual",
        }
    }
}
impl FromSql for Origin {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let name = value.as_str()?;
        [
            Self::Ollama,
            Self::Gemini,
            Self::Codex,
            Self::ClaudeCode,
            Self::Chatgpt,
            Self::Claude,
            Self::Manual,
        ]
        .into_iter()
        .find(|o| o.code() == name)
        .ok_or(FromSqlError::InvalidType)
    }
}

impl Store {
    pub(crate) fn comparison_sources(&self) -> Result<HashMap<i64, Vec<Source>>> {
        self.read_sources("SELECT c.thread,c.position,c.source_chat,c.source_turn,c.origin,c.model,c.digest
            FROM comparison_sources c JOIN threads t ON t.id=c.thread WHERE t.project=? ORDER BY c.thread,c.position",false)
    }
    pub(crate) fn live_sources(&self) -> Result<HashMap<i64, Vec<Source>>> {
        self.read_sources("SELECT l.thread,l.position,coalesce(l.source_thread,l.thread),coalesce(l.source_turn,l.turn),l.origin,l.model,l.digest
            FROM live_routes l JOIN threads t ON t.id=l.thread WHERE t.project=? ORDER BY l.thread,l.position",true)
    }
    fn read_sources(&self, sql: &str, live: bool) -> Result<HashMap<i64, Vec<Source>>> {
        let mut q = self.db.prepare(sql)?;
        let mut rows = q.query([self.active()?])?;
        let mut groups = HashMap::<i64, Vec<Source>>::new();
        while let Some(r) = rows.next()? {
            let group = groups.entry(r.get(0)?).or_default();
            if r.get::<_, u8>(1)? as usize != group.len() {
                return Err("Incomplete comparison".into());
            }
            group.push(Source {
                chat: r.get(2)?,
                turn: r.get(3)?,
                origin: r.get(4)?,
                model: Model {
                    name: r.get(5)?,
                    digest: r.get(6)?,
                },
            });
        }
        // A single live lane is valid only on a reviewed role run. Never
        // interpret a damaged two-lane comparison as a single-model send.
        let widths = if live {
            "SELECT r.thread,r.destinations FROM role_runs r JOIN threads t ON r.thread=t.id WHERE t.project=? AND r.manual_reply_hash IS NULL"
        } else {
            "SELECT r.thread,r.width FROM role_reviews r JOIN threads t ON r.thread=t.id WHERE t.project=?"
        };
        let role_widths = self
            .db
            .prepare(widths)?
            .query_map([self.active()?], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, u8>(1)? as usize))
            })?
            .collect::<rusqlite::Result<HashMap<_, _>>>()?;
        if role_widths.keys().any(|id| !groups.contains_key(id))
            || groups.iter().any(|(id, g)| match role_widths.get(id) {
                Some(width) => g.len() != *width,
                None if live => !(2..=4).contains(&g.len()),
                None => g.len() != 3,
            })
        {
            return Err("Incomplete comparison".into());
        }
        Ok(groups)
    }

    pub fn choices(&self, project: i64) -> Result<Vec<Choice>> {
        if project != self.active()? {
            return Err("Reopen the active project".into());
        }
        let threads: HashMap<_, _> = self.threads()?.into_iter().map(|t| (t.id, t)).collect();
        let mut q = self.db.prepare(
            "SELECT r.id,r.thread,r.lane,r.prompt,substr(r.answer,1,280)
            FROM turns r JOIN threads t ON r.thread=t.id
            WHERE t.project=? AND r.state='complete' AND length(trim(r.answer))>0
            AND NOT EXISTS (SELECT 1 FROM role_runs r WHERE r.thread=t.id)
            AND NOT EXISTS (SELECT 1 FROM live_routes l WHERE l.thread=t.id)
            AND NOT EXISTS (SELECT 1 FROM comparison_sources c WHERE c.thread=t.id)
            ORDER BY r.id DESC",
        )?;
        let mut rows = q.query([project])?;
        let mut choices = vec![];
        while let Some(r) = rows.next()? {
            let chat = r.get(1)?;
            let t = threads.get(&chat).ok_or("Missing chat")?;
            let lane = r.get::<_, u8>(2)? as usize;
            // Imported pairs have a copy of their parent's local answer.
            if lane == 0 && t.imported.is_some() && t.parent.is_some() {
                continue;
            }
            let model = t.route(lane).ok_or("Missing model")?.clone();
            choices.push(Choice {
                source: Source {
                    chat,
                    turn: r.get(0)?,
                    origin: t.origin(lane),
                    model,
                },
                prompt: r.get(3)?,
                excerpt: r.get(4)?,
            });
        }
        Ok(choices)
    }

    pub fn save_comparison(
        &mut self,
        project: i64,
        turns: [i64; 3],
        allow_different_prompts: bool,
    ) -> Result<i64> {
        // The exclusive worker lease covers lookup, validation and the snapshot.
        let choices = self.choices(project)?;
        let mut selected: Vec<&Choice> = vec![];
        for id in turns {
            let item = choices
                .iter()
                .find(|c| c.source.turn == id)
                .ok_or("An answer is unavailable. Choose again in the active project.")?;
            if selected.iter().any(|c| c.source.same_model(&item.source)) {
                return Err("Choose three distinct models".into());
            }
            if !allow_different_prompts && selected.first().is_some_and(|c| c.prompt != item.prompt)
            {
                return Err("Questions differ. Review the wording before comparing.".into());
            }
            selected.push(item);
        }
        let first = &selected[0];
        let title = format!("Compare · {}", auto_title(&first.prompt))
            .chars()
            .take(80)
            .collect::<String>();
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO threads(project,title,model,digest) VALUES(?,?,?,?)",
            params![
                project,
                title,
                first.source.model.name,
                first.source.model.digest
            ],
        )?;
        let thread = tx.last_insert_rowid();
        for (position, choice) in selected.iter().enumerate() {
            let s = &choice.source;
            // These are completed snapshots, never streaming requests. Their
            // display order lives in comparison_sources, separate from chat lanes.
            let turn:i64=tx.query_row("INSERT INTO turns(thread,prompt,answer,state,input_tokens,output_tokens,duration_ns,created)
                SELECT ?,prompt,answer,state,input_tokens,output_tokens,duration_ns,created
                FROM turns WHERE id=? AND thread=? AND state='complete' RETURNING id",
                params![thread,s.turn,s.chat],|r|r.get(0))?;
            tx.execute("INSERT INTO comparison_triples(thread,position,turn,source_chat,source_turn,origin,model,digest)
                VALUES(?,?,?,?,?,?,?,?)",params![thread,position as i64,turn,s.chat,s.turn,s.origin.code(),s.model.name,s.model.digest])?;
        }
        tx.commit()?;
        Ok(thread)
    }
}
