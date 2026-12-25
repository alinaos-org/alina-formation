use super::*;
use std::cell::Cell;

const AGENT: &str = "bc-00000000-0000-0000-0000-000000000001";
struct Synthetic {
    account: Cell<&'static str>,
    state: Cell<State>,
    now: i64,
    agent: Cell<AgentStatus>,
}

impl Provider for Synthetic {
    fn check(&self, _: &str) -> grok::Proof {
        grok::Proof {
            account: Some(self.account.get().into()),
            check: Check {
                state: self.state.get(),
                at: self.now,
                reset_at: Some(self.now + 7200),
                plan: Some(Plan::Premium),
                remaining_percent: Some(78),
                remaining_basis_points: Some(7800),
                extras: None,
            },
        }
    }
    fn observe(&self, _: &str, _: &str, _: &str) -> AgentStatus {
        self.agent.get()
    }
}

fn setup() -> (Connection, Synthetic) {
    let db = Connection::open_in_memory().unwrap();
    schema(&db).unwrap();
    let client = Synthetic {
        account: Cell::new("synthetic-profile"),
        state: Cell::new(State::NeedsOwner),
        now: now(),
        agent: Cell::new(AgentStatus::Active),
    };
    (db, client)
}
fn step(db: &mut Connection, c: &Synthetic, action: Action) -> Result<Desk> {
    let key = view(db, None)?.current.map(|r| r.key);
    apply(db, c, Request { v: 1, key, action })
}
fn approval() -> Approval {
    Approval {
        source: kit::fingerprint(),
        personal_account: true,
        zero_credits: true,
        paid_extras_off: true,
        fixed_included_model: true,
        empty_mac: true,
    }
}
fn issue() -> Action {
    Action::Issue {
        approval: approval(),
    }
}
fn link() -> Action {
    Action::Link {
        agent: AGENT.into(),
    }
}
fn transfer() -> Action {
    Action::Transfer {
        approval: approval(),
    }
}
fn ready(db: &mut Connection, c: &Synthetic) {
    step(db, c, Action::Prepare {}).unwrap();
    step(db, c, Action::Check {}).unwrap();
}
fn issued(db: &mut Connection, c: &Synthetic) {
    ready(db, c);
    let started = step(db, c, issue()).unwrap();
    let setup = started.copy.unwrap();
    assert!(setup.contains("Grok 4.7") && !setup.contains("import SwiftUI"));
    assert_eq!(started.current.unwrap().phase, Phase::Issued);
}

#[test]
fn plan_recheck_and_five_scoped_approvals_are_mandatory() {
    let (mut db, c) = setup();
    step(&mut db, &c, Action::Prepare {}).unwrap();
    assert!(step(&mut db, &c, issue()).is_err());
    step(&mut db, &c, Action::Check {}).unwrap();
    for n in 0..6 {
        let mut a = approval();
        match n {
            0 => a.source.clear(),
            1 => a.personal_account = false,
            2 => a.zero_credits = false,
            3 => a.paid_extras_off = false,
            4 => a.fixed_included_model = false,
            _ => a.empty_mac = false,
        }
        assert!(step(&mut db, &c, Action::Issue { approval: a }).is_err());
    }
    for state in [
        State::Extras,
        State::Incomplete,
        State::Quota,
        State::SignedOut,
        State::Credits,
        State::Subscription,
        State::Expired,
    ] {
        c.state.set(state);
        let result = step(&mut db, &c, issue()).unwrap();
        assert!(result.copy.is_none());
        assert_eq!(result.current.unwrap().check.unwrap().state, state);
        c.state.set(State::NeedsOwner);
        step(&mut db, &c, Action::Check {}).unwrap();
    }
    c.account.set("different");
    let changed = step(&mut db, &c, issue()).unwrap();
    assert!(changed.copy.is_none());
    assert_eq!(
        changed.current.unwrap().check.unwrap().state,
        State::Changed
    );
}

#[test]
fn approval_expires_and_unknown_machine_never_gets_a_packet() {
    let (mut db, c) = setup();
    issued(&mut db, &c);
    assert!(step(&mut db, &c, link()).unwrap().copy.is_none());
    assert!(step(&mut db, &c, transfer()).is_err());
    let check = step(&mut db, &c, Action::Check {})
        .unwrap()
        .current
        .unwrap()
        .check
        .unwrap();
    assert!(!check.fresh(check.at - 1));
    assert!(check.fresh(check.at + 179));
    assert!(!check.fresh(check.at + 180));
    for s in [
        AgentStatus::Creating,
        AgentStatus::Inactive,
        AgentStatus::Mismatch,
        AgentStatus::Unknown,
    ] {
        c.agent.set(s);
        let result = step(&mut db, &c, transfer()).unwrap();
        assert!(result.copy.is_none());
        assert_eq!(result.current.unwrap().phase, Phase::Linked);
    }
    c.agent.set(AgentStatus::Active);
    c.state.set(State::Credits);
    assert!(step(&mut db, &c, transfer()).unwrap().copy.is_none());
}

#[test]
fn stale_window_lost_reply_and_confirmed_stop_are_distinct() {
    let (mut db, c) = setup();
    ready(&mut db, &c);
    let key = view(&db, None).unwrap().current.map(|r| r.key);
    drop(step(&mut db, &c, issue()).unwrap());
    assert!(
        apply(
            &mut db,
            &c,
            Request {
                v: 1,
                key,
                action: issue()
            }
        )
        .is_err()
    );
    assert!(view(&db, None).unwrap().copy.is_none());
    for op in [
        Action::Cancel {},
        Action::Prepare {},
        Action::Delete {},
        Action::ConfirmIncluded {},
        issue(),
        transfer(),
    ] {
        assert!(step(&mut db, &c, op).is_err());
    }
    step(&mut db, &c, link()).unwrap();
    step(&mut db, &c, Action::StopRequested {}).unwrap();
    c.agent.set(AgentStatus::Inactive);
    let stopped = step(&mut db, &c, Action::Refresh {}).unwrap();
    assert_eq!(stopped.current.unwrap().phase, Phase::StopRequested);
    assert!(step(&mut db, &c, Action::ConfirmIncluded {}).is_err());
    step(&mut db, &c, Action::ConfirmStopped {}).unwrap();
    assert!(step(&mut db, &c, Action::Prepare {}).is_err());
    let sealed = step(&mut db, &c, Action::ConfirmIncluded {}).unwrap();
    assert!(sealed.current.unwrap().phase.closed());
    assert!(
        step(&mut db, &c, Action::Delete {})
            .unwrap()
            .current
            .is_none()
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        0
    );
}

#[test]
fn test_receipts_are_untrusted_bound_and_single_use() {
    let (mut db, c) = setup();
    issued(&mut db, &c);
    step(&mut db, &c, link()).unwrap();
    step(&mut db, &c, Action::Check {}).unwrap();
    let result = step(&mut db, &c, transfer()).unwrap();
    let run = result.current.unwrap();
    let text = result.copy.unwrap();
    assert!(text.contains(&run.key.id) && text.contains(&run.source) && !text.ends_with('\n'));
    assert!(text.len() < 100_000 && text.lines().all(|l| l.len() < 256));
    assert!(step(&mut db, &c, transfer()).is_err());
    let valid = Receipt {
        v: 1,
        request: run.key.id.clone(),
        source: run.source.clone(),
        xcode: "27.2".into(),
        device: "iPhone 17".into(),
        ios: "27.2".into(),
        result: Outcome::Passed,
        tests: 1,
        cleaned: true,
        screenshot_sha256: Some("a".repeat(64)),
        summary_sha256: Some("b".repeat(64)),
    };
    for model in [
        "iPhone Air",
        "iPhone SE 3rd generation",
        "iPhone 17 Pro Max",
    ] {
        let mut other = valid.clone();
        other.device = model.into();
        kit::validate(&run, &other).unwrap();
    }
    for i in 0..9 {
        let mut bad = valid.clone();
        match i {
            0 => bad.request.clear(),
            1 => bad.source.clear(),
            2 => bad.xcode = "27.28".into(),
            3 => bad.device = "iPhone 1\nunsafe".into(),
            4 => bad.ios = "16.4".into(),
            5 => bad.tests = 0,
            6 => bad.screenshot_sha256 = None,
            7 => bad.summary_sha256 = bad.screenshot_sha256.clone(),
            _ => bad.result = Outcome::Failed,
        }
        assert!(step(&mut db, &c, Action::Record { receipt: bad }).is_err());
    }
    let saved = step(
        &mut db,
        &c,
        Action::Record {
            receipt: valid.clone(),
        },
    )
    .unwrap();
    assert_eq!(saved.current.unwrap().phase, Phase::Transferred);
    assert!(step(&mut db, &c, Action::Record { receipt: valid }).is_err());
}

#[test]
fn cancellation_unused_and_restarted_history() {
    let (mut db, c) = setup();
    step(&mut db, &c, Action::Prepare {}).unwrap();
    step(&mut db, &c, Action::Cancel {}).unwrap();
    issued(&mut db, &c);
    step(&mut db, &c, Action::ConfirmUnused {}).unwrap();
    schema(&db).unwrap();
    let saved = view(&db, None).unwrap();
    assert_eq!(saved.past[0].phase, Phase::Cancelled);
    assert_eq!(saved.current.unwrap().phase, Phase::Unused);
    assert!(
        serde_json::from_str::<Request>(r#"{"v":1,"action":{"op":"read","prompt":"no"}}"#).is_err()
    );
    db.execute_batch("PRAGMA user_version=99;").unwrap();
    assert!(schema(&db).is_err());
}
