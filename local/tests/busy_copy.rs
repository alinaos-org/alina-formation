//! A busy copy is waited for briefly. Asking about its holder never waits.

use rusqlite::Connection;
use std::{
    fs::{self, File},
    io::Write,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

const BUSY: &str = "Another operation is using this private copy.";
const COPY: &str = "11111111111111111111111111111111";

/// A disposable data directory with one private copy, removed when the test ends.
struct Profile(PathBuf);

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Profile {
    fn new(name: &str) -> Self {
        let own = format!("formation-busy-copy-{name}-{}", std::process::id());
        let root = std::env::temp_dir().join(own);
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Self(root)
    }

    fn root(&self) -> PathBuf {
        self.0.join("data/formation")
    }

    fn lock(&self) -> PathBuf {
        self.root().join("workbench").join(COPY).join("lock")
    }

    fn start(&self, action: &str) -> Child {
        let mut worker = Command::new(env!("CARGO_BIN_EXE_formation-local"))
            .arg("--workbench")
            .env_clear()
            .env("HOME", &self.0)
            .env("XDG_DATA_HOME", self.0.join("data"))
            .env("FORMATION_SYNTHETIC_SERVICES", self.0.join("services"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let request = format!(r#"{{"v":1,"action":{action}}}"#);
        let mut input = worker.stdin.take().unwrap();
        input.write_all(request.as_bytes()).unwrap();
        drop(input);
        worker
    }

    /// A ledger naming one copy that no run owns.
    fn seeded(&self) -> Connection {
        let made = said(self.start(r#"{"action":"queue"}"#));
        assert!(made.contains(r#""kind":"queue""#), "{made}");
        let ledger = self.root().join("workbench.sqlite3");
        let db = Connection::open(ledger).unwrap();
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(self.root().join("workbench").join(COPY))
            .unwrap();
        db.execute(
            "INSERT INTO links VALUES(1,'/nonexistent',?1,0)",
            ["c".repeat(40)],
        )
        .unwrap();
        db.execute(
            "INSERT INTO spaces VALUES(?1,1,'base',NULL,'origin','head',0)",
            [COPY],
        )
        .unwrap();
        db
    }

    /// The copy's own lock, held as another operation would hold it.
    fn hold(&self) -> File {
        let file = File::create(self.lock()).unwrap();
        file.lock().unwrap();
        file
    }
}

/// Everything the worker answered, on either stream.
fn said(worker: Child) -> String {
    let out = worker.wait_with_output().unwrap();
    let both = [out.stdout, out.stderr].concat();
    String::from_utf8_lossy(&both).into_owned()
}

/// Wait until the worker has opened the lock file or has already ended. Where
/// its open files cannot be listed, half a second stands in for that.
fn reached(worker: &mut Child, lock: &Path) {
    let lock = lock.canonicalize().unwrap();
    let open = format!("/proc/{}/fd", worker.id());
    let deadline = Instant::now() + Duration::from_millis(500);
    while Instant::now() < deadline && worker.try_wait().unwrap().is_none() {
        let seen = fs::read_dir(&open)
            .into_iter()
            .flatten()
            .flatten()
            .any(|fd| fs::read_link(fd.path()).is_ok_and(|to| to == lock));
        if seen {
            return;
        }
        sleep(Duration::from_millis(2));
    }
}

fn close() -> String {
    format!(r#"{{"action":"close","space":"{COPY}","confirmed":true}}"#)
}

fn copies(db: &Connection) -> i64 {
    db.query_row("SELECT count(*) FROM spaces", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn a_short_holder_is_waited_for() {
    let profile = Profile::new("short");
    let db = profile.seeded();
    let held = profile.hold();
    let mut worker = profile.start(&close());
    reached(&mut worker, &profile.lock());
    sleep(Duration::from_millis(300));
    drop(held);
    let out = said(worker);
    assert_eq!(copies(&db), 0, "{out}");
}

#[test]
fn a_holder_that_stays_still_ends_in_busy() {
    let profile = Profile::new("long");
    let db = profile.seeded();
    let _held = profile.hold();
    let begun = Instant::now();
    let out = said(profile.start(&close()));
    let took = begun.elapsed();
    assert!(out.contains(BUSY), "{out}");
    assert_eq!(copies(&db), 1, "{out}");
    assert!(took >= Duration::from_millis(700), "{took:?}");
    assert!(took < Duration::from_secs(10), "{took:?}");
}

#[test]
fn stopping_a_check_never_waits_for_the_copy() {
    let profile = Profile::new("stop");
    let db = profile.seeded();
    let stop = format!(r#"{{"action":"stop","space":"{COPY}"}}"#);
    // With nothing running, this request never touches the lock.
    let begun = Instant::now();
    let idle = said(profile.start(&stop));
    let usual = begun.elapsed();
    assert!(idle.contains(r#""requested":false"#), "{idle}");
    // An unsettled running check makes both settle and stop test the lock.
    db.execute(
        "INSERT INTO checks(space,checkpoint,name,command,outcome,detail,output,
             started,unit,settled)
         VALUES(?1,'head','unit','command','running','{}','',0,'formation-check-none',0)",
        [COPY],
    )
    .unwrap();
    let _held = profile.hold();
    let begun = Instant::now();
    let out = said(profile.start(&stop));
    let took = begun.elapsed();
    assert!(out.contains(r#""requested":true"#), "{out}");
    assert!(
        took < usual + Duration::from_millis(700),
        "{took:?} {usual:?}"
    );
}
