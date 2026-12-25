"""One-at-a-time dispatch, independent cancellation and recovery on private loopback."""

import json
import sqlite3
import subprocess
import tempfile
from contextlib import contextmanager
from pathlib import Path
from time import monotonic, sleep

import check_local as local
from check_local_history import MODELS, seed, setup
from check_scheduler import run
from check_shared_sources import archive

COMPARE = {
    "op": "compare",
    "project": 1,
    "id": None,
    "models": MODELS,
    "prompt": "Write a Python decoder.",
    "serial": True,
}


def requests(server):
    return [body["model"] for route, body in server.seen if route == "/api/chat"]


def phases(path, key):
    with sqlite3.connect(path) as db:
        return [
            row[0]
            for row in db.execute(
                "SELECT phase FROM local_outbox WHERE request_id=? ORDER BY turn", [key]
            )
        ]


def read(worker, kind):
    for line in worker.stdout:
        e = json.loads(line)
        if e["event"] == kind:
            return e
    raise AssertionError(f"No {kind}")


def check_queue(env, path, server):
    @contextmanager
    def held(key):
        server.kind = "hold_first"
        server.seen.clear()
        server.release.clear()
        wire = {"v": 2, "request_id": key, "command": COMPARE}
        with subprocess.Popen(
            [local.WORKER],
            env=env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            bufsize=0,
        ) as p:
            try:
                p.stdin.write((json.dumps(wire) + "\n").encode())
                chat = read(p, "started")
                assert [t["serial"] for t in chat["turns"]] == [True, True]
                assert read(p, "queue")["waiting"] == [1]
                assert read(p, "delta")["lane"] == 0
                assert requests(server) == [MODELS[0]["name"]]
                assert phases(path, key) == ["started", "queued"]
                yield p, chat["id"]
            finally:
                server.release.set()
                server.kind = "normal"
                if p.poll() is None:
                    p.wait(10)

    key = "serial-test-saved"
    with held(key) as (p, chat):
        sleep(0.18)
        assert len(requests(server)) == 1
        server.release.set()
        assert read(p, "settled")["state"] == "complete"
        assert read(p, "queue")["waiting"] == []
        history = read(p, "history")
        assert history["id"] == chat
        turns = history["turns"]
        assert all(t["serial"] and t["state"] == "complete" for t in turns)
        assert turns[1]["wait_ms"] >= 160 and "wait_ms" not in turns[0]
        assert requests(server) == [m["name"] for m in MODELS]
        assert p.wait(5) == 0
    assert local.call(env, op="history", id=chat)[-1]["turns"] == turns
    assert run(env, COMPARE, key)[0]["phases"] == ["complete"] * 2
    run(env, COMPARE | {"serial": False}, key, False)
    assert len(requests(server)) == 2
    scores = local.call(env, op="scores", project=1)[-1]["report"]["rows"]
    assert all(row["serial_attempts"] == 1 for row in scores)
    assert [m["queue_median_ms"] for m in scores] == [None, turns[1]["wait_ms"]]
    with sqlite3.connect(path) as db:
        elapsed, wait = db.execute(
            "SELECT elapsed_ms,wait_ms FROM turn_metrics WHERE turn=?", [turns[1]["id"]]
        ).fetchone()
    assert scores[1]["median_ms"] == elapsed and scores[1]["queue_median_ms"] == wait
    print(
        "A then B, queue events, separate timing, persistence, conflict and exact receipt replay passed."
    )

    key = "serial-test-cancel-b"
    with held(key) as (p, chat):
        p.stdin.write(b'{"stop":1}\n')
        stopped = read(p, "settled")
        assert stopped["lane"] == 1 and "No prompt sent" in stopped["problem"]
        server.release.set()
        turns = read(p, "history")["turns"]
        assert [t["state"] for t in turns] == ["complete", "interrupted"]
        assert phases(path, key) == ["complete", "unsent"]
        assert len(requests(server)) == 1
        assert p.wait(5) == 0
    assert local.call(env, op="scores", project=1)[-1]["report"]["not_sent"] == 1

    key = "serial-test-cancel-a"
    with held(key) as (p, chat):
        p.stdin.write(b'{"stop":0}\n')
        stopped = read(p, "settled")
        assert stopped["lane"] == 0 and "unconfirmed" in stopped["problem"]
        assert phases(path, key) == ["uncertain", "queued"]
        # The first client is still in read(). Do not open its slot prematurely.
        sleep(0.16)
        assert len(requests(server)) == 1
        server.release.set()
        turns = read(p, "history")["turns"]
        assert [t["state"] for t in turns] == ["interrupted", "complete"]
        assert len(requests(server)) == 2 and p.wait(5) == 0

    key = "serial-test-cancel-all"
    with held(key) as (p, chat):
        p.stdin.write(b'{"stop_all":true}\n')
        assert p.wait(5) == 0
        assert phases(path, key) == ["uncertain", "unsent"]
        assert len(requests(server)) == 1
    print(
        "Cancelling A, cancelling queued B and stopping both preserved the independent dispatch boundaries."
    )

    for kind in ("enabled", "second_digest"):
        key = "serial-test-" + kind
        with held(key) as (p, chat):
            server.kind = kind
            server.release.set()
            first = read(p, "settled")
            assert first["lane"] == 0 and first["state"] == "complete"
            turns = read(p, "history")["turns"]
            assert "No prompt sent" in turns[1]["problem"]
            assert "not sent" in read(p, "error")["message"]
            assert phases(path, key) == ["complete", "unsent"]
            assert p.wait(5) != 0 and len(requests(server)) == 1

    key = "serial-test-during-check"
    with held(key) as (p, chat):
        server.kind = "slow_check"
        server.received.clear()
        server.release.set()
        assert server.received.wait(5)
        t = monotonic()
        p.stdin.write(b'{"stop":1}\n')
        assert p.wait(4) == 0
        assert phases(path, key) == ["complete", "unsent"]
        assert len(requests(server)) == 1 and monotonic() - t < 4
    print(
        "Queued model change, cloud-enabled transition and cancellation while checking the second client denied unsent dispatch."
    )

    key = "serial-test-lost-worker"
    with held(key) as (p, chat):
        p.kill()
        p.wait(5)
    assert run(env, COMPARE, key)[0]["phases"] == ["uncertain", "unsent"]
    history = local.call(env, op="history", id=chat)[-1]["turns"]
    assert all(t["state"] == "interrupted" for t in history)
    assert "Delivery uncertain" in history[0]["problem"]
    assert "No prompt sent" in history[1]["problem"] and len(requests(server)) == 1
    backup = path.parent.parent / "checked.sqlite3"
    archive(env, "--backup", backup)
    copied = env | {"XDG_DATA_HOME": str(backup.parent / "copy")}
    archive(copied, "--restore", backup)
    assert local.call(copied, op="history", id=chat)[-1]["turns"] == history
    assert run(copied, COMPARE, key)[0]["phases"] == ["uncertain", "unsent"]
    assert len(requests(server)) == 1
    print(
        "Worker loss, restart, backup and restore retained one uncertain attempt and one unsent request without resubmission."
    )


def check_private(env, path, server):
    seed(env, path, [False, True] * 4)
    history = local.call(env, op="history", id=9)[-1]
    assert len(history["turns"]) == 5 and len(history["ratings"]) == 4
    private = history["turns"][-1]
    local.call(
        env,
        op="rate",
        id=9,
        turn=private["id"],
        project=1,
        revision=0,
        preference="useful",
        ok=False,
    )
    report = local.call(env, op="scores", project=1)[-1]["report"]
    assert [m["completion"]["total"] for m in report["rows"]] == [10, 10]
    d = local.call(
        env,
        op="save_decision",
        id=9,
        decision={
            "title": "Scope",
            "conclusion": "Check the answer.",
            "dissent": "",
            "revision": 0,
            "citations": [{"turn": private["id"], "quote": private["answer"]}],
        },
    )[-1]["decision"]
    report = local.call(
        env,
        op="preview_report",
        options={
            "project": 1,
            "id": 9,
            "revision": d["revision"],
            "format": "json",
            "questions": True,
        },
    )[-1]["preview"]
    entry = json.loads(report["text"])["attempts"][0]
    assert (
        entry["question"] is None
        and entry["question_omitted"]
        and private["prompt"] not in report["text"]
    )
    with sqlite3.connect(path) as db:
        db.execute("UPDATE turn_metrics SET serial=1")
    preview = local.call(
        env,
        op="recommend_route",
        project=1,
        enabled=[False] * 3,
        task="code",
        mode="local_only",
        model=MODELS[0],
    )[-1]["preview"]
    matched = preview["local_history"]["comparisons"][0]
    assert matched["paired"] == 8 and not matched["speed"]["leader"]
    assert matched["quality"]["leader"] == "alternative"
    print(
        "Private local lane excluded from scores and ratings. Serial answers kept their ratings and supplied no speed advice."
    )

    sel = {
        "project": 1,
        "id": None,
        "model": MODELS[0],
        "second": MODELS[1],
        "prompt": "Check the file.",
        "serial": True,
    }
    file = path.parent.parent / "example.md"
    file.write_text("An approved selection.")
    sel["path"] = str(file)
    snapshot = local.call(env, op="source", selection=sel)[-1]["snapshot"]
    source = {"op": "source", "selection": sel, "proof": snapshot["proof"]}
    before = len(requests(server))
    run(
        env,
        source | {"selection": sel | {"serial": False}},
        "serial-preview-change",
        False,
    )
    assert len(requests(server)) == before
    turns = run(env, source, "serial-preview-bound")[-1]["turns"]
    assert all(t["serial"] and t["state"] == "complete" for t in turns)
    assert len(requests(server)) == before + 2
    print("A reviewed shared source bound the execution order before dispatch.")


if __name__ == "__main__":
    server = local.fixture()
    try:
        for check in (check_queue, check_private):
            with tempfile.TemporaryDirectory() as tmp:
                env, path = setup(Path(tmp), server)
                check(env, path, server)
    finally:
        server.release.set()
        server.shutdown_request_event.set()
        server.shutdown()
        server.server_close()
