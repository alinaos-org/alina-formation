use formation::{MAX_FRAME, Session};
use serde_json::{Value, json};

fn command(op: &str) -> Value {
    json!({"v":1,"run":"example","op":op,"input":{
        "app":"architecture","prompt":"Inspect this","models":["qwen","gpt"],"sources":["policy"]
    }})
}
fn exchange(session: &mut Session, request: Value) -> Value {
    session.handle(&request.to_string())
}
#[test]
fn direct_input_is_only_selected_context_and_prompt() {
    let mut request = command("prepare");
    request["input"]["direct"] = json!(true);
    let mut engine = Session::default();
    let packet = &exchange(&mut engine, request.clone())["data"]["packet"];
    assert_eq!(packet.as_object().unwrap().len(), 2);
    assert_eq!(packet["sources"].as_array().unwrap().len(), 1);
    assert_eq!(packet["sources"][0]["id"], "policy");
    request["input"]["direct"] = json!(false);
    assert!(exchange(&mut engine, request)["data"]["packet"]["instruction"].is_string());
}
#[test]
fn changing_models_preserves_the_logical_input() {
    let mut engine = Session::default();
    let mut request = command("prepare");
    let original = exchange(&mut engine, request.clone());
    request["input"]["models"] = json!(["claude"]);
    assert_eq!(exchange(&mut engine, request), original);
}
#[test]
fn denies_unknown_or_ambiguous_requests() {
    let mut engine = Session::default();
    for (field, bad) in [
        ("app", json!("shell")),
        ("models", json!(["qwen", "qwen"])),
        ("sources", json!(["/etc/passwd"])),
        ("prompt", json!(" ")),
        ("key", json!("synthetic")),
    ] {
        let mut req = command("start");
        req["input"][field] = bad;
        assert!(exchange(&mut engine, req)["error"].is_string())
    }
    let mut wrong = command("start");
    wrong["v"] = json!(2);
    assert_eq!(exchange(&mut engine, wrong)["error"], "version");
    assert_eq!(
        engine.handle(&"x".repeat(MAX_FRAME + 1))["error"],
        "frame_limit"
    );
}
#[test]
fn retries_do_not_reset_a_cancelled_lane_or_stop_its_peer() {
    let mut engine = Session::default();
    let start = command("start");
    let ack = exchange(&mut engine, start.clone());
    assert_eq!(ack["data"]["accepted"], true);
    let read = |lane: usize, offset: usize| json!({"v":1,"run":"example","op":"read","lane":lane,"offset":offset});
    assert_eq!(exchange(&mut engine, read(0, 10))["error"], "out_of_order");
    let first = exchange(&mut engine, read(0, 0));
    assert_eq!(exchange(&mut engine, read(0, 0)), first);
    exchange(
        &mut engine,
        json!({"v":1,"run":"example","op":"cancel","lane":0}),
    );
    assert_eq!(exchange(&mut engine, start.clone()), ack);
    assert_eq!(
        exchange(&mut engine, read(0, 6))["data"]["status"],
        "cancelled"
    );
    let mut changed = start;
    changed["input"]["prompt"] = json!("Different task");
    assert_eq!(exchange(&mut engine, changed)["error"], "conflict");
    let mut text = String::new();
    for _ in 0..100 {
        let result = exchange(&mut engine, read(1, text.chars().count()));
        text += result["data"]["delta"].as_str().unwrap();
        if result["data"]["status"] == "complete" {
            break;
        }
    }
    let catalog: Value = serde_json::from_str(formation::CATALOG).unwrap();
    assert_eq!(catalog["apps"][0]["answers"][1]["text"], text);
}

#[test]
fn cli_rejects_bad_frames_and_resumes_at_the_next_line() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_formation"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    writeln!(input, "{}", "x".repeat(MAX_FRAME * 2)).unwrap();
    input.write_all(b"\xff\n").unwrap();
    writeln!(input, "{}", command("start")).unwrap();
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let replies: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(replies.len(), 3);
    assert_eq!(replies[0]["error"], "frame_limit");
    assert_eq!(replies[1]["error"], "invalid_request");
    assert_eq!(replies[2]["data"]["accepted"], true);
}
