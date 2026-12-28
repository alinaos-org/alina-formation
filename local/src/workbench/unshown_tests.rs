//! A diff that is not UTF-8 cannot be shown or kept. The run records a
//! refused attempt and goes on.
use super::{cycle, migrate, space};
use crate::{bench::*, protocol::nonce};
use rusqlite::{Connection, params};

/// A working run whose first attempt stands at `stage`.
fn run_at(stage: Stage) -> cycle::Run {
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db).unwrap();
    db.execute(
        "INSERT INTO links VALUES(1,'/src/demo',?,0)",
        ["c".repeat(40)],
    )
    .unwrap();
    let (space_id, id, head) = (nonce().unwrap(), nonce().unwrap(), "a".repeat(40));
    db.execute(
        "INSERT INTO spaces VALUES(?1,1,?2,NULL,?2,?2,0)",
        params![space_id, head],
    )
    .unwrap();
    cycle::enter(
        &mut db,
        &id,
        1,
        &space_id,
        "Edit the page",
        &Policy::default(),
        None,
        "{}",
        None,
    )
    .unwrap();
    let mut run = cycle::load(&db, &id).unwrap();
    run.stage = stage;
    run.attempt = 1;
    run
}

#[test]
fn a_diff_that_is_not_text_is_the_changes_own_fault() {
    let refused = space::diff_text(b"-caf\xe9\n+cafe\n".to_vec());
    assert!(refused.err().is_some_and(|e| e.is::<space::Unfit>()));
    let shown = space::diff_text("-café\n+cafe\n".into()).unwrap();
    assert_eq!(shown, "-café\n+cafe\n");
}

#[test]
fn a_run_records_a_refused_attempt_and_goes_on() {
    for stage in [Stage::Evaluate, Stage::Preserve] {
        let mut run = run_at(stage);
        let diff = space::diff_text(vec![b'-', 0xe9]);
        let shown = cycle::patched(&mut run, diff).unwrap();
        assert!(shown.is_none());
        let [attempt] = &run.memo.attempts[..] else {
            panic!("no refused attempt was recorded");
        };
        assert!(matches!(attempt.standing, Standing::Refused));
        assert!(attempt.reason.contains("UTF-8"), "{}", attempt.reason);
        assert!(matches!(run.stage, Stage::Correct));
        assert!(matches!(run.state, RunState::Working));
    }
}

#[test]
fn other_faults_are_not_charged_to_the_attempt() {
    let mut run = run_at(Stage::Preserve);
    let failed: crate::Result<String> = Err("The workbench failed.".into());
    assert!(cycle::patched(&mut run, failed).is_err());
    assert!(run.memo.attempts.is_empty());
    let kept = cycle::patched(&mut run, Ok("diff")).unwrap();
    assert_eq!(kept, Some("diff"));
    assert!(matches!(run.stage, Stage::Preserve));
}
