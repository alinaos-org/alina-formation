//! Private copies of a linked repository. The ledger names the current
//! checkpoint. Every operation first restores the tree to that checkpoint, so
//! an interrupted write or anything a check left behind cannot carry forward.
//! The host process never opens a file inside a copy. Only sandboxed Git does.
use super::{
    gitbox::{COPY, Call, SOURCE},
    now,
    runner::wipe,
    weave,
};
use crate::{Result, bench::*, protocol::nonce, snapshot};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const STALE: &str = "This change was written against an older checkpoint. Read the copy again.";
const MISSING: &str = "This private copy no longer exists. Open the project again.";
pub(super) const BUSY: &str =
    "Another operation is using this private copy. Try again when it finishes.";

/// A refusal that is the change's own fault. Anything else is a fault in
/// the workbench, and a development run does not charge it to an attempt.
#[derive(Debug)]
pub(super) struct Unfit(String);

impl std::fmt::Display for Unfit {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unfit {}

pub(super) fn home() -> Result<PathBuf> {
    let path = super::base()?.join("workbench");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&path)?;
    Ok(path)
}

pub(super) fn dir(id: &str) -> Result<PathBuf> {
    if !hex(id, &[32]) {
        return Err(MISSING.into());
    }
    Ok(home()?.join(id))
}

/// How long an operation waits for a short holder, such as a read, to finish.
const PATIENCE: Duration = Duration::from_secs(1);

/// One writer per copy. The lock is released when the process ends, so a
/// crashed writer never blocks the next one.
pub(super) fn lock(dir: &Path) -> Result<File> {
    acquire(dir, PATIENCE)?.ok_or_else(|| BUSY.into())
}

/// The same lock without waiting, to learn whether someone holds it now.
/// `None` when someone does.
pub(super) fn try_lock(dir: &Path) -> Result<Option<File>> {
    acquire(dir, Duration::ZERO)
}

fn acquire(dir: &Path, wait: Duration) -> Result<Option<File>> {
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(dir.join("lock"))
        .map_err(|_| MISSING)?;
    let deadline = Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(15));
            }
            Err(fs::TryLockError::WouldBlock) => return Ok(None),
            Err(fs::TryLockError::Error(e)) => return Err(e.into()),
        }
    }
}

pub(super) fn load(db: &Connection, id: &str) -> Result<Space> {
    db.query_row(
        "SELECT s.id,s.project,s.base,s.branch,s.origin,s.head,s.created,
           (SELECT count(*) FROM marks m WHERE m.space=s.id AND m.kind='change')
         FROM spaces s WHERE s.id=?",
        [id],
        |r| {
            Ok(Space {
                id: r.get(0)?,
                project: r.get(1)?,
                base: r.get(2)?,
                branch: r.get(3)?,
                origin: r.get(4)?,
                head: r.get(5)?,
                created: r.get(6)?,
                changes: r.get::<_, i64>(7)? as usize,
            })
        },
    )
    .optional()?
    .ok_or_else(|| MISSING.into())
}

pub(super) fn list(db: &Connection, project: i64) -> Result<Vec<Space>> {
    let mut q = db.prepare("SELECT id FROM spaces WHERE project=? ORDER BY created DESC,id")?;
    let ids = q
        .query_map([project], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    ids.iter().map(|id| load(db, id)).collect()
}

pub(super) fn history(db: &Connection, id: &str) -> Result<Vec<Mark>> {
    let mut q = db.prepare(
        "SELECT seq,kind,checkpoint,parent,summary,files,change,at FROM marks
         WHERE space=? ORDER BY seq DESC LIMIT 200",
    )?;
    let marks = q
        .query_map([id], |r| {
            Ok(Mark {
                seq: r.get(0)?,
                kind: if r.get::<_, String>(1)? == "rollback" {
                    MarkKind::Rollback
                } else {
                    MarkKind::Change
                },
                checkpoint: r.get(2)?,
                parent: r.get(3)?,
                summary: r.get(4)?,
                files: r.get::<_, i64>(5)? as usize,
                change: r.get(6)?,
                at: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(marks)
}

fn commit(text: &str) -> Result<String> {
    if !hex(text, &[40, 64]) {
        return Err("Git returned an unexpected object name.".into());
    }
    Ok(text.to_owned())
}

/// A check can leave folders their owner cannot enter, and Git cannot clean
/// those. Give each folder back to its owner. Links are never followed.
pub(super) fn unlock(root: &Path) {
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        if let Ok(meta) = fs::symlink_metadata(&dir)
            && meta.is_dir()
            && meta.mode() & 0o700 != 0o700
        {
            let open = fs::Permissions::from_mode(meta.mode() & 0o7777 | 0o700);
            let _ = fs::set_permissions(&dir, open);
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                stack.push(entry.path());
            }
        }
    }
}

/// Git leaves a lock file behind when it is killed, and then refuses every
/// later change. The caller holds this copy's own lock, and Git here ends with
/// the worker that started it, so nothing else can be using one of these.
fn unstick(dir: &Path) {
    for folder in ["git", "git/refs", "git/refs/formation", "git/refs/heads"] {
        for entry in fs::read_dir(dir.join(folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            if Path::new(&entry.file_name())
                .extension()
                .is_some_and(|e| e == "lock")
            {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Git never tracks or cleans an entry named `.git`, so a build could leave
/// one anywhere in the tree for a later tool to find. The copy's real Git
/// directory is elsewhere. Remove each such entry itself, without following it
/// or any other link.
fn unplant(tree: &Path) -> Result<()> {
    let mut stack = vec![tree.to_owned()];
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        for entry in entries {
            let entry = entry?;
            let kind = entry.file_type()?;
            if entry.file_name().to_str() != Some(".git") {
                if kind.is_dir() {
                    stack.push(entry.path());
                }
            } else if kind.is_dir() {
                fs::remove_dir_all(entry.path())?;
            } else {
                fs::remove_file(entry.path())?;
            }
        }
    }
    Ok(())
}

/// Make the tree and index equal the checkpoint and drop everything else.
pub(super) fn restore(dir: &Path, head: &str) -> Result<()> {
    unlock(&dir.join("tree"));
    unstick(dir);
    unplant(&dir.join("tree"))?;
    Call::new(&["reset", "-q", "--hard", head])
        .space(dir)
        .env(COPY)
        .seconds(120)
        .run()?;
    Call::new(&["clean", "-q", "-f", "-f", "-d", "-x"])
        .space(dir)
        .env(COPY)
        .seconds(120)
        .run()?;
    let at = Call::new(&["rev-parse", "--verify", "HEAD^{commit}"])
        .space(dir)
        .env(COPY)
        .line()?;
    if at != head {
        return Err("The private copy could not be restored to its checkpoint.".into());
    }
    Ok(())
}

/// Whether a project may have one more private copy.
fn room(db: &Connection, project: i64) -> Result<()> {
    rooms(db, project, 1, 1)
}

/// Whether a project may have this many more unfinished copies at a time, and
/// this many more in all.
pub(super) fn rooms(db: &Connection, project: i64, at_once: usize, more: usize) -> Result<()> {
    // A finished run keeps its copy as evidence and does no more work in it.
    let (open, kept): (i64, i64) = db.query_row(
        "SELECT count(*) FILTER (WHERE t.delivered IS NULL
             AND (r.id IS NULL OR r.state NOT IN ('verified','unverified'))),
           count(*) FROM spaces s LEFT JOIN runs r ON r.space=s.id
             LEFT JOIN talks t ON t.space=s.id WHERE s.project=?",
        [project],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if open as usize + at_once > MAX_SPACES {
        return Err("This project already has eight unfinished runs or private copies. Finish or remove one first.".into());
    }
    if kept as usize >= MAX_KEPT_SPACES {
        return Err("This project keeps 100 private copies. Remove a finished run first.".into());
    }
    if kept as usize + more > MAX_KEPT_SPACES {
        return Err(format!("This project keeps {kept} of 100 private copies, and this work may need {more}. Put its results on branches or remove some.").into());
    }
    Ok(())
}

/// Clear what a worker lost while it was making a copy left behind: copies
/// opened since then that hold nothing, and folders no record names.
pub(super) fn sweep(db: &mut Connection, project: i64, since: i64) -> Result<()> {
    let empty = db
        .prepare(
            "SELECT id FROM spaces s WHERE project=? AND created>=? AND head=origin
                AND NOT EXISTS(SELECT 1 FROM runs WHERE space=s.id)
                AND NOT EXISTS(SELECT 1 FROM talks WHERE space=s.id)
                AND NOT EXISTS(SELECT 1 FROM marks WHERE space=s.id)
                AND NOT EXISTS(SELECT 1 FROM checks WHERE space=s.id)",
        )?
        .query_map(params![project, since], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in empty {
        close(db, &id, true)?;
    }
    // Someone else may be making a copy now. They hold its lock, and write
    // its record right after, so a folder is judged twice, a second apart.
    let lost = |db: &Connection, dir: &Path| {
        let id = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        hex(id, &[32])
            && matches!(try_lock(dir), Ok(Some(_)))
            && load(db, id).is_err_and(|e| e.to_string() == MISSING)
    };
    let mut left: Vec<PathBuf> = fs::read_dir(home()?)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|dir| lost(db, dir))
        .collect();
    if !left.is_empty() {
        thread::sleep(Duration::from_secs(1));
        left.retain(|dir| lost(db, dir));
    }
    for dir in left {
        let _ = wipe(&dir);
    }
    Ok(())
}

pub(super) fn open(db: &mut Connection, project: i64, base: Option<String>) -> Result<Space> {
    let root: String = db
        .query_row("SELECT root FROM links WHERE project=?", [project], |r| {
            r.get(0)
        })
        .optional()?
        .ok_or("Link a repository to this project first.")?;
    let root = PathBuf::from(root);
    room(db, project)?;
    if base.as_deref().is_some_and(|b| !hex(b, &[40, 64])) {
        return Err("Name the starting commit by its full identifier.".into());
    }
    let wanted = format!("{}^{{commit}}", base.as_deref().unwrap_or("HEAD"));
    let source = Call::new(&["rev-parse", "--verify", "--end-of-options", &wanted])
        .source(&root)
        .env(SOURCE)
        .line()
        .map_err(|_| "That commit is not in the linked repository.")?;
    let source = commit(&source)?;
    // Only a copy of the current commit belongs to the current branch.
    let branch = if base.is_none() {
        let (ok, name) = Call::new(&["symbolic-ref", "-q", "--short", "HEAD"])
            .source(&root)
            .env(SOURCE)
            .status()?;
        ok.then(|| String::from_utf8_lossy(&name).trim().to_owned())
            .filter(|b| !b.is_empty() && b.len() <= 255)
    } else {
        None
    };
    let id = nonce()?;
    copy(
        db,
        &id,
        project,
        Held::Checkout(&root),
        &source,
        &source,
        branch,
    )
}

/// Open a private copy at another copy's current checkpoint. Its patch then
/// holds only what is done here. It still belongs to the same source commit.
/// The caller names the new copy first, so what a lost worker left half made
/// under that name is cleared and made again.
pub(super) fn beside(db: &mut Connection, id: &str, new: &str) -> Result<Space> {
    let head = load(db, id)?.head;
    beside_at(db, id, new, &head)
}

/// Open a private copy that starts where another did and follows it through
/// these checkpoints, each with its summary. Its patch then holds what was
/// done there too. Returns the same checkpoints as they are named here.
pub(super) fn follow(
    db: &mut Connection,
    id: &str,
    new: &str,
    steps: &[(String, String)],
) -> Result<Vec<String>> {
    let from = load(db, id)?;
    beside_at(db, id, new, &from.origin)?;
    let made = (|| {
        let (mut at, mut heads) = (from.origin.clone(), vec![]);
        for (head, summary) in steps {
            let files = changed(&dir(id)?, &at, head)?.len();
            heads.push(join(db, new, id, &at, head, summary, files)?);
            at = head.clone();
        }
        Ok(heads)
    })();
    if made.is_err() {
        let _ = close(db, new, true);
    }
    made
}

/// `beside`, at a checkpoint of the other copy.
fn beside_at(db: &mut Connection, id: &str, new: &str, at: &str) -> Result<Space> {
    db.execute("DELETE FROM spaces WHERE id=?", [new])?;
    let _ = wipe(&dir(new)?);
    let from = load(db, id)?;
    room(db, from.project)?;
    let near = dir(id)?;
    let _writer = lock(&near)?;
    copy(
        db,
        new,
        from.project,
        Held::Copy(&near),
        at,
        &from.base,
        None,
    )
}

#[derive(Clone, Copy)]
enum Held<'a> {
    Checkout(&'a Path),
    Copy(&'a Path),
}

impl<'a> Held<'a> {
    fn mount(self, call: Call<'a>) -> Call<'a> {
        match self {
            Self::Checkout(root) => call.source(root),
            Self::Copy(dir) => call.beside(dir),
        }
    }
    fn git(self) -> &'static str {
        match self {
            Self::Checkout(_) => "/source",
            Self::Copy(_) => "/beside",
        }
    }
}

/// A new private copy of one commit, with that commit's files as its origin.
fn copy(
    db: &mut Connection,
    id: &str,
    project: i64,
    from: Held<'_>,
    commit_id: &str,
    base: &str,
    branch: Option<String>,
) -> Result<Space> {
    let dir = dir(id)?;
    let origin = fill(&dir, from, commit_id, base)?;
    let saved = db.execute(
        "INSERT INTO spaces(id,project,base,branch,origin,head,created) VALUES(?,?,?,?,?,?,?)",
        params![id, project, base, branch, origin, origin, now()],
    );
    if let Err(e) = saved {
        let _ = wipe(&dir);
        return Err(e.into());
    }
    load(db, id)
}

/// Another copy of a checkpoint, in a folder of its own, that no ledger knows.
/// An agent changes its files, and `taken` then says what it changed.
pub(super) fn scratch(from: &Path, head: &str, to: &Path) -> Result<String> {
    wipe(to)?;
    fill(to, Held::Copy(from), head, head)
}

/// What a build leaves behind. An agent may run one, and none of it is part
/// of its change.
const LEFTOVERS: &str = "__pycache__/\n*.pyc\n.pytest_cache/\n.mypy_cache/\n.ruff_cache/\nnode_modules/\n/target/\n.DS_Store\n";

/// The edits that lead from a scratch copy's origin to its files as they are
/// now. Nothing in the folder can steer this: its Git directory was out of
/// reach of whoever changed the files.
pub(super) fn taken(dir: &Path, origin: &str) -> Result<Vec<Edit>> {
    unlock(&dir.join("tree"));
    unplant(&dir.join("tree"))?;
    fs::create_dir_all(dir.join("git/info"))?;
    fs::write(dir.join("git/info/exclude"), LEFTOVERS)?;
    let git = |args: &[&str], limit| {
        Call::new(args)
            .space(dir)
            .env(COPY)
            .limit(limit)
            .seconds(120)
            .run()
    };
    git(&["add", "-A", "."], 64 * 1024)?;
    let raw = git(
        &[
            "diff-index",
            "--cached",
            "--raw",
            "-z",
            "--no-renames",
            "--no-abbrev",
            origin,
            "--",
        ],
        1024 * 1024,
    )?;
    let mut parts = raw.split(|c| *c == 0).filter(|i| !i.is_empty());
    let mut edits = vec![];
    while let (Some(meta), Some(path)) = (parts.next(), parts.next()) {
        let (meta, path) = (std::str::from_utf8(meta)?, std::str::from_utf8(path));
        let path = path.map_err(|_| Unfit("It changed a file whose name is not text.".into()))?;
        let fields: Vec<&str> = meta.trim_start_matches(':').split(' ').collect();
        let [old_mode, mode, old, new, status] = fields[..] else {
            return Err("Unsupported Git listing.".into());
        };
        if edits.len() == MAX_EDITS {
            return Err(Unfit(format!("It changed more than {MAX_EDITS} files.")).into());
        }
        if status == "D" {
            edits.push(Edit::Delete { path: path.into() });
            continue;
        }
        if !["100644", "100755"].contains(&mode) {
            return Err(Unfit(format!("It made {path} something other than a file.")).into());
        }
        let text = |id: &str| -> Result<String> {
            let blob = git(&["cat-file", "blob", id], MAX_FILE_BYTES + 1)
                .map_err(|_| Unfit(format!("{path} is too large.")))?;
            Ok(String::from_utf8(blob)
                .map_err(|_| Unfit(format!("It wrote {path}, which is not text.")))?)
        };
        let now = text(new)?;
        let same = old_mode == mode;
        // A large file is given as the passage that changed, so the limits
        // count what was written and not what was there.
        let part = if status == "M" && same && now.len() > 8 * 1024 {
            text(old).ok().and_then(|was| passage(&was, &now))
        } else {
            None
        };
        edits.push(match part {
            Some(part) => Edit::Replace {
                path: path.into(),
                parts: vec![part],
            },
            None => Edit::Write {
                path: path.into(),
                text: now,
                executable: (!same).then_some(mode == "100755"),
            },
        });
    }
    Ok(edits)
}

/// The one passage that turns a text into another, with enough lines around
/// it to occur once. `None` when that saves nothing.
fn passage(was: &str, now: &str) -> Option<Part> {
    let (a, b): (Vec<&str>, Vec<&str>) = (
        was.split_inclusive('\n').collect(),
        now.split_inclusive('\n').collect(),
    );
    let mut first = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let most = a.len().min(b.len()) - first;
    let mut last = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take(most)
        .take_while(|(x, y)| x == y)
        .count();
    loop {
        let find = a[first..a.len() - last].concat();
        let with = b[first..b.len() - last].concat();
        if (find.len() + with.len()) * 2 > now.len() {
            return None;
        }
        if !find.is_empty() && was.match_indices(&find).count() == 1 {
            return Some(Part { find, with });
        }
        if first == 0 && last == 0 {
            return None;
        }
        first = first.saturating_sub(1);
        last = last.saturating_sub(1);
    }
}

/// Fill a new folder with one commit and its files. Returns the commit it
/// starts from.
fn fill(dir: &Path, from: Held<'_>, commit_id: &str, base: &str) -> Result<String> {
    let there = [("GIT_DIR", from.git())];
    let tree = from
        .mount(Call::new(&[
            "rev-parse",
            "--verify",
            &format!("{commit_id}^{{tree}}"),
        ]))
        .env(&there)
        .line()?;
    for part in ["git", "tree", "cache"] {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir.join(part))?;
    }
    let made = (|| -> Result<String> {
        let _writer = lock(dir)?;
        Call::new(&["init", "-q", "--template="])
            .space(dir)
            .env(COPY)
            .run()?;
        // Read the source objects through a throwaway index kept beside the
        // private repository. The source index and worktree are never used.
        let export = [
            ("GIT_DIR", from.git()),
            ("GIT_WORK_TREE", "/tree"),
            ("GIT_INDEX_FILE", "/git/export.index"),
        ];
        from.mount(Call::new(&["read-tree", commit_id]))
            .space(dir)
            .env(&export)
            .seconds(120)
            .run()?;
        from.mount(Call::new(&["checkout-index", "-a"]))
            .space(dir)
            .env(&export)
            .seconds(300)
            .run()?;
        fs::remove_file(dir.join("git/export.index"))?;
        Call::new(&["add", "-A", "-f", "."])
            .space(dir)
            .env(COPY)
            .seconds(300)
            .run()?;
        let copied = Call::new(&["write-tree"]).space(dir).env(COPY).line()?;
        if copied != tree {
            return Err(
                "The copy differs from the commit. Content filters and submodules are not supported yet."
                    .into(),
            );
        }
        let origin = commit(
            &Call::new(&["commit-tree", &tree, "-m", &format!("Base {base}")])
                .space(dir)
                .env(COPY)
                .line()?,
        )?;
        Call::new(&["update-ref", "HEAD", &origin])
            .space(dir)
            .env(COPY)
            .run()?;
        restore(dir, &origin)?;
        Ok(origin)
    })();
    if made.is_err() {
        let _ = wipe(dir);
    }
    made
}

struct Entry {
    mode: String,
    kind: String,
}

/// Current entries for the named paths at a checkpoint. Absent paths are omitted.
fn entries(dir: &Path, head: &str, paths: &[&str]) -> Result<Vec<(String, Entry)>> {
    let mut args = vec!["ls-tree", "-z", head, "--"];
    args.extend_from_slice(paths);
    let out = Call::new(&args)
        .space(dir)
        .env(COPY)
        .limit(1024 * 1024)
        .run()?;
    let mut found = vec![];
    for item in out.split(|c| *c == 0).filter(|i| !i.is_empty()) {
        let text = std::str::from_utf8(item)?;
        let (meta, path) = text.split_once('\t').ok_or("Unsupported Git listing.")?;
        let mut fields = meta.split(' ');
        let (Some(mode), Some(kind)) = (fields.next(), fields.next()) else {
            return Err("Unsupported Git listing.".into());
        };
        found.push((
            path.to_owned(),
            Entry {
                mode: mode.into(),
                kind: kind.into(),
            },
        ));
    }
    Ok(found)
}

/// The exact import stream for one checkpoint. Paths were validated, so none
/// needs quoting. Formation writes the header, author, parent and modes.
fn stream(change: &Change, modes: &[String], at: i64) -> Vec<u8> {
    let mut out = Vec::new();
    let mut put = |s: &str| out.extend_from_slice(s.as_bytes());
    put("commit refs/formation/next\n");
    put(&format!(
        "committer Formation <formation@localhost> {at} +0000\n"
    ));
    put(&format!(
        "data {}\n{}\n",
        change.summary.len(),
        change.summary
    ));
    put(&format!("from {}\n", change.parent));
    for (edit, mode) in change.edits.iter().zip(modes) {
        match edit {
            Edit::Write { path, text, .. } => {
                put(&format!("M {mode} inline {path}\ndata {}\n", text.len()));
                put(text);
                put("\n");
            }
            Edit::Delete { path } => put(&format!("D {path}\n")),
            Edit::Replace { .. } => unreachable!("replacements are resolved first"),
        }
    }
    put("done\n");
    out
}

/// File modes for each edit, after refusing anything that would replace a
/// folder, a link or a nested repository, or delete what is not there.
fn plan(change: &Change, current: &[(String, Entry)]) -> Result<Vec<String>> {
    let find = |path: &str| current.iter().find(|(p, _)| p == path).map(|(_, e)| e);
    let mut modes = vec![];
    for edit in &change.edits {
        let path = edit.path();
        let mut end = 0;
        while let Some(step) = path[end..].find('/') {
            end += step;
            if find(&path[..end]).is_some_and(|e| e.kind != "tree") {
                return Err("A change cannot put a file beneath an existing file.".into());
            }
            end += 1;
        }
        let entry = find(path);
        if entry
            .is_some_and(|e| e.kind != "blob" || !matches!(e.mode.as_str(), "100644" | "100755"))
        {
            return Err("A change can edit regular files only, never folders or links.".into());
        }
        modes.push(match edit {
            Edit::Delete { .. } => {
                if entry.is_none() {
                    return Err("A change cannot delete a file that is not in the copy.".into());
                }
                String::new()
            }
            Edit::Write { executable, .. } => match (executable, entry) {
                (Some(true), _) => "100755".into(),
                (Some(false), _) | (None, None) => "100644".into(),
                (None, Some(e)) => e.mode.clone(),
            },
            Edit::Replace { .. } => {
                return Err("Resolve replacements before planning a change.".into());
            }
        });
    }
    Ok(modes)
}

/// Whole files in place of exact replacements, read at the copy's current
/// checkpoint. A passage that does not fit is the change's own fault.
pub(super) fn resolve(db: &Connection, id: &str, edits: &[Edit]) -> Result<Vec<Edit>> {
    edits
        .iter()
        .map(|edit| {
            let Edit::Replace { path, parts } = edit else {
                return Ok(edit.clone());
            };
            let View::Source { text, .. } = read(db, id, path.clone())
                .map_err(|e| Unfit(format!("{path} cannot be edited in part. {e}")))?
            else {
                return Err("That file could not be read.".into());
            };
            Ok(Edit::Write {
                path: path.clone(),
                text: swap(path, &text, parts).map_err(Unfit)?,
                executable: None,
            })
        })
        .collect()
}

/// A form feed or a mark that turns text direction, which real files hold.
fn held(c: char) -> bool {
    matches!(c, '\u{c}' | '\u{61c}' | '\u{200e}' | '\u{200f}')
        || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// The change with what `resolve` makes of its edits. What it asks to write is
/// checked first. The size limits then hold for what it comes to, but what a
/// file already held is not refused as the change's own.
pub(super) fn whole(
    change: &Change,
    resolve: impl FnOnce(&[Edit]) -> Result<Vec<Edit>>,
) -> Result<Change> {
    validate_change(change).map_err(|e| Unfit(e.to_string()))?;
    let made = Change {
        edits: resolve(&change.edits)?,
        ..change.clone()
    };
    // Replacements can grow a file or the change past its limit.
    let mut measured = made.clone();
    for edit in &mut measured.edits {
        if let Edit::Write { text, .. } = edit {
            // As many bytes as before, so the limits still count them all.
            let mut plain = String::with_capacity(text.len());
            for c in text.chars() {
                if held(c) {
                    plain.extend(std::iter::repeat_n('?', c.len_utf8()));
                } else {
                    plain.push(c);
                }
            }
            *text = plain;
        }
    }
    validate_change(&measured).map_err(|e| Unfit(e.to_string()))?;
    Ok(made)
}

pub(super) fn apply(db: &mut Connection, id: &str, change: &Change) -> Result<(Space, Mark)> {
    // The record names the change as it was asked for.
    let asked = change;
    let made = whole(asked, |edits| {
        if asked.parent != load(db, id)?.head {
            return Err(STALE.into());
        }
        resolve(db, id, edits)
    })?;
    let change = &made;
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    if change.parent != space.head {
        return Err(STALE.into());
    }
    restore(&dir, &space.head)?;
    let mut wanted: Vec<&str> = vec![];
    for edit in &change.edits {
        let path = edit.path();
        wanted.push(path);
        wanted.extend(path.match_indices('/').map(|(i, _)| &path[..i]));
    }
    wanted.sort_unstable();
    wanted.dedup();
    let modes =
        plan(change, &entries(&dir, &space.head, &wanted)?).map_err(|e| Unfit(e.to_string()))?;
    let at = now();
    let import = stream(change, &modes, at);
    Call::new(&["fast-import", "--quiet", "--force", "--done"])
        .space(&dir)
        .env(COPY)
        .input(&import)
        .seconds(120)
        .run()
        .map_err(|_| Unfit("Git refused this change. Check the file paths.".into()))?;
    let names = String::from_utf8(
        Call::new(&[
            "rev-parse",
            "refs/formation/next^{commit}",
            "refs/formation/next^{tree}",
            &format!("{}^{{tree}}", space.head),
            "refs/formation/next^",
        ])
        .space(&dir)
        .env(COPY)
        .run()?,
    )?;
    let names: Vec<_> = names.lines().collect();
    let [next, tree, before, parent] = names[..] else {
        return Err("Git returned an unexpected checkpoint.".into());
    };
    let next = commit(next)?;
    if parent != space.head {
        return Err("Git returned an unexpected checkpoint.".into());
    }
    if tree == before {
        return Err(Unfit("This change leaves every file as it was.".into()).into());
    }
    // The ledger moves first. A crash before the tree is updated is repaired
    // by the restore that begins the next operation.
    let digest = snapshot::hash(&serde_json::to_vec(asked)?);
    let mark = advance(
        db,
        &space,
        &next,
        &change.summary,
        change.edits.len(),
        digest,
        at,
    )?;
    restore(&dir, &next)?;
    Ok((load(db, id)?, mark))
}

/// Move a copy's ledger to a new checkpoint made on top of its current one.
fn advance(
    db: &mut Connection,
    space: &Space,
    next: &str,
    summary: &str,
    files: usize,
    digest: String,
    at: i64,
) -> Result<Mark> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if tx.execute(
        "UPDATE spaces SET head=? WHERE id=? AND head=?",
        params![next, space.id, space.head],
    )? != 1
    {
        return Err(STALE.into());
    }
    let seq: i64 = tx.query_row(
        "SELECT coalesce(max(seq),0)+1 FROM marks WHERE space=?",
        [&space.id],
        |r| r.get(0),
    )?;
    let mark = Mark {
        seq,
        kind: MarkKind::Change,
        checkpoint: next.to_owned(),
        parent: space.head.clone(),
        summary: summary.to_owned(),
        files,
        change: digest,
        at,
    };
    tx.execute(
        "INSERT INTO marks(space,seq,kind,checkpoint,parent,summary,files,change,at)
         VALUES(?,?,'change',?,?,?,?,?,?)",
        params![
            space.id,
            seq,
            mark.checkpoint,
            mark.parent,
            mark.summary,
            mark.files as i64,
            mark.change,
            at
        ],
    )?;
    tx.commit()?;
    Ok(mark)
}

/// Take over what another copy did since it was opened beside this one, as
/// one checkpoint. Both must still agree on where it began. Repeating this
/// after a lost worker changes nothing.
pub(super) fn join(
    db: &mut Connection,
    id: &str,
    other: &str,
    since: &str,
    head: &str,
    summary: &str,
    files: usize,
) -> Result<String> {
    let (dir, near) = (dir(id)?, dir(other)?);
    let _writer = lock(&dir)?;
    let _reader = lock(&near)?;
    let space = load(db, id)?;
    let tree = |dir: &Path, at: &str| {
        Call::new(&["rev-parse", "--verify", &format!("{at}^{{tree}}")])
            .space(dir)
            .env(COPY)
            .line()
    };
    let (have, want) = (tree(&dir, &space.head)?, tree(&near, head)?);
    if have == want {
        restore(&dir, &space.head)?;
        return Ok(space.head);
    }
    if tree(&near, since)? != have {
        return Err("This part was not made on top of the parts before it.".into());
    }
    let borrow = [
        ("GIT_DIR", "/git"),
        ("GIT_WORK_TREE", "/tree"),
        ("GIT_ALTERNATE_OBJECT_DIRECTORIES", "/beside/objects"),
    ];
    let next = commit(
        &Call::new(&["commit-tree", &want, "-p", &space.head, "-F", "-"])
            .space(&dir)
            .beside(&near)
            .env(&borrow)
            .input(summary.as_bytes())
            .line()?,
    )?;
    let pack = Call::new(&[
        "pack-objects",
        "--stdout",
        "--revs",
        "-q",
        "--no-reuse-delta",
    ])
    .space(&dir)
    .beside(&near)
    .env(&borrow)
    .input(format!("{next}\n^{}\n", space.head).as_bytes())
    .limit(64 * 1024 * 1024)
    .seconds(120)
    .run()?;
    Call::new(&["unpack-objects", "-q", "--strict"])
        .space(&dir)
        .env(COPY)
        .input(&pack)
        .seconds(120)
        .run()?;
    let digest = snapshot::hash(want.as_bytes());
    advance(db, &space, &next, summary, files, digest, now())?;
    restore(&dir, &next)?;
    Ok(next)
}

/// The most one copy may send to or take from another computer at a time.
pub(super) const MAX_PACK: usize = 256 * 1024 * 1024;

/// Which of these commits a copy holds. None when the copy cannot be read.
pub(super) fn holds(dir: &Path, commits: &[String]) -> Vec<String> {
    let mut asked = String::new();
    for c in commits.iter().filter(|c| hex(c, &[40, 64])) {
        asked.push_str(&format!("{c}^{{commit}}\n"));
    }
    if asked.is_empty() || !dir.join("git/HEAD").exists() {
        return vec![];
    }
    let out = Call::new(&["cat-file", "--batch-check"])
        .space(dir)
        .env(COPY)
        .input(asked.as_bytes())
        .limit(4 * 1024 * 1024)
        .run()
        .unwrap_or_default();
    String::from_utf8_lossy(&out)
        .lines()
        .filter_map(|l| l.split_once(" commit "))
        .map(|(c, _)| c.to_owned())
        .filter(|c| commits.contains(c))
        .collect()
}

/// Everything these commits need beyond the ones the other side has.
pub(super) fn bundle(dir: &Path, want: &[String], have: &[String]) -> Result<Vec<u8>> {
    let mut list = String::new();
    for c in want {
        list.push_str(&format!("{}\n", commit(c)?));
    }
    for c in have {
        list.push_str(&format!("^{}\n", commit(c)?));
    }
    Call::new(&["pack-objects", "--stdout", "--revs", "-q"])
        .space(dir)
        .env(COPY)
        .input(list.as_bytes())
        .limit(MAX_PACK)
        .seconds(300)
        .run()
        .map_err(|_| "This copy is larger than 256 MiB, or could not be read.".into())
}

/// Take commits from another computer into a copy, which is made if it is not
/// there. Git checks each object against its own name. The copy then stands
/// at `head`. The caller holds the lock.
pub(super) fn receive(dir: &Path, head: &str, pack: &[u8]) -> Result<()> {
    for part in ["git", "tree", "cache"] {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir.join(part))?;
    }
    if !dir.join("git/HEAD").exists() {
        Call::new(&["init", "-q", "--template="])
            .space(dir)
            .env(COPY)
            .run()?;
    }
    if !pack.is_empty() {
        Call::new(&["index-pack", "--stdin", "--strict"])
            .space(dir)
            .env(COPY)
            .input(pack)
            .seconds(300)
            .run()
            .map_err(|_| "What arrived is not a whole set of files.")?;
    }
    if holds(dir, &[head.to_owned()]).is_empty() {
        return Err("The files of that checkpoint did not arrive.".into());
    }
    restore(dir, head)
}

/// One change in a row of them, between two checkpoints.
pub(super) struct Step {
    pub number: u32,
    pub from: String,
    pub to: String,
    pub summary: String,
    pub keep: bool,
}

/// Make one step again on top of another checkpoint. When both change the same
/// lines, name the first such file.
fn again(dir: &Path, step: &Step, on: &str) -> Result<std::result::Result<String, String>> {
    let base = format!("--merge-base={}", step.from);
    let args = [
        "merge-tree",
        "--write-tree",
        "--no-messages",
        "-z",
        &base,
        on,
        &step.to,
    ];
    let (clean, out) = Call::new(&args)
        .space(dir)
        .env(COPY)
        .limit(1024 * 1024)
        .status()?;
    let mut fields = out.split(|c| *c == 0).filter(|f| !f.is_empty());
    let tree = commit(std::str::from_utf8(fields.next().unwrap_or_default())?.trim())?;
    let mut import = format!(
        "commit refs/formation/next\ncommitter Formation <formation@localhost> {} +0000\ndata {}\n{}\nfrom {on}\nM 040000 {tree} \"\"\n",
        now(),
        step.summary.len(),
        step.summary
    )
    .into_bytes();
    if !clean {
        // Git names the old, our and their side of each file it could not join.
        let mut files: Vec<(&str, Vec<[&str; 3]>)> = vec![];
        for field in fields {
            let text = std::str::from_utf8(field)?;
            let (meta, path) = text.split_once('\t').ok_or("Unsupported Git listing.")?;
            let side: Vec<_> = meta.split(' ').collect();
            let [mode, blob, stage] = side[..] else {
                return Err("Unsupported Git listing.".into());
            };
            match files.last_mut().filter(|(p, _)| *p == path) {
                Some((_, sides)) => sides.push([mode, blob, stage]),
                None => files.push((path, vec![[mode, blob, stage]])),
            }
        }
        if files.is_empty() {
            return Ok(Err(String::new()));
        }
        for (path, sides) in files {
            let [
                [mode, old, "1"],
                [ours_mode, ours, "2"],
                [theirs_mode, theirs, "3"],
            ] = sides[..]
            else {
                return Ok(Err(path.to_owned()));
            };
            if mode != ours_mode || mode != theirs_mode || !matches!(mode, "100644" | "100755") {
                return Ok(Err(path.to_owned()));
            }
            let Some(text) = woven(dir, old, ours, theirs)? else {
                return Ok(Err(path.to_owned()));
            };
            import.extend(format!("M {mode} inline {path}\ndata {}\n{text}\n", text.len()).bytes());
        }
    }
    import.extend(b"done\n");
    Call::new(&["fast-import", "--quiet", "--force", "--done"])
        .space(dir)
        .env(COPY)
        .input(&import)
        .seconds(120)
        .run()?;
    let next = Call::new(&["rev-parse", "refs/formation/next^{commit}"])
        .space(dir)
        .env(COPY)
        .line()?;
    Ok(Ok(commit(&next)?))
}

/// One file with both changes, line by line.
fn woven(dir: &Path, old: &str, ours: &str, theirs: &str) -> Result<Option<String>> {
    let text = |blob: &str| -> Result<Option<Vec<String>>> {
        let bytes = Call::new(&["cat-file", "blob", blob])
            .space(dir)
            .env(COPY)
            .limit(2 * 1024 * 1024)
            .run()?;
        Ok(String::from_utf8(bytes).ok().map(|t| weave::lines(&t)))
    };
    let (Some(base), Some(mine), Some(other)) = (text(old)?, text(ours)?, text(theirs)?) else {
        return Ok(None);
    };
    let change = |blob: &str, new: &[String]| -> Result<Option<Vec<weave::Hunk>>> {
        let args = [
            "diff",
            "-U0",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            old,
            blob,
        ];
        let out = Call::new(&args)
            .space(dir)
            .env(COPY)
            .limit(8 * 1024 * 1024)
            .run()?;
        Ok(weave::hunks(&String::from_utf8_lossy(&out), new))
    };
    let (Some(mine), Some(other)) = (change(ours, &mine)?, change(theirs, &other)?) else {
        return Ok(None);
    };
    Ok(weave::weave(&base, &mine, &other))
}

/// Make the kept steps again without the others, each on top of the last, and
/// move the copy there. If two of them change the same lines, nothing moves.
/// Returns the new checkpoint of each kept step.
pub(super) fn without(db: &mut Connection, id: &str, steps: &[Step]) -> Result<Vec<String>> {
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    let mut at = steps
        .first()
        .ok_or("Nothing to put together.")?
        .from
        .clone();
    let (mut made, mut dropped) = (vec![], vec![]);
    for step in steps {
        if !step.keep {
            dropped.push(step.number.to_string());
            continue;
        }
        if dropped.is_empty() {
            at = step.to.clone();
            made.push((at.clone(), step.summary.clone()));
            continue;
        }
        at = match again(&dir, step, &at)? {
            Ok(next) => next,
            Err(_) => {
                return Err(format!(
                    "Improvement {} changes the same lines as improvement {}, which came before it. Leave out both or neither. The finished work is as it was.",
                    step.number,
                    dropped.join(" or ")
                )
                .into());
            }
        };
        made.push((at.clone(), step.summary.clone()));
    }
    put(db, &space, &made)?;
    restore(&dir, &at)?;
    Ok(made.into_iter().map(|(head, _)| head).collect())
}

/// Record these checkpoints one after another and point the copy at the last.
fn put(db: &mut Connection, space: &Space, made: &[(String, String)]) -> Result<()> {
    let id = &space.id;
    let at = made.last().map_or(&space.head, |(head, _)| head);
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if tx.execute(
        "UPDATE spaces SET head=? WHERE id=? AND head=?",
        params![at, id, space.head],
    )? != 1
    {
        return Err(STALE.into());
    }
    let mut parent = space.head.clone();
    for (checkpoint, summary) in made {
        tx.execute(
            "INSERT INTO marks(space,seq,kind,checkpoint,parent,summary,files,change,at)
             SELECT ?1,coalesce(max(seq),0)+1,'change',?2,?3,?4,0,'',?5 FROM marks WHERE space=?1",
            params![id, checkpoint, parent, summary, now()],
        )?;
        parent = checkpoint.clone();
    }
    tx.commit()?;
    Ok(())
}

/// What making a finished change again on a newer commit came to.
pub(super) enum Moved {
    /// The new copy, still at that commit, and each step as it is there. A
    /// step whose change that commit already holds has none.
    Ready(Space, Vec<Option<String>>),
    /// The newer commit changes the same place, in this file when it is known.
    Clash(String),
    /// The checkout is still at the commit the change started from.
    Still,
}

/// Open a copy of the checkout's commit and make another copy's steps again
/// there, without standing on them yet, so the checks can first run on that
/// commit alone.
pub(super) fn onto(db: &mut Connection, other: &str, steps: &[(String, String)]) -> Result<Moved> {
    let from = load(db, other)?;
    let new = open(db, from.project, None)?;
    let made = (|| {
        if new.base == from.base {
            return Ok(Moved::Still);
        }
        let (dir, near) = (dir(&new.id)?, dir(other)?);
        let _writer = lock(&dir)?;
        let last = steps.last().ok_or("Nothing to bring over.")?;
        let pack = {
            let _reader = lock(&near)?;
            bundle(&near, std::slice::from_ref(&last.0), &[])?
        };
        Call::new(&["index-pack", "--stdin", "--strict"])
            .space(&dir)
            .env(COPY)
            .input(&pack)
            .seconds(300)
            .run()?;
        let tree = |at: &str| {
            Call::new(&["rev-parse", "--verify", &format!("{at}^{{tree}}")])
                .space(&dir)
                .env(COPY)
                .line()
        };
        let (mut before, mut at) = (from.origin.clone(), new.head.clone());
        let mut heads = vec![];
        for (i, (to, summary)) in steps.iter().enumerate() {
            let step = Step {
                number: i as u32 + 1,
                from: std::mem::replace(&mut before, to.clone()),
                to: to.clone(),
                summary: summary.clone(),
                keep: true,
            };
            let next = match again(&dir, &step, &at)? {
                Ok(next) => next,
                Err(file) => return Ok(Moved::Clash(file)),
            };
            if tree(&next)? == tree(&at)? {
                heads.push(None);
            } else {
                heads.push(Some(next.clone()));
                at = next;
            }
        }
        Ok(Moved::Ready(new.clone(), heads))
    })();
    if !matches!(made, Ok(Moved::Ready(..))) {
        let _ = close(db, &new.id, true);
    }
    made
}

/// Stand on steps that `onto` made. Repeating this after a lost worker
/// changes nothing.
pub(super) fn stand(db: &mut Connection, id: &str, made: &[(String, String)]) -> Result<()> {
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    let (at, _) = made.last().ok_or("Nothing to bring over.")?;
    if space.head != *at {
        put(db, &space, made)?;
    }
    restore(&dir, at)
}

pub(super) fn rollback(db: &mut Connection, id: &str, checkpoint: &str) -> Result<Space> {
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    let known = checkpoint == space.origin
        || db
            .prepare("SELECT 1 FROM marks WHERE space=? AND checkpoint=?")?
            .exists(params![id, checkpoint])?;
    if !known {
        return Err("That checkpoint does not belong to this private copy.".into());
    }
    if checkpoint != space.head {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute(
            "UPDATE spaces SET head=? WHERE id=? AND head=?",
            params![checkpoint, id, space.head],
        )? != 1
        {
            return Err(STALE.into());
        }
        tx.execute(
            "INSERT INTO marks(space,seq,kind,checkpoint,parent,summary,files,change,at)
             SELECT ?1,coalesce(max(seq),0)+1,'rollback',?2,?3,'Returned to an earlier checkpoint',0,'',?4
             FROM marks WHERE space=?1",
            params![id, checkpoint, space.head, now()],
        )?;
        tx.commit()?;
    }
    // Returning to the current checkpoint still discards stray files.
    restore(&dir, checkpoint)?;
    load(db, id)
}

/// A diff as text. One that is not UTF-8 is the change's own fault.
pub(super) fn diff_text(bytes: Vec<u8>) -> Result<String> {
    const BINARY: &str = "This copy changes text that is not UTF-8. Its patch cannot be shown.";
    String::from_utf8(bytes).map_err(|_| Unfit(BINARY.into()).into())
}

pub(super) fn patch(db: &Connection, id: &str) -> Result<View> {
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    let files = changed(&dir, &space.origin, &space.head)?;
    let bytes = difference(&dir, &space.origin, &space.head)?;
    let sha256 = snapshot::hash(&bytes);
    let patch = diff_text(bytes)?;
    Ok(View::Patch {
        space: space.id,
        base: space.base,
        head: space.head,
        files,
        patch,
        sha256,
    })
}

/// The files that differ between two checkpoints of one copy.
fn changed(dir: &Path, from: &str, to: &str) -> Result<Vec<Touched>> {
    let names = Call::new(&["diff", "--name-status", "-z", "--no-renames", from, to])
        .space(dir)
        .env(COPY)
        .limit(1024 * 1024)
        .run()?;
    let mut parts = names.split(|c| *c == 0).filter(|i| !i.is_empty());
    let mut files = vec![];
    while let (Some(status), Some(path)) = (parts.next(), parts.next()) {
        files.push(Touched {
            status: std::str::from_utf8(status)?.into(),
            path: std::str::from_utf8(path)?.into(),
        });
    }
    Ok(files)
}

/// The paths that differ, and whether each was there before.
pub(super) fn touched(
    db: &Connection,
    id: &str,
    from: &str,
    to: &str,
) -> Result<Vec<(String, bool)>> {
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    load(db, id)?;
    let files = changed(&dir, from, to)?.into_iter();
    Ok(files.map(|f| (f.path, f.status != "A")).collect())
}

/// The patch between two checkpoints of one copy.
fn difference(dir: &Path, from: &str, to: &str) -> Result<Vec<u8>> {
    Call::new(&[
        "diff",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "--full-index",
        "--binary",
        from,
        to,
    ])
    .space(dir)
    .env(COPY)
    .limit(MAX_PATCH_BYTES)
    .seconds(60)
    .run()
}

/// Refuse a checkpoint that this copy never had.
fn own(db: &Connection, space: &Space, checkpoint: &str) -> Result<()> {
    if checkpoint == space.origin
        || db
            .prepare("SELECT 1 FROM marks WHERE space=? AND checkpoint=?")?
            .exists(params![space.id, checkpoint])?
    {
        return Ok(());
    }
    Err("That checkpoint does not belong to this private copy.".into())
}

/// The change between two of a copy's checkpoints. It reads saved objects and
/// never the tree, so it does not wait for a check that is running there.
pub(super) fn between(db: &Connection, id: &str, from: &str, to: &str) -> Result<View> {
    let dir = dir(id)?;
    let space = load(db, id)?;
    own(db, &space, from)?;
    own(db, &space, to)?;
    let bytes = difference(&dir, from, to)?;
    Ok(View::Patch {
        space: space.id,
        base: space.base,
        head: to.to_owned(),
        files: changed(&dir, from, to)?,
        sha256: snapshot::hash(&bytes),
        patch: diff_text(bytes)?,
    })
}

/// The files that differ from the starting commit, without waiting either.
pub(super) fn differing(space: &Space) -> Result<Vec<Touched>> {
    changed(&dir(&space.id)?, &space.origin, &space.head)
}

/// Lines that hold a text or match a pattern, as `path:line: text`, and
/// whether there were more than are given.
pub(super) fn search(
    db: &Connection,
    id: &str,
    what: &str,
    pattern: bool,
    folder: &str,
) -> Result<(Vec<String>, bool)> {
    const MOST: usize = 200;
    valid_folder(folder)?;
    if what.is_empty() || what.len() > 500 || what.chars().any(|c| hidden(c) && c != '\t') {
        return Err("Search for one line of up to 500 characters.".into());
    }
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    let how = if pattern { "-E" } else { "-F" };
    let mut args = vec![
        "grep",
        "-n",
        "-I",
        "-z",
        "-m",
        "50",
        how,
        "-e",
        what,
        &space.head,
    ];
    if !folder.is_empty() {
        args.extend(["--", folder]);
    }
    let (found, out) = Call::new(&args)
        .space(&dir)
        .env(COPY)
        .limit(8 * 1024 * 1024)
        .status()
        .map_err(|_| "That search took too long or found too much. Narrow it.")?;
    if !found {
        return Ok((vec![], false));
    }
    let text = String::from_utf8_lossy(&out);
    let mut lines = text.split('\n').filter_map(|line| {
        let mut fields = line.splitn(3, '\0');
        let path = fields.next()?.split_once(':')?.1;
        let (at, said) = (fields.next()?, fields.next()?);
        let said: String = said.chars().take(300).collect();
        valid_path(path).ok()?;
        Some(format!("{path}:{at}: {said}"))
    });
    let first: Vec<_> = lines.by_ref().take(MOST).collect();
    Ok((first, lines.next().is_some()))
}

/// When a copy reached a checkpoint last.
pub(super) fn reached(db: &Connection, space: &Space) -> Result<i64> {
    Ok(db.query_row(
        "SELECT coalesce(max(at),?) FROM marks WHERE space=? AND checkpoint=? AND kind='change'",
        params![space.created, space.id, space.head],
        |r| r.get(0),
    )?)
}

/// What a copy holds now that it did not hold at one of its checkpoints.
pub(super) fn since(db: &Connection, id: &str, checkpoint: &str) -> Result<String> {
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let head = load(db, id)?.head;
    diff_text(difference(&dir, checkpoint, &head)?)
}

/// One commit of a delivered branch: a checkpoint, what it says and its date.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Commit {
    pub head: String,
    pub message: String,
    pub at: i64,
}

/// Make the commits of a branch in the private copy, oldest first, on top of
/// the commit it started from. The linked repository is only read. The dates
/// come from the run, so repeating this names the same commits.
pub(super) fn build(db: &Connection, id: &str, commits: &[Commit]) -> Result<Vec<String>> {
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    line_up(&dir, &root(db, space.project)?, &space.base, commits)
}

/// The linked checkout of a project.
pub(super) fn root(db: &Connection, project: i64) -> Result<PathBuf> {
    let root: String = db.query_row("SELECT root FROM links WHERE project=?", [project], |r| {
        r.get(0)
    })?;
    Ok(root.into())
}

// The copy borrows the source's objects for these commands only.
const BORROW: [(&str, &str); 3] = [
    ("GIT_DIR", "/git"),
    ("GIT_WORK_TREE", "/tree"),
    ("GIT_ALTERNATE_OBJECT_DIRECTORIES", "/source/objects"),
];

fn line_up(dir: &Path, root: &Path, base: &str, commits: &[Commit]) -> Result<Vec<String>> {
    let mut made: Vec<String> = vec![];
    for Commit { head, message, at } in commits {
        let date = format!("{at} +0000");
        let dated = [
            BORROW[0],
            BORROW[1],
            BORROW[2],
            ("GIT_AUTHOR_DATE", date.as_str()),
            ("GIT_COMMITTER_DATE", date.as_str()),
        ];
        let tree = Call::new(&["rev-parse", "--verify", &format!("{head}^{{tree}}")])
            .space(dir)
            .env(COPY)
            .line()?;
        let parent = made.last().map_or(base, String::as_str);
        let next = commit(
            &Call::new(&["commit-tree", &tree, "-p", parent, "-F", "-"])
                .source(root)
                .space(dir)
                .env(&dated)
                .input(message.as_bytes())
                .line()
                .map_err(
                    |_| "The linked repository no longer holds the commit this run started from.",
                )?,
        )?;
        made.push(next);
    }
    Ok(made)
}

/// Add one new branch to the linked repository, with one commit for each
/// checkpoint and message, on top of the commit this copy started from.
/// Nothing that exists there is changed. Repeating this finds the branch in
/// place.
pub(super) fn deliver(
    db: &Connection,
    id: &str,
    commits: &[Commit],
    branch: &str,
) -> Result<String> {
    const LARGE: &str = "The linked repository did not take this change. Export the patch instead.";
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    let root = root(db, space.project)?;
    let wanted = format!("refs/heads/{branch}");
    let made = line_up(&dir, &root, &space.base, commits)?
        .pop()
        .unwrap_or_else(|| space.base.clone());
    let (there, at) = Call::new(&["rev-parse", "--verify", "-q", &wanted])
        .source(&root)
        .env(SOURCE)
        .status()?;
    if there {
        return if String::from_utf8_lossy(&at).trim() == made {
            Ok(made)
        } else {
            Err("The linked repository already has a branch with that name. Choose another.".into())
        };
    }
    let pack = Call::new(&[
        "pack-objects",
        "--stdout",
        "--revs",
        "-q",
        "--no-reuse-delta",
    ])
    .source(&root)
    .space(&dir)
    .env(&BORROW)
    .input(format!("{made}\n^{}\n", space.base).as_bytes())
    .limit(64 * 1024 * 1024)
    .seconds(120)
    .run()
    .map_err(|_| LARGE)?;
    Call::new(&["unpack-objects", "-q", "--strict"])
        .source(&root)
        .adding()
        .env(SOURCE)
        .input(&pack)
        .seconds(120)
        .run()
        .map_err(|_| LARGE)?;
    // An all-zero old value makes Git refuse a branch that appeared since.
    let none = "0".repeat(made.len());
    Call::new(&["update-ref", "--no-deref", &wanted, &made, &none])
        .source(&root)
        .adding()
        .env(SOURCE)
        .run()
        .map_err(|_| "Git refused that branch. Choose another name.")?;
    let now = Call::new(&["rev-parse", "--verify", &format!("{wanted}^{{commit}}")])
        .source(&root)
        .env(SOURCE)
        .line()?;
    if now != made {
        return Err("The new branch could not be confirmed. Look at it before you use it.".into());
    }
    Ok(made)
}

/// Whether the linked checkout's current commit holds this one.
pub(super) fn holding(db: &Connection, project: i64, commit: &str) -> bool {
    let root = db.query_row("SELECT root FROM links WHERE project=?", [project], |r| {
        r.get::<_, String>(0)
    });
    root.is_ok_and(|root| {
        let asked = Call::new(&["merge-base", "--is-ancestor", commit, "HEAD"])
            .source(Path::new(&root))
            .env(SOURCE)
            .status();
        asked.is_ok_and(|(held, _)| held)
    })
}

/// Remove a delivered branch while it still points at `commit`. False when it
/// is already gone.
pub(super) fn undeliver(db: &Connection, id: &str, branch: &str, commit: &str) -> Result<bool> {
    let space = load(db, id)?;
    let root: String = db.query_row(
        "SELECT root FROM links WHERE project=?",
        [space.project],
        |r| r.get(0),
    )?;
    let root = PathBuf::from(root);
    let name = format!("refs/heads/{branch}");
    let read = || -> Result<Option<String>> {
        let (there, at) = Call::new(&["rev-parse", "--verify", "-q", &name])
            .source(&root)
            .env(SOURCE)
            .status()?;
        Ok(there.then(|| String::from_utf8_lossy(&at).trim().to_owned()))
    };
    match read()? {
        // An unreadable repository must not look like a missing branch.
        None => {
            Call::new(&["rev-parse", "--verify", "HEAD^{commit}"])
                .source(&root)
                .env(SOURCE)
                .run()
                .map_err(|_| "The linked repository could not be read.")?;
            return Ok(false);
        }
        Some(at) if at != commit => {
            return Err("That branch has moved since Formation made it, so it was left alone. Remove it yourself if you no longer want it.".into());
        }
        Some(_) => {}
    }
    if in_use(&root.join(".git"), &name)? {
        return Err(
            "A worktree is on that branch. Switch it to another branch first. Nothing was removed."
                .into(),
        );
    }
    // Git compares the old commit as it removes the branch, so one that moves
    // in between is refused and never lost.
    Call::new(&["update-ref", "--no-deref", "-d", &name, commit])
        .source(&root)
        .adding()
        .env(SOURCE)
        .run()
        .map_err(|_| "Git did not remove that branch. It may have moved or been packed. Nothing was removed. You can use git branch -D.")?;
    if read()?.is_some() {
        return Err("The branch is still there. Look at it before you use it.".into());
    }
    Ok(true)
}

/// Whether the checkout or one of its worktrees is on a branch, or is in the
/// middle of rebasing or bisecting it.
pub(super) fn in_use(git: &Path, name: &str) -> Result<bool> {
    let mut places = vec![git.to_path_buf()];
    match std::fs::read_dir(git.join("worktrees")) {
        Ok(all) => {
            for entry in all {
                places.push(entry?.path());
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    // A bisect records the branch it started from by its short name.
    let short = name.strip_prefix("refs/heads/");
    for place in places {
        for file in [
            "HEAD",
            "rebase-merge/head-name",
            "rebase-apply/head-name",
            "BISECT_START",
        ] {
            match std::fs::read(place.join(file)) {
                Ok(text) => {
                    let text = String::from_utf8_lossy(&text);
                    let text = text.trim();
                    let found = if file == "BISECT_START" {
                        Some(text) == short
                    } else {
                        text.strip_prefix("ref:").map_or(text, str::trim) == name
                    };
                    if found {
                        return Ok(true);
                    }
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                    ) => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
    Ok(false)
}

pub(super) fn files(db: &Connection, id: &str, folder: String, page: u32) -> Result<View> {
    valid_folder(&folder)?;
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    let object = if folder.is_empty() {
        space.head.clone()
    } else {
        format!("{}:{folder}", space.head)
    };
    let out = Call::new(&["ls-tree", "-z", &object])
        .space(&dir)
        .env(COPY)
        .limit(4 * 1024 * 1024)
        .run()
        .map_err(|_| "That folder is not in the copy.")?;
    let mut names = vec![];
    for item in out.split(|c| *c == 0).filter(|i| !i.is_empty()) {
        let Ok(text) = std::str::from_utf8(item) else {
            continue;
        };
        let (meta, name) = text.split_once('\t').ok_or("Unsupported Git listing.")?;
        names.push(if meta.contains(" tree ") {
            format!("{name}/")
        } else {
            name.to_owned()
        });
    }
    let total = names.len();
    let start = (page as usize).saturating_mul(PAGE).min(total);
    Ok(View::Files {
        space: space.id,
        checkpoint: space.head,
        folder,
        page,
        total,
        names: names[start..(start + PAGE).min(total)].to_vec(),
    })
}

/// Every file name at the current checkpoint, up to the inventory limit, and
/// how many there are in all. Names that are not plain paths are left out.
pub(super) fn inventory(db: &Connection, id: &str) -> Result<(Vec<String>, usize)> {
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    let out = Call::new(&["ls-tree", "-r", "-z", "--name-only", &space.head])
        .space(&dir)
        .env(COPY)
        .limit(8 * 1024 * 1024)
        .run()
        .map_err(|_| "This copy has too many files to list.")?;
    let mut names = vec![];
    let mut total = 0;
    for item in out.split(|c| *c == 0).filter(|i| !i.is_empty()) {
        total += 1;
        if names.len() < MAX_INVENTORY
            && let Ok(name) = std::str::from_utf8(item)
            && valid_path(name).is_ok()
        {
            names.push(name.to_owned());
        }
    }
    Ok((names, total))
}

/// Open tasks and skipped tests the project's own files mark, as
/// `path:line: text`. Few enough for one request.
pub(super) fn signs(db: &Connection, id: &str) -> Result<Vec<String>> {
    const MARKS: &str = r"\b(TODO|FIXME|HACK|XXX)\b|#\[ignore|mark\.(skip|xfail)|@unittest\.skip|\bt\.Skip\(|\b(it|test|describe)\.(skip|todo)\(";
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    let (found, out) = Call::new(&["grep", "-n", "-I", "-z", "-E", "-e", MARKS, &space.head])
        .space(&dir)
        .env(COPY)
        .limit(4 * 1024 * 1024)
        .status()?;
    // No match is a refusal too, and neither is a reason to stop a run.
    if !found {
        return Ok(vec![]);
    }
    let text = String::from_utf8_lossy(&out);
    Ok(text
        .lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\0');
            let path = fields.next()?.split_once(':')?.1;
            let (at, said) = (fields.next()?, fields.next()?);
            let said: String = said
                .trim()
                .chars()
                .filter(|c| !hidden(*c))
                .take(160)
                .collect();
            valid_path(path).ok()?;
            Some(format!("{path}:{at}: {said}"))
        })
        .take(60)
        .collect())
}

pub(super) const ABSENT: &str = "That file is not in the copy or is larger than 1 MiB.";
pub(super) const NOT_TEXT: &str = "That file is not UTF-8 text.";

pub(super) fn read(db: &Connection, id: &str, path: String) -> Result<View> {
    valid_path(&path)?;
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    let bytes = Call::new(&["cat-file", "blob", &format!("{}:{path}", space.head)])
        .space(&dir)
        .env(COPY)
        .limit(MAX_FILE_BYTES)
        .run()
        .map_err(|_| ABSENT)?;
    let sha256 = snapshot::hash(&bytes);
    let text = String::from_utf8(bytes).map_err(|_| NOT_TEXT)?;
    Ok(View::Source {
        space: space.id,
        checkpoint: space.head,
        path,
        text,
        sha256,
    })
}

pub(super) fn close(db: &mut Connection, id: &str, confirmed: bool) -> Result<()> {
    if !confirmed {
        return Err("Confirm removal of this private copy and its checkpoints.".into());
    }
    let dir = dir(id)?;
    load(db, id)?;
    {
        let _writer = lock(&dir)?;
        super::remote::outdated(db, id)?;
        db.execute("DELETE FROM spaces WHERE id=?", [id])?;
    }
    wipe(&dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, mode: &str, kind: &str) -> (String, Entry) {
        (
            path.into(),
            Entry {
                mode: mode.into(),
                kind: kind.into(),
            },
        )
    }

    fn change(edits: Vec<Edit>) -> Change {
        Change {
            schema: CHANGE_SCHEMA.into(),
            parent: "b".repeat(40),
            summary: "Fix the parser".into(),
            edits,
        }
    }

    fn write(path: &str, executable: Option<bool>) -> Edit {
        Edit::Write {
            path: path.into(),
            text: "new\n".into(),
            executable,
        }
    }

    #[test]
    fn modes_follow_the_existing_file_unless_stated() {
        let current = [
            entry("src", "040000", "tree"),
            entry("src/run.sh", "100755", "blob"),
            entry("src/lib.rs", "100644", "blob"),
        ];
        let c = change(vec![
            write("src/run.sh", None),
            write("src/lib.rs", Some(true)),
            write("src/new.rs", None),
            write("src/run2.sh", Some(false)),
            Edit::Delete {
                path: "src/lib.rs".into(),
            },
        ]);
        assert_eq!(
            plan(&c, &current).unwrap(),
            ["100755", "100755", "100644", "100644", ""]
        );
    }

    #[test]
    fn links_folders_and_missing_files_are_refused() {
        let current = [
            entry("src", "040000", "tree"),
            entry("link", "120000", "blob"),
            entry("vendor", "160000", "commit"),
            entry("file", "100644", "blob"),
        ];
        for edit in [
            write("src", None),
            write("link", None),
            write("vendor", None),
            write("file/inside.rs", None),
            write("link/inside.rs", None),
            Edit::Delete {
                path: "absent".into(),
            },
            Edit::Delete { path: "src".into() },
        ] {
            assert!(
                plan(&change(vec![edit.clone()]), &current).is_err(),
                "{edit:?}"
            );
        }
        assert!(plan(&change(vec![write("src/deep/new.rs", None)]), &current).is_ok());
    }

    #[test]
    fn the_import_stream_is_exact() {
        let c = change(vec![
            write("a b/c.rs", None),
            Edit::Delete { path: "old".into() },
        ]);
        let text = String::from_utf8(stream(&c, &["100644".into(), String::new()], 7)).unwrap();
        assert_eq!(
            text,
            format!(
                "commit refs/formation/next\ncommitter Formation <formation@localhost> 7 +0000\n\
                 data 14\nFix the parser\nfrom {}\nM 100644 inline a b/c.rs\ndata 4\nnew\n\nD old\ndone\n",
                "b".repeat(40)
            )
        );
    }
}
