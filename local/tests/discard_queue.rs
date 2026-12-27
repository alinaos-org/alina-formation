//! Discarding a run takes its unfinished queue entries with it.

use rusqlite::{Connection, params};
use std::{
    fs,
    io::Write,
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    process::{Command, Output, Stdio},
};

/// A disposable data directory, removed when the test ends.
struct Profile(PathBuf);

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Profile {
    fn new(name: &str) -> Self {
        let own = format!("formation-{name}-{}", std::process::id());
        let root = std::env::temp_dir().join(own);
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Self(root)
    }

    fn ask(&self, action: &str) -> Output {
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
        worker.wait_with_output().unwrap()
    }

    fn discard(&self, run: &str) -> Output {
        let action = format!(r#"{{"action":"discard","run":"{run}","confirmed":true}}"#);
        self.ask(&action)
    }

    /// A ledger with two runs, each in its own copy, and entries naming them.
    fn seeded(&self) -> Connection {
        let made = self.ask(r#"{"action":"queue"}"#);
        assert!(made.status.success(), "{made:?}");
        let root = self.0.join("data/formation");
        let db = Connection::open(root.join("workbench.sqlite3")).unwrap();
        db.execute(
            "INSERT INTO links VALUES(1,'/nonexistent',?1,0)",
            ["c".repeat(40)],
        )
        .unwrap();
        for (run, space) in [("a", "1"), ("b", "2")] {
            let (run, space) = (run.repeat(32), space.repeat(32));
            let folder = root.join("workbench").join(&space);
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(folder)
                .unwrap();
            db.execute(
                "INSERT INTO spaces VALUES(?1,1,'base',NULL,'origin','head',0)",
                [&space],
            )
            .unwrap();
            db.execute(
                "INSERT INTO runs(id,project,space,goal,policy,state,stage,memo,created,updated)
                 VALUES(?1,1,?2,'goal','{}','waiting','evidence','{}',0,0)",
                [&run, &space],
            )
            .unwrap();
        }
        let (gone, kept) = ("a".repeat(32), "b".repeat(32));
        for (id, state, run) in [
            (1, "queued", Some(&gone)),
            (2, "running", Some(&gone)),
            (3, "done", Some(&gone)),
            (4, "failed", Some(&gone)),
            (5, "queued", Some(&kept)),
            (6, "queued", None),
        ] {
            db.execute(
                "INSERT INTO queue(id,project,goal,policy,advisor,state,run,created,changed)
                 VALUES(?1,1,'goal','{}','{}',?2,?3,0,0)",
                params![id, state, run],
            )
            .unwrap();
        }
        db
    }
}

fn entries(db: &Connection) -> Vec<(i64, Option<String>)> {
    db.prepare("SELECT id,run FROM queue ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn runs(db: &Connection) -> i64 {
    db.query_row("SELECT count(*) FROM runs", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn discarding_a_run_removes_its_unfinished_queue_entries() {
    let profile = Profile::new("discard");
    let db = profile.seeded();
    let out = profile.discard(&"a".repeat(32));
    assert_eq!(runs(&db), 1, "{out:?}");
    let kept = Some("b".repeat(32));
    assert_eq!(
        entries(&db),
        [(3, None), (4, None), (5, kept), (6, None)],
        "{out:?}"
    );
}

#[test]
fn queue_entries_leave_in_the_same_transaction_as_their_run() {
    let profile = Profile::new("together");
    let db = profile.seeded();
    // When an entry cannot be removed, the run stays as well.
    db.execute_batch(
        "CREATE TRIGGER hold BEFORE DELETE ON queue BEGIN SELECT RAISE(ABORT,'held'); END;",
    )
    .unwrap();
    let out = profile.discard(&"a".repeat(32));
    assert_eq!(runs(&db), 2, "{out:?}");
    assert_eq!(entries(&db).len(), 6, "{out:?}");
    // When the run cannot be removed, its entries stay as well.
    db.execute_batch(
        "DROP TRIGGER hold;
         CREATE TRIGGER hold BEFORE DELETE ON runs BEGIN SELECT RAISE(ABORT,'held'); END;",
    )
    .unwrap();
    let out = profile.discard(&"a".repeat(32));
    assert_eq!(runs(&db), 2, "{out:?}");
    assert_eq!(entries(&db).len(), 6, "{out:?}");
}
