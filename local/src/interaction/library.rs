//! Open a new short lease for each view and confirmation. The desktop and
//! interaction process use the same constraints and the same SQLite records.
use super::*;
use crate::{
    Store,
    develop::goals,
    protocol::{
        Command,
        develop::{GoalBook, GoalPlan},
    },
    snapshot,
};
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior, params};
use std::{
    fs::{File, Metadata},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::Duration,
};

pub(super) trait Available<T> {
    fn available(self) -> Answer<T>;
}
impl<T, E> Available<T> for std::result::Result<T, E> {
    fn available(self) -> Answer<T> {
        self.map_err(|_| Reason::Unavailable)
    }
}

// Pin inodes until session death. A new library can use identical ids and
// revision numbers. O_PATH avoids keeping a database transaction open.
struct Pin(File);
impl Pin {
    fn open(path: &Path, dir: bool) -> Answer<Self> {
        let f = File::options()
            .read(true)
            .custom_flags(libc::O_PATH | libc::O_NOFOLLOW)
            .open(path)
            .available()?;
        let m = f.metadata().available()?;
        if !owner(&m)
            || (dir && (!m.is_dir() || m.mode() & 0o077 != 0))
            || (!dir && (!m.is_file() || m.nlink() != 1 || m.mode() & 0o077 != 0))
        {
            return Err(Reason::Denied);
        }
        Ok(Self(f))
    }
    fn check(&self, path: &Path) -> Answer<()> {
        let p = self.0.metadata().available()?;
        let m = std::fs::symlink_metadata(path).map_err(|_| Reason::Stale)?;
        if m.dev() != p.dev()
            || m.ino() != p.ino()
            || !owner(&m)
            || m.mode() & 0o077 != 0
            || (m.is_file() && m.nlink() != 1)
        {
            return Err(Reason::Stale);
        }
        Ok(())
    }
}
fn owner(m: &Metadata) -> bool {
    // SAFETY: geteuid takes no arguments and returns this process's effective uid.
    m.uid() == unsafe { libc::geteuid() }
}

#[derive(PartialEq, Eq)]
pub(super) struct Mark {
    pub project: i64,
    pub generation: i64,
    pub revision: i64,
    // No raw project or goal text retained as session identity.
    fingerprint: String,
}

pub(super) struct Current {
    pub name: String,
    pub book: GoalBook,
    pub mark: Mark,
}

fn current(db: &Connection) -> Answer<Current> {
    let (project, name, generation): (i64, String, i64) = db
        .query_row(
            "SELECT p.id,p.name,c.generation FROM projects p JOIN selection s ON s.project=p.id
         JOIN control_scope c ON c.singleton=1 WHERE s.singleton=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .available()?;
    if project < 1 || generation < 0 {
        return Err(Reason::Unavailable);
    }
    let book = goals::read(db, project).available()?;
    let fingerprint = snapshot::hash(&serde_json::to_vec(&(&name, &book)).available()?);
    Ok(Current {
        name,
        mark: Mark {
            project,
            generation,
            revision: book.revision,
            fingerprint,
        },
        book,
    })
}

impl Current {
    fn state(&self, scope: String) -> State {
        State {
            scope,
            revision: self.mark.revision,
            goals: self.book.plan.goals.len() as u8,
            selected: self.book.plan.active.map(|i| i as u8 + 1),
        }
    }
}

pub(super) struct Library {
    root: PathBuf,
    dir: Pin,
    database: Pin,
    pub mark: Mark,
    pub state: State,
}
pub(super) enum Edit {
    Project(Command),
    Goals(GoalPlan),
}

pub(super) struct Prepared {
    pub card: Card,
    pub change: Option<(&'static str, Edit)>,
}
impl Prepared {
    fn binding(&self) -> Answer<String> {
        // Include the resolved project ID or complete successor plan in
        // addition to what was displayed. The client never supplies this hash.
        let successor = match &self.change {
            None => Vec::new(),
            Some((_, Edit::Goals(plan))) => serde_json::to_vec(plan).available()?,
            Some((_, Edit::Project(cmd))) => serde_json::to_vec(cmd).available()?,
        };
        Ok(snapshot::hash(
            &serde_json::to_vec(&(&self.card, successor)).available()?,
        ))
    }
}

fn connection(path: &Path, write: bool) -> Answer<Connection> {
    let flags = if write {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let db =
        Connection::open_with_flags(path, flags | OpenFlags::SQLITE_OPEN_NOFOLLOW).available()?;
    db.busy_timeout(Duration::from_millis(75)).available()?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON;")
        .available()?;
    if db
        .query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
        .available()?
        != crate::store::SCHEMA_VERSION
    {
        return Err(Reason::Unavailable);
    }
    if write {
        db.execute_batch("PRAGMA synchronous=FULL;").available()?;
    }
    Ok(db)
}

impl Library {
    pub fn bind() -> Answer<Self> {
        let root = Store::private_root().available()?;
        let dir = Pin::open(&root, true)?;
        let path = root.join("chats.sqlite3");
        // Validate the existing catalog before doing *any* migration or
        // recovery. Current profiles need no writes to open an interaction.
        let writer = Store::try_lease(&root).available()?;
        let prior = if path.try_exists().available()? || path.is_symlink() {
            let file = Pin::open(&path, false)?;
            let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW;
            let db = Connection::open_with_flags(&path, flags).available()?;
            db.busy_timeout(Duration::from_millis(75)).available()?;
            db.execute_batch("PRAGMA trusted_schema=OFF;").available()?;
            crate::archive_check::catalog(&db).available()?;
            let version: i64 = db
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .available()?;
            file.check(&path)?;
            Some((file, version))
        } else {
            None
        };
        dir.check(&root)?;
        let upgrade = !prior
            .as_ref()
            .is_some_and(|(_, v)| *v == crate::store::SCHEMA_VERSION);
        if upgrade {
            // First open or an older, recognized version needs a writer. A
            // busy current profile still permits a scoped stop.
            Store::open_held(root.clone(), writer.ok_or(Reason::Busy)?).available()?;
        }
        let database = if let Some((file, _)) = prior {
            file
        } else {
            Pin::open(&path, false)?
        };
        let mut db = connection(&path, false)?;
        let tx = db.transaction().available()?;
        if upgrade {
            crate::archive_check::catalog(&tx).available()?;
        }
        let value = current(&tx)?;
        dir.check(&root)?;
        database.check(&path)?;
        let state = value.state(nonce()?);
        Ok(Self {
            root,
            dir,
            database,
            mark: value.mark,
            state,
        })
    }

    pub fn verify_file(&self) -> Answer<()> {
        self.dir.check(&self.root)?;
        self.database.check(&self.root.join("chats.sqlite3"))
    }

    fn lease(&self) -> Answer<File> {
        self.verify_file()?;
        Store::try_lease(&self.root)
            .available()?
            .ok_or(Reason::Busy)
    }

    fn check(&self, db: &Connection) -> Answer<Current> {
        self.verify_file()?;
        let now = current(db)?;
        if now.mark != self.mark {
            return Err(Reason::Stale);
        }
        Ok(now)
    }

    pub fn view(&self, intent: &Intent) -> Answer<(Card, Option<String>)> {
        let _lease = self.lease()?;
        let mut db = connection(&self.root.join("chats.sqlite3"), false)?;
        let tx = db.transaction().available()?;
        let now = self.check(&tx)?;
        let p = super::prepare::build(&tx, now, intent)?;
        // Apply the same plain-text controls to preexisting values, including
        // content saved by general desktop editors or restored from an archive.
        for part in &p.card.fields {
            if !part.text.is_empty() {
                super::intent::plain(&part.text, 420, false)?;
            }
        }
        let digest = if p.change.is_some() {
            Some(p.binding()?)
        } else {
            None
        };
        self.verify_file()?;
        Ok((p.card, digest))
    }

    pub fn apply(
        &mut self,
        intent: &Intent,
        binding: &str,
        surface: Surface,
        live: impl Fn() -> Answer<()>,
    ) -> Answer<Reply> {
        let _lease = self.lease()?;
        let mut db = connection(&self.root.join("chats.sqlite3"), true)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .available()?;
        let now = self.check(&tx)?;
        let p = super::prepare::build(&tx, now, intent)?;
        if p.binding()? != binding {
            return Err(Reason::Stale);
        }
        let (op, edit) = p.change.ok_or(Reason::Denied)?;
        match edit {
            Edit::Project(cmd) => {
                Store::update_project(&tx, self.mark.project, cmd).available()?;
            }
            Edit::Goals(plan) => {
                goals::write(&tx, self.mark.project, self.mark.revision, &plan).available()?;
            }
        };
        let value = current(&tx)?;
        let receipt = nonce()?;
        let state = value.state(nonce()?);
        record(&tx, &value.mark, op, surface, &receipt)?;
        // Check the owner channel, clock and profile inside the transaction.
        // Dropping the uncommitted transaction rolls back the effects too.
        self.verify_file()?;
        live()?;
        tx.commit().map_err(|_| Reason::Unknown)?;
        self.mark = value.mark;
        self.state = state.clone();
        Ok(Reply::Saved {
            state,
            receipt,
            operation: op.into(),
            replay: false,
        })
    }

    pub fn target(&self) -> Answer<i64> {
        self.verify_file()?;
        let mut db = connection(&self.root.join("chats.sqlite3"), false)?;
        let tx = db.transaction().available()?;
        self.check(&tx)?;
        Ok(self.mark.project)
    }
}

fn record(
    tx: &Transaction<'_>,
    mark: &Mark,
    op: &str,
    surface: Surface,
    receipt: &str,
) -> Answer<()> {
    let channel = match surface {
        Surface::Desktop => "desktop",
        Surface::Voice => "voice",
        Surface::AiGlasses => "ai_glasses",
        Surface::ArGlasses => "ar_glasses",
    };
    tx.execute(
        "INSERT INTO control_changes(receipt,project,revision,operation,surface) VALUES(?,?,?,?,?)",
        params![receipt, mark.project, mark.revision, op, channel],
    )
    .available()?;
    tx.execute(
        "DELETE FROM control_changes WHERE project=? AND id NOT IN
         (SELECT id FROM control_changes WHERE project=? ORDER BY id DESC LIMIT 32)",
        [mark.project; 2],
    )
    .available()?;
    Ok(())
}
