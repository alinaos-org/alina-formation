//! Project-local editable briefs. No file handles, excerpts, live policy,
//! pending replies or local model choices are part of the saved document.
use super::*;
use rusqlite::OptionalExtension;

const CHANGED: &str = "The saved task changed or was removed. Reopen the task list or save a copy.";
const INVALID: &str = "Invalid saved task.";
const PAGE: usize = 9;

fn validate(data: &TaskDocument) -> Result<String> {
    if data.schema != "formation.task/1" {
        return Err("Unknown task format.".into());
    }
    validate_member(&data.member)?;
    recipients(data.member.provider, &data.also)?;
    // Unfinished briefs may omit acceptance criteria or constraints. The
    // normal packet compiler requires them before disclosure or submission.
    packet::check_brief(&data.brief, false)?;
    let raw = serde_json::to_string(&data)?;
    if raw.len() > 32768 {
        return Err("Task exceeds 32 KiB.".into());
    }
    Ok(raw)
}

fn digest(project: i64, key: TaskKey, raw: &str) -> Result<String> {
    Ok(snapshot::hash(&serde_json::to_vec(&(project, key, raw))?))
}

fn decode(project: i64, key: TaskKey, raw: String, hash: String) -> Result<TaskDocument> {
    if raw.len() > 32768 || hash != digest(project, key, &raw)? {
        return Err(INVALID.into());
    }
    let doc: TaskDocument = serde_json::from_str(&raw)?;
    if validate(&doc)? != raw {
        return Err(INVALID.into());
    }
    Ok(doc)
}

fn get(db: &Connection, project: i64, key: TaskKey) -> Result<TaskDocument> {
    let (raw, hash) = db
        .query_row(
            "SELECT document,digest FROM dev_tasks WHERE project=? AND id=? AND revision=?",
            params![project, key.id, key.revision],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(CHANGED)?;
    decode(project, key, raw, hash)
}

pub(super) fn current(db: &Connection, project: i64, key: Option<TaskKey>) -> Result<()> {
    if let Some(key) = key {
        get(db, project, key)?;
    }
    Ok(())
}

pub(super) fn attach(db: &Connection, thread: i64, key: Option<TaskKey>) -> Result<()> {
    if let Some(k) = key {
        let saved = db.execute(
            "INSERT INTO task_runs(thread,task,revision)
            SELECT h.id,t.id,t.revision FROM threads h JOIN dev_tasks t ON t.project=h.project
            WHERE h.id=? AND t.id=? AND t.revision=?",
            params![thread, k.id, k.revision],
        )?;
        if saved != 1 {
            return Err(CHANGED.into());
        }
    }
    Ok(())
}

pub(super) fn save(
    db: &mut Store,
    project: i64,
    previous: Option<TaskKey>,
    request_id: String,
    data: TaskDocument,
) -> Result<View> {
    scope(db, project)?;
    let raw = validate(&data)?;
    if request_id.len() != 32
        || !request_id
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        return Err("Invalid task save identifier.".into());
    }
    let tx = db.db.transaction()?;
    if tx
        .prepare("SELECT 1 FROM task_saves WHERE request_id=?")?
        .exists([&request_id])?
    {
        return Err("This save was already recorded. Check the task list.".into());
    }
    let key = if let Some(old) = previous {
        get(&tx, project, old)?;
        TaskKey {
            id: old.id,
            revision: old.revision.checked_add(1).ok_or(CHANGED)?,
        }
    } else {
        tx.execute(
            "INSERT INTO dev_tasks(project,revision,document,digest) VALUES(?,1,?,?)",
            params![project, raw, "0".repeat(64)],
        )?;
        TaskKey {
            id: tx.last_insert_rowid(),
            revision: 1,
        }
    };
    let hash = digest(project, key, &raw)?;
    if tx.execute(
        "UPDATE dev_tasks SET revision=?,document=?,digest=?,modified=unixepoch()
        WHERE project=? AND id=? AND revision=?",
        params![
            key.revision,
            raw,
            hash,
            project,
            key.id,
            previous.map_or(1, |k| k.revision)
        ],
    )? != 1
    {
        return Err(CHANGED.into());
    }
    tx.execute(
        "INSERT INTO task_saves(request_id,task,revision) VALUES(?,?,?)",
        params![request_id, key.id, key.revision],
    )?;
    tx.commit()?;
    Ok(View::TaskSaved { key })
}

pub(super) fn list(db: &Store, project: i64, query: String, page: u32) -> Result<View> {
    scope(db, project)?;
    field(&query, 150, true, false)?;
    let needle = query.trim().to_lowercase();
    let mut stmt = db.db.prepare(
        "SELECT d.id,d.revision,d.document,d.digest,d.modified,
        (SELECT count(*) FROM task_runs r JOIN turns t ON r.thread=t.thread WHERE r.task=d.id)
        FROM dev_tasks d WHERE d.project=? ORDER BY d.modified DESC,d.id DESC",
    )?;
    let mut rows = stmt.query([project])?;
    let mut matches = 0usize;
    let mut tasks = Vec::new();
    let offset = (page as usize)
        .checked_mul(PAGE)
        .ok_or("Invalid task page.")?;
    while let Some(r) = rows.next()? {
        let key = TaskKey {
            id: r.get(0)?,
            revision: r.get(1)?,
        };
        let data = decode(project, key, r.get(2)?, r.get(3)?)?;
        let b = &data.brief;
        if !needle.is_empty()
            && ![
                &b.objective,
                &b.constraints,
                &b.acceptance,
                &b.questions,
                &b.decisions,
                &data.member.role,
                data.member.provider.label(),
            ]
            .into_iter()
            .any(|s| s.to_lowercase().contains(&needle))
            && !data
                .also
                .iter()
                .any(|p| p.label().to_lowercase().contains(&needle))
        {
            continue;
        }
        if matches >= offset && tasks.len() < PAGE {
            tasks.push(TaskInfo {
                key,
                title: store::auto_title(&b.objective),
                role: data.member.role,
                provider: data.member.provider,
                peers: data.also,
                modified: r.get(4)?,
                replies: r.get(5)?,
            });
        }
        matches += 1;
    }
    Ok(View::Tasks {
        tasks,
        page,
        total: matches,
    })
}

pub(super) fn open(db: &Store, project: i64, key: TaskKey) -> Result<View> {
    scope(db, project)?;
    let data = get(&db.db, project, key)?;
    let replies = recent(&db.db, project, Some(key.id))?;
    Ok(View::Task {
        key,
        data: Box::new(data),
        replies,
    })
}

pub(super) fn remove(db: &mut Store, project: i64, key: TaskKey, confirmed: bool) -> Result<View> {
    scope(db, project)?;
    if !confirmed {
        return Err("Confirm removal of this saved task.".into());
    }
    let tx = db.db.transaction()?;
    if tx.execute(
        "DELETE FROM dev_tasks WHERE id=? AND revision=? AND project=?",
        params![key.id, key.revision, project],
    )? != 1
    {
        return Err(CHANGED.into());
    }
    tx.commit()?;
    Ok(View::TaskRemoved { key })
}

pub(super) fn check(db: &Connection) -> Result<()> {
    if db.prepare("SELECT 1 FROM task_runs r JOIN dev_tasks d ON d.id=r.task
        JOIN threads h ON h.id=r.thread WHERE h.project!=d.project OR r.revision>d.revision
        UNION ALL SELECT 1 FROM dev_tasks d WHERE d.revision!=(SELECT count(*) FROM task_saves WHERE task=d.id)
        OR d.revision!=(SELECT max(revision) FROM task_saves WHERE task=d.id) LIMIT 1")?.exists([])? {
        return Err(INVALID.into());
    }
    let mut q = db.prepare("SELECT project,id,revision,document,digest FROM dev_tasks")?;
    let mut rows = q.query([])?;
    while let Some(r) = rows.next()? {
        decode(
            r.get(0)?,
            TaskKey {
                id: r.get(1)?,
                revision: r.get(2)?,
            },
            r.get(3)?,
            r.get(4)?,
        )?;
    }
    Ok(())
}
