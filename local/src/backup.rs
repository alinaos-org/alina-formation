//! Standalone SQLite snapshots. Publish a verified copy atomically, without replacement.
use crate::{Result, Store};
use rusqlite::{Connection, OpenFlags, backup::NO_PROGRESS};
use std::{
    ffi::OsString,
    fs::{self, File},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
};

pub fn run(args: &[OsString]) -> Result<()> {
    let [mode, path] = args else {
        return Err("Use --backup FILE or --restore FILE".into());
    };
    let root = Store::private_root()?;
    let _writer = Store::lease(&root)?;
    let db = root.join("chats.sqlite3");
    let path = std::path::absolute(path)?;
    let (source, target) = if mode == "--backup" {
        (&db, &path)
    } else if mode == "--restore" {
        (&path, &db)
    } else {
        return Err("Unknown worker option".into());
    };
    if !fs::symlink_metadata(source)?.is_file() {
        return Err("Expected a regular database file".into());
    }
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let mut candidate = target.as_os_str().to_owned();
        candidate.push(suffix);
        if Path::new(&candidate).try_exists()? || Path::new(&candidate).is_symlink() {
            return Err("Choose an unused backup name or an empty destination profile".into());
        }
    }
    let parent = target.parent().ok_or("Missing destination directory")?;
    let stage = parent.join(format!(".formation-{}", crate::protocol::nonce()?));
    fs::DirBuilder::new().mode(0o700).create(&stage)?;
    let result = copy(source, target, &stage);
    fs::remove_dir_all(&stage)?;
    result?;
    File::open(parent)?.sync_all()?;
    println!("Verified database copy saved to {}", target.display());
    Ok(())
}

fn copy(source: &Path, target: &Path, stage: &Path) -> Result<()> {
    let tmp = stage.join("db");
    File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let src = Connection::open_with_flags(
        source,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    if src.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == 0 {
        return Err("Unrecognized database".into());
    }
    src.backup("main", &tmp, NO_PROGRESS)?;
    let mut db = Connection::open(&tmp)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA journal_mode=DELETE; PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")?;
    // Validate the staged snapshot against its own schema version before
    // migrations or recovery can run. Validate the result again below.
    crate::archive_check::catalog(&db)?;
    Store::migrate(&mut db)?;
    if db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? != "ok"
        || db.prepare("PRAGMA foreign_key_check")?.exists([])?
        || !db
            .prepare(
                "SELECT 1 FROM selection JOIN projects ON project=projects.id WHERE singleton=1",
            )?
            .exists([])?
    {
        return Err("Database failed integrity checks".into());
    }
    db.prepare(
        "SELECT request_id,phase,payload FROM receipts JOIN local_outbox USING(request_id)",
    )?;
    crate::native::read(&db)?;
    crate::native::queue_order(&db)?;
    db.prepare("SELECT dispatch FROM live_routes")?;
    db.prepare("SELECT root,turn,request_id,dispatch,problem FROM followups")?;
    crate::archive_check::records(&db)?;
    crate::snapshot::validate(&db)?;
    db.close().map_err(|(_, e)| e)?;
    File::open(&tmp)?.sync_all()?;
    fs::hard_link(tmp, target)?;
    Ok(())
}
