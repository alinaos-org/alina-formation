"""Manual subscription comparison, using only isolated scripted native clients."""

import json
import subprocess
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_followups import command
from check_scheduler import counts, policy, run, save

QUESTION = (
    "Review the recovery proposal.\n\n"
    + "Source evidence · safely interrupted.\n" * 53
    + "End of both excerpts."
)
PAIR = {
    "op": "ask_subscriptions",
    "project": 1,
    "prompt": QUESTION,
    "codex": False,
    "claude": True,
    "gemini": check_live.GEMINI,
    "included_only_confirmed": True,
}


def interruption(home, crash):
    """Interrupt column A while B still awaits its one allowed slot."""
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    save(env, parallel=1)
    (root / "claude/hold").touch()
    key = "subscription-pair-interrupted"
    request = {"v": 2, "request_id": key, "command": PAIR}
    with subprocess.Popen(
        [local.WORKER], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE
    ) as worker:
        worker.stdin.write((json.dumps(request) + "\n").encode())
        worker.stdin.flush()
        start = json.loads(worker.stdout.readline())
        assert start["event"] == "started"
        queue = json.loads(worker.stdout.readline())
        assert queue["event"] == "queue" and queue["waiting"] == [1], queue
        for line in worker.stdout:
            event = json.loads(line)
            if event["event"] == "delta" and event["lane"] == 0:
                break
        else:
            raise AssertionError("Expected partial output from the first subscription")
        assert counts(root) == [0, 1, 0]
        if crash:
            worker.kill()
        else:
            worker.stdin.write(b'{"stop_all":true}\n')
            worker.stdin.flush()
        worker.communicate(timeout=8)
    (root / "claude/hold").unlink()
    key_replay = run(env, PAIR, key)
    assert len(key_replay) == 1
    receipt = key_replay[0]
    assert receipt["phases"] == ["uncertain", "unsent"], receipt
    history = local.call(env, op="history", id=start["id"])[-1]
    first, second = history["turns"]
    assert first["state"] == second["state"] == "interrupted"
    assert first["answer"] == "Record the rationale" and not second["answer"]
    assert "before dispatch" in second["problem"]
    assert counts(root) == [0, 1, 0] == policy(env)["starts"]


def three_subscriptions(home):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    command = PAIR | {"codex": True}
    key = "subscription-triple-allowed"
    result = run(env, command, key)[-1]
    assert [s["origin"] for s in result["threads"][0]["sources"]] == [
        "codex",
        "claude_code",
        "gemini",
    ]
    assert [t["state"] for t in result["turns"]] == ["complete"] * 3
    assert run(env, command, key)[0]["phases"] == ["complete"] * 3
    assert counts(root) == [1, 1, 1] == policy(env)["starts"]
    local.call(env, op="delete", id=result["id"])
    local.call(env, ok=False, op="history", id=result["id"])
    # v13 keeps a receipt after deletion without retaining chat content.
    assert run(env, command, key) == [
        {"event": "receipt", "request_id": key, "thread": None, "phases": []}
    ]
    run(env, command | {"prompt": "Different task"}, key, False)
    assert counts(root) == [1, 1, 1] == policy(env)["starts"]


def exercise(home):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    # This test deliberately has no Ollama daemon.
    local.call(env, ok=False, **PAIR)
    for i, change in enumerate(
        [
            {"project": 2},
            {"included_only_confirmed": False},
            {"prompt": "/usage"},
            {"prompt": "x" * 6145},
            {"gemini": None},
            {"gemini": "not-a-model"},
            {"model": local.MODEL},
            {"route": {}},
            {"api_key": "not-an-api-key"},
        ]
    ):
        run(env, PAIR | change, f"subscription-pair-deny-{i}", False)
    assert counts(root) == [0, 0, 0]
    key = "subscription-pair-main"
    data = run(env, PAIR, key)[-1]
    assert [s["origin"] for s in data["threads"][0]["sources"]] == [
        "claude_code",
        "gemini",
    ]
    assert [t["state"] for t in data["turns"]] == ["complete", "complete"], data[
        "turns"
    ]
    assert [t["lane"] for t in data["turns"]] == [0, 1]
    assert run(env, PAIR, key)[0]["phases"] == ["complete", "complete"]
    run(env, PAIR | {"codex": True}, key, False)
    assert counts(root) == [0, 1, 1] == policy(env)["starts"]
    for provider in ("claude", "antigravity"):
        assert (root / provider / "requests").read_text().splitlines() == [
            json.dumps(QUESTION)
        ]
    chat = data["id"]

    def read():
        return local.call(env, op="history", id=chat)[-1]

    assert read()["turns"] == data["turns"]
    text = {
        "title": "Recovery",
        "conclusion": "Investigate first",
        "dissent": "Who owns the record?",
        "revision": 0,
        "citations": [{"turn": t["id"], "quote": t["answer"]} for t in data["turns"]],
    }
    saved = local.call(env, op="save_decision", id=chat, decision=text)[-1]["decision"]
    assert read()["decision"] == saved
    path = Path(
        local.call(
            env,
            op="export_decision",
            id=chat,
            revision=saved["revision"],
            format="json",
        )[-1]["path"]
    )
    assert [e["lane"] for e in json.loads(path.read_bytes())["evidence"]] == ["A", "B"]
    assert "Ollama" not in path.read_text()
    first = command(data, 0, "Follow-up for just one provider.")
    run(env, first, "subscription-followup-denied", False)
    run(env, first | {"included_only_confirmed": True}, "subscription-followup-first")
    assert counts(root) == [0, 2, 1]
    assert len(read()["followups"]) == 1
    retry = {
        "op": "retry_live",
        "id": chat,
        "project": 1,
        "turn": data["turns"][0]["id"],
        "included_only_confirmed": True,
    }
    run(
        env,
        retry | {"included_only_confirmed": False},
        "subscription-retry-denied",
        False,
    )
    run(env, retry, "subscription-retry-first")
    assert counts(root) == [0, 3, 1]
    save(env, daily=[None, 3, 1])
    (root / "codex/credits").touch()
    blocked = run(env, PAIR | {"codex": True}, "subscription-credits-cap")[-1]
    assert all(t["state"] == "interrupted" for t in blocked["turns"])
    assert counts(root) == [0, 3, 1] == policy(env)["starts"]
    assert read()["decision"] == saved
    print(
        "Subscription pair, identical source text, approval, replay, decision, export, first-column follow-up and retry, credit and cap denials passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        exercise(root / "pair")
        interruption(root / "stop", False)
        interruption(root / "crash", True)
        three_subscriptions(root / "three")
        print(
            "First-column cancellation and worker loss, queued peer, replay, three eligible subscriptions and deletion passed."
        )
