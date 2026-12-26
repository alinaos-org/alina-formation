"""Confirming a suggestion records one selected answer. Synthetic clients only."""

import json
import socket
import sqlite3
import subprocess
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_scheduler import counts, run, save
from check_scores import scores


def exercise(home, server):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    path = root / "chats.sqlite3"
    path.touch(mode=0o600)
    with sqlite3.connect(path) as db:
        for n in range(1, 22):
            db.executescript((local.ROOT / f"local/src/v{n}.sql").read_text())
        assert db.execute("pragma user_version").fetchone() == (21,)
    assert "routes" not in scores(env)
    local_only = {
        "mode": "local_only",
        "baseline": "ollama",
        "paired": 0,
        "used_history": False,
        "manual_task": False,
    }
    base = {
        "op": "send",
        "task": "code",
        "project": 1,
        "id": None,
        "lane": 0,
        "model": local.MODEL,
        "prompt": "Implement a Rust iterator for a PRIVATE list.",
        "route": local_only,
    }
    speed = local_only | {
        "mode": "speed",
        "baseline": "codex",
        "paired": 11,
        "used_history": True,
    }
    remote = check_live.REQUEST | {
        "task": "code",
        "codex": False,
        "claude": False,
        "prompt": base["prompt"],
        "route": speed | {"mode": "quality"},
    }
    for n, invalid in enumerate(
        [
            base | {"route": local_only | {"prompt": "PRIVATE"}},
            base | {"route": speed | {"paired": 7}},
            base | {"route": speed | {"paired": 513}},
            base | {"route": speed | {"used_history": False}},
            base | {"route": speed | {"mode": "balanced"}},
            base | {"route": speed | {"baseline": "claude_code"}},
            base | {"route": speed | {"baseline": "ollama"}},
            base | {"task": "planning"},
            base | {"task": None},
            base | {"id": 1},
            base | {"lane": 1},
            remote | {"route": local_only},
            remote | {"route": speed | {"manual_task": True}, "task": "mixed"},
            remote | {"codex": True},
            remote | {"claude": True},
            remote | {"gemini": None, "claude": True},
            remote | {"gemini": None},
            remote | {"included_only_confirmed": False},
        ]
    ):
        assert (
            run(env, invalid, f"invalid-route-{n:03d}", False)[-1]["event"] == "error"
        )
    local.call(env, **base, ok=False)
    assert not server.seen and counts(root) == [0] * 3 and "routes" not in scores(env)
    print(
        "Schema 21 upgrade, missing confirmation, old protocol and incompatible annotations refused without starting clients."
    )
    # A historical suggestion may pick local, or one eligible subscription
    # beside the local reference. A manual request leaves no annotation.
    cmd = base | {"route": speed}
    one = run(env, cmd, "observed-route-001")[-1]
    assert run(env, cmd, "observed-route-001")[-1]["event"] == "receipt"
    run(env, base, "observed-route-001", False)
    two = run(env, remote, "observed-route-002")[-1]
    assert len(two["turns"]) == 2 and counts(root) == [0, 0, 1]
    local.call(
        env, op="send", model=local.MODEL, id=None, lane=0, prompt="Manual question"
    )
    report = scores(env)
    assert sum(r["completion"]["total"] for r in report["rows"]) == 4
    logs = report["routes"]
    assert [e["origin"] for e in logs["recent"]] == ["gemini", "ollama"]
    assert [e["sample"]["chat"] for e in logs["recent"]] == [two["id"], one["id"]]
    assert [m["mode"] for m in logs["modes"]] == ["quality", "speed"]
    assert all(
        m["choices"]
        == m["changed"]
        == m["started"]
        == m["used_history"]
        == m["completion"]["hits"]
        == 1
        for m in logs["modes"]
    )
    assert "PRIVATE" not in json.dumps(logs)
    picked = two["turns"][1]["id"]
    for rev, choice in enumerate(["useful", "missed", "clear"]):
        local.call(
            env,
            op="rate",
            project=1,
            id=two["id"],
            turn=picked,
            revision=rev,
            preference=choice,
        )
        later = scores(env, task="code")["routes"]
        assert later["recent"][0]["note"] == remote["route"]
        metric = later["modes"][0]["useful"]
        assert (metric["hits"], metric["total"]) == (
            int(choice == "useful"),
            int(choice != "clear"),
        )
    assert "routes" not in scores(env, task="writing")
    assert counts(root) == [0, 0, 1]
    print(
        "Selected answer only, manual exclusion, replay without dispatch, changed-body denial, filters and feedback updates passed."
    )
    # A note can never unlock quota or count an unstarted client as failed.
    save(env, daily=[None, None, 1])
    blocked = run(env, remote, "observed-route-003")[-1]
    latest = scores(env)["routes"]
    assert (
        counts(root) == [0, 0, 1]
        and latest["recent"][0]["sample"]["chat"] == blocked["id"]
    )
    assert latest["recent"][0]["started"] is False
    assert (
        latest["modes"][0]["unsent"] == 1
        and latest["modes"][0]["completion"]["total"] == 1
    )
    other = local.call(env, op="create_project", name="Other")[-1]["project"]
    assert "routes" not in scores(env, project=other)
    local.call(env, op="select_project", id=1)
    for entry in [one, two, blocked]:
        local.call(env, op="delete", id=entry["id"])
    assert "routes" not in scores(env)
    with sqlite3.connect(path) as db:
        assert db.execute("select count(*) from route_notes").fetchone() == (0,)
        assert db.execute("pragma user_version").fetchone() == (32,)
        assert not db.execute("pragma foreign_key_check").fetchall()
    print(
        "Daily cap held, unsent distinguished, project isolation and cascading deletion passed."
    )
    # Lose the worker after its first committed prefix and separately stop a
    # second turn. Reopen the same receipts without any resubmission.
    server.kind = "hold"
    try:
        for stop in (False, True):
            key = f"routed-recovery-{int(stop)}"
            wire = {"v": 2, "request_id": key, "command": base}
            with subprocess.Popen(
                [local.WORKER], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE
            ) as child:
                try:
                    child.stdin.write(json.dumps(wire).encode() + b"\n")
                    child.stdin.flush()
                    assert json.loads(child.stdout.readline())["event"] == "started"
                    assert json.loads(child.stdout.readline())["event"] == "delta"
                    if stop:
                        child.stdin.write(b'{"stop":0}\n')
                        child.stdin.flush()
                        child.communicate(timeout=5)
                        assert child.returncode == 0
                    else:
                        child.kill()
                        child.wait(timeout=5)
                finally:
                    if child.poll() is None:
                        child.kill()
            before = len(server.seen)
            assert run(env, base, key)[-1]["event"] == "receipt"
            assert len(server.seen) == before
    finally:
        server.kind = "normal"
        server.release.set()
    interrupted = scores(env)["routes"]
    assert [item["sample"]["state"] for item in interrupted["recent"]] == [
        "stopped",
        "interrupted",
    ]
    m = interrupted["modes"][0]
    assert m["started"] == m["choices"] == 2 and m["stopped"] == 1
    assert m["completion"]["total"] == 1 and m["completion"]["hits"] == 0
    for e in interrupted["recent"]:
        local.call(env, op="delete", id=e["sample"]["chat"])
    assert "routes" not in scores(env)
    print(
        "Worker loss, cancellation, durable annotations and zero repeat requests passed."
    )
    # A bounded history lists the newest 24, while statistics cover all.
    for i in range(26):
        run(
            env,
            base
            | {
                "task": "engineering",
                "route": local_only | {"manual_task": True},
                "prompt": f"Short synthetic request {i}.",
            },
            f"observed-choice-{i:03d}",
        )
    all_items = scores(env)["routes"]
    assert all_items["modes"][0]["choices"] == 26
    assert len(all_items["recent"]) == 24
    assert all(
        e["note"]["manual_task"] and e["sample"]["task"] == "engineering"
        for e in all_items["recent"]
    )
    with sqlite3.connect(path) as db:
        db.execute(
            "UPDATE turns SET created=unixepoch()-60*86400 WHERE id IN (SELECT turn FROM route_notes ORDER BY turn LIMIT 6)"
        )
    assert scores(env, period="month")["routes"]["modes"][0]["choices"] == 20
    assert scores(env, period="quarter")["routes"]["modes"][0]["choices"] == 26
    print(
        "Manual task correction, active project, 30/90 day filters and 24-row limit passed."
    )


if __name__ == "__main__":
    if not __debug__ or [n for _, n in socket.if_nameindex()] != ["lo"]:
        raise SystemExit("Use loopback-only network isolation with assertions enabled.")
    with tempfile.TemporaryDirectory() as temp:
        server = local.fixture()
        try:
            exercise(Path(temp), server)
        finally:
            server.shutdown()
            server.server_close()
