//! Acceptance tests for the workbench part of `--support`. Synthetic data only.
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    iter::repeat_n,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const MARKER: &str = "PRIVATE_MARKER_never_in_diagnostics";
const RUNS: [(&str, usize); 4] = [
    ("working", 1),
    ("waiting", 2),
    ("stopped", 3),
    ("verified", 4),
];

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let id = std::process::id();
        let dir = format!("formation-{name}-{id}-{MARKER}");
        let path = std::env::temp_dir().join(dir);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn root(&self) -> PathBuf {
        self.0.join("data/formation")
    }

    fn ledger(&self) -> PathBuf {
        self.root().join("workbench.sqlite3")
    }

    fn worker(&self, args: &[&str], input: &str) -> Vec<u8> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_formation-local"))
            .args(args)
            .env_clear()
            .env("HOME", &self.0)
            .env("XDG_DATA_HOME", self.0.join("data"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        drop(stdin);
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{args:?} failed");
        output.stdout
    }

    /// The parsed summary, after checking that nothing private is in it.
    fn support(&self) -> Value {
        let bytes = self.worker(&["--support"], "");
        let text = String::from_utf8(bytes).unwrap();
        for secret in [MARKER, "cccccccc", "dddddddd", "00000000"] {
            assert!(!text.contains(secret), "{text}");
        }
        serde_json::from_str(&text).unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// A current ledger, written by the workbench itself.
fn current_ledger(home: &Home) -> Connection {
    let request = r#"{"v":1,"action":{"action":"projects"}}"#;
    home.worker(&["--workbench"], request);
    Connection::open(home.ledger()).unwrap()
}

fn version(db: &Connection) -> i64 {
    let query = "PRAGMA user_version";
    db.query_row(query, [], |r| r.get(0)).unwrap()
}

fn fill(db: &Connection) {
    let root = format!("/{MARKER}");
    let identity = "c".repeat(40);
    let link = "INSERT INTO links VALUES(?,?,?,0)";
    for project in [1, 2] {
        db.execute(link, params![project, root, identity]).unwrap();
    }
    let space = "INSERT INTO spaces VALUES(?1,1,?2,?2,?2,?2,0)";
    let run = "INSERT INTO runs(id,project,space,goal,policy,state,stage,memo,created,updated)
        VALUES(?1,1,?1,?2,?2,?3,?2,?2,0,0)";
    let states = RUNS.iter().flat_map(|&(s, n)| repeat_n(s, n));
    for (n, state) in states.enumerate() {
        let id = format!("{n:032x}");
        db.execute(space, params![id, MARKER]).unwrap();
        db.execute(run, params![id, MARKER, state]).unwrap();
    }
    // One part of a larger goal. Only the whole is counted as a run.
    let part = format!("{:032x}", 98);
    db.execute(space, params![part, MARKER]).unwrap();
    db.execute(run, params![part, MARKER, "working"]).unwrap();
    let joined = "UPDATE runs SET whole=?,part=1 WHERE id=?";
    db.execute(joined, params![format!("{:032x}", 0), part])
        .unwrap();
    // One copy that no run owns.
    let spare = format!("{:032x}", 99);
    db.execute(space, params![spare, MARKER]).unwrap();
    let runner = "INSERT INTO runners VALUES(1,1,?,?,0)";
    let digest = "d".repeat(64);
    db.execute(runner, params![digest, MARKER]).unwrap();
}

/// Asserts a ledger state that carries no counts.
fn expect(home: &Home, state: &str) -> Value {
    let summary = home.support();
    assert_eq!(summary["workbench"]["database"], state);
    assert_eq!(summary["workbench"]["totals"], Value::Null);
    summary
}

#[test]
fn an_absent_ledger_is_never_created_and_a_broken_one_stays_apart() {
    let home = Home::new("missing");
    expect(&home, "missing");
    assert!(!home.0.join("data").exists());
    let history = r#"{"v":1,"command":{"op":"history","id":null}}"#;
    home.worker(&[], history);
    let summary = expect(&home, "missing");
    assert!(!home.ledger().exists());
    assert_eq!(summary.as_object().unwrap().len(), 9);
    assert_eq!(summary["format"], "formation-support/v1");
    assert_eq!(summary["database"], "ready");
    assert_eq!(summary["totals"]["projects"], 1);

    fs::write(home.ledger(), [7u8; 512]).unwrap();
    chmod(&home.ledger(), 0o600);
    let summary = home.support();
    let state = summary["workbench"]["database"].as_str().unwrap();
    assert_ne!(state, "ready");
    assert_ne!(state, "missing");
    assert_eq!(summary["workbench"]["totals"], Value::Null);
    assert_eq!(summary["database"], "ready");
    assert_eq!(summary["totals"]["projects"], 1);
    assert_eq!(fs::read(home.ledger()).unwrap(), [7u8; 512]);
}

#[test]
fn a_ready_ledger_is_counted_without_being_changed() {
    let home = Home::new("ready");
    let db = current_ledger(&home);
    // The writer stays open, so the newest rows are still in its log.
    fill(&db);
    let wal = home.root().join("workbench.sqlite3-wal");
    let bytes = || [home.ledger(), wal.clone()].map(|p| fs::read(p).unwrap());
    let before = bytes();
    let summary = home.support();
    let expected = json!({
        "expected_schema": version(&db),
        "database": "ready",
        "totals": {
            "linked_projects": 2,
            "private_copies": 12,
            "saved_runners": 1,
            "runs": {
                "working": 1,
                "waiting": 2,
                "stopped": 3,
                "verified": 4,
                "unverified": 0,
            },
        },
    });
    assert_eq!(summary["workbench"], expected);
    assert_eq!(summary["database"], "missing");
    assert_eq!(summary["totals"], Value::Null);
    assert!(bytes() == before, "the ledger changed");
}

#[test]
fn other_ledger_states_are_named_and_left_alone() {
    let home = Home::new("states");
    let db = current_ledger(&home);
    let current = version(&db);
    for (set, state) in [(current - 1, "older_schema"), (99, "newer_schema")] {
        let sql = format!("PRAGMA user_version={set}");
        db.execute_batch(&sql).unwrap();
        expect(&home, state);
        assert_eq!(version(&db), set);
    }
    drop(db);

    let private = "private_directory_required";
    chmod(&home.ledger(), 0o644);
    expect(&home, private);
    chmod(&home.ledger(), 0o600);

    let moved = home.root().join("ledger.real");
    fs::rename(home.ledger(), &moved).unwrap();
    symlink(&moved, home.ledger()).unwrap();
    expect(&home, private);

    chmod(&home.root(), 0o755);
    let summary = expect(&home, private);
    assert_eq!(summary["database"], private);
    chmod(&home.root(), 0o700);
}

#[test]
fn a_new_data_folder_has_no_upgrade_copies() {
    let home = Home::new("no-copies");
    let none = json!({"count": 0, "bytes": 0});
    assert_eq!(home.support()["upgrade_copies"], none);
    assert!(!home.0.join("data").exists());
    let history = r#"{"v":1,"command":{"op":"history","id":null}}"#;
    home.worker(&[], history);
    assert_eq!(home.support()["upgrade_copies"], none);
}

#[test]
fn upgrade_copies_are_counted_without_being_opened_followed_or_named() {
    let home = Home::new("copies");
    let root = home.root();
    fs::create_dir_all(&root).unwrap();
    chmod(&root, 0o700);
    let named = format!("before-upgrade-{MARKER}.sqlite3");
    let copies = [
        ("before-upgrade-chats-v31.sqlite3", 100),
        ("before-upgrade-workbench-v3.sqlite3", 2000),
        (named.as_str(), 30),
    ];
    for (name, size) in copies {
        let path = root.join(name);
        let body: Vec<u8> = MARKER.bytes().cycle().take(size).collect();
        fs::write(&path, body).unwrap();
        // Counting needs the size only, never the contents.
        chmod(&path, 0o000);
    }
    for name in [
        "before-upgrade-chats-v31.4242.part",
        "before-upgrade-chats-v31.sqlite3-wal",
        "kept-before-upgrade-chats.sqlite3",
    ] {
        fs::write(root.join(name), [2u8; 700]).unwrap();
    }
    let outside = home.0.join("outside");
    fs::write(&outside, [1u8; 5000]).unwrap();
    let link = |to: &Path, name: &str| symlink(to, root.join(name)).unwrap();
    link(&outside, "before-upgrade-link-v1.sqlite3");
    link(&home.0.join("gone"), "before-upgrade-gone-v1.sqlite3");
    let folder = root.join("before-upgrade-folder-v1.sqlite3");
    fs::create_dir(&folder).unwrap();
    chmod(&folder, 0o700);
    let inner = folder.join("before-upgrade-inner-v1.sqlite3");
    fs::write(inner, [3u8; 900]).unwrap();

    let text = String::from_utf8(home.worker(&["--support"], "")).unwrap();
    for secret in ["before-upgrade", ".sqlite3"] {
        assert!(!text.contains(secret), "{text}");
    }
    let summary = home.support();
    let expected = json!({"count": 3, "bytes": 2130});
    assert_eq!(summary["upgrade_copies"], expected);

    // A linked data folder is not followed.
    let moved = home.0.join("moved");
    fs::rename(&root, &moved).unwrap();
    symlink(&moved, &root).unwrap();
    let linked = home.support();
    let seen = &linked["upgrade_copies"];
    let none = json!({"count": 0, "bytes": 0});
    assert!(seen.is_null() || *seen == none, "{seen}");
}
