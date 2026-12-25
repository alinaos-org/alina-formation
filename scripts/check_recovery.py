"""Packaged local recovery and cancellation under backpressure on a private loopback."""

import fcntl
import json
import os
import sqlite3
import subprocess
import tempfile
from pathlib import Path
from time import monotonic, sleep

import check_local as local


def report(name, times, threshold):
    p95 = sorted(times)[28]
    print(f"{name} across 30 runs, p95 {p95:.1f} ms, max {max(times):.1f} ms")
    assert p95 < threshold


def recover(env, home):
    local.call(env, op="history", id=None)
    times = []
    with sqlite3.connect(home / "formation/chats.sqlite3") as db:
        db.executemany(
            "INSERT INTO threads(title,model,digest) VALUES(?,?,?)",
            (
                (f"Fixture {i}", local.MODEL["name"], local.MODEL["digest"])
                for i in range(500)
            ),
        )
        db.executemany(
            "INSERT INTO turns(thread,prompt,answer,state) VALUES(?,?,?,'complete')",
            (
                (1 + i // 20, f"Question {i}", "Synthetic answer" * 5)
                for i in range(10000)
            ),
        )
        for _ in range(30):
            db.execute("UPDATE turns SET state='streaming' WHERE id%100=0")
            db.commit()
            start = monotonic()
            event = local.call(env, op="history", id=500)[-1]
            times.append((monotonic() - start) * 1000)
            assert (
                len(event["threads"]) == 500
                and event["turns"][-1]["state"] == "interrupted"
            )
            assert db.execute(
                "SELECT count(*) FROM turns WHERE state='interrupted'"
            ).fetchone() == (100,)
        assert (
            len(local.call(env, op="search", query="Question 9999")[-1]["threads"]) == 1
        )
    report("Recovery through parsed history, 10k turns / 100 interrupted", times, 5000)


def stop(env):
    server = local.fixture()
    server.kind = "flood"
    times = []
    try:
        for _ in range(30):
            with subprocess.Popen(
                [local.WORKER],
                env=env,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                bufsize=0,
            ) as worker:
                fcntl.fcntl(worker.stdout, fcntl.F_SETPIPE_SZ, 4096)
                worker.stdin.write(
                    local.request(
                        op="send",
                        project=1,
                        id=None,
                        model=local.MODEL,
                        prompt="Stop under load",
                    )
                )
                assert json.loads(worker.stdout.readline())["event"] == "started"
                assert json.loads(worker.stdout.readline())["event"] == "delta"
                sleep(0.08)
                start = monotonic()
                worker.stdin.write(b'{"stop":0}\n')
                output, _ = worker.communicate(timeout=5)
                times.append((monotonic() - start) * 1000)
                last = json.loads(output.splitlines()[-1])
                assert (
                    worker.returncode == 0
                    and last["turns"][-1]["state"] == "interrupted"
                )
                assert len(last["turns"][-1]["answer"]) < 128 * 64
    finally:
        server.release.set()
        server.shutdown()
    report("Stop through worker exit, stalled output", times, 250)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as path:
        env = dict(os.environ, XDG_DATA_HOME=path, HOME=path)
        recover(env, Path(path))
        stop(dict(env, XDG_DATA_HOME=str(Path(path) / "stops")))
