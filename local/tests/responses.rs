//! Projected, synthetic stream fixtures only. No API key, remote client,
//! credential store or user profile. These tests are separate from dispatch.
#[path = "responses/stream.rs"]
mod stream;

use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};
use stream::{Outcome::*, replay};

const WIRE: &str = concat!(include_str!("responses/temperature.sse"), "\n");
const REQUEST: &str = include_str!("responses/request.json");

fn play(wire: &str) -> (stream::Outcome, Option<Value>) {
    replay(REQUEST, wire.as_bytes(), false)
}

fn trial(receipt: Option<Value>) -> Value {
    let rate = json!({"revision":1,"valid_from":0,"expires":300,
        "usd_per_million":[{"lane":0,"input":"2","cached":"1","output":"4"},
                            {"lane":1,"input":"2","cached":"1","output":"4"}]});
    let v = json!({"format":"formation.synthetic-price.v1","reviewed_at":10,"start_at":11,
        "caps":{"comparison":"1","project":"2","profile":"3"},
        "reviewed":rate,"current":rate,
        "bounds":[{"input":128,"output":64},{"input":128,"output":64}],
        "receipts":[receipt.unwrap_or(json!({"state":"missing"})),{"state":"missing"}]});
    let mut child = Command::new(env!("CARGO_BIN_EXE_formation-local"))
        .env_clear()
        .arg("--simulate-quote")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(v.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["real_dispatch"], false);
    assert_eq!(result["persisted"], false);
    assert_eq!(result["lanes"][1]["state"], "uncertain");
    result["lanes"][0].clone()
}

#[test]
fn completion_matches_fragments_and_charges_reasoning_only_once() {
    let (outcome, receipt) = play(WIRE);
    assert_eq!(outcome, Answer("ΔT = −2 °C".into()));
    assert_eq!(
        play(&WIRE.replace('\n', "\r\n")),
        (outcome, receipt.clone())
    );
    assert_eq!(
        receipt,
        Some(json!({"state":"metered","lane":0,"revision":1,
        "input":48,"cached":16,"output":20,"reasoning":8}))
    );
    let result = trial(receipt);
    assert_eq!(result["settled"], "0.00016");
    assert_eq!(result["maximum"], "0.000512");
}

#[test]
fn text_can_complete_without_reconcilable_usage() {
    let mut terminal: Value = serde_json::from_str(
        WIRE.lines()
            .nth(18)
            .unwrap()
            .strip_prefix("data: ")
            .unwrap(),
    )
    .unwrap();
    terminal["response"]["usage"] = Value::Null;
    let wire = format!(
        "{}data: {terminal}\n\n",
        WIRE.split("data: {\"sequence_number\":9,").next().unwrap()
    );
    let (answer, receipt) = play(&wire);
    assert_eq!(answer, Answer("ΔT = −2 °C".into()));
    assert_eq!(receipt, None);
    let held = trial(receipt);
    assert_eq!(held["state"], "uncertain");
    assert_eq!(held["maximum"], "0.000512");
    assert!(held["settled"].is_null());
    for bad in [
        WIRE.replace("tokens\":68", "tokens\":67"),
        WIRE.replace("tokens\":16", "tokens\":49"),
        WIRE.replace("tokens\":8", "tokens\":21"),
        WIRE.replace("tokens\":0", "tokens\":1"),
        WIRE.replace("tokens\":20", "tokens\":65")
            .replace("tokens\":68", "tokens\":113"),
        WIRE.replace("tokens\":48", "tokens\":129")
            .replace("tokens\":68", "tokens\":149"),
    ] {
        assert_eq!(play(&bad), (Answer("ΔT = −2 °C".into()), None));
    }
}

#[test]
fn distinguish_a_refusal_even_with_usage() {
    let wire = WIRE
        .replace("output_text", "refusal")
        .replace("\"text\":", "\"refusal\":")
        .replace(",\"annotations\":[]", "")
        .replace(",\"logprobs\":[]", "")
        .replace("ΔT = ", "I ")
        .replace("−2 °C", "decline.");
    let (outcome, receipt) = play(&wire);
    assert_eq!(outcome, Refusal("I decline.".into()));
    assert!(receipt.is_some());
    assert_eq!(
        play(&wire.replacen("response.refusal.delta", "response.output_text.delta", 1)),
        (Invalid, None)
    );
}

#[test]
fn no_partial_answer_on_disconnect_stop_or_provider_failure() {
    for i in 0..WIRE.len() {
        let (result, receipt) = replay(REQUEST, &WIRE.as_bytes()[..i], false);
        assert!(matches!(result, Disconnected | Invalid));
        assert!(receipt.is_none());
    }
    let prefix = WIRE.split("data: {\"sequence_number\":5,").next().unwrap();
    assert_eq!(play(prefix), (Disconnected, None));
    assert_eq!(replay(REQUEST, prefix.as_bytes(), true), (Cancelled, None));
    for (status, result) in [("failed", Failed), ("incomplete", Incomplete)] {
        let end = json!({"sequence_number":5,"type":format!("response.{status}"),
            "response":{"id":"resp_trial","model":"synthetic-fixture","status":status,"output":[]}});
        assert_eq!(play(&format!("{prefix}data: {end}\n\n")), (result, None));
    }
    let error = json!({"sequence_number":5,"type":"error","code":"fixture","message":"synthetic error","param":null});
    assert_eq!(play(&format!("{prefix}data: {error}\n\n")), (Error, None));
}

#[test]
fn reject_duplicate_reordered_unrelated_and_unsupported_events() {
    for (before, after) in [
        ("sequence_number\":5", "sequence_number\":4"),
        ("sequence_number\":4", "sequence_number\":6"),
        (
            "sequence_number\":5",
            "sequence_number\":5,\"sequence_number\":5",
        ),
        ("output_index\":0", "output_index\":1"),
        ("content_index\":0", "content_index\":1"),
        ("resp_trial", "resp_other"),
        ("msg_trial", "msg_other"),
        ("role\":\"assistant", "role\":\"user"),
        ("message", "function_call"),
        ("ΔT = ", "+"),
        (
            "response.output_text.delta",
            "response.function_call_arguments.delta",
        ),
        ("response.completed", "response.output_item.done"),
        ("response.created", "response.completed"),
        ("ΔT = −2 °C", "2"),
        (
            "output_tokens\":20",
            "output_tokens\":10,\"output_tokens\":20",
        ),
        ("tokens\":68", "tokens\":-1"),
        ("tokens\":68", "tokens\":4294967296"),
        ("tokens\":68", "tokens\":68,\"other_cost\":1"),
    ] {
        assert_eq!(
            play(&WIRE.replacen(before, after, 1)),
            (Invalid, None),
            "{before}"
        );
    }
    assert_eq!(play(&WIRE.repeat(2)), (Invalid, None));
    assert_eq!(play(&WIRE.repeat(40)), (Invalid, None));
}

#[test]
fn fixture_request_forbids_implicit_permission_and_tool_access() {
    for (before, after) in [
        ("false", "true"),
        ("true", "false"),
        ("64", "0"),
        ("none", "auto"),
        ("[]", "[{}]"),
        ("synthetic-fixture", "other"),
        ("{", "{\"previous_response_id\":\"resp_other\","),
        ("{", "{\"authorization\":\"fixture\","),
        ("{", "{\"store\":false,"),
        ("{", "{\"background\":true,"),
    ] {
        assert_eq!(
            replay(&REQUEST.replace(before, after), WIRE.as_bytes(), false),
            (Invalid, None)
        );
    }
}
