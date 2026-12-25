//! The development workbench. Its ledger is separate from conversations, so a
//! long operation never holds the conversation writer and the conversation
//! schema is unchanged. A linked checkout is read, never written. Changes go
//! to private copies under Formation's own data directory.
mod gitbox;
mod space;

use crate::{Result, Store, bench::*, develop};
use gitbox::{Call, SOURCE};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MIGRATIONS: &[&str] = &["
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
    PRAGMA user_version=1;"];

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn ledger() -> Result<Connection> {
    let path = Store::private_root()?.join("workbench.sqlite3");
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
    migrate(&mut db)?;
    Ok(db)
}

fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if !(0..=MIGRATIONS.len() as i64).contains(&version) {
        return Err("This workbench ledger was written by a newer Formation.".into());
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
    Ok(View::Desk {
        project,
        name,
        repository,
        spaces: space::list(db, project)?,
    })
}

fn link(db: &Connection, project: i64, root: &str) -> Result<()> {
    project_name(project)?;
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

/// One sentence for speech or a compact card. No source text or paths.
fn say(view: &View) -> String {
    match view {
        View::Desk {
            name,
            repository: None,
            ..
        } => format!("{name} has no linked repository."),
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
    }
}

pub fn handle(action: Action) -> Result<View> {
    let mut db = ledger()?;
    match action {
        Action::Desk { project } => desk(&db, project),
        Action::Link { project, root } => {
            link(&db, project, &root)?;
            desk(&db, project)
        }
        Action::Unlink { project, confirmed } => {
            unlink(&db, project, confirmed)?;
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
            Ok(View::Closed { space })
        }
    }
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
    let view = handle(request.action)?;
    let mut out = io::stdout().lock();
    serde_json::to_writer(
        &mut out,
        &Event::View {
            v: VERSION,
            say: say(&view),
            view: Box::new(view),
        },
    )?;
    out.write_all(b"\n")?;
    out.flush()?;
    Ok(())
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
            spaces: vec![],
        };
        let line = say(&view);
        assert_eq!(
            line,
            "Formation is linked on main, with 1 uncommitted entry and 0 private copies."
        );
        assert!(!line.contains("/home"));
    }
}
