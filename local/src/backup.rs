//! Standalone SQLite snapshots. Publish a verified copy atomically, without replacement.
use crate::{Result, Store};
use rusqlite::{Connection, OpenFlags, backup::NO_PROGRESS};
use std::{
    ffi::OsString,
    fs::{self, File},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
    time::Duration,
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

/// How long the copy made before an upgrade is kept. It still holds what the
/// owner deletes afterwards, so it does not stay for good.
const KEEP: Duration = Duration::from_secs(14 * 24 * 60 * 60);

/// Save a private copy of a database whose schema is about to change, as
/// `before-upgrade-NAME-vN.sqlite3` beside it. One copy per database is kept.
/// If it cannot be saved, the upgrade does not start.
pub(crate) fn before_upgrade(db: &Connection, root: &Path, name: &str, latest: i64) -> Result<()> {
    let prefix = format!("before-upgrade-{name}-v");
    let earlier: Vec<_> = fs::read_dir(root)?
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| n.starts_with(&prefix))
        })
        .collect();
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let mut keep = None;
    if (1..latest).contains(&version) {
        let path = root.join(format!("{prefix}{version}.sqlite3"));
        // Two programs may open the ledger at once, so each writes its own part.
        let part = root.join(format!("{prefix}{version}.{}.part", std::process::id()));
        let save = || -> Result<()> {
            File::options()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&part)?;
            db.backup("main", &part, NO_PROGRESS)?;
            File::open(&part)?.sync_all()?;
            fs::rename(&part, &path)?;
            Ok(File::open(root)?.sync_all()?)
        };
        if save().is_err() {
            let _ = fs::remove_file(&part);
            return Err("Formation could not save a copy before upgrading your saved work, so it changed nothing. Free some disk space and open it again.".into());
        }
        keep = path.file_name().map(ToOwned::to_owned);
    }
    for entry in earlier {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|age| age > KEEP));
        let whole = entry.path().extension().is_some_and(|e| e == "sqlite3");
        if old || (whole && keep.as_ref().is_some_and(|k| *k != entry.file_name())) {
            let _ = fs::remove_file(entry.path());
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::unix::fs::PermissionsExt, time::SystemTime};

    #[test]
    fn an_upgrade_keeps_one_private_copy_for_a_while() {
        let root = std::env::temp_dir().join(format!("formation-upgrade-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        let db = Connection::open(root.join("chats.sqlite3")).unwrap();
        let copies = || {
            let mut found: Vec<_> = fs::read_dir(&root)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .filter(|n| n.starts_with("before-upgrade"))
                .collect();
            found.sort();
            found
        };
        // A new database has nothing to lose.
        before_upgrade(&db, &root, "chats", 3).unwrap();
        assert!(copies().is_empty());
        db.execute_batch("CREATE TABLE a(b); INSERT INTO a VALUES(7); PRAGMA user_version=1;")
            .unwrap();
        before_upgrade(&db, &root, "chats", 3).unwrap();
        assert_eq!(copies(), ["before-upgrade-chats-v1.sqlite3"]);
        let path = root.join(&copies()[0]);
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        let kept = Connection::open(&path).unwrap();
        assert_eq!(
            kept.query_row("SELECT b FROM a", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            7
        );
        // The next upgrade replaces it. An open without one leaves it alone.
        db.execute_batch("PRAGMA user_version=2;").unwrap();
        before_upgrade(&db, &root, "chats", 3).unwrap();
        db.execute_batch("PRAGMA user_version=3;").unwrap();
        before_upgrade(&db, &root, "chats", 3).unwrap();
        assert_eq!(copies(), ["before-upgrade-chats-v2.sqlite3"]);
        // After two weeks it goes.
        File::options()
            .write(true)
            .open(root.join(&copies()[0]))
            .unwrap()
            .set_modified(SystemTime::now() - KEEP - Duration::from_secs(60))
            .unwrap();
        before_upgrade(&db, &root, "chats", 3).unwrap();
        assert!(copies().is_empty());
        fs::remove_dir_all(&root).unwrap();
    }
}
