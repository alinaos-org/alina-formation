//! A replacement can grow a file or a change past its limit. The run records
//! a refused attempt and goes on.
use super::{cycle, migrate, space};
use crate::{bench::*, protocol::nonce};
use rusqlite::{Connection, params};
use std::fs;

/// Drive a run whose resolved change is waiting to be applied. The size limits
/// are met before Git is needed. Later steps may need Git, so what `drive`
/// returns is not judged here, only what it wrote down.
fn refuses(files: usize, bytes: usize) {
    let edits: Vec<Edit> = (0..files)
        .map(|n| Edit::Write {
            path: format!("src/big{n}.txt"),
            text: "x".repeat(bytes),
            executable: None,
        })
        .collect();
    let head = "a".repeat(40);
    let why = validate_change(&Change {
        schema: CHANGE_SCHEMA.into(),
        parent: head.clone(),
        summary: "Grow".into(),
        edits: edits.clone(),
    })
    .unwrap_err();

    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db).unwrap();
    db.execute(
        "INSERT INTO links VALUES(1,'/src/demo',?,0)",
        ["c".repeat(40)],
    )
    .unwrap();
    let (space_id, run) = (nonce().unwrap(), nonce().unwrap());
    db.execute(
        "INSERT INTO spaces VALUES(?1,1,?2,NULL,?2,?2,0)",
        params![space_id, head],
    )
    .unwrap();
    let memo = format!(
        r#"{{"frozen":"{head}","pending":{{"summary":"Grow","edits":{}}}}}"#,
        serde_json::to_string(&edits).unwrap()
    );
    cycle::enter(
        &mut db,
        &run,
        1,
        &space_id,
        "Grow the files",
        &Policy::default(),
        None,
        &memo,
        None,
    )
    .unwrap();
    db.execute("UPDATE runs SET stage='apply'", []).unwrap();

    let dir = space::dir(&space_id).unwrap();
    fs::create_dir_all(&dir).unwrap();
    let driven = cycle::drive(&mut db, &run, &mut |_| {});
    let after = cycle::load(&db, &run);
    fs::remove_dir_all(&dir).unwrap();
    let after = after.unwrap();

    let [attempt] = &after.memo.attempts[..] else {
        panic!("no refused attempt was recorded: {driven:?}");
    };
    assert!(matches!(attempt.standing, Standing::Refused));
    assert!(attempt.reason.contains(why), "{}", attempt.reason);
    assert!(after.memo.pending.is_none());
    assert!(matches!(after.state, RunState::Working | RunState::Waiting));
}

/// The private copy goes to a folder of the test's own, never to the data
/// folder of whoever runs it. The environment names that folder, so each case
/// runs in a process of its own.
fn apart(name: &str) -> bool {
    const CHILD: &str = "FORMATION_OVERSIZE_CHILD";
    if std::env::var_os(CHILD).is_some() {
        return true;
    }
    let home = std::env::temp_dir().join(format!("formation-{name}-{}", nonce().unwrap()));
    fs::create_dir_all(home.join("data")).unwrap();
    let (_, module) = module_path!().split_once("::").unwrap();
    let done = std::process::Command::new(std::env::current_exe().unwrap())
        .arg(format!("{module}::{name}"))
        .arg("--exact")
        .env(CHILD, "1")
        .env("HOME", &home)
        .env("XDG_DATA_HOME", home.join("data"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&done.stdout);
    fs::remove_dir_all(&home).unwrap();
    assert!(done.status.success() && said.contains("1 passed"), "{said}");
    false
}

#[test]
fn a_file_grown_past_its_limit_is_a_refused_attempt() {
    if !apart("a_file_grown_past_its_limit_is_a_refused_attempt") {
        return;
    }
    refuses(1, 1024 * 1024 + 1);
}

#[test]
fn a_change_grown_past_its_limit_is_a_refused_attempt() {
    if !apart("a_change_grown_past_its_limit_is_a_refused_attempt") {
        return;
    }
    refuses(5, 900 * 1024);
}
