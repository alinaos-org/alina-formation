use super::super::super::{BASE, migrate};
use super::super::{Place, attend_run, holds};
use crate::{bench::*, protocol::nonce};
use rusqlite::{Connection, params};
use std::{fs, path::PathBuf, process::Command, time::Duration};

const MACHINE: i64 = 1;
/// Names the data folder of the process that one test starts for itself.
const HOUSE: &str = "FORMATION_HELD_TEST";

fn ledger() -> Connection {
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db).unwrap();
    db.execute_batch("PRAGMA foreign_keys=OFF;").unwrap();
    db
}

fn tower() -> Place {
    Place {
        id: MACHINE,
        name: "Tower".into(),
        reach: Reach {
            name: "Tower".into(),
            host: "tower.invalid".into(),
            user: "me".into(),
            port: 22,
            key_file: String::new(),
            program: "/opt/formation-local".into(),
        },
        host_key: "ssh-ed25519 synthetic".into(),
        sender: "a".repeat(32),
    }
}

fn pending(db: &Connection, machine: i64, kind: &str, id: &str) {
    db.execute(
        "INSERT INTO copies(machine,kind,id,gone) VALUES(?,?,?,1)",
        params![machine, kind, id],
    )
    .unwrap();
}

/// The `gone` mark of a row, if the row is there.
fn gone(db: &Connection, machine: i64, kind: &str, id: &str) -> Vec<i64> {
    db.prepare("SELECT gone FROM copies WHERE machine=? AND kind=? AND id=?")
        .unwrap()
        .query_map(params![machine, kind, id], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn a_run_sent_again_is_no_longer_to_be_removed() {
    let db = ledger();
    pending(&db, MACHINE, "run", "r");
    pending(&db, MACHINE + 1, "run", "r");
    holds(&db, &tower(), "run", "r").unwrap();
    assert_eq!(gone(&db, MACHINE, "run", "r"), [0]);
    assert_eq!(gone(&db, MACHINE + 1, "run", "r"), [1]);
}

#[test]
fn a_space_held_again_stays_to_be_removed() {
    let db = ledger();
    pending(&db, MACHINE, "space", "s");
    holds(&db, &tower(), "space", "s").unwrap();
    assert_eq!(gone(&db, MACHINE, "space", "s"), [1]);
    holds(&db, &tower(), "space", "new").unwrap();
    assert_eq!(gone(&db, MACHINE, "space", "new"), [0]);
}

#[test]
fn a_send_that_never_left_keeps_the_removal_pending() {
    if let Some(house) = std::env::var_os(HOUSE) {
        return never_sent(PathBuf::from(house));
    }
    // It needs a data folder of its own, which a process chooses only once.
    let house = std::env::temp_dir().join(format!("formation-held-{}", nonce().unwrap()));
    fs::create_dir_all(&house).unwrap();
    let (_, module) = module_path!().split_once("::").unwrap();
    let out = Command::new(std::env::current_exe().unwrap())
        .arg(format!(
            "{module}::a_send_that_never_left_keeps_the_removal_pending"
        ))
        .args(["--exact", "--nocapture"])
        .env(HOUSE, &house)
        .output()
        .unwrap();
    let ran = house.join("ran").exists();
    fs::remove_dir_all(&house).unwrap();
    assert!(
        out.status.success() && ran,
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn never_sent(house: PathBuf) {
    BASE.set(house.clone()).unwrap();
    let (run, space) = ("e".repeat(32), "f".repeat(32));
    let copies = house.join("workbench");
    fs::create_dir_all(copies.join(&space)).unwrap();
    // A folder where the host key file goes, so SSH is never started.
    let key = format!("formation-machine-{MACHINE}.known_hosts");
    fs::create_dir(copies.join(key)).unwrap();
    let mut db = ledger();
    let commit = "c".repeat(40);
    db.execute("INSERT INTO links VALUES(1,'/src/demo',?,0)", [&commit])
        .unwrap();
    db.execute(
        "INSERT INTO spaces VALUES(?1,1,?2,NULL,?2,?2,0)",
        params![space, commit],
    )
    .unwrap();
    let policy = serde_json::to_string(&Policy::default()).unwrap();
    db.execute(
        "INSERT INTO runs(id,project,space,goal,policy,state,stage,memo,created,updated)
         VALUES(?,1,?,'g',?,'working','understand','{}',0,0)",
        params![run, space, policy],
    )
    .unwrap();
    let place = tower();
    let reach = serde_json::to_string(&place.reach).unwrap();
    db.execute(
        "INSERT INTO machines(id,name,reach,host_key,sender,trusted,created)
         VALUES(?,?,?,?,?,1,0)",
        params![place.id, place.name, reach, place.host_key, place.sender],
    )
    .unwrap();
    // One it had to remove stays to be removed. One it never had leaves no mark,
    // or the owner would be told that something of theirs is still there.
    for held in [true, false] {
        db.execute("DELETE FROM copies", []).unwrap();
        if held {
            pending(&db, MACHINE, "run", &run);
        }
        db.execute(
            "INSERT INTO away(run,machine,trip,since,seen) VALUES(?,?,'t',0,0)",
            params![run, MACHINE],
        )
        .unwrap();
        // What it returns is a view of the run. The ledger is what is asked here.
        let result = attend_run(&mut db, &run, Duration::ZERO, &mut |_| {});
        let away: i64 = db
            .query_row("SELECT count(*) FROM away", [], |r| r.get(0))
            .unwrap();
        assert_eq!(away, 0, "the run did not stay here: {:?}", result.err());
        let left = if held { vec![1] } else { vec![] };
        assert_eq!(gone(&db, MACHINE, "run", &run), left);
    }
    fs::write(house.join("ran"), "").unwrap();
}
