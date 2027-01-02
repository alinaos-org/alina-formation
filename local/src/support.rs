//! Explicit, local diagnostics. Only constants, booleans and aggregate counts
//! may leave this module. Never open client homes, read logs or recover a run.
use crate::{Result, Store, native, protocol, store::SCHEMA_VERSION};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::{
    cmp::Ordering,
    fs::{self, File},
    io::{ErrorKind, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
    time::Duration,
};

/// The workbench ledger version this build writes: one for each of its
/// migrations. The support tests fail if the two differ.
const LEDGER_SCHEMA: i64 = crate::workbench::SCHEMA;

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Missing,
    PrivateDirectoryRequired,
    Unavailable,
    OlderSchema,
    NewerSchema,
    FailedChecks,
    Ready,
}

#[derive(Serialize)]
struct Counts {
    projects: i64,
    chats: i64,
    turns: i64,
    incomplete_turns: i64,
    active_or_unrecovered: i64,
    decisions: i64,
    missing_receipt_targets: i64,
    unresolved_reservations: i64,
    paused_clients: i64,
}

#[derive(Serialize)]
struct Runs {
    working: i64,
    waiting: i64,
    stopped: i64,
    verified: i64,
    unverified: i64,
}

#[derive(Serialize)]
struct LedgerCounts {
    linked_projects: i64,
    private_copies: i64,
    saved_runners: i64,
    runs: Runs,
}

#[derive(Serialize)]
struct Workbench {
    expected_schema: i64,
    database: State,
    totals: Option<LedgerCounts>,
}

#[derive(Default, Serialize)]
struct Copies {
    count: u64,
    bytes: u64,
}

#[derive(Serialize)]
struct Summary {
    format: &'static str,
    version: &'static str,
    os: &'static str,
    arch: &'static str,
    expected_schema: i64,
    database: State,
    totals: Option<Counts>,
    workbench: Workbench,
    upgrade_copies: Option<Copies>,
}

/// Why a database in the data directory must not be opened, judged without
/// opening or creating anything.
fn barrier(root: &Path, path: &Path) -> Result<Option<State>> {
    for (entry, directory) in [(root, true), (path, false)] {
        let meta = match fs::symlink_metadata(entry) {
            Ok(m) => m,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Some(State::Missing)),
            Err(e) => return Err(e.into()),
        };
        if meta.mode() & 0o077 != 0
            || if directory {
                !meta.is_dir()
            } else {
                !meta.is_file()
            }
        {
            return Ok(Some(State::PrivateDirectoryRequired));
        }
    }
    Ok(None)
}

fn read_only(path: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.busy_timeout(Duration::from_secs(2))?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")?;
    Ok(db)
}

fn schema_state(found: i64, expected: i64) -> Option<State> {
    match found.cmp(&expected) {
        Ordering::Less => Some(State::OlderSchema),
        Ordering::Equal => None,
        Ordering::Greater => Some(State::NewerSchema),
    }
}

fn inspect() -> Result<(State, Option<Counts>)> {
    let root = Store::root()?;
    let path = root.join("chats.sqlite3");
    if let Some(state) = barrier(&root, &path)? {
        return Ok((state, None));
    }
    let mut db = read_only(&path)?;
    let tx = db.transaction()?;
    let schema = tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?;
    if let Some(state) = schema_state(schema, SCHEMA_VERSION) {
        return Ok((state, None));
    }
    if tx.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))? != "ok"
        || tx.prepare("PRAGMA foreign_key_check")?.exists([])?
        || !tx
            .prepare(
                "SELECT 1 FROM selection JOIN projects ON project=projects.id WHERE singleton=1",
            )?
            .exists([])?
        || native::queue_order(&tx).is_err()
        || crate::snapshot::validate(&tx).is_err()
        || crate::archive_check::records(&tx).is_err()
    {
        return Ok((State::FailedChecks, None));
    }
    let count = |sql: &str| tx.query_row(sql, [], |r| r.get::<_, i64>(0));
    let totals = Counts {
        projects: count("SELECT count(*) FROM projects")?,
        chats: count("SELECT count(*) FROM threads")?,
        turns: count("SELECT count(*) FROM turns")?,
        incomplete_turns: count(
            "SELECT count(*) FROM turns WHERE state IN ('interrupted','length')",
        )?,
        active_or_unrecovered: count("SELECT count(*) FROM turns WHERE state='streaming'")?,
        decisions: count("SELECT count(*) FROM decisions")?,
        missing_receipt_targets: count("SELECT count(*) FROM receipts WHERE thread IS NULL")?,
        unresolved_reservations: count(
            "SELECT count(*) FROM reservations WHERE state IN ('started','uncertain')",
        )?,
        paused_clients: count(
            "SELECT count(*) FROM native_limits WHERE daily=0
                OR blocked=1 AND (resumes IS NULL OR resumes>unixepoch())",
        )?,
    };
    tx.commit()?;
    Ok((State::Ready, Some(totals)))
}

/// The workbench ledger is counted as it stands. Its own writer creates and
/// migrates it, so that writer is never used here.
fn inspect_ledger() -> Result<(State, Option<LedgerCounts>)> {
    let root = Store::root()?;
    let path = root.join("workbench.sqlite3");
    if let Some(state) = barrier(&root, &path)? {
        return Ok((state, None));
    }
    let mut db = read_only(&path)?;
    let tx = db.transaction()?;
    let schema = tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?;
    if let Some(state) = schema_state(schema, LEDGER_SCHEMA) {
        return Ok((state, None));
    }
    let count = |sql: &str| tx.query_row(sql, [], |r| r.get::<_, i64>(0));
    let totals = LedgerCounts {
        linked_projects: count("SELECT count(*) FROM links")?,
        private_copies: count("SELECT count(*) FROM spaces")?,
        saved_runners: count("SELECT count(*) FROM runners")?,
        runs: Runs {
            working: count("SELECT count(*) FROM runs WHERE whole IS NULL AND state='working'")?,
            waiting: count("SELECT count(*) FROM runs WHERE whole IS NULL AND state='waiting'")?,
            stopped: count("SELECT count(*) FROM runs WHERE whole IS NULL AND state='stopped'")?,
            verified: count("SELECT count(*) FROM runs WHERE whole IS NULL AND state='verified'")?,
            unverified: count(
                "SELECT count(*) FROM runs WHERE whole IS NULL AND state='unverified'",
            )?,
        },
    };
    tx.commit()?;
    Ok((State::Ready, Some(totals)))
}

/// Copies saved before an upgrade, sized from their directory entries. None is
/// opened, and a symbolic link is neither followed nor counted.
fn upgrade_copies() -> Result<Copies> {
    let root = Store::root()?;
    let mut copies = Copies::default();
    match fs::symlink_metadata(&root) {
        Ok(m) if m.is_dir() && m.mode() & 0o077 == 0 => {}
        Ok(_) => return Err("The data directory is not private.".into()),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(copies),
        Err(e) => return Err(e.into()),
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.as_encoded_bytes();
        if name.starts_with(b"before-upgrade-") && name.ends_with(b".sqlite3") {
            // Describes the entry itself, never a link's target.
            let meta = entry.metadata()?;
            if meta.is_file() {
                copies.count += 1;
                copies.bytes += meta.len();
            }
        }
    }
    Ok(copies)
}

fn publish(target: &Path, bytes: &[u8]) -> Result<()> {
    if target.extension().is_none_or(|s| s != "json") {
        return Err("Choose an unused .json filename for the support summary.".into());
    }
    let path = std::path::absolute(target)?;
    let parent = path.parent().ok_or("Missing support summary directory.")?;
    let temp = parent.join(format!(".formation-support-{}", protocol::nonce()?));
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    let result = (|| -> Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::hard_link(&temp, &path)?;
        Ok(())
    })();
    fs::remove_file(&temp)?;
    result?;
    File::open(parent)?.sync_all()?;
    Ok(())
}

pub fn run(destination: Option<&Path>) -> Result<()> {
    let (database, totals) = inspect().unwrap_or((State::Unavailable, None));
    let (ledger, counts) = inspect_ledger().unwrap_or((State::Unavailable, None));
    let summary = Summary {
        format: "formation-support/v1",
        version: env!("CARGO_PKG_VERSION"),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        expected_schema: SCHEMA_VERSION,
        database,
        totals,
        workbench: Workbench {
            expected_schema: LEDGER_SCHEMA,
            database: ledger,
            totals: counts,
        },
        upgrade_copies: upgrade_copies().ok(),
    };
    let mut bytes = serde_json::to_vec_pretty(&summary)?;
    bytes.push(b'\n');
    match destination {
        Some(path) => {
            publish(path,&bytes).map_err(|_|"Could not save support summary. Choose an unused .json file in a writable folder.")?;
            println!("Saved a local support summary. Inspect the aggregate counts before sharing.");
        }
        None => std::io::stdout().lock().write_all(&bytes)?,
    }
    Ok(())
}
