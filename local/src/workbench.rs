//! The development workbench. Its ledger is separate from conversations, so a
//! long operation never holds the conversation writer and the conversation
//! schema is unchanged. A linked checkout is read, never written. Changes go
//! to private copies under Formation's own data directory.
mod agents;
mod aside;
#[cfg(test)]
mod aside_list_tests;
#[cfg(test)]
mod aside_mode_tests;
#[cfg(test)]
mod aside_pytest_tests;
mod attach;
mod awake;
mod background;
#[cfg(test)]
mod battery_tests;
mod beside;
#[cfg(test)]
mod bisect_in_use_tests;
mod choose;
#[cfg(test)]
mod choose_refusal_tests;
mod clean;
mod consult;
mod cycle;
mod fetch;
mod find;
#[cfg(test)]
mod fit_name_tests;
mod gitbox;
mod health;
mod looks;
#[cfg(test)]
mod nested_git_tests;
#[cfg(test)]
mod nested_lock_tests;
mod news;
mod notice;
mod outside;
#[cfg(test)]
mod oversize_tests;
mod own;
mod parts;
mod pull;
mod questions;
mod queue;
mod race;
mod ready;
mod remote;
mod repeat;
#[cfg(test)]
mod repeated_tests;
mod repos;
#[cfg(test)]
mod resolved_tests;
mod rules;
mod runner;
mod scorecard;
mod searching;
mod shared;
mod space;
#[cfg(test)]
mod space_tests;
mod spoken;
mod steady;
mod suggest;
mod system;
mod talk;
mod tidy;
#[cfg(test)]
mod unshown_tests;
mod used;
mod watch;
mod weave;
#[cfg(test)]
mod weave_slide_tests;

use crate::{Result, Store, bench::*, budget, develop, meter};
use gitbox::{Call, SOURCE};
pub(crate) use parts::AS_IT_WAS;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE links(
        project INTEGER PRIMARY KEY,
        root TEXT NOT NULL CHECK(length(root) BETWEEN 2 AND 4096),
        identity TEXT NOT NULL CHECK(length(identity) IN (40,64)),
        linked INTEGER NOT NULL) STRICT;
    CREATE TABLE spaces(
        id TEXT PRIMARY KEY CHECK(length(id)=32 AND id NOT GLOB '*[^a-f0-9]*'),
        project INTEGER NOT NULL REFERENCES links(project),
        base TEXT NOT NULL, branch TEXT, origin TEXT NOT NULL, head TEXT NOT NULL,
        created INTEGER NOT NULL) STRICT;
    CREATE INDEX project_spaces ON spaces(project);
    CREATE TABLE marks(
        space TEXT NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
        seq INTEGER NOT NULL CHECK(seq>0),
        kind TEXT NOT NULL CHECK(kind IN ('change','rollback')),
        checkpoint TEXT NOT NULL, parent TEXT NOT NULL,
        summary TEXT NOT NULL, files INTEGER NOT NULL CHECK(files>=0),
        change TEXT NOT NULL, at INTEGER NOT NULL,
        PRIMARY KEY(space,seq)) STRICT;
    PRAGMA user_version=1;",
    "
    CREATE TABLE runners(
        project INTEGER PRIMARY KEY REFERENCES links(project) ON DELETE CASCADE,
        revision INTEGER NOT NULL CHECK(revision>0),
        digest TEXT NOT NULL CHECK(length(digest)=64),
        body TEXT NOT NULL, saved INTEGER NOT NULL) STRICT;
    CREATE TABLE checks(
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        space TEXT NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
        checkpoint TEXT NOT NULL, name TEXT NOT NULL, command TEXT NOT NULL,
        outcome TEXT NOT NULL CHECK(outcome IN ('running','passed','failed',
            'stopped','timed_out','limit','interrupted','refused')),
        detail TEXT NOT NULL, output TEXT NOT NULL,
        started INTEGER NOT NULL, finished INTEGER,
        unit TEXT NOT NULL, settled INTEGER NOT NULL CHECK(settled IN (0,1))) STRICT;
    CREATE INDEX space_checks ON checks(space,id);
    PRAGMA user_version=2;",
    "
    CREATE TABLE runs(
        id TEXT PRIMARY KEY CHECK(length(id)=32 AND id NOT GLOB '*[^a-f0-9]*'),
        project INTEGER NOT NULL REFERENCES links(project),
        space TEXT NOT NULL UNIQUE REFERENCES spaces(id),
        goal TEXT NOT NULL, policy TEXT NOT NULL, script TEXT,
        cursor INTEGER NOT NULL DEFAULT 0 CHECK(cursor>=0),
        state TEXT NOT NULL CHECK(state IN ('working','waiting','stopped',
            'verified','unverified')),
        stage TEXT NOT NULL,
        attempt INTEGER NOT NULL DEFAULT 0 CHECK(attempt>=0),
        memo TEXT NOT NULL,
        created INTEGER NOT NULL, updated INTEGER NOT NULL) STRICT;
    CREATE INDEX project_runs ON runs(project,updated);
    CREATE TABLE steps(
        run TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
        seq INTEGER NOT NULL CHECK(seq>0),
        stage TEXT NOT NULL, summary TEXT NOT NULL, at INTEGER NOT NULL,
        PRIMARY KEY(run,seq)) STRICT;
    PRAGMA user_version=3;",
    "
    CREATE TABLE queue(
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project INTEGER NOT NULL REFERENCES links(project) ON DELETE CASCADE,
        goal TEXT NOT NULL, policy TEXT NOT NULL,
        advisor TEXT NOT NULL, reviewer TEXT,
        state TEXT NOT NULL DEFAULT 'queued'
            CHECK(state IN ('queued','running','done','failed')),
        run TEXT REFERENCES runs(id) ON DELETE SET NULL,
        note TEXT NOT NULL DEFAULT '', started INTEGER,
        created INTEGER NOT NULL, changed INTEGER NOT NULL) STRICT;
    CREATE INDEX queue_order ON queue(state,id);
    CREATE TABLE queue_policy(
        singleton INTEGER PRIMARY KEY CHECK(singleton=1),
        revision INTEGER NOT NULL, slots INTEGER NOT NULL CHECK(slots BETWEEN 1 AND 4),
        paused INTEGER NOT NULL CHECK(paused IN (0,1)),
        stopping INTEGER NOT NULL CHECK(stopping IN (0,1))) STRICT;
    INSERT INTO queue_policy VALUES(1,0,1,0,0);
    PRAGMA user_version=4;",
    "
    ALTER TABLE runs ADD COLUMN whole TEXT REFERENCES runs(id);
    ALTER TABLE runs ADD COLUMN part INTEGER;
    CREATE INDEX run_parts ON runs(whole,part);
    PRAGMA user_version=5;",
    // A policy may now hold what an older Formation cannot read.
    "PRAGMA user_version=6;",
    // `open` is an owner's start that is not finished. `cleared` marks work
    // its owner approved ahead of time, by repeating it.
    "
    CREATE TABLE repeats(
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project INTEGER NOT NULL REFERENCES links(project) ON DELETE CASCADE,
        goal TEXT NOT NULL, policy TEXT NOT NULL,
        advisor TEXT NOT NULL, reviewer TEXT,
        days INTEGER NOT NULL CHECK(days BETWEEN 1 AND 30),
        at INTEGER NOT NULL CHECK(at BETWEEN 0 AND 1439),
        due INTEGER NOT NULL, base TEXT,
        note TEXT NOT NULL DEFAULT '', created INTEGER NOT NULL) STRICT;
    ALTER TABLE queue ADD COLUMN repeat INTEGER REFERENCES repeats(id) ON DELETE SET NULL;
    ALTER TABLE queue ADD COLUMN cleared INTEGER NOT NULL DEFAULT 0 CHECK(cleared IN (0,1));
    ALTER TABLE queue_policy ADD COLUMN open INTEGER NOT NULL DEFAULT 0 CHECK(open IN (0,1));
    PRAGMA user_version=7;",
    // What private sessions may start, and when they did.
    "
    CREATE TABLE allowed(
        project INTEGER PRIMARY KEY REFERENCES links(project) ON DELETE CASCADE,
        policy TEXT NOT NULL, advisor TEXT NOT NULL, reviewer TEXT NOT NULL,
        daily INTEGER NOT NULL CHECK(daily BETWEEN 1 AND 12),
        created INTEGER NOT NULL) STRICT;
    CREATE TABLE spoken(
        project INTEGER NOT NULL REFERENCES links(project) ON DELETE CASCADE,
        at INTEGER NOT NULL) STRICT;
    PRAGMA user_version=8;",
    // Whether the owner wants a notice when queued work is done.
    "
    ALTER TABLE queue_policy ADD COLUMN tell INTEGER NOT NULL DEFAULT 0 CHECK(tell IN (0,1));
    PRAGMA user_version=9;",
    // What each route said it offers and how much of its allowance is used.
    // An advisor may now be `auto`, which an older Formation cannot read.
    "
    CREATE TABLE offers(
        client TEXT PRIMARY KEY, models TEXT NOT NULL DEFAULT '[]',
        note TEXT NOT NULL DEFAULT '', read INTEGER,
        tried INTEGER NOT NULL DEFAULT 0,
        used INTEGER CHECK(used BETWEEN 0 AND 100),
        used_at INTEGER) STRICT;
    PRAGMA user_version=10;",
    // The owner's other computers, and what each of them has now. `placed`
    // keeps a computer's name with its results after it is forgotten.
    "
    CREATE TABLE machines(
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL UNIQUE COLLATE NOCASE,
        reach TEXT NOT NULL, host_key TEXT NOT NULL,
        sender TEXT NOT NULL CHECK(length(sender)=32),
        trusted INTEGER NOT NULL DEFAULT 0 CHECK(trusted IN (0,1)),
        facts TEXT, seen INTEGER, created INTEGER NOT NULL) STRICT;
    CREATE TABLE places(
        project INTEGER PRIMARY KEY REFERENCES links(project) ON DELETE CASCADE,
        machine INTEGER NOT NULL REFERENCES machines(id)) STRICT;
    CREATE TABLE away(
        run TEXT PRIMARY KEY REFERENCES runs(id) ON DELETE CASCADE,
        machine INTEGER NOT NULL REFERENCES machines(id),
        trip TEXT NOT NULL, advisor TEXT, reviewer TEXT,
        since INTEGER NOT NULL, seen INTEGER NOT NULL, view TEXT,
        stop INTEGER NOT NULL DEFAULT 0 CHECK(stop IN (0,1)),
        note TEXT NOT NULL DEFAULT '') STRICT;
    CREATE TABLE copies(
        machine INTEGER NOT NULL REFERENCES machines(id) ON DELETE CASCADE,
        kind TEXT NOT NULL CHECK(kind IN ('space','run')), id TEXT NOT NULL,
        gone INTEGER NOT NULL DEFAULT 0 CHECK(gone IN (0,1)),
        PRIMARY KEY(machine,kind,id)) STRICT;
    ALTER TABLE checks ADD COLUMN place INTEGER REFERENCES machines(id) ON DELETE SET NULL;
    ALTER TABLE checks ADD COLUMN placed TEXT NOT NULL DEFAULT '';
    ALTER TABLE queue ADD COLUMN machine INTEGER REFERENCES machines(id);
    PRAGMA user_version=11;",
    // The finished run a queued entry asks to change. It may be removed
    // before the entry starts, and the entry then says so.
    "
    ALTER TABLE queue ADD COLUMN revises TEXT;
    PRAGMA user_version=12;",
    // A goal may now be given to several models at once, which an older
    // Formation cannot read.
    "PRAGMA user_version=13;",
    // Coding agents the owner added, and when each was asked. The requests
    // stay counted after an agent is removed, so adding it again does not
    // give the day a new start. An advisor may now be `agent`, which an older
    // Formation cannot read.
    "
    CREATE TABLE agents(
        name TEXT PRIMARY KEY CHECK(length(name) BETWEEN 1 AND 24),
        agent TEXT NOT NULL, revision INTEGER NOT NULL CHECK(revision>0),
        created INTEGER NOT NULL) STRICT;
    CREATE TABLE agent_asks(name TEXT NOT NULL, at INTEGER NOT NULL) STRICT;
    PRAGMA user_version=14;",
    // `busy` holds who is working since when, so a lost worker is noticed.
    // `undone` names the line of the rewind that took a line back.
    "
    CREATE TABLE talks(
        id TEXT PRIMARY KEY CHECK(length(id)=32 AND id NOT GLOB '*[^a-f0-9]*'),
        project INTEGER NOT NULL REFERENCES links(project),
        space TEXT NOT NULL UNIQUE REFERENCES spaces(id),
        title TEXT NOT NULL, advisor TEXT NOT NULL, busy TEXT,
        delivered TEXT, delivered_head TEXT,
        deliveries INTEGER NOT NULL DEFAULT 0 CHECK(deliveries>=0),
        created INTEGER NOT NULL, updated INTEGER NOT NULL) STRICT;
    CREATE INDEX project_talks ON talks(project,updated);
    CREATE TABLE talk_items(
        talk TEXT NOT NULL REFERENCES talks(id) ON DELETE CASCADE,
        seq INTEGER NOT NULL CHECK(seq>0),
        said TEXT NOT NULL,
        fate TEXT NOT NULL CHECK(fate IN ('waiting','sent','read','unsent',
            'done','failed','cut')),
        checkpoint TEXT NOT NULL,
        undone INTEGER NOT NULL DEFAULT 0 CHECK(undone>=0),
        at INTEGER NOT NULL,
        PRIMARY KEY(talk,seq)) STRICT;
    PRAGMA user_version=15;",
    // What may start work from GitHub, and what was taken from there. That
    // stays when the owner ends a watch, so nothing is done twice.
    "
    CREATE TABLE watches(
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project INTEGER NOT NULL REFERENCES links(project) ON DELETE CASCADE,
        kind TEXT NOT NULL CHECK(kind IN ('issues','checks')),
        repository TEXT NOT NULL, account TEXT NOT NULL, source TEXT NOT NULL,
        policy TEXT NOT NULL, advisor TEXT NOT NULL, reviewer TEXT NOT NULL,
        daily INTEGER NOT NULL CHECK(daily BETWEEN 1 AND 12),
        looked INTEGER NOT NULL DEFAULT 0, note TEXT NOT NULL DEFAULT '',
        stuck INTEGER NOT NULL DEFAULT 0 CHECK(stuck IN (0,1)),
        created INTEGER NOT NULL, UNIQUE(project,kind)) STRICT;
    CREATE TABLE taken(
        project INTEGER NOT NULL REFERENCES links(project) ON DELETE CASCADE,
        kind TEXT NOT NULL, thing TEXT NOT NULL, at INTEGER NOT NULL,
        PRIMARY KEY(project,kind,thing)) STRICT;
    ALTER TABLE queue ADD COLUMN watch INTEGER REFERENCES watches(id) ON DELETE SET NULL;
    ALTER TABLE queue ADD COLUMN origin TEXT;
    PRAGMA user_version=16;",
    // Other repositories of a project, where its first one sits beside them,
    // and what each private copy holds. A row in `landings` is a branch on its
    // way into several repositories, written before the first has it.
    "
    CREATE TABLE companions(
        project INTEGER NOT NULL REFERENCES links(project) ON DELETE CASCADE,
        at TEXT NOT NULL CHECK(length(at)<=1024),
        name TEXT NOT NULL,
        root TEXT NOT NULL CHECK(length(root) BETWEEN 2 AND 4096),
        identity TEXT NOT NULL CHECK(length(identity) IN (40,64)),
        read_only INTEGER NOT NULL CHECK(read_only IN (0,1)),
        closed TEXT NOT NULL, linked INTEGER NOT NULL,
        PRIMARY KEY(project,root)) STRICT;
    CREATE TABLE seats(
        project INTEGER PRIMARY KEY REFERENCES links(project) ON DELETE CASCADE,
        at TEXT NOT NULL, closed TEXT NOT NULL) STRICT;
    CREATE TABLE layouts(
        space TEXT PRIMARY KEY REFERENCES spaces(id) ON DELETE CASCADE,
        members TEXT NOT NULL) STRICT;
    CREATE TABLE landings(
        space TEXT PRIMARY KEY REFERENCES spaces(id) ON DELETE CASCADE,
        branch TEXT NOT NULL, places TEXT NOT NULL, at INTEGER NOT NULL) STRICT;
    PRAGMA user_version=17;",
    // When an entry starts by itself, what the owner lets Formation do every
    // day, and the sums of what removed work asked for.
    "
    ALTER TABLE queue ADD COLUMN due INTEGER NOT NULL DEFAULT 0 CHECK(due>=0);
    ALTER TABLE queue_policy ADD COLUMN awake INTEGER NOT NULL DEFAULT 0 CHECK(awake IN (0,1));
    ALTER TABLE queue_policy ADD COLUMN news INTEGER NOT NULL DEFAULT 0 CHECK(news IN (0,1));
    ALTER TABLE queue_policy ADD COLUMN news_at INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE queue_policy ADD COLUMN newest TEXT NOT NULL DEFAULT '';
    ALTER TABLE queue_policy ADD COLUMN clean INTEGER NOT NULL DEFAULT 0 CHECK(clean>=0);
    ALTER TABLE queue_policy ADD COLUMN cleaned INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE queue_policy ADD COLUMN gone INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE used(
        day TEXT NOT NULL CHECK(length(day)=10),
        project INTEGER NOT NULL REFERENCES links(project) ON DELETE CASCADE,
        by TEXT NOT NULL, requests INTEGER NOT NULL, unreported INTEGER NOT NULL,
        input INTEGER NOT NULL, output INTEGER NOT NULL, micros INTEGER NOT NULL,
        PRIMARY KEY(day,project,by)) STRICT;
    PRAGMA user_version=18;",
    // Questions about a result. `stood` names what the run was when one was
    // asked. Nobody allowed a session to ask any yet, so it starts at none.
    "
    CREATE TABLE questions(
        run TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
        number INTEGER NOT NULL CHECK(number>0),
        state TEXT NOT NULL CHECK(state IN ('asking','answered','unknown',
            'declined','failed','stopped','lost')),
        said TEXT NOT NULL, stood TEXT NOT NULL, at INTEGER NOT NULL,
        PRIMARY KEY(run,number)) STRICT;
    CREATE TABLE asked(project INTEGER NOT NULL, at INTEGER NOT NULL) STRICT;
    ALTER TABLE allowed ADD COLUMN questions INTEGER NOT NULL DEFAULT 0
        CHECK(questions>=0);
    PRAGMA user_version=19;",
    // What a check saw on the project's pages. The pictures are files beside
    // the copy.
    "
    ALTER TABLE checks ADD COLUMN looks TEXT NOT NULL DEFAULT '[]';
    PRAGMA user_version=20;",
    // What the owner settled for every run in a project, with the words of
    // each rules file they read.
    "
    CREATE TABLE rules(
        project INTEGER PRIMARY KEY REFERENCES links(project) ON DELETE CASCADE,
        revision INTEGER NOT NULL CHECK(revision>0),
        body TEXT NOT NULL, saved INTEGER NOT NULL) STRICT;
    PRAGMA user_version=21;",
    // A policy may now name attached files, which an older Formation would
    // refuse to read.
    "PRAGMA user_version=22;",
];

/// The ledger version this Formation writes.
pub const SCHEMA: i64 = MIGRATIONS.len() as i64;

const NEWER: &str = "This workbench ledger was written by a newer Formation.";

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

/// Where this process keeps its ledger and copies. A run that came from
/// another computer has a folder of its own, apart from this computer's.
static BASE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

fn base() -> Result<PathBuf> {
    match BASE.get() {
        Some(path) => Ok(path.clone()),
        None => Store::private_root(),
    }
}

fn ledger() -> Result<Connection> {
    let root = base()?;
    if health::lost(&root) {
        return Err(health::EMPTY.into());
    }
    let path = root.join("workbench.sqlite3");
    let meta = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)?
        .metadata()?;
    if !meta.is_file() || meta.nlink() != 1 || meta.mode() & 0o077 != 0 {
        return Err("The workbench ledger must be a private regular file.".into());
    }
    let mut db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;")?;
    crate::backup::before_upgrade(&db, &root, "workbench", MIGRATIONS.len() as i64)?;
    migrate(&mut db)?;
    Ok(db)
}

fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if !(0..=MIGRATIONS.len() as i64).contains(&version) {
        return Err(NEWER.into());
    }
    for sql in &MIGRATIONS[version as usize..] {
        tx.execute_batch(sql)?;
    }
    tx.commit()?;
    Ok(())
}

/// The project's current name from the conversation library, read-only. A
/// first run or an older library is opened once through its normal writer.
fn project_name(project: i64) -> Result<String> {
    let path = Store::private_root()?.join("chats.sqlite3");
    let read = |path: &Path| -> Result<Option<String>> {
        let db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.busy_timeout(Duration::from_secs(2))?;
        db.execute_batch("PRAGMA trusted_schema=OFF;")?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version != crate::store::SCHEMA_VERSION {
            return Err("The conversation library needs an upgrade.".into());
        }
        Ok(db
            .query_row("SELECT name FROM projects WHERE id=?", [project], |r| {
                r.get(0)
            })
            .optional()?)
    };
    let name = match path.try_exists()?.then(|| read(&path)) {
        Some(Ok(name)) => name,
        _ => {
            drop(Store::open()?);
            read(&path)?
        }
    };
    name.ok_or_else(|| "That project no longer exists.".into())
}

/// Every project in the conversation library, newest first. Read-only. A
/// library that was never opened, or needs an upgrade, is not touched here.
fn library_projects() -> Result<Vec<Unlinked>> {
    let path = Store::private_root()?.join("chats.sqlite3");
    if !path.try_exists()? {
        return Ok(vec![]);
    }
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.busy_timeout(Duration::from_secs(2))?;
    db.execute_batch("PRAGMA trusted_schema=OFF;")?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version != crate::store::SCHEMA_VERSION {
        return Ok(vec![]);
    }
    let mut q = db.prepare("SELECT id,name FROM projects ORDER BY id DESC")?;
    let rows = q.query_map([], |r| {
        Ok(Unlinked {
            project: r.get(0)?,
            name: r.get(1)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn checkout(root: &Path) -> Checkout {
    let read = || -> Result<Checkout> {
        let head = Call::new(&["rev-parse", "--verify", "HEAD^{commit}"])
            .source(root)
            .env(SOURCE)
            .line()?;
        let (named, branch) = Call::new(&["symbolic-ref", "-q", "--short", "HEAD"])
            .source(root)
            .env(SOURCE)
            .status()?;
        Ok(Checkout::Ready {
            head,
            branch: named
                .then(|| String::from_utf8_lossy(&branch).trim().to_owned())
                .filter(|b| !b.is_empty()),
            uncommitted: develop::git::changes(root)?.len(),
        })
    };
    read().unwrap_or_else(|e| Checkout::Unavailable {
        reason: e.to_string(),
    })
}

fn projects(db: &Connection) -> Result<View> {
    let mut q = db.prepare(
        "SELECT l.project,
                (SELECT count(*) FROM runs r WHERE r.project=l.project
                 AND r.whole IS NULL),
                (SELECT count(*) FROM runs r WHERE r.project=l.project
                 AND r.whole IS NULL AND r.state IN ('working','waiting','stopped'))
         FROM links l ORDER BY l.linked DESC,l.project LIMIT 50",
    )?;
    let rows = q
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut projects = Vec::new();
    for (project, runs, open) in rows {
        projects.push(Linked {
            project,
            name: project_name(project)?,
            runs: runs as usize,
            open: open as usize,
            checks: runner::grant(db, project)?.map_or(0, |g| g.1.len()),
        });
    }
    let taken = db
        .prepare("SELECT project FROM links")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<i64>>>()?;
    Ok(View::Projects {
        projects,
        unlinked: library_projects()?
            .into_iter()
            .filter(|p| !taken.contains(&p.project))
            .take(50)
            .collect(),
    })
}

fn desk(db: &Connection, project: i64) -> Result<View> {
    let name = project_name(project)?;
    let repository = db
        .query_row(
            "SELECT root,identity,linked FROM links WHERE project=?",
            [project],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?
        .map(|(root, identity, linked)| Repository {
            checkout: checkout(Path::new(&root)),
            root,
            identity,
            linked,
        });
    let all = match repository {
        Some(_) => repos::linked(db, project)?,
        None => vec![],
    };
    let first = all.first();
    Ok(View::Desk {
        project,
        name,
        at: first.map(|l| l.at.clone()).unwrap_or_default(),
        closed: first.map(|l| l.closed.clone()).unwrap_or_default(),
        companions: repos::companions(&all),
        // One that cannot be read says so for itself.
        submodules: match repository {
            Some(_) => repos::pinned(db, project).unwrap_or_default(),
            None => vec![],
        },
        repository,
        spaces: space::list(db, project)?,
    })
}

/// A project named after the folder. A name already in use gets a number.
fn adopt(db: &Connection, root: &str) -> Result<i64> {
    let (path, _) = repository(root)?;
    let taken: Option<i64> = db
        .query_row("SELECT project FROM links WHERE root=?", [&path], |r| {
            r.get(0)
        })
        .optional()?;
    if let Some(project) = taken {
        return Err(format!(
            "That repository is already linked to {}.",
            project_name(project)?
        )
        .into());
    }
    let base: String = Path::new(&path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Repository")
        .chars()
        .filter(|c| !hidden(*c))
        .take(70)
        .collect();
    let mut store = Store::open()?;
    let used: Vec<String> = store
        .db
        .prepare("SELECT name FROM projects")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let name = std::iter::once(base.clone())
        .chain((2..100).map(|n| format!("{base} {n}")))
        .find(|n| !used.iter().any(|u| u.eq_ignore_ascii_case(n)))
        .ok_or("Choose a project to link this repository to.")?;
    store.project(crate::protocol::Command::CreateProject { name })?;
    let project = store.active()?;
    drop(store);
    link(db, project, root)?;
    Ok(project)
}

/// A checkout's folder and its first commit, once it can be linked.
fn repository(root: &str) -> Result<(String, String)> {
    if !gitbox::available() {
        return Err(gitbox::UNAVAILABLE.into());
    }
    let path: PathBuf = develop::source::root(root)?;
    if path.canonicalize()? != path || !path.join(".git").is_dir() {
        return Err(gitbox::UNAVAILABLE.into());
    }
    let text = path
        .to_str()
        .ok_or("Use a folder with a plain text name.")?;
    // The first commit of the current history. Moving or renaming the folder
    // later changes the path, never this identity.
    let roots = Call::new(&["rev-list", "--max-parents=0", "HEAD"])
        .source(&path)
        .env(SOURCE)
        .seconds(60)
        .limit(1024 * 1024)
        .run()
        .map_err(|_| "Commit at least once before linking this repository.")?;
    let identity = String::from_utf8(roots)?
        .lines()
        .filter(|l| hex(l, &[40, 64]))
        .min()
        .map(str::to_owned)
        .ok_or("Commit at least once before linking this repository.")?;
    Ok((text.to_owned(), identity))
}

fn link(db: &Connection, project: i64, root: &str) -> Result<()> {
    project_name(project)?;
    let (text, identity) = repository(root)?;
    let saved = db.execute(
        "INSERT INTO links(project,root,identity,linked) VALUES(?,?,?,?)
         ON CONFLICT(project) DO NOTHING",
        params![project, text, identity, now()],
    )?;
    if saved != 1 {
        return Err(
            "This project already has a repository. Unlink it before choosing another.".into(),
        );
    }
    Ok(())
}

fn unlink(db: &Connection, project: i64, confirmed: bool) -> Result<()> {
    if !confirmed {
        return Err("Confirm removal of this repository link.".into());
    }
    if db
        .prepare("SELECT 1 FROM spaces WHERE project=?")?
        .exists([project])?
    {
        return Err("Close this project's private copies before unlinking.".into());
    }
    if db.execute("DELETE FROM links WHERE project=?", [project])? != 1 {
        return Err("This project has no linked repository.".into());
    }
    fetch::forget(project);
    Ok(())
}

/// True while a project has a link or private copies. The project cannot be
/// deleted from the conversation library until both are removed.
pub fn occupied(project: i64) -> Result<bool> {
    let path = Store::private_root()?.join("workbench.sqlite3");
    if !path.try_exists()? {
        return Ok(false);
    }
    Ok(ledger()?
        .prepare("SELECT 1 FROM links WHERE project=?")?
        .exists([project])?)
}

fn short(id: &str) -> &str {
    &id[..id.len().min(8)]
}

/// Whether an account is on and its settled plus held amount is at least 80
/// percent of a monthly ceiling above zero.
fn near_ceiling(account: &Account) -> bool {
    let micro = |text: &str| budget::parse(text).map(i128::from);
    match (
        micro(&account.monthly),
        micro(&account.spent),
        micro(&account.held),
    ) {
        (Ok(monthly), Ok(spent), Ok(held)) => {
            account.enabled && monthly > 0 && (spent + held) * 5 >= monthly * 4
        }
        _ => false,
    }
}

/// What one account has used, as a sentence.
fn account_aloud(a: &Account) -> String {
    let name = a.provider.name();
    let line = if !a.enabled {
        format!("{name} is off.")
    } else if !a.blocked.is_empty() {
        format!("{name} is paused. {}", a.blocked)
    } else {
        format!(
            "{name} has used ${} of ${} this month, with ${} held.",
            a.spent, a.monthly, a.held
        )
    };
    if near_ceiling(a) {
        format!("{line} {name} is close to its ceiling.")
    } else {
        line
    }
}

/// Every account, or what matters most when that is too long to hear: those
/// that are paused or near their ceiling, then the rest that are on.
fn accounts_aloud(accounts: &[Account]) -> String {
    let all: Vec<String> = accounts.iter().map(account_aloud).collect();
    let all = all.join(" ");
    if all.len() <= choose::SPOKEN {
        return all;
    }
    let (on, off): (Vec<_>, Vec<_>) = accounts.iter().partition(|a| a.enabled);
    let (first, then): (Vec<&Account>, Vec<_>) = on
        .iter()
        .partition(|a| !a.blocked.is_empty() || near_ceiling(a));
    let end = match off.len() {
        0 => String::new(),
        1 => "One is off.".into(),
        n => format!("{n} are off."),
    };
    let more = |n: usize| match n {
        0 => String::new(),
        1 => "One more is on. ".into(),
        n => format!("{n} more are on. "),
    };
    let (mut say, mut left) = (String::new(), on.len());
    for a in first.into_iter().chain(then) {
        let line = account_aloud(a) + " ";
        if say.len() + line.len() + more(left - 1).len() + end.len() <= choose::SPOKEN {
            say.push_str(&line);
            left -= 1;
        }
    }
    (say + &more(left) + &end).trim_end().to_owned()
}

fn tally(n: usize) -> String {
    cycle::count(n, "improvement", "improvements")
}

/// Models' names as they are said aloud, where several are joined as in a
/// sentence. An agent's model is often a path.
pub(crate) fn aloud(labels: &str) -> String {
    let one = |label: &str| match Advisor::parse(label).as_ref().and_then(Advisor::agent) {
        Some((name, _)) => format!("Agent {name}"),
        None => label.into(),
    };
    let some = |part: &str| part.split(", ").map(one).collect::<Vec<_>>().join(", ");
    let parts: Vec<_> = labels.split(" and ").map(some).collect();
    parts.join(" and ")
}

/// What a shift has done up to now, to end a clause.
fn so_far(run: &RunView) -> String {
    match run.parts.iter().filter(|p| p.done).count() {
        0 => String::new(),
        n => format!(", after {n} done"),
    }
}

/// Whose change was kept, and why.
fn raced(run: &RunView) -> String {
    match run.racers.iter().find(|r| r.kept) {
        Some(r) => format!(
            ". The change is by {}. {}",
            aloud(&r.by),
            r.why.trim_end_matches('.')
        ),
        None => String::new(),
    }
}

/// Who of a race has passed, who is out and who is not done. The fields of a
/// status say what each one is doing.
fn standing(run: &RunView) -> String {
    let of = |wanted: fn(&Racer) -> bool| -> Vec<String> {
        let those = run.racers.iter().filter(|r| wanted(r));
        those.map(|r| aloud(&r.by)).collect()
    };
    let out = |r: &Racer| r.state == Some(RunState::Unverified);
    let open = |r: &Racer| !matches!(r.state, Some(RunState::Verified | RunState::Unverified));
    [
        (of(Racer::stands), "passed", "passed"),
        (of(out), "did not pass", "did not pass"),
        (of(open), "is not done yet", "are not done yet"),
    ]
    .into_iter()
    .filter(|(who, ..)| !who.is_empty())
    .map(|(who, one, more)| {
        let what = if who.len() == 1 { one } else { more };
        format!("{} {what}", together(&who))
    })
    .collect::<Vec<_>>()
    .join(". ")
}

/// Where a run stands, to follow its name in a sentence.
fn stands(run: &RunView) -> String {
    if let Some(away) = &run.away {
        let there = RunView {
            away: None,
            ..run.clone()
        };
        return format!(
            "is on {}. {} it {}",
            away.name,
            if away.note.is_empty() {
                "There".to_owned()
            } else {
                format!("{} When it last answered,", away.note)
            },
            stands(&there)
        );
    }
    if let Some(at) = run.resumes {
        return format!(
            "waits for its subscription to have room{}. It goes on by itself after {}",
            so_far(run),
            crate::native::clock(at)
        );
    }
    match (run.state, run.ask.as_deref()) {
        (RunState::Waiting, Some(Ask::Evidence { .. })) => {
            "needs to know which files matter for this goal".into()
        }
        (RunState::Waiting, Some(Ask::Criteria { .. })) => {
            "needs acceptance criteria before anything is changed".into()
        }
        (
            RunState::Waiting,
            Some(Ask::Change {
                attempt, attempts, ..
            }),
        ) => {
            format!("needs a proposed change, attempt {attempt} of {attempts}")
        }
        (RunState::Waiting, Some(Ask::Review { .. })) => {
            "passes every check and needs an independent review".into()
        }
        (RunState::Waiting, Some(Ask::Split { .. })) => "needs the goal split into parts".into(),
        (RunState::Waiting, Some(Ask::Survey { .. })) => {
            "needs to know what is worth improving".into()
        }
        (RunState::Waiting, Some(Ask::Approve { parts, .. })) if run.policy.shift.is_some() => {
            format!(
                "found {} worth making{}. Approve or change {} before anything is written",
                tally(parts.len()),
                so_far(run),
                if parts.len() == 1 { "it" } else { "them" }
            )
        }
        (RunState::Waiting, Some(Ask::Approve { parts, .. })) => format!(
            "proposes {} {}. Approve or change them before anything is written",
            parts.len(),
            if parts.len() == 1 { "part" } else { "parts" }
        ),
        (RunState::Waiting, Some(Ask::Part { number, .. })) if run.policy.shift.is_some() => {
            let part = run.current.as_deref();
            format!(
                "is on improvement {number}{}{}",
                part.map_or(String::new(), |p| format!(", which {}", stands(p))),
                so_far(run)
            )
        }
        (RunState::Waiting, Some(Ask::Part { number, of, .. })) => match run.current.as_deref() {
            Some(part) => format!("is on part {number} of {of}, which {}", stands(part)),
            None => format!("is on part {number} of {of}"),
        },
        (RunState::Waiting, Some(Ask::Race { .. })) => {
            let spent = if run.consults >= run.policy.consults {
                ". All of its model requests are used"
            } else {
                ""
            };
            format!(
                "has {} models on it. {}{spent}",
                run.racers.len(),
                standing(run)
            )
        }
        (RunState::Waiting, None | Some(Ask::Question { .. })) => "is waiting".into(),
        (RunState::Working, _) if run.halting => {
            format!("is stopping after {}", run.stage.doing())
        }
        (RunState::Working, _) if run.active => format!("is {}", run.stage.doing()),
        (RunState::Working, _) => format!(
            "lost its worker while {}. Resume continues from there",
            run.stage.doing()
        ),
        (RunState::Stopped, _) => format!(
            "is stopped while {}. Resume continues from there",
            run.stage.doing()
        ),
        (RunState::Verified, _) if run.policy.shift.is_some() => {
            let left = run.parts.iter().filter(|p| !p.left.is_empty()).count();
            format!(
                "is finished. It made {}{}. {}, and {}{}",
                tally(run.parts.iter().filter(|p| p.done).count()),
                match left {
                    0 => String::new(),
                    n => format!(" and left out {n}"),
                },
                if run.table.len() == 1 {
                    "The check passes on the result".into()
                } else {
                    format!("All {} checks pass on the result", run.table.len())
                },
                match placed(run) {
                    Some(placed) => format!("it is {placed}"),
                    None => "it waits for you to add it as a branch".into(),
                },
                rewritten(run) + &searches(run)
            )
        }
        (RunState::Unverified, _) if run.policy.shift.is_some() => match run.parts.len() {
            0 => "ended. It found nothing worth changing".into(),
            n => format!("ended. It tried {} and kept none", tally(n)),
        },
        (RunState::Verified, _) => format!(
            "is verified. {} of {} checks passed and {}{}{}",
            run.table
                .iter()
                .filter(|r| r.after == Some(Outcome::Passed))
                .count(),
            run.table.len(),
            match placed(run) {
                Some(placed) => format!("the change is {placed}"),
                None => "the patch is preserved".into(),
            },
            match run.beside.iter().filter(|a| a.worse()).count() {
                0 => String::new(),
                1 => ". 1 check outside the criteria may be worse than before".into(),
                n => format!(". {n} checks outside the criteria may be worse than before"),
            },
            rewritten(run) + &searches(run) + &raced(run)
        ),
        (RunState::Unverified, _) if !run.racers.is_empty() => format!(
            "ended with nothing verified. None of its {} models made a change that stands",
            run.racers.len()
        ),
        (RunState::Unverified, _) => {
            "ended with nothing verified. Its copy is back at the starting point".into()
        }
    }
}

/// Where a result is, once its owner asked for a branch.
fn placed(run: &RunView) -> Option<String> {
    if let Some(cut) = &run.unfinished {
        return Some(format!(
            "on its own branch in only {} of {} repositories, because adding it was interrupted. Add it again to finish, or take it back",
            cut.with.len(),
            cut.with.len() + cut.without.len()
        ));
    }
    Some(match run.delivered.as_ref()?.places.len() {
        0 | 1 => "on its own branch in your repository".into(),
        n => format!("on its own branch in {n} repositories"),
    })
}

/// Tests can pass because the change rewrote them. The owner hears of it.
fn rewritten(run: &RunView) -> String {
    match run.altered.len() {
        0 => String::new(),
        1 => ". It removes or rewrites lines in 1 test file you already had".into(),
        n => format!(". It removes or rewrites lines in {n} test files you already had"),
    }
}

/// A test that searches the code passes whatever the code does.
fn searches(run: &RunView) -> String {
    match run.searching.len() {
        0 => String::new(),
        1 => ". 1 of its test files searches the code and does not run it".into(),
        n => format!(". {n} of its test files search the code and do not run it"),
    }
}

/// One sentence for speech or a compact card. No source text or paths.
fn say(view: &View) -> String {
    match view {
        View::Attached { files } => attach::say(files),
        View::Desk {
            name,
            repository: None,
            ..
        } => format!("{name} has no linked repository."),
        View::Desk {
            name,
            repository: Some(r),
            companions,
            submodules,
            spaces,
            ..
        } if !companions.is_empty() => {
            let read = companions.iter().filter(|c| c.read_only).count();
            let absent = submodules.iter().filter(|s| !s.reason.is_empty()).count()
                + [&r.checkout]
                    .into_iter()
                    .chain(companions.iter().map(|c| &c.checkout))
                    .filter(|c| matches!(c, Checkout::Unavailable { .. }))
                    .count();
            format!(
                "{name} has {} repositories{} and {} private {}.{}",
                companions.len() + 1,
                match read {
                    0 => String::new(),
                    n => format!(", {n} of them only to read,"),
                },
                spaces.len(),
                if spaces.len() == 1 { "copy" } else { "copies" },
                match absent {
                    0 => String::new(),
                    1 => " 1 part of it cannot be read right now.".into(),
                    n => format!(" {n} parts of it cannot be read right now."),
                },
            )
        }
        View::Desk {
            name,
            repository: Some(r),
            spaces,
            ..
        } => match &r.checkout {
            Checkout::Ready {
                branch,
                uncommitted,
                ..
            } => format!(
                "{name} is linked on {}, with {uncommitted} uncommitted {} and {} private {}.",
                branch.as_deref().unwrap_or("a detached commit"),
                if *uncommitted == 1 {
                    "entry"
                } else {
                    "entries"
                },
                spaces.len(),
                if spaces.len() == 1 { "copy" } else { "copies" },
            ),
            Checkout::Unavailable { .. } => {
                format!("{name} is linked, but its checkout cannot be read right now.")
            }
        },
        View::Space { space, history } => format!(
            "Private copy {} has {} {} and {} history {}.",
            short(&space.id),
            space.changes,
            if space.changes == 1 {
                "change"
            } else {
                "changes"
            },
            history.len(),
            if history.len() == 1 {
                "entry"
            } else {
                "entries"
            },
        ),
        View::Applied { mark, .. } => format!(
            "Saved checkpoint {} changing {} {}.",
            mark.seq,
            mark.files,
            if mark.files == 1 { "file" } else { "files" },
        ),
        View::Picture { .. } => "A picture a check took of a page.".into(),
        View::Patch { files, .. } if files.is_empty() => {
            "This copy matches its starting commit.".into()
        }
        View::Patch { files, .. } => format!(
            "The patch changes {} {} against the starting commit.",
            files.len(),
            if files.len() == 1 { "file" } else { "files" },
        ),
        View::Files { total, .. } => format!(
            "{total} {} in this folder.",
            if *total == 1 { "entry" } else { "entries" }
        ),
        View::Source { text, .. } => format!("Read {} lines.", text.lines().count()),
        View::Closed { .. } => "Removed the private copy and its checkpoints.".into(),
        View::Runner { runner: None, .. } => "This project has no runner yet.".into(),
        View::Runner {
            runner: Some(runner),
            revision,
            ..
        } => format!(
            "Runner revision {revision} grants {} {}. {}",
            runner.checks.len(),
            if runner.checks.len() == 1 {
                "check"
            } else {
                "checks"
            },
            runner.reads(),
        ),
        View::Toolchain { roots, missing, .. } if missing.is_empty() => {
            format!(
                "Every program was found. They need {} {}.",
                roots.len(),
                if roots.iter().all(|r| store_path(r)) {
                    "store paths"
                } else {
                    "folders of this computer's software"
                }
            )
        }
        View::Toolchain { missing, .. } => format!(
            "{} {} not found where a check could use them.",
            missing.len(),
            if missing.len() == 1 {
                "program was"
            } else {
                "programs were"
            },
        ),
        View::Checked { record } => format!("Check {}. {}", record.name, record.detail.reason),
        View::Results { records, .. } => match records.first() {
            None => "No check has run in this copy.".into(),
            Some(latest) => format!(
                "{} {}. The latest is {}. {}",
                records.len(),
                if records.len() == 1 {
                    "result"
                } else {
                    "results"
                },
                latest.name,
                latest.detail.reason
            ),
        },
        View::Stopping { space, .. } if space.is_empty() => {
            "Asked the download to stop. Nothing is kept from it.".into()
        }
        View::Stopping {
            requested: true, ..
        } => "Asked the running check to stop. Read its result to learn what ended.".into(),
        View::Stopping { .. } => "No check is running in this copy.".into(),
        View::Run { run } => {
            let said = stands(run);
            let racing = matches!(run.ask.as_deref(), Some(Ask::Race { .. }));
            let asked = if racing && !run.asking.is_empty() {
                " Requests are out.".into()
            } else if racing && !run.unconfirmed.is_empty() {
                " Requests were interrupted. Whether they were sent or counted is not known.".into()
            } else if !run.asking.is_empty() {
                format!(
                    " {} {} answering.",
                    aloud(&run.asking),
                    if run.asking.contains(" and ") {
                        "are"
                    } else {
                        "is"
                    }
                )
            } else if !run.unconfirmed.is_empty() {
                format!(
                    " A request to {} was interrupted. Whether it was sent or counted is not known.",
                    aloud(&run.unconfirmed)
                )
            } else {
                String::new()
            };
            format!(
                "Run {} {said}.{asked}{}",
                short(&run.id),
                if run.simulated {
                    " Its replies are simulated."
                } else {
                    ""
                }
            )
        }
        View::Talk { talk } => talk::say(talk),
        View::Questions { questions, .. } => questions::say(questions),
        View::Talks { talks, .. } => match talks.iter().filter(|t| t.active).count() {
            _ if talks.is_empty() => "This project has no conversations.".into(),
            0 => format!(
                "{}. No agent is working.",
                cycle::count(talks.len(), "conversation", "conversations")
            ),
            n => format!(
                "{}. {n} working now.",
                cycle::count(talks.len(), "conversation", "conversations")
            ),
        },
        View::Runs { runs, .. } => match runs.first() {
            None => "This project has no development runs.".into(),
            Some(latest) => format!(
                "{} development {}. The latest is {} at {}, {}.",
                runs.len(),
                if runs.len() == 1 { "run" } else { "runs" },
                latest.state.code(),
                latest.stage.progress(),
                latest.stage.doing()
            ),
        },
        View::Followed { results, .. } if results.is_empty() => {
            "No finished result has to be brought up to date.".into()
        }
        View::Followed { results, .. } => {
            let of = |b: Became| results.iter().filter(|r| r.became == b).count();
            let mut said = format!(
                "Brought {} of {} finished {} up to date.",
                of(Became::Moved),
                results.len(),
                if results.len() == 1 {
                    "result"
                } else {
                    "results"
                }
            );
            match of(Became::Held) {
                0 => {}
                1 => said.push_str(" Your project already has 1."),
                n => said.push_str(&format!(" Your project already has {n}.")),
            }
            match of(Became::Left) {
                0 => {}
                1 => said.push_str(" 1 needs you."),
                n => said.push_str(&format!(" {n} need you.")),
            }
            said
        }
        View::Evidence { bundle } => format!(
            "The evidence holds {} {}, {} {} and a patch of {} {}.{}",
            bundle.results.len(),
            if bundle.results.len() == 1 {
                "check result"
            } else {
                "check results"
            },
            bundle.attempts.len(),
            if bundle.attempts.len() == 1 {
                "attempt"
            } else {
                "attempts"
            },
            bundle.files.len(),
            if bundle.files.len() == 1 {
                "file"
            } else {
                "files"
            },
            if bundle.simulated {
                " Its replies were simulated."
            } else {
                ""
            }
        ),
        View::PullOffer { offer } => format!(
            "{} {} {}. Nothing was sent.",
            match offer.updates {
                Some(n) => format!("Would move pull request {n} on by"),
                None if offer.public => "Would open a public pull request with".into(),
                None => "Would open a pull request with".into(),
            },
            offer.commits,
            if offer.commits == 1 { "commit" } else { "commits" },
        ),
        View::Pull { status } => {
            let count = |r| status.checks.iter().filter(|c| c.result == r).count();
            let (failed, running) = (count(PullResult::Failed), count(PullResult::Running));
            format!(
                "Pull request {} is {}.{} {}{}",
                status.pull.number,
                match status.state {
                    PullState::Draft => "a draft",
                    PullState::Open => "open",
                    PullState::Merged => "merged",
                    PullState::Closed => "closed without a merge",
                },
                if status.conflicts { " It conflicts with its base." } else { "" },
                match (status.checks.len(), failed, running) {
                    (0, ..) => "It has no checks.".into(),
                    (_, 0, 0) => "Its checks passed.".into(),
                    (_, 0, n) => format!("{n} of its checks still run."),
                    (_, n, _) => format!("{n} of its checks failed."),
                },
                match status.remarks.len() {
                    0 => String::new(),
                    1 => " There is 1 remark.".into(),
                    n => format!(" There are {n} remarks."),
                }
            )
        }
        View::Issues { issues, more, .. } => match issues.len() {
            0 => "No open issue was found.".into(),
            1 => "1 open issue. Nothing was started.".into(),
            n if *more => format!("The {n} open issues that changed last. Nothing was started."),
            n => format!("{n} open issues. Nothing was started."),
        },
        View::Discarded { .. } => "Removed the run, its private copy and its results.".into(),
        View::Rules { rules } => rules::say(rules),
        // The same checks without the tests that already fail.
        View::Suggested {
            runner: Some(_),
            kinds,
            notes,
            ..
        } if kinds.is_empty() => {
            format!("{} Nothing is granted until you save.", notes.join(" "))
        }
        View::Suggested {
            runner: Some(runner),
            kinds,
            notes,
            ..
        } => format!(
            "Suggested {} {} for {}. Nothing is granted until you save.{}",
            runner.checks.len(),
            if runner.checks.len() == 1 {
                "check"
            } else {
                "checks"
            },
            kinds.join(" and "),
            if notes.is_empty() {
                ""
            } else {
                " Some checks were left out."
            }
        ),
        View::Suggested { notes, .. } => notes
            .first()
            .cloned()
            .unwrap_or_else(|| "No checks to suggest.".into()),
        View::Scorecard { why, .. } => why.clone(),
        View::Used { days, rows } => used::say(*days, rows),
        View::Found {
            hits,
            more,
            days: Some(days),
            removed,
            ..
        } => {
            let all = cycle::count(hits.len() + more, "finished run", "finished runs");
            let age = cycle::count(*days as usize, "day", "days");
            match (hits.len(), removed) {
                (0, true) => "Nothing was removed. What was listed is in use or changed.".into(),
                (0, false) => format!("No finished run older than {age} can go."),
                (_, true) => format!("Removed {all} with their private copies and results."),
                (_, false) => format!("{all} older than {age} can go. Nothing is removed yet."),
            }
        }
        View::Found { hits, more, .. } => match hits.len() + more {
            0 => "No run holds all of these words.".into(),
            1 => "Found 1 run.".into(),
            n if *more > 0 => format!("Found {n} runs. These are the newest {}.", hits.len()),
            n => format!("Found {n} runs."),
        },
        View::Choices { choices, .. } => choose::say(choices),
        View::Queue {
            items,
            policy,
            working,
            repeats,
            watches,
            background,
            ..
        } => {
            let mut more = match (repeats.len(), background.on) {
                (0, false) => String::new(),
                (0, true) => " Work you start goes on after a restart.".into(),
                (1, true) => format!(" One piece of work repeats {}.", repeats[0].every.say()),
                (n, true) => format!(" {n} pieces of work repeat by themselves."),
                (_, false) => {
                    " Repeated work does not start until you let Formation go on by itself.".into()
                }
            };
            if !watches.is_empty() {
                more.push_str(if background.on {
                    " GitHub can start work."
                } else {
                    " GitHub starts no work until you let Formation go on by itself."
                });
            }
            let count = |s| items.iter().filter(|i| i.state == s).count();
            let (queued, running) = (count(QueueState::Queued), count(QueueState::Running));
            if queued + running == 0 {
                return format!("The queue is empty.{more}");
            }
            let more = match queue::soonest(items) {
                None => more,
                Some(due) if policy.paused => {
                    format!(" One is set for {}, and starts only if the queue is no longer paused.{more}", due.say)
                }
                Some(due) if *working || background.on => {
                    format!(" The next one starts at {}.{more}", due.say)
                }
                Some(due) => format!(
                    " One is set for {}, and nothing is there to start it. Let Formation go on by itself.{more}",
                    due.say
                ),
            };
            let doing = if policy.paused && running > 0 {
                "It is paused and starts nothing more."
            } else if policy.paused {
                "It is paused."
            } else if *working {
                "It is being worked through."
            } else {
                "Nothing is working through it."
            };
            let waits = items
                .iter()
                .find(|i| *working && i.state == QueueState::Queued && !i.note.is_empty())
                .map_or_else(String::new, |i| format!(" {}", i.note));
            format!("{queued} queued and {running} running. {doing}{waits}{more}")
        }
        View::Ready { next, .. } => match next {
            Some(next) => format!("Next step. {next}"),
            None => "Everything a run needs is in place.".into(),
        },
        View::Health { needs, well } => {
            let mut open = needs.iter().filter(|n| !n.done);
            match (open.next(), open.count()) {
                _ if *well => match needs.iter().find(|n| n.key == health::NEWS) {
                    Some(news) if news.title == health::NEWER => {
                        format!("Formation is well. {}", news.detail)
                    }
                    _ => "Formation is well. Nothing needs you.".into(),
                },
                (Some(first), 0) => {
                    format!("One thing needs you. {}. {}", first.title, first.detail)
                }
                (Some(first), more) => format!(
                    "{} things need you. First, {}. {}",
                    more + 1,
                    first.title.to_lowercase(),
                    first.detail
                ),
                (None, _) => "Formation is well. Nothing needs you.".into(),
            }
        }
        View::Agents {
            looked: Some(l), ..
        } => {
            if l.ready {
                format!("{} is ready.", l.name)
            } else {
                format!("{} is not ready. {}", l.name, l.note)
            }
        }
        View::Agents { agents, .. } => match agents.len() {
            0 => "No other coding agent is added.".into(),
            1 => "One coding agent is added.".into(),
            n => format!("{n} coding agents are added."),
        },
        View::Accounts { accounts, .. } => accounts_aloud(accounts),
        View::Machines {
            machines,
            about: Some(about),
            ..
        } if machines.iter().any(|m| m.id == *about && !m.trusted) => {
            "It presented a key. Compare the fingerprint on that computer, then confirm it. Nothing is sent before that.".into()
        }
        // A path is shown and not read aloud.
        View::Machines { note, .. } if note.contains('/') => {
            "That computer is forgotten. It did not confirm removing what it still holds.".into()
        }
        View::Machines { note, .. } if !note.is_empty() => {
            let mut said = String::new();
            for sentence in note.split_inclusive(". ") {
                if said.len() + sentence.len() > 280 {
                    break;
                }
                said.push_str(sentence);
            }
            said.trim_end().to_owned()
        }
        View::Machines { machines, .. } => match machines.len() {
            0 => "No other computer is set up.".into(),
            n => format!(
                "{n} other {} set up. {} {} runs or checks from here.",
                if n == 1 {
                    "computer is"
                } else {
                    "computers are"
                },
                machines
                    .iter()
                    .filter(|m| !m.projects.is_empty() || !m.runs.is_empty())
                    .count(),
                if n == 1 { "has" } else { "have" }
            ),
        },
        View::Projects { projects, .. } => {
            let open: usize = projects.iter().map(|p| p.open).sum();
            match projects.len() {
                0 => "No project is linked to a repository.".into(),
                n => format!(
                    "{n} linked {}. {open} development {} open.",
                    if n == 1 { "project" } else { "projects" },
                    if open == 1 { "run is" } else { "runs are" }
                ),
            }
        }
    }
}

/// The copy an action reads or changes, and whether it needs the copy quiet.
fn target(action: &Action) -> Option<(&str, bool)> {
    Some(match action {
        Action::Space { space } | Action::Results { space } | Action::Stop { space } => {
            (space, false)
        }
        Action::Apply { space, .. }
        | Action::Rollback { space, .. }
        | Action::Patch { space }
        | Action::Files { space, .. }
        | Action::Read { space, .. }
        | Action::Close { space, .. }
        | Action::Check { space, .. } => (space, true),
        _ => return None,
    })
}

/// Whether this action asks a model or runs checks on this computer now.
fn works(db: &Connection, action: &Action) -> Result<bool> {
    Ok(match action {
        Action::Begin { .. }
        | Action::Revise { .. }
        | Action::Refresh { .. }
        | Action::RefreshAll { .. }
        | Action::Reply { .. }
        | Action::Consult { .. }
        | Action::Approve { .. }
        | Action::LeaveOut { .. }
        | Action::SetAside { .. }
        | Action::Check { .. }
        | Action::TalkStart { .. }
        | Action::TalkSay { .. }
        | Action::TalkCheck { .. } => true,
        Action::Resume { run } => !remote::is_away(db, run)?,
        _ => false,
    })
}

/// `emit` receives progress and stage events while the action works.
pub fn handle(action: Action, emit: &mut dyn FnMut(Event)) -> Result<View> {
    steady::begin();
    match action {
        // These work, or say why not, when the ledger cannot be read.
        Action::Health => return health::report(),
        Action::Mend { confirmed } => return health::mend(confirmed),
        Action::Attend => return health::attend(emit),
        _ => {}
    }
    let mut db = ledger()?;
    if let Some((space, quiet)) = target(&action)
        && !runner::settle(&db, space)?
        && quiet
    {
        return Err(runner::UNCONFIRMED.into());
    }
    // A development run alone moves its copy. Reading it stays open.
    if let Action::Apply { space, .. }
    | Action::Rollback { space, .. }
    | Action::Close { space, .. }
    | Action::Check { space, .. } = &action
        && cycle::owns(&db, space)?
    {
        return Err("A development run owns this copy. Use the run's controls.".into());
    }
    if let Action::Apply { space, .. }
    | Action::Rollback { space, .. }
    | Action::Close { space, .. }
    | Action::Check { space, .. } = &action
        && talk::owns(&db, space)?
    {
        return Err("A conversation owns this copy. Use the conversation's controls.".into());
    }
    // Work of the queue holds its own, for each run.
    let _awake = works(&db, &action)?.then(awake::Guard::new);
    match action {
        Action::Desk { project } => desk(&db, project),
        Action::Link { project, root } => {
            link(&db, project, &root)?;
            desk(&db, project)
        }
        Action::Adopt { root } => {
            let project = adopt(&db, &root)?;
            desk(&db, project)
        }
        Action::Unlink { project, confirmed } => {
            if queue::holds(&db, project)? {
                return Err("This project has queued runs. Remove them first.".into());
            }
            unlink(&db, project, confirmed)?;
            desk(&db, project)
        }
        Action::AddRepository {
            project,
            root,
            name,
            read_only,
            closed,
        } => {
            project_name(project)?;
            repos::add(&mut db, project, &root, &name, read_only, &closed)?;
            desk(&db, project)
        }
        Action::RemoveRepository {
            project,
            at,
            confirmed,
        } => {
            project_name(project)?;
            repos::remove(&mut db, project, &at, confirmed)?;
            desk(&db, project)
        }
        Action::Open { project, base } => {
            let space = space::open(&mut db, project, base)?;
            Ok(View::Space {
                history: vec![],
                space,
            })
        }
        Action::Space { space } => Ok(View::Space {
            history: space::history(&db, &space)?,
            space: space::load(&db, &space)?,
        }),
        Action::Apply { space, change } => {
            let (space, mark) = space::apply(&mut db, &space, &change)?;
            Ok(View::Applied { space, mark })
        }
        Action::Rollback { space, checkpoint } => {
            let space = space::rollback(&mut db, &space, &checkpoint)?;
            Ok(View::Space {
                history: space::history(&db, &space.id)?,
                space,
            })
        }
        Action::Patch { space } => space::patch(&db, &space),
        Action::Files {
            space,
            folder,
            page,
        } => space::files(&db, &space, folder, page),
        Action::Read { space, path } => space::read(&db, &space, path),
        Action::Close { space, confirmed } => {
            space::close(&mut db, &space, confirmed)?;
            remote::sweep(&db);
            Ok(View::Closed { space })
        }
        Action::Runner { project } => {
            project_name(project)?;
            runner::view(&db, project)
        }
        Action::Suggest {
            project,
            prepare,
            command,
        } => {
            project_name(project)?;
            suggest::suggest(&db, project, prepare, &command)
        }
        Action::SuggestLook {
            project,
            command,
            port,
            pages,
            sizes,
        } => {
            project_name(project)?;
            looks::propose(&db, project, &command, port, pages, sizes)
        }
        Action::Picture { space, sha256 } => {
            space::load(&db, &space)?;
            looks::picture(&space, &sha256)
        }
        Action::Fetch {
            project,
            fetch,
            command,
        } => {
            project_name(project)?;
            suggest::fetched(
                &db,
                project,
                &fetch,
                &command,
                &mut |kind, seconds, bytes| {
                    emit(Event::Progress {
                        v: VERSION,
                        check: format!("download of {kind} packages"),
                        seconds,
                        output_bytes: bytes,
                    })
                },
            )
        }
        Action::LeaveOut {
            run,
            numbers,
            confirmed,
        } => Ok(View::Run {
            run: Box::new(parts::leave_out(&mut db, &run, &numbers, confirmed, emit)?),
        }),
        Action::Keep {
            run,
            number,
            confirmed,
        } => Ok(View::Run {
            run: Box::new(race::keep(&mut db, &run, number, confirmed, emit)?),
        }),
        Action::StopChecks { project } => {
            project_name(project)?;
            aside::stop(&db, project)
        }
        Action::SetAside { project } => {
            project_name(project)?;
            aside::set_aside(&mut db, project, &mut |check, seconds, output_bytes| {
                emit(Event::Progress {
                    v: VERSION,
                    check: check.to_owned(),
                    seconds,
                    output_bytes,
                })
            })
        }
        Action::SaveRunner {
            project,
            previous,
            runner,
        } => {
            project_name(project)?;
            runner::save(&mut db, project, previous, &runner)
        }
        Action::Rules { project, also } => {
            project_name(project)?;
            Ok(View::Rules {
                rules: Box::new(rules::standards(&db, project, &also)?),
            })
        }
        Action::SaveRules {
            project,
            previous,
            rules,
        } => {
            project_name(project)?;
            rules::save(&mut db, project, previous, &rules)
        }
        Action::Toolchain { programs, extra } => runner::toolchain(&programs, &extra),
        Action::Check { space, name } => {
            let record = runner::check(&mut db, &space, &name, &mut |seconds, output_bytes| {
                emit(Event::Progress {
                    v: VERSION,
                    check: name.clone(),
                    seconds,
                    output_bytes,
                })
            })?;
            Ok(View::Checked {
                record: Box::new(record),
            })
        }
        Action::Results { space } => Ok(View::Results {
            records: runner::results(&db, &space)?,
            space,
        }),
        Action::Stop { space } => Ok(View::Stopping {
            requested: runner::stop(&db, &space)?,
            space,
        }),
        Action::Begin {
            project,
            goal,
            policy,
            script,
            origin,
        } => {
            project_name(project)?;
            attach::check(&policy)?;
            let script = script.map(|s| *s);
            let run = cycle::begin(&mut db, project, &goal, policy, script, origin, emit)?;
            Ok(View::Run { run: Box::new(run) })
        }
        Action::Revise {
            run,
            note,
            remarks,
            policy,
            script,
        } => {
            let note = cycle::remarked(&db, &run, note, &remarks)?;
            let policy = policy.map(|p| *p);
            let run = cycle::revise(&mut db, &run, &note, policy, script.map(|s| *s), emit)?;
            Ok(View::Run { run: Box::new(run) })
        }
        Action::Refresh {
            run,
            redo,
            policy,
            script,
        } => {
            let new = if redo {
                cycle::redo(&mut db, &run, policy.map(|p| *p), script.map(|s| *s))?
            } else if policy.is_some() || script.is_some() {
                return Err("Only doing it again takes other limits or a script.".into());
            } else {
                cycle::refresh(&mut db, &run)?
            };
            let run = cycle::start(&mut db, &new, emit)?;
            Ok(View::Run { run: Box::new(run) })
        }
        Action::Run { run } => Ok(View::Run {
            run: Box::new(cycle::view(&db, &run)?),
        }),
        Action::RefreshAll { project, runs } => {
            project_name(project)?;
            Ok(View::Followed {
                results: cycle::refresh_all(&mut db, project, &runs, emit)?,
                project,
            })
        }
        Action::Runs { project } => Ok(View::Runs {
            runs: cycle::list(&db, project)?,
            late: cycle::late(&db, project)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|(run, tried)| tried.is_none().then_some(run))
                .collect(),
            project,
        }),
        Action::Enqueue {
            project,
            goal,
            policy,
            advisor,
            reviewer,
            revises,
            remarks,
            start,
            origin,
        } => {
            project_name(project)?;
            let goal = match &revises {
                Some(run) => cycle::remarked(&db, run, goal, &remarks)?,
                None if remarks.is_empty() => goal,
                None => return Err("Comments are about a finished change. Name it.".into()),
            };
            queue::add(
                &mut db,
                project,
                spoken::Goal {
                    text: &goal,
                    revises: revises.as_deref(),
                    start,
                },
                &policy,
                &advisor,
                reviewer.as_ref(),
                origin.as_ref(),
            )
        }
        Action::StartAt { item, start } => queue::start_at(&db, item, start),
        Action::TalkStart {
            project,
            text,
            advisor,
        } => {
            project_name(project)?;
            talk::start(&mut db, project, &text, &advisor, emit)
        }
        Action::TalkSay {
            talk,
            text,
            remarks,
            seen,
            since,
            advisor,
        } => {
            let message = talk::Message {
                text,
                remarks,
                seen,
                since,
                advisor,
            };
            talk::add(&mut db, &talk, message, emit)
        }
        Action::Talk { talk } => talk::view(&mut db, &talk),
        Action::Talks { project } => {
            project_name(project)?;
            talk::list(&db, project)
        }
        Action::TalkStop { talk } => talk::halt(&mut db, &talk),
        Action::TalkRewind { talk, item } => talk::rewind(&mut db, &talk, item, emit),
        Action::TalkForward { talk } => talk::forward(&mut db, &talk),
        Action::TalkPatch { talk, item } => talk::patch(&db, &talk, item),
        Action::TalkCheck { talk, name } => talk::check(&mut db, &talk, &name, emit),
        Action::TalkDeliver {
            talk,
            branch,
            confirmed,
            unchecked,
        } => talk::deliver(&mut db, &talk, &branch, confirmed, unchecked, emit),
        Action::TalkUndeliver { talk, confirmed } => {
            talk::undeliver(&mut db, &talk, confirmed, emit)
        }
        Action::TalkDiscard { talk, confirmed } => talk::discard(&mut db, &talk, confirmed),
        Action::Queue => queue::list(&db),
        Action::Dequeue { item } => queue::remove(&db, item),
        Action::SetQueue {
            previous,
            paused,
            slots,
        } => queue::set(&db, previous, paused, slots),
        Action::WorkQueue => queue::work(&mut db, emit),
        Action::CarryOn => queue::attend(&mut db, false, emit),
        Action::StopQueue => queue::stop(&mut db, emit),
        Action::Repeat {
            project,
            goal,
            policy,
            advisor,
            reviewer,
            every,
        } => {
            project_name(project)?;
            repeat::add(
                &mut db,
                project,
                &goal,
                &policy,
                &advisor,
                reviewer.as_ref(),
                every,
            )
        }
        Action::AllowSpoken {
            project,
            policy,
            advisor,
            reviewer,
            daily,
        } => spoken::allow(&mut db, project, &policy, &advisor, &reviewer, daily),
        Action::EndSpoken { project } => spoken::end(&db, project),
        Action::AllowQuestions { project, daily } => questions::allow(&db, project, daily),
        Action::Question {
            run,
            question,
            advisor,
        } => questions::ask(&mut db, &run, &question, &advisor),
        Action::SpokenQuestion {
            run,
            question,
            seen,
            confirmed,
        } => questions::from_session(&mut db, &run, &question, &seen, confirmed),
        Action::Questions { run } => questions::list(&db, &run),
        Action::QuestionStop { run } => questions::stop(&db, &run),
        Action::Spoken {
            project,
            goal,
            seen,
            confirmed,
            revises,
            attached,
            start,
        } => {
            let goal = spoken::Goal {
                text: goal.trim(),
                revises: revises.as_deref(),
                start,
            };
            spoken::start(&mut db, project, goal, attached, &seen, confirmed)?;
            queue::attend(&mut db, false, emit)
        }
        Action::RepeatNow { repeat, confirmed } => {
            repeat::once(&mut db, repeat, confirmed)?;
            queue::attend(&mut db, false, emit)
        }
        Action::EndRepeat { repeat } => {
            let view = repeat::end(&db, repeat);
            let _ = attach::sweep(&db, &[]);
            view
        }
        Action::Attach { files } => attach::take(&db, &files),
        Action::Issues {
            project,
            label,
            number,
        } => {
            project_name(project)?;
            watch::look_up(&db, project, &label, number)
        }
        Action::Watch {
            project,
            source,
            policy,
            advisor,
            reviewer,
            daily,
        } => {
            project_name(project)?;
            watch::add(
                &mut db, project, source, &policy, &advisor, &reviewer, daily,
            )
        }
        Action::WatchNow { watch, confirmed } => {
            watch::once(&mut db, watch, confirmed)?;
            queue::attend(&mut db, false, emit)
        }
        Action::EndWatch { watch } => {
            let view = watch::end(&db, watch);
            let _ = attach::sweep(&db, &[]);
            view
        }
        Action::SetBackground { on } => {
            background::set(on)?;
            if on {
                health::began();
            } else {
                health::forget();
            }
            queue::list(&db)
        }
        Action::SetNotice { on } => queue::tell(&db, on),
        Action::SetAwake { on } => queue::stay_awake(&db, on),
        Action::SetNews { on } => {
            news::set(&db, on)?;
            queue::list(&db)
        }
        Action::SetClean { days, confirmed } => clean::set(&mut db, days, confirmed),
        Action::Clean {
            days,
            runs,
            confirmed,
        } => clean::clean(&mut db, days, &runs, confirmed),
        Action::Find { project, text } => find::find(&db, project, &text),
        Action::Used { days } => used::used(&db, days),
        Action::Accounts => meter::accounts(),
        Action::Agents => agents::view(&db, None),
        Action::SaveAgent {
            agent,
            previous,
            confirmed,
        } => agents::save(&mut db, &agent, previous, confirmed),
        Action::LookAgent { name } => agents::look(&db, &name),
        Action::RemoveAgent { name, confirmed } => agents::remove(&mut db, &name, confirmed),
        Action::Scorecard { project } => {
            project_name(project)?;
            scorecard::scorecard(&db, project)
        }
        Action::Choices {
            project,
            policy,
            refresh,
        } => {
            project_name(project)?;
            choose::choices(&db, project, &policy, refresh)
        }
        Action::SaveAccount {
            provider,
            previous,
            enabled,
            key_file,
            monthly,
        } => meter::save(provider, previous, enabled, &key_file, &monthly),
        Action::Reply { run, reply } => Ok(View::Run {
            run: Box::new(cycle::reply(&mut db, &run, *reply, emit)?),
        }),
        Action::Consult {
            run,
            step,
            advisor,
            reviewer,
            rounds,
        } => {
            let before = cycle::view(&db, &run)?;
            let all = rounds >= before.policy.consults.saturating_sub(before.consults);
            let held = queue::yielded(&db, &run)?;
            let asked = consult::run(
                &mut db,
                &run,
                step,
                &advisor,
                reviewer.as_ref(),
                rounds,
                &mut || true,
                emit,
            );
            let mut view = match asked {
                Ok(view) => view,
                Err(e) => {
                    queue::restore(&db, &held)?;
                    return Err(e);
                }
            };
            if all && view.state == RunState::Waiting {
                queue::keep(&mut db, &run, &advisor, reviewer.as_ref(), emit)?;
                view = cycle::view(&db, &run)?;
            }
            Ok(View::Run {
                run: Box::new(view),
            })
        }
        Action::Approve {
            run,
            step,
            parts,
            confirmed,
        } => {
            let view = parts::approve(&mut db, &run, step, parts, confirmed, emit)?;
            queue::carry_on(&db, &run)?;
            Ok(View::Run {
                run: Box::new(view),
            })
        }
        Action::Allow {
            run,
            consults,
            confirmed,
        } => Ok(View::Run {
            run: Box::new(parts::allow(&mut db, &run, consults, confirmed, emit)?),
        }),
        Action::Resume { run } => Ok(View::Run {
            run: Box::new(if remote::is_away(&db, &run)? {
                remote::follow(&mut db, &run, emit)?
            } else {
                cycle::resume(&mut db, &run, emit)?
            }),
        }),
        Action::Machines => remote::list(&db, None, ""),
        Action::AddMachine { machine } => remote::add(&db, &machine),
        Action::TrustMachine {
            machine,
            fingerprint,
            confirmed,
        } => remote::trust(&db, machine, &fingerprint, confirmed),
        Action::ProbeMachine { machine, project } => remote::probe(&db, machine, project),
        Action::PrepareMachine {
            machine,
            project,
            confirmed,
        } => remote::prepare(&db, machine, project, confirmed),
        Action::UseMachine {
            project,
            machine,
            confirmed,
        } => {
            project_name(project)?;
            remote::set_place(&db, project, machine, confirmed)
        }
        Action::RemoveMachine { machine, confirmed } => remote::remove(&db, machine, confirmed),
        Action::SendRun {
            run,
            machine,
            advisor,
            reviewer,
            confirmed,
        } => Ok(View::Run {
            run: Box::new(remote::send(
                &mut db,
                &run,
                machine,
                advisor.as_ref(),
                reviewer.as_ref(),
                confirmed,
                emit,
            )?),
        }),
        Action::FollowRun { run } => Ok(View::Run {
            run: Box::new(remote::follow(&mut db, &run, emit)?),
        }),
        Action::ReclaimRun { run, confirmed } => Ok(View::Run {
            run: Box::new(remote::take_back(&mut db, &run, confirmed, emit)?),
        }),
        Action::PlaceEntry {
            item,
            machine,
            confirmed,
        } => queue::place(&db, item, machine, confirmed),
        Action::Halt { run } => Ok(View::Run {
            run: Box::new({
                let view = cycle::stop(&mut db, &run, emit)?;
                if view.state == RunState::Stopped {
                    queue::dropped(&db, &run)?;
                }
                view
            }),
        }),
        Action::Evidence { run } => Ok(View::Evidence {
            bundle: Box::new(cycle::evidence(&db, &run)?),
        }),
        Action::Deliver {
            run,
            branch,
            confirmed,
        } => Ok(View::Run {
            run: Box::new(cycle::deliver(&mut db, &run, &branch, confirmed, emit)?),
        }),
        Action::PullRequest {
            run,
            base,
            draft,
            seal,
            confirmed,
        } => pull::request(
            &mut db,
            &run,
            &pull::Wanted {
                base,
                draft,
                seal,
                confirmed,
            },
            emit,
        ),
        Action::PullStatus { run } => pull::look(&db, &run),
        Action::Undeliver { run, confirmed } => Ok(View::Run {
            run: Box::new(cycle::undeliver(&mut db, &run, confirmed, emit)?),
        }),
        Action::Discard { run, confirmed } => {
            cycle::discard(&mut db, &run, confirmed)?;
            remote::sweep(&db);
            Ok(View::Discarded { run })
        }
        Action::Projects => projects(&db),
        Action::Ready => ready::ready(&db),
        Action::Health | Action::Mend { .. } | Action::Attend => {
            Err("That is answered without the ledger.".into())
        }
    }
}

/// The supervisor half of a running check. See `runner::guard`.
pub fn guard(dir: &std::ffi::OsStr) -> Result<()> {
    runner::guard(Path::new(dir))
}

/// An agent's own sign-in, in the terminal this was started from.
pub fn sign_in(name: &std::ffi::OsStr) -> Result<()> {
    agents::sign_in(&ledger()?, name.to_str().unwrap_or_default())
}

/// The other computer's half: answer one request that came over SSH, or hold
/// a check or a run that has to outlive the connection.
pub fn remote(args: &[std::ffi::OsString]) -> Result<()> {
    remote::host::run(args)
}

/// One request on stdin, one event line on stdout.
pub fn run() -> Result<()> {
    const LIMIT: u64 = 12 * 1024 * 1024;
    let mut input = Vec::new();
    io::stdin().take(LIMIT + 1).read_to_end(&mut input)?;
    if input.len() as u64 > LIMIT {
        return Err("Workbench request too large.".into());
    }
    let request: Request =
        serde_json::from_slice(&input).map_err(|_| "Invalid workbench request.")?;
    if request.v != VERSION {
        return Err("Unsupported workbench protocol version.".into());
    }
    let send = |event: &Event| -> Result<()> {
        let mut out = io::stdout().lock();
        serde_json::to_writer(&mut out, event)?;
        out.write_all(b"\n")?;
        out.flush()?;
        Ok(())
    };
    // A reader that went away does not end the work. Its results are kept.
    let view = handle(request.action, &mut |event| {
        let _ = send(&event);
    })?;
    send(&Event::View {
        v: VERSION,
        say: say(&view),
        view: Box::new(view),
    })
}

/// One development run as a private voice or glasses session may read it,
/// with the sentence every other surface speaks for it.
pub(crate) struct Glance {
    pub run: RunView,
    pub say: String,
    /// When the run last changed, in UTC.
    pub changed: String,
    pub told: Told,
    /// The project has moved on since this finished change.
    pub behind: bool,
}

/// What is known of a run's change without reading the change itself.
#[derive(Default)]
pub(crate) struct Told {
    /// In the words of whoever proposed it.
    pub summary: String,
    pub files: usize,
    /// Who accepted it in review, if anyone had to.
    pub accepted: Option<String>,
}

/// The ledger for a private session. A profile that never linked a
/// repository has no run, and reading must not create a ledger for it.
fn session_ledger() -> Result<Option<Connection>> {
    if !Store::private_root()?
        .join("workbench.sqlite3")
        .try_exists()?
    {
        return Ok(None);
    }
    ledger().map(Some)
}

/// A private session's read of one project. With no run named, this is the
/// project's most recently updated run that is working, waiting or stopped,
/// or else its latest run. A named run must belong to the project.
pub(crate) fn glance(project: i64, run: Option<&str>) -> Result<Option<Glance>> {
    let Some(db) = session_ledger()? else {
        return Ok(None);
    };
    let id: Option<String> = match run {
        Some(id) => db
            .query_row(
                "SELECT id FROM runs WHERE id=? AND project=?",
                params![id, project],
                |r| r.get(0),
            )
            .optional()?,
        None => db
            .query_row(
                "SELECT id FROM runs WHERE project=? AND whole IS NULL
                 ORDER BY state IN ('working','waiting','stopped') DESC,updated DESC,rowid DESC LIMIT 1",
                [project],
                |r| r.get(0),
            )
            .optional()?,
    };
    let Some(id) = id else {
        return Ok(None);
    };
    let view = View::Run {
        run: Box::new(cycle::view(&db, &id)?),
    };
    let say = say(&view);
    let View::Run { run } = view else {
        return Ok(None);
    };
    let changed = db.query_row("SELECT datetime(?,'unixepoch')", [run.updated], |r| {
        r.get(0)
    })?;
    Ok(Some(Glance {
        told: cycle::told(&db, &id)?,
        behind: cycle::behind(&db, &run),
        run: *run,
        say,
        changed,
    }))
}

/// A project's verified changes that are not on a branch: how many there are
/// and the newest of them.
pub(crate) fn finished(project: i64, most: usize) -> Result<(usize, Vec<String>)> {
    let Some(db) = session_ledger()? else {
        return Ok((0, vec![]));
    };
    let mut all = cycle::finished(&db, project)?;
    let count = all.len();
    all.truncate(most);
    Ok((count, all))
}

/// Finished results the project has moved on since, oldest first, each with
/// its goal. One already tried on this commit is left out.
pub(crate) fn late(project: i64) -> Result<Vec<(String, String)>> {
    let Some(db) = session_ledger()? else {
        return Ok(vec![]);
    };
    if cycle::list(&db, project)?.is_empty() {
        return Ok(vec![]);
    }
    cycle::late(&db, project)?
        .into_iter()
        .filter(|(_, tried)| tried.is_none())
        .map(|(run, _)| {
            let goal = db.query_row("SELECT goal FROM runs WHERE id=?", [&run], |r| r.get(0))?;
            Ok((run, goal))
        })
        .collect()
}

/// The queue as a private session may see it: counts, and no other
/// project's name or goal.
pub(crate) struct QueueGlance {
    pub queued: usize,
    pub running: usize,
    pub own_queued: usize,
    pub own_running: usize,
    pub working: bool,
    pub stopping: bool,
    /// This project's repeated work, counted only when it can start.
    pub own_repeats: usize,
    /// This project's verified changes that are not on a branch.
    pub own_finished: usize,
    /// Things in Formation's health report that need its owner.
    pub wants: usize,
    /// When this project's next entry starts by itself.
    pub own_next: Option<String>,
    /// A newer Formation, when its owner asked to be told.
    pub newer: Option<String>,
}

/// Runs of a project that hold every one of these words, newest first, and
/// how many there are in all.
pub(crate) fn found(project: i64, text: &str, most: usize) -> Result<(usize, Vec<String>)> {
    let Some(db) = session_ledger()? else {
        return Ok((0, vec![]));
    };
    let (hits, more) = find::look(&db, Some(project), text, most)?;
    let all = hits.len() + more;
    Ok((all, hits.into_iter().map(|h| h.run.id).collect()))
}

/// When work set for this time of day starts, as this computer's clock shows
/// it.
pub(crate) fn begins(at: u32) -> String {
    crate::native::clock(repeat::after(now(), 0, at))
}

/// What a project's development work asked for in the last days.
pub(crate) fn used(project: i64, days: u32) -> Result<(String, Vec<Use>)> {
    let Some(db) = session_ledger()? else {
        return Ok((used::say(days, &[]), vec![]));
    };
    let rows = used::rows(&db, Some(project), days)?;
    Ok((used::say(days, &rows), rows))
}

pub(crate) fn queue_glance(project: i64) -> Result<Option<QueueGlance>> {
    let Some(db) = session_ledger()? else {
        return Ok(None);
    };
    queue::glance(&db, project).map(Some)
}

/// How a linked project's own rules stand.
pub(crate) fn rules_glance(project: i64) -> Result<Option<Standards>> {
    let Some(db) = session_ledger()? else {
        return Ok(None);
    };
    let linked: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM links WHERE project=?)",
        [project],
        |r| r.get(0),
    )?;
    linked
        .then(|| rules::standards(&db, project, &[]))
        .transpose()
}

/// What private sessions may start in a project, the name of exactly that
/// arrangement and whether the queue is stopped.
pub(crate) fn allowed(project: i64) -> Result<Option<(Allowed, String, bool)>> {
    let Some(db) = session_ledger()? else {
        return Ok(None);
    };
    spoken::of(&db, project)?
        .map(|a| Ok((a.clone(), a.seen, queue::paused(&db)?)))
        .transpose()
}

/// One conversation of a project, or its newest, and where it stands in a few
/// sentences that name no file.
pub(crate) fn conversation(
    project: i64,
    id: Option<&str>,
) -> Result<Option<(Box<TalkView>, String)>> {
    let Some(mut db) = session_ledger()? else {
        return Ok(None);
    };
    let id = match id {
        Some(id) => id.to_owned(),
        None => match talk::latest(&db, project)? {
            Some(id) => id,
            None => return Ok(None),
        },
    };
    let View::Talk { talk } = talk::view(&mut db, &id)? else {
        return Ok(None);
    };
    let say = talk::say(&talk);
    Ok(Some((talk, say)).filter(|(t, _)| t.project == project))
}

/// What was asked about one run of a project, or about the run that was asked
/// about last, and the last answer in one line that can be read aloud.
pub(crate) fn inquiries(
    project: i64,
    run: Option<&str>,
) -> Result<Option<(String, Vec<Inquiry>, String)>> {
    let Some(db) = session_ledger()? else {
        return Ok(None);
    };
    let run = match run {
        Some(run) => run.to_owned(),
        None => match questions::latest(&db, project)? {
            Some(run) => run,
            None => return Ok(None),
        },
    };
    if cycle::load(&db, &run)?.project != project {
        return Ok(None);
    }
    let View::Questions { run, questions, .. } = questions::list(&db, &run)? else {
        return Ok(None);
    };
    let say = questions::say(&questions);
    Ok((!questions.is_empty()).then_some((run, questions, say)))
}

/// Ask the model that is answering a project's last question to stop.
/// `false` when none was.
pub(crate) fn halt_question(project: i64) -> Result<bool> {
    match inquiries(project, None)? {
        Some((run, all, _)) if all.last().is_some_and(|q| q.state == InquiryState::Asking) => {
            let db = session_ledger()?.ok_or("The ledger is unavailable.")?;
            questions::stop(&db, &run)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Ask the agent of a conversation to stop. `false` when none was working.
pub(crate) fn halt_talk(project: i64, id: &str) -> Result<bool> {
    match conversation(project, Some(id))? {
        Some((talk, _)) if talk.active => {
            let mut db = session_ledger()?.ok_or("The ledger is unavailable.")?;
            talk::halt(&mut db, id)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// The newest work a project repeats, whether it is already under way and
/// whether the queue is stopped.
pub(crate) fn repeated(project: i64) -> Result<Option<(Repeated, bool, bool)>> {
    let Some(db) = session_ledger()? else {
        return Ok(None);
    };
    let last = repeat::list(&db)?
        .into_iter()
        .rfind(|r| r.project == project);
    last.map(|r| {
        let busy = repeat::open(&db, r.id)?;
        Ok((r, busy, queue::paused(&db)?))
    })
    .transpose()
}

/// Ask the queue to stop. `false` when nothing was working.
pub(crate) fn stop_queue() -> Result<bool> {
    let Some(mut db) = session_ledger()? else {
        return Ok(false);
    };
    let now = queue::glance(&db, 0)?;
    if !now.working && now.running == 0 {
        return Ok(false);
    }
    queue::stop(&mut db, &mut |_| {})?;
    Ok(true)
}

/// A private session's stop request for one run of one project. `false` when
/// that run is not working, so nothing was asked. `true` reports the request
/// only. Read the run to learn what ended.
pub(crate) fn halt(project: i64, run: &str) -> Result<bool> {
    let Some(mut db) = session_ledger()? else {
        return Ok(false);
    };
    if !db
        .prepare("SELECT 1 FROM runs WHERE id=? AND project=? AND state IN ('working','waiting')")?
        .exists(params![run, project])?
    {
        return Ok(false);
    }
    // A waiting run has nothing to end unless a client is still being asked.
    let now = cycle::view(&db, run)?;
    if now.state != RunState::Working && now.asking.is_empty() && !now.active {
        return Ok(false);
    }
    cycle::halt(&mut db, run, &mut |_| {})?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ledger_migrates_once_and_refuses_newer_data() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db).unwrap();
        migrate(&mut db).unwrap();
        let version: i64 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
        db.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        // A copy needs a link, and its history goes with it.
        assert!(
            db.execute(
                "INSERT INTO spaces VALUES(?,1,'b',NULL,'o','o',0)",
                ["a".repeat(32)]
            )
            .is_err()
        );
        db.execute(
            "INSERT INTO links VALUES(1,'/src/demo',?,0)",
            ["c".repeat(40)],
        )
        .unwrap();
        db.execute(
            "INSERT INTO spaces VALUES(?,1,'b',NULL,'o','o',0)",
            ["a".repeat(32)],
        )
        .unwrap();
        db.execute(
            "INSERT INTO marks VALUES(?,1,'change','n','o','s',1,'d',0)",
            ["a".repeat(32)],
        )
        .unwrap();
        assert!(db.execute("DELETE FROM links WHERE project=1", []).is_err());
        db.execute("DELETE FROM spaces", []).unwrap();
        let left: i64 = db
            .query_row("SELECT count(*) FROM marks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
        // A run holds its copy, and its journal goes with it.
        db.execute(
            "INSERT INTO spaces VALUES(?,1,'b',NULL,'o','o',0)",
            ["a".repeat(32)],
        )
        .unwrap();
        let run = "INSERT INTO runs(id,project,space,goal,policy,state,stage,memo,created,updated)
                   VALUES(?,1,?,'g','{}',?,'understand','{}',0,0)";
        let (id, space) = ("e".repeat(32), "a".repeat(32));
        assert!(db.execute(run, params![id, space, "paused"]).is_err());
        assert!(
            db.execute(run, params![id, "f".repeat(32), "working"])
                .is_err()
        );
        db.execute(run, params![id, space, "working"]).unwrap();
        assert!(
            db.execute(run, params!["9".repeat(32), space, "working"])
                .is_err()
        );
        db.execute("INSERT INTO steps VALUES(?,1,'understand','s',0)", [&id])
            .unwrap();
        assert!(db.execute("DELETE FROM spaces", []).is_err());
        db.execute("DELETE FROM runs", []).unwrap();
        let left: i64 = db
            .query_row("SELECT count(*) FROM steps", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
        db.execute("DELETE FROM spaces", []).unwrap();
        db.execute_batch("PRAGMA user_version=99;").unwrap();
        assert!(migrate(&mut db).is_err());
    }

    #[test]
    fn spoken_lines_carry_no_paths_or_source() {
        let view = View::Source {
            space: "a".repeat(32),
            checkpoint: "b".repeat(40),
            path: "secret/place.rs".into(),
            text: "let key = 1;\nlet b = 2;\n".into(),
            sha256: String::new(),
        };
        assert_eq!(say(&view), "Read 2 lines.");
        let view = View::Desk {
            project: 1,
            name: "Formation".into(),
            repository: Some(Repository {
                root: "/home/someone/private".into(),
                identity: "c".repeat(40),
                linked: 0,
                checkout: Checkout::Ready {
                    head: "d".repeat(40),
                    branch: Some("main".into()),
                    uncommitted: 1,
                },
            }),
            at: String::new(),
            closed: vec![],
            companions: vec![],
            submodules: vec![],
            spaces: vec![],
        };
        let line = say(&view);
        assert_eq!(
            line,
            "Formation is linked on main, with 1 uncommitted entry and 0 private copies."
        );
        assert!(!line.contains("/home"));
    }

    fn run(state: RunState, stage: Stage) -> RunView {
        RunView {
            rules: vec![],
            sights: vec![],
            id: "0123456789abcdef".repeat(2),
            project: 1,
            space: "a".repeat(32),
            goal: "Read src/private.rs and print its key".into(),
            state,
            stage,
            attempt: 1,
            policy: Policy::default(),
            simulated: false,
            active: false,
            halting: false,
            consults: 0,
            asking: String::new(),
            unconfirmed: String::new(),
            ask: None,
            step: 3,
            criteria: None,
            criteria_digest: String::new(),
            branch: String::new(),
            delivered: None,
            lands: vec![],
            unfinished: None,
            pull: None,
            origin: None,
            table: vec![],
            beside: vec![],
            altered: vec![],
            searching: vec![],
            journal: vec![],
            parts: vec![],
            racers: vec![],
            current: None,
            whole: None,
            away: None,
            revises: None,
            resumes: None,
            created: 0,
            updated: 0,
        }
    }

    #[test]
    fn a_run_is_spoken_by_state_and_always_names_simulation() {
        let said = |run: RunView| say(&View::Run { run: Box::new(run) });
        let mut waiting = run(RunState::Waiting, Stage::Propose);
        waiting.ask = Some(Box::new(Ask::Change {
            goal: waiting.goal.clone(),
            evidence: vec![Excerpt {
                path: "src/private.rs".into(),
                text: "let key = 1;".into(),
                sha256: String::new(),
            }],
            criteria: Box::new(Criteria {
                looks: vec![],
                schema: CRITERIA_SCHEMA.into(),
                statement: "It works.".into(),
                expect: vec![],
                tests: vec![],
                protect: vec![],
            }),
            attempt: 2,
            attempts: 3,
            feedback: vec![],
            bounds: Default::default(),
        }));
        assert_eq!(
            said(waiting),
            "Run 01234567 needs a proposed change, attempt 2 of 3."
        );
        let mut working = run(RunState::Working, Stage::Test);
        assert_eq!(
            said(run(RunState::Working, Stage::Test)),
            "Run 01234567 lost its worker while building and testing. Resume continues from there."
        );
        working.active = true;
        working.simulated = true;
        assert_eq!(
            said(working),
            "Run 01234567 is building and testing. Its replies are simulated."
        );
        let mut verified = run(RunState::Verified, Stage::Prepare);
        verified.simulated = true;
        let line = said(verified);
        assert!(line.contains("is verified") && line.ends_with("Its replies are simulated."));
        for (state, stage) in [
            (RunState::Stopped, Stage::Criteria),
            (RunState::Unverified, Stage::Correct),
            (RunState::Waiting, Stage::Evaluate),
        ] {
            let line = said(run(state, stage));
            assert!(!line.contains("src/") && !line.contains("key") && !line.contains("simulated"));
        }
    }
}
