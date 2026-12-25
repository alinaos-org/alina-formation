//! Freeze only the selected UTF-8 lines. Paths stay off the wire and out of SQLite.
use crate::{Result, Store, protocol::*};
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

pub fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) struct ReadSpan {
    pub text: String,
    pub span: Span,
    pub identity: (u64, u64, i64, i64),
}

fn read_span(path: &str, lines: Option<[usize; 2]>) -> Result<ReadSpan> {
    read_opened(path, lines, false)
}

pub(crate) fn read_source(path: &str) -> Result<ReadSpan> {
    read_opened(path, None, true)
}

fn read_opened(path: &str, lines: Option<[usize; 2]>, exact: bool) -> Result<ReadSpan> {
    if !Path::new(path).is_absolute() || path.chars().any(char::is_control) {
        return Err("Choose an absolute path to a regular text file".into());
    }
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let meta = file.metadata()?;
    // Check the opened object, including symlinks in parent directories.
    use std::os::fd::AsRawFd;
    let resolved = std::fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))?;
    if (exact && resolved.as_os_str() != path)
        || resolved.starts_with(crate::Store::root()?.canonicalize()?)
        || meta.nlink() != 1
        || ["/proc", "/dev", "/sys"]
            .iter()
            .any(|p| resolved.starts_with(p))
        || resolved.components().any(|c| {
            matches!(
                c.as_os_str().to_str(),
                Some(".ssh" | ".gnupg" | ".codex" | ".claude" | ".gemini" | ".aws" | ".env")
            )
        })
    {
        return Err(
            "Choose a standalone text file outside private client and system directories".into(),
        );
    }
    const LIMIT: u64 = 1024 * 1024;
    if !meta.is_file() || meta.len() > LIMIT {
        return Err("Choose a regular file up to 1 MiB".into());
    }
    let mut bytes = vec![];
    (&file).take(LIMIT + 1).read_to_end(&mut bytes)?;
    let after = file.metadata()?;
    if bytes.len() as u64 != meta.len()
        || bytes.contains(&0)
        || meta.ctime() != after.ctime()
        || meta.ctime_nsec() != after.ctime_nsec()
        || after.nlink() != 1
    {
        return Err("Changed or binary file".into());
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| "Select valid UTF-8 text")?;
    let count = text.split_inclusive('\n').count();
    let [first, last] = lines.unwrap_or([1, count]);
    if first == 0 || last < first || last > count {
        return Err("Invalid line selection".into());
    }
    let chosen: String = text
        .split_inclusive('\n')
        .skip(first - 1)
        .take(last - first + 1)
        .collect();
    Ok(ReadSpan {
        identity: (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec()),
        span: Span {
            sha256: hash(&bytes),
            first,
            last,
            omitted: bytes.len() - chosen.len(),
        },
        text: chosen,
    })
}

pub fn revision(db: &Connection) -> Result<i64> {
    Ok(db.query_row(
        "SELECT revision FROM source_clock WHERE singleton=1",
        [],
        |r| r.get(0),
    )?)
}

pub fn validate(db: &Connection) -> Result<()> {
    revision(db)?;
    if !db
        .prepare(
            "SELECT 1 FROM sqlite_schema WHERE type='trigger' AND
        ((name='inherit_on_branch' AND tbl_name='threads')
          OR (name='inherit_on_comparison' AND tbl_name='comparison_triples')
          OR (name='inherit_on_role_copy' AND tbl_name='role_copies')
          OR (name='expire_previews' AND tbl_name='source_spans'))
        GROUP BY type HAVING count(*)=4",
        )?
        .exists([])?
    {
        return Err("Missing source tracking trigger".into());
    }
    if db.prepare("SELECT 1 FROM local_outbox o JOIN turns t ON t.id=o.turn
        LEFT JOIN source_spans s ON s.turn=t.id AND s.slot=0
        WHERE o.source_hash IS NOT s.sha256 OR o.first_line IS NOT s.first_line OR o.last_line IS NOT s.last_line
           OR (s.thread IS NOT NULL AND s.thread!=t.thread) LIMIT 1")?.exists([])? ||
       db.prepare("SELECT 1 FROM source_spans s JOIN turns t ON s.turn=t.id
          WHERE s.thread!=t.thread OR NOT EXISTS(SELECT 1 FROM local_outbox WHERE turn=s.turn)
             OR (s.slot>0 AND NOT EXISTS(SELECT 1 FROM source_spans p WHERE p.turn=s.turn AND p.slot=s.slot-1))
          LIMIT 1")?.exists([])? {
        return Err("Invalid local source references".into());
    }
    Ok(())
}

impl Store {
    pub fn file_references(&self, chat: i64) -> Result<Vec<FileReference>> {
        let mut q=self.db.prepare("SELECT s.id,s.sha256,s.first_line,s.last_line,
            (SELECT count(DISTINCT other.thread) FROM source_spans other JOIN threads h ON h.id=other.thread
             WHERE h.project=? AND other.sha256=s.sha256) FROM source_spans s
            WHERE s.thread=? AND s.id=(SELECT max(x.id) FROM source_spans x WHERE x.thread=s.thread AND x.sha256=s.sha256)
            ORDER BY s.id DESC")?;
        Ok(q.query_map(params![self.active()?, chat], |r| {
            Ok(FileReference {
                id: r.get(0)?,
                sha256: r.get(1)?,
                first_line: r.get(2)?,
                last_line: r.get(3)?,
                chats: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
}

pub fn freeze(selection: &Selection, prior: Vec<Turn>, revision: i64) -> Result<Snapshot> {
    let mut prompt = selection.prompt.trim().to_owned();
    if prompt.is_empty() {
        return Err("Enter a message first".into());
    }
    if selection.additional.len() >= FILES_PER_PREVIEW {
        return Err("Select at most four files or line ranges.".into());
    }
    let mut identities = Vec::new();
    let mut spans = Vec::new();
    if let Some(path) = &selection.path {
        let files = std::iter::once((path.as_str(), selection.lines)).chain(
            selection
                .additional
                .iter()
                .map(|a| (a.path.as_str(), a.lines)),
        );
        for (i, (file, lines)) in files.enumerate() {
            let part = read_span(file, lines)?;
            if selection.additional.is_empty() {
                prompt.push_str("\n\nSelected text\n");
            } else {
                prompt.push_str(&format!("\n\nSelected text {}\n", i + 1));
            }
            prompt.push_str(&part.text);
            identities.push(part.identity);
            spans.push(part.span);
        }
    } else if selection.lines.is_some() || !selection.additional.is_empty() {
        return Err("Missing source file".into());
    }
    let excluded = prior
        .iter()
        .filter(|t| t.state != "complete")
        .map(|t| t.id)
        .collect::<Vec<_>>();
    let (first, second) = prior.into_iter().partition(|t| t.lane == 0);
    let payload =
        crate::ollama::payload(&selection.model, &crate::ollama::messages(first, &prompt)?);
    let second_payload = if let Some(model) = &selection.second {
        Some(crate::ollama::payload(
            model,
            &crate::ollama::messages(second, &prompt)?,
        ))
    } else {
        None
    };
    let proof = hash(&serde_json::to_vec(&(
        "local-source/v2",
        revision,
        selection,
        identities,
        &spans,
        &excluded,
        &payload,
        &second_payload,
    ))?);
    let mut spans = spans.into_iter();
    Ok(Snapshot {
        prompt,
        span: spans.next(),
        additional: spans.collect(),
        excluded,
        payload,
        second_payload,
        proof,
    })
}
