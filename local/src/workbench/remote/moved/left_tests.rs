use super::super::{link::Fault, never_left};
use rusqlite::{Connection, params};

/// A ledger with one run being sent, and what was shown of it there.
fn sent(view: Option<&str>) -> Connection {
    let mut db = Connection::open_in_memory().unwrap();
    super::super::super::migrate(&mut db).unwrap();
    db.execute_batch("PRAGMA foreign_keys=OFF;").unwrap();
    db.execute(
        "INSERT INTO away(run,machine,trip,since,seen,view) VALUES('r',1,'t',0,1,?)",
        params![view],
    )
    .unwrap();
    db
}

fn refusals() -> [Fault; 3] {
    [
        Fault::Said("said".into()),
        Fault::Shut("shut".into()),
        Fault::Unreached("unreached".into()),
    ]
}

#[test]
fn a_send_never_shown_there_stays_here() {
    let db = sent(None);
    for fault in refusals() {
        assert!(never_left(&db, "r", true, 0, &fault).unwrap());
        assert!(!never_left(&db, "r", false, 0, &fault).unwrap());
        assert!(!never_left(&db, "r", true, 1, &fault).unwrap());
    }
    let lost = Fault::Lost("lost".into());
    assert!(!never_left(&db, "r", true, 0, &lost).unwrap());
}

#[test]
fn a_run_shown_there_is_not_given_up_by_a_later_fault() {
    let db = sent(Some("{}"));
    for fault in refusals() {
        assert!(!never_left(&db, "r", true, 0, &fault).unwrap());
    }
    let lost = Fault::Lost("lost".into());
    assert!(!never_left(&db, "r", true, 0, &lost).unwrap());
}
