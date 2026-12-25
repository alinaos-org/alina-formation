"""Follow one recovery change through the packaged worker. All clients are fixtures."""

import json
import socket
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_archive import cli, support
from check_develop import command, op, preview, recorded
from check_patch import sha, verify
from check_reply_passages import passages
from check_role_review import pasted, prepare, save
from check_scheduler import counts, run
from check_tasks import save_task

TEAMS = Path(__file__).resolve().parents[1] / "desktop/gpui/src/develop/teams"
POLICY = """{
  "queued": "wait",
  "started": "retry",
  "completed": "show"
}
"""
FIX = '  "started": "reconcile",'
BRIEF = {
    "objective": "Prevent duplicate delivery when restarting a queue.",
    "constraints": "Change one recovery rule. Preserve the two other states.",
    "acceptance": "A possibly delivered request stays pending for reconciliation.",
}


def evaluate(text):
    """An independent three-state oracle. No project code or model output runs."""
    policy = json.loads(text)
    assert set(policy) == {"queued", "started", "completed"}
    assert policy["queued"] == "wait" and policy["completed"] == "show"
    return policy["started"] == "reconcile"


def trial(home):
    root = home / "source"
    relative = "config/recovery.json"
    path = root / relative
    path.parent.mkdir(parents=True)
    path.write_text(POLICY)
    assert not evaluate(path.read_text())
    env = check_live.setup(home, home / "data")
    data = home / "data/formation"
    team = json.loads((TEAMS / "feature.json").read_bytes())
    architect, _, algorithm, _, tester, reviewer = team["members"]
    edition = op(env, "save_team", project=1, team=team)["edition"]
    task = save_task(
        env,
        {
            "schema": "formation.task/1",
            "brief": BRIEF,
            "member": architect,
            "also": ["gemini"],
        },
        1,
    )
    base = {"project": 1, "task": task, "team_revision": edition["id"], "brief": BRIEF}
    page = op(
        env,
        "read_file",
        project=1,
        query={
            "root": str(root),
            "relative": relative,
            "first": 1,
            "changes": False,
        },
    )["page"]
    selection = {"path": str(path), "lines": [2, 4], "proof": page["proof"]}
    first = "An interrupted request might have reached the server."
    second = "A retry is safe only with a verified idempotency contract."
    (data / "claude/synthesis").write_text(first + "\nDo not send this private note.")
    (data / "antigravity/synthesis").write_text(second)
    pair = base | {"member": architect, "also": ["gemini"], "file": selection}
    packet, cmd, nonce = command(env, pair)
    comparison = run(env, cmd, nonce)[-1]
    assert recorded(data, "claude") == recorded(data, "antigravity") == packet["text"]
    assert str(root) not in packet["text"] and "retry" in packet["text"]
    initial = [t["id"] for t in comparison["turns"]]
    assert run(env, cmd, nonce)[-1]["phases"] == ["complete", "complete"]
    assert counts(data) == [0, 1, 1]
    print(
        "One reviewed file selection, two scripted clients and no duplicate on reopen."
    )

    explain = base | {
        "member": algorithm,
        "file": selection,
        "passages": passages(env, initial, [first, second]),
    }
    assert "private note" not in preview(env, explain)["text"]
    proposal = pasted(env, explain, "Use the pending state.\n```json\n" + FIX + "\n```")
    third = proposal["turn"]
    test = base | {"member": tester, "prior": {"turn": third, "quote": FIX}}
    assert json.loads(preview(env, test)["text"])["evidence"]["unverified_manual"]
    control = "A completed request still shows its original result."
    fourth = pasted(env, test, control)["turn"]
    original_ids = [*initial, third, fourth]
    review = prepare(env, original_ids)
    assert review["different"] and not review["repeated"]
    save(env, review, False, accept_different=False)
    history = save(env, review)
    replies = history["turns"]
    assert counts(data) == [0, 1, 1] and FIX in replies[2]["answer"]
    conclusion = "Reconcile an interrupted delivery before any new attempt."
    dissent = "Some services may support idempotent retries."
    decision = local.call(
        env,
        op="save_decision",
        id=history["id"],
        decision={
            "title": "Recovery after an uncertain delivery",
            "revision": 0,
            "conclusion": conclusion,
            "dissent": dissent,
            "citations": [
                {"turn": t["id"], "quote": q}
                for t, q in zip(
                    replies, [first, second, FIX.strip(), control], strict=True
                )
            ],
        },
    )[-1]["decision"]
    key = {"thread": history["id"], "revision": decision["revision"]}
    choice = {"key": key, "conclusion": conclusion, "dissent": dissent}
    record = op(env, "decision_source", project=1, key=key)["source"]
    assert record["citations"] == 4 and record["cites_unverified"]
    print(
        "Unharnessed and Copilot manual fixtures, four citations and recorded dissent."
    )

    replacement = replies[2]["answer"].split("```json\n", 1)[1].split("\n```", 1)[0]
    assert replacement == FIX
    request = {
        "project": 1,
        "root": str(root),
        "path": str(path),
        "sha256": sha(POLICY),
        "edit": {"lines": [3, 3], "text": replacement},
    }
    patch = op(env, "preview_patch", request=request)["preview"]
    change = {
        "path": str(path),
        "lines": [1, patch["lines"]],
        "proposal": request["edit"],
        "proof": {
            "sha256": sha(POLICY),
            "change": {"root": str(root), "sha256": patch["hunk_sha256"]},
        },
    }
    proposal_review = base | {"member": reviewer, "file": change, "decision": choice}
    (data / "claude/synthesis").write_text("Run the three independent state checks.")
    message, cmd, nonce = command(env, proposal_review)
    contents = json.loads(message["text"])
    assert contents["decision"]["cites_unverified"]
    assert contents["decision"]["dissent"]["quote"] == dissent
    assert contents["file"]["proposed_diff_sha256"] == patch["hunk_sha256"]
    assert all(
        value not in message["text"]
        for value in [str(root), "private note", first, second]
    )
    assert run(env, cmd, nonce)[-1]["turns"][0]["state"] == "complete"
    assert recorded(data, "claude") == message["text"] and counts(data) == [0, 2, 1]
    exported = op(
        env,
        "export_patch",
        request=request,
        ticket=patch["ticket"],
        destination="downloads",
    )
    expected = POLICY.replace('"retry"', '"reconcile"')
    diff = Path(exported["path"]).read_text()
    assert diff == patch["diff"] and patch["added"] == patch["removed"] == 1
    verify(home, root, relative, POLICY, diff, expected, patch)
    assert evaluate(expected) and path.read_text() == POLICY
    print(
        "Reviewed hunk, independent Git apply on a copy and all three state checks passed."
    )

    backup = home / "recovery.sqlite3"
    cli(env, "--backup", backup)
    restored = home / "restore"
    other = check_live.setup(restored, restored / "data")
    cli(other, "--restore", backup)
    support(other, True)
    assert op(other, "decision_source", project=1, key=key)["source"] == record
    activity = op(other, "read_task", project=1, key=task)
    assert len(activity["replies"]) == 5
    assert counts(restored / "data/formation") == [0, 0, 0]
    assert counts(data) == [0, 2, 1]
    print(
        "Recovered one task, five replies and the decision with no new client requests."
    )


if __name__ == "__main__":
    if [name for _, name in socket.if_nameindex()] != ["lo"]:
        raise SystemExit("Use disposable clients in a loopback-only namespace.")
    with tempfile.TemporaryDirectory() as directory:
        trial(Path(directory))
