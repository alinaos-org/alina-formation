//! What one refusal takes out of a start's choices.
use super::choose::{Chooser, Picked};
use crate::bench::*;
use rusqlite::{Connection, params};

const RUN: &str = "0123456789abcdef0123456789abcdef";

/// Only what picking for a waiting run reads.
const SCHEMA: &str = "
CREATE TABLE runs(id TEXT, project INTEGER, space TEXT, goal TEXT, policy TEXT, script TEXT,
    state TEXT, stage TEXT, memo TEXT, cursor INTEGER, attempt INTEGER, created INTEGER,
    updated INTEGER, whole TEXT);
CREATE TABLE offers(client TEXT PRIMARY KEY, models TEXT DEFAULT '[]', note TEXT DEFAULT '',
    read INTEGER, tried INTEGER DEFAULT 0, used INTEGER, used_at INTEGER);
";

fn waiting(policy: Policy) -> RunView {
    RunView {
        rules: vec![],
        sights: vec![],
        altered: vec![],
        searching: vec![],
        journal: vec![],
        halting: false,
        consults: 0,
        parts: vec![],
        racers: vec![],
        current: None,
        asking: String::new(),
        unconfirmed: String::new(),
        branch: String::new(),
        delivered: None,
        lands: vec![],
        unfinished: None,
        pull: None,
        origin: None,
        whole: None,
        id: RUN.into(),
        project: 1,
        space: String::new(),
        goal: "Add triple.".into(),
        state: RunState::Waiting,
        stage: Stage::Evidence,
        attempt: 0,
        policy,
        simulated: false,
        active: false,
        ask: Some(Box::new(Ask::Evidence {
            goal: "Add triple.".into(),
            files: vec![],
            truncated: false,
        })),
        step: 0,
        criteria: None,
        criteria_digest: String::new(),
        table: vec![],
        beside: vec![],
        created: 0,
        updated: 0,
        away: None,
        revises: None,
        resumes: None,
    }
}

/// Whom a start picks when `fixed` is set for the request and `refused` has
/// refused.
fn after_refusal(refused: &str, fixed: &str) -> Picked {
    let refused = Advisor::parse(refused).unwrap();
    let mut policy = Policy::default();
    policy.choosing.among = vec![Client::Ollama, Client::Claude];
    policy.choosing.fixed = vec![Fixed {
        request: "evidence".into(),
        advisor: Advisor::parse(fixed).unwrap(),
    }];
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(SCHEMA).unwrap();
    db.execute(
        "INSERT INTO runs VALUES(?1,1,'','Add triple.',?2,NULL,?3,?4,'{}',0,0,0,0,NULL)",
        params![
            RUN,
            serde_json::to_string(&policy).unwrap(),
            RunState::Waiting.code(),
            Stage::Evidence.code()
        ],
    )
    .unwrap();
    let mut chooser = Chooser::new(&db, 1).unwrap();
    chooser.refused(&refused);
    chooser.pick(&db, &waiting(policy), None).unwrap()
}

#[test]
fn one_ollama_model_refusing_leaves_the_others() {
    let other = "Ollama other:3b";
    let picked = after_refusal("Ollama coder:7b", other);
    let wanted = Advisor::parse(other).unwrap();
    assert_eq!(picked.map(|(who, _)| who), Ok(wanted));
}

#[test]
fn the_model_that_refused_stays_out() {
    let same = "Ollama coder:7b";
    assert!(after_refusal(same, same).is_err());
}

#[test]
fn a_subscription_client_refuses_for_all_its_models() {
    let other = "Claude Code claude-sonnet-5-6";
    assert!(after_refusal("Claude Code claude-opus-5-6", other).is_err());
    // It can be picked, so the refusal is what kept it out.
    let picked = after_refusal("Ollama coder:7b", other);
    let wanted = Advisor::parse(other).unwrap();
    assert_eq!(picked.map(|(who, _)| who), Ok(wanted));
}
