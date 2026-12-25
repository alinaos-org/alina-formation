"""Count SQLite appends, verify every streamed prefix and recover after a worker loss.

Run inside a loopback-only namespace. All three tests use private disposable
profiles and a synthetic HTTP server. Only the individual SQL update counts,
event counts and worker hashes enter the comparison. The extra counting
trigger deliberately changes timing, so these are not latency measurements.
"""

import argparse
import hashlib
import json
import socket
import sqlite3
import subprocess
import tempfile
from contextlib import closing
from http.server import ThreadingHTTPServer
from pathlib import Path
from threading import Barrier, Event, Thread, Timer

import check_local as local

N = 400
MODELS = [local.MODEL, local.SECOND]


def text(lane, n):
    return f"{'αβ'[lane]}{n + 1:03}✨ "


class Burst(local.Fixture):
    def do_POST(self):
        if self.path != "/api/chat":
            super().do_POST()
            return
        req = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        lane = [m["name"] for m in MODELS].index(req["model"])
        self.send_response(200)
        self.end_headers()

        def frame(content, done=False):
            data = {
                "model": req["model"],
                "message": {"role": "assistant", "content": content},
                "done": done,
            }
            if done:
                data.update(done_reason="stop", prompt_eval_count=7, eval_count=N)
            return json.dumps(data).encode() + b"\n"

        ready = b"".join(frame(text(lane, i)) for i in range(N))
        self.server.gate.wait(timeout=5)
        try:
            self.wfile.write(ready)
            if self.server.release.wait(12):
                self.wfile.write(frame("", True))
        except (BrokenPipeError, ConnectionResetError):
            pass


def exercise(worker, server, mode):
    server.gate = Barrier(2)
    server.release = Event()
    with tempfile.TemporaryDirectory() as folder:
        env = {"HOME": folder, "XDG_DATA_HOME": folder, "PATH": folder}
        local.WORKER = worker
        assert not local.call(env, op="history")[-1]["threads"]
        path = Path(folder) / "formation/chats.sqlite3"
        with closing(sqlite3.connect(path)) as db:
            db.executescript("""
            CREATE TABLE observed(lane INTEGER, bytes_added INTEGER);
            CREATE TRIGGER count_appends AFTER UPDATE OF answer ON turns
            WHEN new.answer <> old.answer BEGIN
                INSERT INTO observed VALUES(new.lane,length(cast(new.answer AS BLOB))-length(cast(old.answer AS BLOB)));
            END;
            """)
            seen = [0, 0]
            partial = ["", ""]
            events = []
            with subprocess.Popen(
                [worker], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE
            ) as proc:
                timer = Timer(20, proc.kill)
                timer.start()
                try:
                    proc.stdin.write(
                        local.request(
                            op="compare",
                            project=1,
                            models=MODELS,
                            prompt="Exercise two synthetic streams.",
                        )
                    )
                    proc.stdin.flush()
                    for line in proc.stdout:
                        msg = json.loads(line)
                        events.append(msg["event"])
                        if msg["event"] != "delta":
                            continue
                        lane = msg["lane"]
                        expected = text(lane, seen[lane])
                        assert msg["text"] == expected
                        seen[lane] += 1
                        partial[lane] += expected
                        # Each event was emitted only after its whole prefix committed.
                        (actual,) = db.execute(
                            "select answer from turns where lane=?", (lane,)
                        ).fetchone()
                        assert actual.startswith(partial[lane])
                        if mode == "kill" and sum(seen) == 64:
                            proc.kill()
                            break
                        if mode == "stop" and sum(seen) == 64:
                            proc.stdin.write(b'{"stop":1}\n')
                            proc.stdin.flush()
                        if seen[0] == N and (seen[1] == N or mode == "stop"):
                            server.release.set()
                    status = proc.wait(timeout=6)
                finally:
                    timer.cancel()
                    server.release.set()
                    if proc.poll() is None:
                        proc.kill()
            assert (status == 0) == (mode != "kill"), (status, events[-3:])
            assert events[0] == "started"
            thread = local.call(env, op="history", id=1)[-1]
            turns = thread["turns"]
            assert len(turns) == 2
            updates = [0, 0]
            for i, t in enumerate(turns):
                assert t["lane"] == i
                full = "".join(text(i, n) for n in range(N))
                assert full.startswith(t["answer"]) and t["answer"].startswith(
                    partial[i]
                )
                if mode == "kill" or (mode == "stop" and i == 1):
                    assert t["state"] == "interrupted", (mode, t["state"])
                else:
                    assert (
                        t["state"] == "complete"
                        and t["answer"] == full
                        and seen[i] == N
                    )
                count, total = db.execute(
                    "select count(*),coalesce(sum(bytes_added),0) from observed where lane=?",
                    (i,),
                ).fetchone()
                assert total == len(t["answer"].encode())
                updates[i] = count
            assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
            assert not db.execute("PRAGMA foreign_key_check").fetchall()
            assert local.call(env, op="history", id=1)[-1] == thread
            return {
                "deltas_observed": seen,
                "updates": updates,
                "states": [t["state"] for t in turns],
            }


def check(root, count):
    worker = (root / "bin/formation-local").resolve(strict=True)
    results = {
        "worker_sha256": hashlib.sha256(worker.read_bytes()).hexdigest(),
        "runs": [],
    }
    for mode in ["stop", "kill"] + ["full"] * count:
        with ThreadingHTTPServer(("127.0.0.1", 11434), Burst) as server:
            server.kind = "normal"
            server.multi = True
            server.seen = []
            Thread(
                target=server.serve_forever, kwargs={"poll_interval": 0.02}, daemon=True
            ).start()
            try:
                results["runs"].append({"test": mode, **exercise(worker, server, mode)})
            finally:
                server.shutdown()
    return results


if __name__ == "__main__":
    if not __debug__ or [name for _, name in socket.if_nameindex()] != ["lo"]:
        raise SystemExit(
            "Use a private loopback-only namespace with assertions enabled."
        )
    parser = argparse.ArgumentParser()
    parser.add_argument("--before", type=Path)
    parser.add_argument("--root", type=Path, default=local.ROOT / "result")
    parser.add_argument("--runs", type=int, default=1, choices=range(1, 21))
    args = parser.parse_args()
    report = {"format": "formation-burst-fixture/v1", "chunks_per_lane": N}
    if args.before:
        report["before"] = check(args.before, args.runs)
    report["after"] = check(args.root, args.runs)
    print(json.dumps(report, indent=2))
