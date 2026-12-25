use rusqlite::Connection;
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn recovery_delete_and_newer_schema() {
    let root = std::env::temp_dir().join(format!("formation-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let path = root.join("formation/chats.sqlite3");
    let run = |req: Value| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_formation-local"))
            .env("XDG_DATA_HOME", &root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        writeln!(child.stdin.take().unwrap(), "{req}").unwrap();
        let out = child.wait_with_output().unwrap();
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let list = json!({"v":1,"command":{"op":"history","id":null}});
    assert_eq!(
        run(json!({"v":2,"command":{"op":"history","id":null}}))["event"],
        "error"
    );
    assert!(!path.exists());
    fs::create_dir(root.join("formation")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(root.join("formation"), fs::Permissions::from_mode(0o700)).unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute_batch(include_str!("../src/v1.sql")).unwrap();
    db.execute_batch(
        "INSERT INTO threads(title,model,digest) VALUES('Example','test','fixture');
        INSERT INTO turns(thread,prompt,answer,state) VALUES(1,'What?','par','streaming');
        INSERT INTO threads(id,title,model,digest) VALUES(20,'Removed','test','fixture');
        DELETE FROM threads WHERE id=20;",
    )
    .unwrap();
    let history = run(json!({"v":1,"command":{"op":"history","id":1}}));
    assert_eq!(history["projects"], json!([{"id":1,"name":"Personal"}]));
    assert_eq!(history["turns"][0]["id"], 1);
    assert_eq!(history["turns"][0]["lane"], 0);
    assert_eq!(
        db.query_row(
            "SELECT seq FROM sqlite_sequence WHERE name='threads'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        20
    );
    assert_eq!(history["turns"][0]["state"], "interrupted");
    assert_eq!(history["turns"][0]["answer"], "par");
    assert_eq!(
        run(json!({"v":1,"command":{"op":"delete","id":1}}))["threads"],
        json!([])
    );
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM turns", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    db.execute_batch("PRAGMA user_version=99").unwrap();
    assert_eq!(run(list)["event"], "error");
    drop(db);
    fs::remove_dir_all(root).unwrap();
}
