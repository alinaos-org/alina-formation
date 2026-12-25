"""Hold a private SQLite writer during local streams. No clients outside loopback."""

import json
import select
import socket
import sqlite3
import subprocess
import tempfile
from contextlib import closing
from pathlib import Path

import check_local as local
from check_local_history import setup
from check_scheduler import run
from check_serial import COMPARE, phases, read, requests


def case(home, server, mode):
    server.kind = "hold_first"
    server.seen.clear()
    server.release.clear()
    env, path = setup(home, server)
    key = "formation-held-writer-" + mode
    wire = {"v": 2, "request_id": key, "command": COMPARE}
    with (
        subprocess.Popen(
            [local.WORKER],
            env=env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            bufsize=0,
        ) as worker,
        closing(sqlite3.connect(path)) as db,
    ):
        try:
            worker.stdin.write((json.dumps(wire) + "\n").encode())
            chat = read(worker, "started")
            assert read(worker, "queue")["waiting"] == [1]
            first = read(worker, "delta")
            assert first["lane"] == 0 and first["text"] == "Hello "
            assert phases(path, key) == ["started", "queued"]
            db.execute("begin immediate")
            server.release.set()
            # Block at the second append. Neither later text nor B may appear
            # before the database is writable again.
            assert not select.select([worker.stdout], [], [], 0.30)[0]
            if mode == "stop":
                worker.stdin.write(b'{"stop_all":true}\n')
            elif mode == "kill":
                worker.kill()
            assert len(requests(server)) == 1
            assert phases(path, key) == ["started", "queued"]
            rows = db.execute("select answer from turns order by id").fetchall()
            assert rows == [("Hello ",), ("",)], rows
            if mode in ("timeout", "kill"):
                assert worker.wait(timeout=9) != 0
            else:
                assert not select.select([worker.stdout], [], [], 0.3)[0]
            db.rollback()
            out, err = worker.communicate(timeout=7)
            assert not err
            events = [json.loads(line) for line in out.splitlines()]
            if mode == "timeout":
                assert (
                    len(events) == 1
                    and events[0]["event"] == "error"
                    and "locked" in events[0]["message"]
                ), events
            elif mode == "kill":
                assert not events
            else:
                assert worker.returncode == 0 and events[-1]["event"] == "history", (
                    events
                )
        finally:
            db.rollback()
            server.release.set()
            if worker.poll() is None:
                worker.kill()
                worker.wait(timeout=5)

        # Recovery first. Reopening the same receipt must never repeat a call.
        replay = run(env, COMPARE, key)
        print(mode, replay[0]["phases"])
        assert len(replay) == 1
        saved = local.call(env, op="history", id=chat["id"])[-1]["turns"]
        if mode == "resume":
            assert [t["answer"] for t in saved] == ["Hello world", "Other world"]
            assert [t["state"] for t in saved] == ["complete"] * 2
            assert replay[0]["phases"] == ["complete", "complete"]
            assert len(requests(server)) == 2
        else:
            assert saved[0]["answer"] in ("Hello ", "Hello world")
            if mode != "stop":
                assert saved[0]["answer"] == "Hello "
            assert saved[1]["answer"] == ""
            assert [t["state"] for t in saved] == ["interrupted"] * 2
            assert replay[0]["phases"] == ["uncertain", "unsent"]
            assert len(requests(server)) == 1
            assert "No prompt sent" in saved[1]["problem"]
        assert local.call(env, op="history", id=chat["id"])[-1]["turns"] == saved
        assert run(env, COMPARE, key) == replay
        assert len(requests(server)) == (2 if mode == "resume" else 1)
        assert db.execute("pragma integrity_check").fetchall() == [("ok",)]
        assert not db.execute("pragma foreign_key_check").fetchall()
        assert not (home / "unexpected").exists()


if __name__ == "__main__":
    if not __debug__ or [name for _, name in socket.if_nameindex()] != ["lo"]:
        raise SystemExit("Use a private loopback-only namespace and enable assertions.")
    server = local.fixture()
    try:
        for mode in ("resume", "stop", "kill", "timeout"):
            with tempfile.TemporaryDirectory() as tmp:
                case(Path(tmp), server, mode)
    finally:
        server.release.set()
        server.shutdown_request_event.set()
        server.shutdown()
        server.server_close()
