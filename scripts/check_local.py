"""Exercise the packaged local worker against a private Ollama fixture or a real local model."""

import argparse
import json
import os
import sqlite3
import subprocess
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKER = ROOT / "result/bin/formation-local"
MODEL = {"name": "example:latest", "digest": "a" * 64}


SECOND = {"name": "other:latest", "digest": "c" * 64}


class Fixture(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.0"

    def log_message(self, *args):
        pass

    def do_GET(self):
        kind = self.server.kind
        body = json.loads(
            self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}"
        )
        self.server.seen.append((self.path, body))
        if kind == "redirect":
            self.send_response(302)
            self.send_header("Location", "http://127.0.0.1:11434/unexpected")
            self.end_headers()
            return
        self.send_response(200)
        self.end_headers()

        def send(data):
            self.wfile.write(json.dumps(data).encode() + b"\n")
            self.wfile.flush()

        if self.path == "/api/status":
            if kind == "slow_check":
                self.server.received.set()
                self.server.shutdown_request_event.wait(10)
                return
            send({} if kind == "old" else {"cloud": {"disabled": kind != "enabled"}})
        elif self.path == "/api/tags":
            model = MODEL.copy()
            if kind == "digest":
                model["digest"] = "b" * 64
            if kind == "remote":
                model["remote_model"] = "other"
            models = [model, dict(MODEL, name="x:cloud")]
            if self.server.multi:
                models.append(
                    dict(SECOND, digest="b" * 64) if kind == "second_digest" else SECOND
                )
            send({"models": models})
        elif self.path == "/api/show":
            show = {
                "capabilities": ["completion"],
                "model_info": {
                    "general.architecture": "test",
                    "test.context_length": 8192,
                },
            }
            if kind == "remote_show":
                show["remote_host"] = "example.invalid"
            send(show)
        elif self.path == "/api/chat":

            def frame(text, done=False):
                return {
                    "model": body["model"],
                    "message": {
                        "role": "assistant",
                        "content": text,
                        "thinking": "PRIVATE_REASONING_FIXTURE",
                    },
                    "done": done,
                }

            if kind == "before_first":
                self.server.received.set()
                self.server.release.wait(10)
                return
            second = body["model"] == SECOND["name"]
            send(frame("Other " if second else "Hello "))
            if kind == "flood":
                # Fill the worker's bounded update channel while stdout is stalled.
                try:
                    self.wfile.write(
                        (json.dumps(frame("x" * 128)).encode() + b"\n") * 480
                    )
                    self.wfile.flush()
                    self.server.release.wait(5)
                except (BrokenPipeError, ConnectionResetError):
                    pass
                return
            if not second and kind == "hold_first":
                self.server.release.wait(10)
            if second and kind == "drop_second":
                return
            if kind == "hold" or (kind == "hold_second" and second):
                self.server.release.wait(12)
            elif kind != "eof":
                send(
                    dict(
                        frame("world", True),
                        done_reason="length" if kind == "length" else "stop",
                        prompt_eval_count=8,
                        eval_count=2,
                        total_duration=1000,
                    )
                )

    do_POST = do_GET


def fixture():
    server = ThreadingHTTPServer(("127.0.0.1", 11434), Fixture)
    server.kind = "normal"
    server.multi = False
    server.seen = []
    server.release = threading.Event()
    server.received = threading.Event()
    server.shutdown_request_event = threading.Event()
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def request(**cmd):
    return (json.dumps({"v": 1, "command": cmd}) + "\n").encode()


def call(env, ok=True, **cmd):
    run = subprocess.run(
        [WORKER],
        check=False,
        input=request(**cmd),
        env=env,
        capture_output=True,
        timeout=195,
    )
    events = [json.loads(x) for x in run.stdout.splitlines()]
    assert b"PRIVATE_REASONING_FIXTURE" not in run.stdout
    assert (
        events
        and (run.returncode == 0) == ok
        and (events[-1]["event"] == "error") != ok
    ), events
    return events


def checks(env, server):
    def run(**cmd):
        return call(env, **cmd)[-1]

    if server:
        for kind in ["enabled", "old", "remote", "remote_show", "digest", "redirect"]:
            server.kind = kind
            run(op="send", id=None, model=MODEL, prompt="Must stay local", ok=False)
        assert all(
            p in ("/api/status", "/api/tags", "/api/show") for p, _ in server.seen
        )
        assert run(op="history", id=None)["threads"] == []
        server.kind = "normal"
        print(
            "Cloud, unknown status, remote metadata, digest change and redirects denied."
        )
    models = run(op="models")["models"]
    if server:
        assert models == [MODEL]
    model = models[0]
    if not server:
        print("Verified local digest", model["digest"][:12])
    first = call(
        env,
        op="send",
        model=model,
        id=None,
        prompt="What is 2 + 2? Reply with one number.",
    )
    assert first[0]["event"] == "started" and any(e["event"] == "delta" for e in first)
    tid = first[0]["id"]
    restored = run(op="history", id=tid)
    assert restored == first[-1]
    turn = restored["turns"][0]
    assert (
        turn["state"] == "complete"
        and turn["answer"].strip()
        and turn["output_tokens"] > 0
    ), turn
    print(
        "Model",
        model["name"],
        "completed and reopened.",
        turn["input_tokens"],
        "input tokens,",
        turn["output_tokens"],
        "output tokens.",
    )
    send = {"op": "send", "id": tid, "model": model}
    if server:
        server.kind = "eof"
        run(**send, prompt="Dropped", ok=False)
        server.kind = "length"
        assert run(**send, prompt="Capped")["turns"][-1]["state"] == "length"
        server.kind = "hold"
        with subprocess.Popen(
            [WORKER], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE
        ) as proc:
            try:
                proc.stdin.write(request(**send, prompt="Crash"))
                proc.stdin.close()
                assert json.loads(proc.stdout.readline())["event"] == "started"
                assert json.loads(proc.stdout.readline())["event"] == "delta"
                run(op="history", id=tid, ok=False)
            finally:
                proc.kill()
                proc.wait()
                server.release.set()
        server.kind = "normal"
        prior = len(server.seen)
        turns = run(op="history", id=tid)["turns"]
        assert len(server.seen) == prior
        assert [t["state"] for t in turns] == [
            "complete",
            "interrupted",
            "length",
            "interrupted",
        ]
        assert turns[-1]["answer"] == "Hello "
        print(
            "Truncation, writer exclusion and crash recovery passed without redispatch."
        )
    later = run(**send, prompt="Add one to that number. Reply with one number.")
    assert later["turns"][-1]["state"] == "complete"
    if server:
        outgoing = server.seen[-1][1]
        assert [m["content"] for m in outgoing["messages"]] == [
            turn["prompt"],
            turn["answer"],
            later["turns"][-1]["prompt"],
        ]
        assert not outgoing.get("tools") and outgoing["options"]["num_predict"] == 512
    assert run(op="delete", id=tid)["threads"] == []
    run(op="history", id=tid, ok=False)
    db = Path(env["XDG_DATA_HOME"]) / "formation/chats.sqlite3"
    assert db.stat().st_mode & 0o077 == 0
    with sqlite3.connect(db) as connection:
        assert connection.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert connection.execute("SELECT count(*) FROM turns").fetchone() == (0,)
    print("Follow-up, delete and SQLite integrity passed.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--live",
        action="store_true",
        help="Send two synthetic prompts to the first installed local model",
    )
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as profile:
        server = None if args.live else fixture()
        try:
            checks(
                dict(
                    os.environ,
                    XDG_DATA_HOME=profile,
                    HTTP_PROXY="http://127.0.0.1:1",
                    NO_PROXY="",
                ),
                server,
            )
        finally:
            if server:
                server.shutdown()
                server.server_close()
