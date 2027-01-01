use crate::{Result, protocol::*};
use rusqlite::{Connection, Transaction, params};
use std::{
    env,
    fs::{self, File},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::PathBuf,
};

/// Closed set of private, client-owned profiles. No wire representation or key value.
pub enum ProfileHandle {
    Codex,
    Claude,
    Antigravity,
    Grok,
}
impl ProfileHandle {
    pub fn directory(self) -> Result<PathBuf> {
        let root = Store::private_root()?;
        let name = match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Antigravity => "antigravity",
            Self::Grok => "grok",
        };
        let path = root.join(name);
        if !matches!(self, Self::Claude) {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&path)?;
        }
        let meta = fs::symlink_metadata(&path)?;
        if !meta.is_dir() || meta.mode() & 0o077 != 0 {
            return Err("A private native profile is required".into());
        }
        Ok(path)
    }
}

pub struct Intent {
    pub serial: bool,
    pub route: Option<crate::protocol::RouteNote>,
    pub key: String,
    pub hash: String,
    pub task: Option<TaskKind>,
}
pub(crate) const MIGRATIONS: &[&str] = &[
    include_str!("v1.sql"),
    include_str!("v2.sql"),
    include_str!("v3.sql"),
    include_str!("v4.sql"),
    include_str!("v5.sql"),
    include_str!("v6.sql"),
    include_str!("v7.sql"),
    include_str!("v8.sql"),
    include_str!("v9.sql"),
    include_str!("v10.sql"),
    include_str!("v11.sql"),
    include_str!("v12.sql"),
    include_str!("v13.sql"),
    include_str!("v14.sql"),
    include_str!("v15.sql"),
    include_str!("v16.sql"),
    include_str!("v17.sql"),
    include_str!("v18.sql"),
    include_str!("v19.sql"),
    include_str!("v20.sql"),
    include_str!("v21.sql"),
    include_str!("v22.sql"),
    include_str!("v23.sql"),
    include_str!("v24.sql"),
    include_str!("v25.sql"),
    include_str!("v26.sql"),
    include_str!("v27.sql"),
    include_str!("v28.sql"),
    include_str!("v29.sql"),
    include_str!("v30.sql"),
    include_str!("v31.sql"),
    include_str!("v32.sql"),
    include_str!("v33.sql"),
    include_str!("v34.sql"),
];
pub const SCHEMA_VERSION: i64 = MIGRATIONS.len() as i64;

pub struct Store {
    pub(crate) db: Connection,
    _writer: File,
}

impl Store {
    pub(crate) fn root() -> Result<PathBuf> {
        Ok(env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .or_else(|| std::env::home_dir().map(|h| h.join(".local/share")))
            .ok_or("No personal data directory")?
            .join("formation"))
    }
    pub fn private_root() -> Result<PathBuf> {
        let root = Self::root()?;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&root)?;
        let meta = fs::symlink_metadata(&root)?;
        if !meta.is_dir() || meta.mode() & 0o077 != 0 {
            return Err("Formation data directory must be private (0700)".into());
        }
        Ok(root)
    }
    pub fn lease(root: &std::path::Path) -> Result<File> {
        Self::try_lease(root)?.ok_or_else(|| "Another local operation is running".into())
    }

    pub(crate) fn try_lease(root: &std::path::Path) -> Result<Option<File>> {
        let writer = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(root.join("local.lock"))?;
        let m = writer.metadata()?;
        if !m.is_file()
            || m.nlink() != 1
            || m.mode() & 0o077 != 0
            || m.uid() != root.metadata()?.uid()
        {
            return Err("Formation lock must be private".into());
        }
        match writer.try_lock() {
            Ok(()) => Ok(Some(writer)),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(e)) => Err(e.into()),
        }
    }
    pub fn open() -> Result<Self> {
        let root = Self::private_root()?;
        let writer = Self::lease(&root)?;
        Self::open_held(root, writer)
    }
    pub(crate) fn open_held(root: PathBuf, writer: File) -> Result<Self> {
        crate::live::recover_profiles(&root);
        File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(root.join("chats.sqlite3"))?;
        let mut db = Connection::open(root.join("chats.sqlite3"))?;
        db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;")?;
        crate::backup::before_upgrade(&db, &root, "chats", SCHEMA_VERSION)?;
        Self::migrate(&mut db)?;
        Ok(Self {
            db,
            _writer: writer,
        })
    }
    pub fn migrate(db: &mut Connection) -> Result<()> {
        let tx = db.transaction()?;
        let version = tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?;
        if !(0..=SCHEMA_VERSION).contains(&version) {
            return Err("Unsupported conversation database version".into());
        }
        for sql in &MIGRATIONS[version as usize..] {
            tx.execute_batch(sql)?;
        }
        tx.execute("UPDATE followups SET problem=CASE WHEN dispatch='queued' THEN 'Interrupted before dispatch.' ELSE 'Worker lost. Usage unconfirmed.' END
            WHERE turn IN (SELECT id FROM turns WHERE state='streaming')",[])?;
        crate::budget::recover(&tx)?;
        tx.execute("UPDATE live_routes SET problem=CASE WHEN dispatch='queued' THEN 'Interrupted before dispatch.' ELSE 'Worker lost. Usage unconfirmed.' END
            WHERE dispatch IS NOT NULL AND turn IN (SELECT id FROM turns WHERE state='streaming')",[])?;
        // Exclusive writer lease proves any previous stream lost its owner.
        tx.execute(
            "UPDATE turns SET state='interrupted' WHERE state='streaming'",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn active(&self) -> Result<i64> {
        Ok(self
            .db
            .query_row("SELECT project FROM selection", [], |r| r.get(0))?)
    }
    fn projects(&self) -> Result<Vec<Project>> {
        let mut q = self.db.prepare(
            "SELECT id,name,EXISTS(SELECT 1 FROM teams WHERE project=projects.id)
                OR EXISTS(SELECT 1 FROM dev_tasks WHERE project=projects.id)
                OR EXISTS(SELECT 1 FROM project_goals WHERE project=projects.id AND
                    json_array_length(document,'$.goals')>0) FROM projects ORDER BY id",
        )?;
        Ok(q.query_map([], |r| {
            Ok(Project {
                id: r.get(0)?,
                name: r.get(1)?,
                has_development: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
    pub fn project(&mut self, cmd: Command) -> Result<()> {
        let active = self.active()?;
        let tx = self.db.transaction()?;
        Self::update_project(&tx, active, cmd)?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn update_project(tx: &Transaction<'_>, active: i64, cmd: Command) -> Result<i64> {
        let selected = match cmd {
            Command::CreateProject { name } => {
                let name = title(&name)?;
                tx.execute("INSERT INTO projects(name) VALUES(?)", [name])
                    .map_err(|e| match e.sqlite_error_code() {
                        Some(rusqlite::ErrorCode::ConstraintViolation) => {
                            "Project name already exists"
                        }
                        _ => "Could not create project",
                    })?;
                tx.last_insert_rowid()
            }
            Command::SelectProject { id } => id,
            Command::RenameProject { id, name } if id == active => {
                tx.execute(
                    "UPDATE projects SET name=? WHERE id=?",
                    params![title(&name)?, id],
                )?;
                id
            }
            Command::DeleteProject { id } if id == active && id != 1 => {
                tx.execute("UPDATE selection SET project=1", [])?;
                let removed = tx.execute(
                    "DELETE FROM projects WHERE id=?1
                     AND NOT EXISTS(SELECT 1 FROM threads WHERE project=?1)
                     AND NOT EXISTS(SELECT 1 FROM teams WHERE project=?1)
                     AND NOT EXISTS(SELECT 1 FROM dev_tasks WHERE project=?1)
                     AND NOT EXISTS(SELECT 1 FROM project_goals WHERE project=?1 AND
                         json_array_length(document,'$.goals')>0)",
                    [id],
                )?;
                if removed != 1 {
                    return Err("Only empty projects can be deleted".into());
                }
                1
            }
            _ => return Err("Cannot change this project".into()),
        };
        tx.execute("UPDATE selection SET project=?", [selected])?;
        Ok(selected)
    }
    pub(crate) fn threads(&self) -> Result<Vec<Thread>> {
        let mut sources = self.comparison_sources()?;
        let mut live = self.live_sources()?;
        let mut q = self.db.prepare(
            "SELECT id,title,model,digest,second_model,second_digest,parent,
             CASE WHEN claude_session THEN 'claude_code' ELSE imported END,
             (SELECT title FROM decisions WHERE thread=threads.id),
             EXISTS(SELECT 1 FROM role_runs WHERE thread=threads.id)
                OR EXISTS(SELECT 1 FROM role_reviews WHERE thread=threads.id),
             (SELECT t.id FROM turns t JOIN role_runs r ON t.thread=r.thread
                WHERE r.thread=threads.id AND r.manual_reply_hash IS NOT NULL) FROM threads
             WHERE project=? ORDER BY (SELECT max(id) FROM turns WHERE thread=threads.id) DESC,id DESC")?;
        Ok(q.query_map([self.active()?], |r| {
            let second = match r.get::<_, Option<String>>(4)? {
                Some(name) => Some(Model {
                    name,
                    digest: r.get(5)?,
                }),
                None => None,
            };
            Ok(Thread {
                id: r.get(0)?,
                title: r.get(1)?,
                model: Model {
                    name: r.get(2)?,
                    digest: r.get(3)?,
                },
                second,
                parent: r.get(6)?,
                snippet: None,
                imported: r.get(7)?,
                decision_title: r.get(8)?,
                role_run: r.get(9)?,
                live: live.contains_key(&r.get::<_, i64>(0)?),
                sources: {
                    let id = r.get::<_, i64>(0)?;
                    if let Some(turn) = r.get::<_, Option<i64>>(10)? {
                        vec![crate::protocol::Source {
                            chat: id,
                            turn,
                            origin: crate::protocol::Origin::Manual,
                            model: Model {
                                name: r.get(2)?,
                                digest: String::new(),
                            },
                        }]
                    } else {
                        live.remove(&id)
                            .or_else(|| sources.remove(&id))
                            .unwrap_or_default()
                    }
                },
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
    pub fn thread(&self, id: i64) -> Result<Thread> {
        self.threads()?
            .into_iter()
            .find(|t| t.id == id)
            .ok_or_else(|| "Conversation no longer exists in this project".into())
    }
    pub fn turns(&self, id: i64) -> Result<Vec<Turn>> {
        self.turn_rows(id, false)
    }
    pub(crate) fn turn_rows(&self, id: i64, replies: bool) -> Result<Vec<Turn>> {
        let mut q = self.db.prepare(if replies {
            "SELECT t.id,l.position,t.prompt,t.answer,t.state,t.input_tokens,t.output_tokens,t.duration_ns,f.problem,0,NULL
             FROM turns t JOIN followups f ON f.turn=t.id JOIN live_routes l ON l.turn=f.root AND l.thread=t.thread
             WHERE t.thread=? AND t.thread IN (SELECT id FROM threads WHERE project=?) ORDER BY t.id"
        }else{
            "SELECT t.id,coalesce(l.position,s.position,t.lane),t.prompt,t.answer,t.state,t.input_tokens,t.output_tokens,t.duration_ns,
             coalesce(l.problem,case o.phase
                 when 'unsent' then 'Local request ended before dispatch. No prompt sent.'
                 when 'uncertain' then 'Delivery uncertain. Check Ollama before retrying. Any partial text is excluded from later context.'
             end),
             coalesce(m.serial,0),m.wait_ms
             FROM turns t LEFT JOIN turn_metrics m ON m.turn=t.id
             LEFT JOIN local_outbox o ON o.turn=t.id LEFT JOIN live_routes l ON l.turn=t.id AND l.thread=t.thread LEFT JOIN comparison_sources s ON s.turn=t.id AND s.thread=t.thread
             WHERE t.thread=? AND t.thread IN (SELECT id FROM threads WHERE project=?)
             AND NOT EXISTS(SELECT 1 FROM followups f WHERE f.turn=t.id) ORDER BY t.id"})?;
        Ok(q.query_map([id, self.active()?], |r| {
            Ok(Turn {
                id: r.get(0)?,
                lane: r.get::<_, u8>(1)?.into(),
                prompt: r.get(2)?,
                answer: r.get(3)?,
                state: r.get(4)?,
                input_tokens: r.get(5)?,
                output_tokens: r.get(6)?,
                duration_ns: r.get(7)?,
                problem: r.get(8)?,
                serial: r.get(9)?,
                wait_ms: r.get(10)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
    pub fn history(&self, id: Option<i64>, query: &str) -> Result<Event> {
        let query = query.trim();
        let needle = query.to_lowercase();
        let mut threads = vec![];
        for mut thread in self.threads()? {
            if !needle.is_empty()
                && !thread.title.to_lowercase().contains(&needle)
                && !thread
                    .decision_title
                    .as_ref()
                    .is_some_and(|t| t.to_lowercase().contains(&needle))
            {
                thread.snippet = self
                    .turns(thread.id)?
                    .into_iter()
                    .chain(self.turn_rows(thread.id, true)?)
                    .rev()
                    .flat_map(|t| [t.prompt, t.answer])
                    .find_map(|text| snippet(&text, &needle));
                if thread.snippet.is_none() {
                    continue;
                }
            }
            threads.push(thread);
        }
        let turns = match id {
            Some(id) if threads.iter().any(|t| t.id == id) => self.turns(id)?,
            Some(_) => return Err("Conversation no longer exists in this project".into()),
            None => vec![],
        };
        Ok(Event::History {
            files: match id {
                Some(chat) => self.file_references(chat)?,
                None => vec![],
            },
            ratings: match id {
                Some(chat) => self.ratings(chat)?,
                None => vec![],
            },
            subscriptions: threads
                .iter()
                .any(|t| Some(t.id) == id && t.live)
                .then(|| crate::native::read(&self.db).map(Box::new))
                .transpose()?,
            followups: match id {
                Some(chat) => self.turn_rows(chat, true)?,
                None => vec![],
            },
            project: self.active()?,
            projects: self.projects()?,
            synthesis: match id {
                Some(id) => self.synthesis(id)?.map(Box::new),
                None => None,
            },
            deliberation: match id {
                Some(id) => self.deliberation(id)?.map(Box::new),
                None => None,
            },
            decision: match id {
                Some(id) => self.decision(id)?,
                None => None,
            },
            attempts: match id {
                Some(chat) => self.attempts(chat)?,
                None => vec![],
            },
            threads,
            id,
            turns,
            query: query.to_owned(),
        })
    }
    pub fn rename(&self, id: i64, name: &str) -> Result<()> {
        self.thread(id)?;
        self.db.execute(
            "UPDATE threads SET title=? WHERE id=?",
            params![title(name)?, id],
        )?;
        Ok(())
    }
    pub fn delete(&self, id: i64) -> Result<()> {
        self.thread(id)?;
        self.db.execute("DELETE FROM threads WHERE id=?", [id])?;
        Ok(())
    }
    // A fork is a snapshot of only this lane. Its own rows survive removal of the original.
    fn branch(
        tx: &Transaction<'_>,
        project: i64,
        parent: i64,
        turn: &Turn,
        model: &Model,
        revision: Option<&str>,
    ) -> Result<i64> {
        // A prompt-based name keeps nested branches recognizable even after parent deletion.
        let label = auto_title(revision.unwrap_or(&turn.prompt));
        let id = tx.query_row(
            "INSERT INTO threads(project,parent,title,model,digest)
             SELECT project,id,?3,?4,?5 FROM threads WHERE id=?1 AND project=?2
             RETURNING id",
            params![parent, project, label, model.name, model.digest],
            |row| row.get::<_, i64>(0),
        )?;
        tx.execute(
            "UPDATE threads SET title=? WHERE id=?",
            params![format!("Branch {id} · {label}"), id],
        )?;
        tx.execute(
            "INSERT INTO turns(thread,prompt,answer,state,input_tokens,output_tokens,duration_ns,created)
            SELECT ?1,prompt,answer,state,input_tokens,output_tokens,duration_ns,created
            FROM turns WHERE thread=?2 AND lane=?3 AND state='complete'
            AND (id<?4 OR (?5 AND id=?4)) ORDER BY id",
            params![id,parent,turn.lane as i64,turn.id,revision.is_none()],
        )?;
        Ok(id)
    }
    pub fn fork(&mut self, id: i64, turn: &Turn, model: &Model) -> Result<i64> {
        if turn.state != "complete" {
            return Err("Branch after a completed reply or edit the prompt".into());
        }
        let project = self.active()?;
        let tx = self.db.transaction()?;
        let branch = Self::branch(&tx, project, id, turn, model, None)?;
        tx.commit()?;
        Ok(branch)
    }
    pub fn replay(&self, intent: &Intent) -> Result<Option<Event>> {
        use rusqlite::OptionalExtension;
        let found = self
            .db
            .query_row(
                "SELECT body_hash,thread FROM receipts WHERE request_id=?",
                [&intent.key],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<i64>>(1)?)),
            )
            .optional()?;
        let Some((hash, thread)) = found else {
            return Ok(None);
        };
        if hash != intent.hash {
            return Err("Request ID already used for a different command".into());
        }
        if let Some(id) = thread {
            self.thread(id)?;
        }
        let mut query = self.db.prepare(
            "SELECT phase FROM (
                SELECT turn AS position,phase FROM local_outbox WHERE request_id=?1
                UNION ALL SELECT l.position,CASE WHEN t.state!='interrupted' THEN t.state
                    WHEN l.dispatch='queued' THEN 'unsent' ELSE 'uncertain' END
                FROM live_routes l JOIN turns t ON l.turn=t.id JOIN receipts r ON r.thread=l.thread
                WHERE r.request_id=?1 AND l.dispatch IS NOT NULL
                    AND NOT EXISTS(SELECT 1 FROM followups WHERE request_id=?1)
                UNION ALL SELECT l.position,CASE WHEN t.state!='interrupted' THEN t.state
                    WHEN f.dispatch='queued' THEN 'unsent' ELSE 'uncertain' END
                FROM followups f JOIN turns t ON t.id=f.turn JOIN live_routes l ON l.turn=f.root
                WHERE f.request_id=?1
            ) ORDER BY position",
        )?;
        let phases = query
            .query_map([&intent.key], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(Event::Receipt {
            request_id: intent.key.clone(),
            thread,
            phases,
        }))
    }
    pub fn begin(
        &mut self,
        id: Option<i64>,
        edit: Option<(i64, &Turn)>,
        routes: &[crate::LocalRequest],
        intent: &Intent,
        spans: &[Span],
        prompt: &str,
    ) -> Result<i64> {
        let project = self.active()?;
        let tx = self.db.transaction()?;
        let model = &routes[0].1;
        let thread = if let Some((source, turn)) = edit {
            Self::branch(&tx, project, source, turn, model, Some(prompt))?
        } else if let Some(id) = id {
            id
        } else {
            let second = routes.get(1).map(|r| &r.1);
            tx.execute(
                "INSERT INTO threads(project,title,model,digest,second_model,second_digest)
                 VALUES(?,?,?,?,?,?)",
                params![
                    project,
                    auto_title(prompt),
                    model.name,
                    model.digest,
                    second.map(|m| &m.name),
                    second.map(|m| &m.digest)
                ],
            )?;
            tx.last_insert_rowid()
        };
        tx.execute(
            "INSERT INTO receipts(request_id,body_hash,thread) VALUES(?,?,?)",
            params![intent.key, intent.hash, thread],
        )?;
        for (lane, model, _, messages) in routes {
            tx.execute(
                "INSERT INTO turns(thread,lane,prompt,state) VALUES(?,?,?,'streaming')",
                params![thread, *lane as i64, prompt],
            )?;
            let turn = tx.last_insert_rowid();
            let retry = edit.is_some_and(|(_, prior)| prior.prompt.trim() == prompt.trim());
            crate::scores::stage(&tx, turn, intent.task, prompt, retry)?;
            if let Some(note) = intent.route {
                crate::route_notes::save(&tx, turn, note)?;
            }
            if intent.serial {
                tx.execute("UPDATE turn_metrics SET serial=1 WHERE turn=?", [turn])?;
            }
            let body = serde_json::to_vec(&crate::ollama::payload(model, messages))?;
            let span = spans.first();
            tx.execute(
                "INSERT INTO local_outbox(turn,request_id,payload,source_hash,first_line,last_line)
                VALUES(?,?,?,?,?,?)",
                params![
                    turn,
                    intent.key,
                    body,
                    span.map(|s| &s.sha256),
                    span.map(|s| s.first as i64),
                    span.map(|s| s.last as i64)
                ],
            )?;
            for (slot, span) in spans.iter().enumerate() {
                tx.execute(
                    "INSERT INTO source_spans(thread,turn,slot,sha256,first_line,last_line)
                    VALUES(?,?,?,?,?,?)",
                    params![
                        thread,
                        turn,
                        i64::try_from(slot)?,
                        span.sha256,
                        i64::try_from(span.first)?,
                        i64::try_from(span.last)?
                    ],
                )?;
            }
        }
        tx.commit()?;
        Ok(thread)
    }
    pub fn finish(&self, turn: i64, stats: Option<crate::ollama::Stats>) -> Result<()> {
        let (state, input, output, duration) = match stats {
            Some(s) => (
                if s.capped { "length" } else { "complete" },
                s.input,
                s.output,
                s.duration,
            ),
            None => ("interrupted", None, None, None),
        };
        self.db.execute(
            "UPDATE turns SET state=?,input_tokens=?,output_tokens=?,duration_ns=?
             WHERE id=? AND state='streaming'",
            params![state, input, output, duration, turn],
        )?;
        Ok(())
    }
}

pub(crate) fn auto_title(prompt: &str) -> String {
    // Keep a selected file's first words out of automatic chat, branch and
    // comparison titles even when the owner's question is very short.
    let question = prompt
        .split_once("\n\nSelected text")
        .map_or(prompt, |(q, _)| q);
    let line = question.split_whitespace().collect::<Vec<_>>().join(" ");
    let Some((end, _)) = line.char_indices().nth(51) else {
        return line;
    };
    let prefix = &line[..end];
    let short = prefix
        .rsplit_once(' ')
        .map(|(before, _)| before)
        .filter(|before| before.len() > prefix.len() / 2)
        .unwrap_or(prefix);
    format!("{short}…")
}

fn title(text: &str) -> Result<&str> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 80 || text.chars().any(char::is_control) {
        return Err("Use a single line of 1 to 80 characters".into());
    }
    Ok(text)
}

fn snippet(text: &str, needle: &str) -> Option<String> {
    let folded = text.to_lowercase();
    let offset = folded.find(needle)?;
    let skip = folded[..offset].chars().count().saturating_sub(25);
    let sample: String = text.chars().skip(skip).take(105).collect();
    Some(sample.split_whitespace().collect::<Vec<_>>().join(" "))
}
