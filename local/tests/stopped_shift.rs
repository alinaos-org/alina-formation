//! Changing what is left of a stopped shift does not charge it for the stop.

use rusqlite::{Connection, params};
use serde_json::json;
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
    fn new() -> Self {
        let own = format!("formation-stopped-shift-{}", std::process::id());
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
}

#[test]
fn time_spent_stopped_is_left_out_when_the_owner_changes_what_is_left() {
    let profile = Profile::new();
    let made = profile.ask(r#"{"action":"queue"}"#);
    assert!(made.status.success(), "{made:?}");
    let root = profile.0.join("data/formation");
    let db = Connection::open(root.join("workbench.sqlite3")).unwrap();
    let (run, space) = ("a".repeat(32), "1".repeat(32));
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(root.join("workbench").join(&space))
        .unwrap();
    db.execute(
        "INSERT INTO links VALUES(1,'/nonexistent',?1,0)",
        ["c".repeat(40)],
    )
    .unwrap();
    db.execute(
        "INSERT INTO spaces VALUES(?1,1,'base',NULL,'origin','head',0)",
        [&space],
    )
    .unwrap();
    // A one hour shift that worked for 100 seconds, then sat stopped for two hours.
    let policy = json!({"shift":{"most":8,"minutes":60},"consults":60,"rehearse":true});
    let memo = json!({"step":3,"approved":true,"portions":[{"goal":"Old improvement."}]});
    db.execute(
        "INSERT INTO runs(id,project,space,goal,policy,state,stage,memo,created,updated)
         VALUES(?1,1,?2,'goal',?3,'stopped','evidence',
             json_set(?4,'$.began',unixepoch()-7300),0,unixepoch()-7200)",
        params![run, space, policy.to_string(), memo.to_string()],
    )
    .unwrap();
    let query = "SELECT json_extract(memo,'$.began') FROM runs";
    let began: i64 = db.query_row(query, [], |r| r.get(0)).unwrap();

    let action = json!({"action":"approve","run":run,"step":3,"confirmed":true,
        "parts":["New improvement."]});
    // The seeded copy holds no repository, so only the ledger is judged here.
    let out = profile.ask(&action.to_string());

    let (later, goal, left): (i64, String, String) = db
        .query_row(
            "SELECT json_extract(memo,'$.began'),
                    json_extract(memo,'$.portions[0].goal'),
                    json_extract(memo,'$.portions[0].left')
             FROM runs WHERE id=?",
            [&run],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    let moved = later - began;
    assert!((7200..7260).contains(&moved), "{moved} {out:?}");
    assert_eq!(goal, "New improvement.", "{out:?}");
    assert!(left.is_empty(), "{left} {out:?}");
}
