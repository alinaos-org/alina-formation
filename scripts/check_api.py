"""Check the direct OpenAI and Anthropic API route with a synthetic provider.

The provider is a small server on this computer. No model, account or outside
network is used, and the worker refuses to send it any key that does not say
it is synthetic. The check covers what may spend: an account is off until the
owner sets a key file and a ceiling, every request is held at its worst case
first, a refusal gives the hold back, and a timeout, a stop or a lost worker
keeps it. Nothing is ever sent twice or moved between a subscription and an
API account.
"""

import json
import os
import signal
import sqlite3
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import check_cycle as cyc
from check_cycle import GOAL, GOOD, ROOT, TRIPLE, ask, call, change, git, refuse, start, wait_for

EVIDENCE = cyc.EVIDENCE
ACCEPT = {"answer": "review", "verdict": "accept", "findings": ["It meets the criteria."]}
KEYS = {"anthropic": "synthetic-anthropic-key-SENTINEL", "openai": "synthetic-openai-key-SENTINEL"}
HAIKU, LUNA = "claude-haiku-5-5", "gpt-6-luna"
A = {"client": "anthropic_api", "model": HAIKU}
O = {"client": "openai_api", "model": LUNA}


class Provider(BaseHTTPRequestHandler):
    """Answers like either provider. `plan` says how the next ones go."""

    seen, plan, text = [], {"mode": "ok"}, {}
    release = threading.Event()

    def log_message(self, *_):
        pass

    def event(self, value):
        self.wfile.write(f"event: {value['type']}\ndata: {json.dumps(value)}\n\n".encode())
        self.wfile.flush()

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        who = "anthropic" if self.path == "/v1/messages" else "openai"
        self.seen.append({"who": who, "path": self.path, "headers": dict(self.headers), "body": body})
        mode = self.plan["mode"]
        if isinstance(mode, int):
            said = json.dumps(self.plan["error"]).encode()
            self.send_response(mode)
            self.send_header("content-length", str(len(said)))
            self.end_headers()
            self.wfile.write(said)
            return
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.end_headers()
        text = json.dumps(self.text[who])
        served = self.plan.get("served", body["model"])
        try:
            if who == "anthropic":
                usage = {"input_tokens": 1000, "cache_read_input_tokens": 200, "cache_creation_input_tokens": 0}
                self.event(
                    {"type": "message_start", "message": {"model": served, "usage": {**usage, "output_tokens": 1}}}
                )
                self.event({"type": "content_block_delta", "delta": {"type": "text_delta", "text": text[:9]}})
            else:
                self.event({"type": "response.created", "response": {"model": served}})
                self.event({"type": "response.output_text.delta", "delta": text[:9]})
            if mode == "hold":
                self.release.wait(30)
                return
            if mode == "drop":
                return
            if who == "anthropic":
                self.event({"type": "content_block_delta", "delta": {"type": "text_delta", "text": text[9:]}})
                self.event({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"output_tokens": 100}})
                self.event({"type": "message_stop"})
            else:
                self.event({"type": "response.output_text.delta", "delta": text[9:]})
                details = {"cached_tokens": 200, "cache_write_tokens": 0}
                usage = {"input_tokens": 1200, "input_tokens_details": details, "output_tokens": 100}
                self.event({"type": "response.completed", "response": {"model": served, "usage": usage}})
        except (BrokenPipeError, ConnectionResetError):
            pass


def test(home, port):
    data = home / "data"
    profile = data / "formation"
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(data),
        "LANG": "C.UTF-8",
        "PATH": "/nonexistent",
        "FORMATION_SYNTHETIC_API": f"{port}:3",
        "ANTHROPIC_API_KEY": "AMBIENT_SENTINEL",
        "OPENAI_API_KEY": "AMBIENT_SENTINEL",
        "HTTPS_PROXY": "http://127.0.0.1:9",
        "HTTP_PROXY": "http://127.0.0.1:9",
    }
    seen, printed = Provider.seen, []

    def worker(**command):
        code = cyc.subprocess.run(
            [cyc.WORKER],
            input=(json.dumps({"v": 1, "command": command}) + "\n").encode(),
            env=env,
            capture_output=True,
            check=True,
        )
        return [json.loads(line) for line in code.stdout.splitlines()][-1]

    def accounts():
        view = ask(env, action="accounts")
        printed.append(json.dumps(view))
        return {a["provider"]: a for a in view["accounts"]}

    def save(provider, enabled=True, monthly="0.10", key=None, needle=None):
        action = dict(
            action="save_account",
            provider=provider,
            previous=accounts()[provider]["revision"],
            enabled=enabled,
            key_file=str(key or home / f"{provider}.key"),
            monthly=monthly,
        )
        return refuse(env, needle, **action) if needle else ask(env, **action)

    def ledger():
        with sqlite3.connect(profile / "chats.sqlite3") as db:
            return db.execute(
                "SELECT c.provider,c.model,r.state,r.actual,c.input,c.cached,c.output FROM api_charges c "
                "JOIN reservations r ON r.id=c.reservation ORDER BY r.id"
            ).fetchall()

    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(cyc.CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    worker(op="create_project", name="Calculator")
    with sqlite3.connect(profile / "chats.sqlite3") as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Calculator'")
    ask(env, action="link", project=project, root=str(source))
    found = ask(
        {**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])},
        action="toolchain",
        programs=["python3", "sh", "env"],
    )
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    syntax = ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"]
    ask(
        env,
        action="save_runner",
        project=project,
        previous=0,
        runner={
            "schema": "formation.runner/1",
            "roots": found["roots"],
            "path": found["path"],
            "checks": [
                {"name": "unit", "argv": unit, "limits": cyc.limits()},
                {"name": "syntax", "argv": syntax, "limits": cyc.limits()},
            ],
        },
    )

    def begin(consults=8):
        return call(env, action="begin", project=project, goal=GOAL, policy={"consults": consults})[0]

    def consult(view, advisor, **more):
        view, _, _ = call(env, action="consult", run=view["id"], step=view["step"], advisor=advisor, **more)
        printed.append(json.dumps(view))
        return view

    def last(view):
        run = ask(env, action="run", run=view["id"])
        notes = [line["summary"] for line in run["journal"]]
        printed.append(json.dumps(run))
        return notes[-1], ask(env, action="evidence", run=view["id"])["bundle"]["exchanges"][-1]

    def failed(view, advisor, needle):
        """One request that gives nothing usable, and what it left behind."""
        after = consult(view, advisor, rounds=3)
        assert after["state"] == "waiting" and after["step"] == view["step"], after
        note, exchange = last(view)
        assert needle in note and not exchange["used"], (needle, note)
        return exchange

    # ---- Everything is off at first. No ceiling, no key, nothing sent.
    assert all(
        not a["enabled"] and a["monthly"] == "0.00" and not a["key_file"] and a["spent"] == "0.00"
        for a in accounts().values()
    ), accounts()
    Provider.text = {"anthropic": EVIDENCE, "openai": EVIDENCE}
    view = begin(consults=30)
    assert not failed(view, A, "The Anthropic API account is off. Nothing was sent.")["sent"]
    request = dict(action="consult", run=view["id"], step=view["step"])
    refuse(env, "Name the model", **request, advisor={"client": "openai_api"})
    refuse(env, "no price for that model", **request, advisor={"client": "openai_api", "model": "gpt-unknown"})
    refuse(env, "no price for that model", **request, advisor={"client": "openai_api", "model": HAIKU})

    # ---- Only a private file may hold a key, and only the owner sets a cap.
    for provider, key in KEYS.items():
        path = home / f"{provider}.key"
        path.write_text(key + "\n")
        path.chmod(0o644)
        save(provider, needle="private file")
        path.chmod(0o600)
        save(provider, monthly="0", needle="above zero")
        save(provider, monthly="1e3", needle="Enter USD")
    link = home / "link.key"
    link.symlink_to(home / "openai.key")
    save("openai", key=link, needle="private file")
    save("openai", key="openai.key", needle="full path")
    (home / "two.key").write_text("synthetic-one\nsynthetic-two\n")
    (home / "two.key").chmod(0o600)
    save("openai", key=home / "two.key", needle="one key")
    # One named entry of a private settings file is enough. No copy is needed.
    shared = home / "shared.env"
    shared.write_text(
        f"OTHER_KEY=other-SENTINEL\nexport OPENAI_API_KEY='{KEYS['openai']}'\nOPENAI_API_KEY_OLD=old-SENTINEL\n"
        "TWICE=synthetic-one\nTWICE=synthetic-two\n"
    )
    save("openai", key=f"{shared}#OPENAI_API_KEY", needle="private file")
    shared.chmod(0o600)
    for name in ("MISSING", "TWICE", "OPENAI_API"):
        save("openai", key=f"{shared}#{name}", needle="exactly once")
    save("openai", key=shared, needle="one key")
    save("anthropic")
    save("openai")
    refuse(
        env,
        "changed since it was read",
        action="save_account",
        provider="openai",
        previous=0,
        enabled=True,
        key_file=str(home / "openai.key"),
        monthly="5",
    )

    # ---- The profile and project limits count too, and both start at zero.
    assert not failed(view, O, "over the project's daily limit")["sent"]
    limits = worker(op="limits", project=project)
    worker(
        op="set_limits",
        project=project,
        revision=limits["revision"],
        caps={"profile": "1", "project": "1", "comparison": "0"},
    )
    assert not seen and not ledger()

    # ---- One verified run: Anthropic proposes and OpenAI reviews.
    good = begin()
    Provider.text = {"anthropic": EVIDENCE, "openai": ACCEPT}
    good = consult(good, A)
    Provider.text["anthropic"] = TRIPLE
    good = consult(good, A)
    Provider.text["anthropic"] = change(GOOD)
    good = consult(good, A, reviewer=O, rounds=3)
    assert good["state"] == "verified" and good["consults"] == 4, good
    assert [r["who"] for r in seen] == ["anthropic"] * 3 + ["openai"]
    # Haiku: 1,000 plain, 200 cached and 100 output tokens. Luna costs the same.
    exchanges = ask(env, action="evidence", run=good["id"])["bundle"]["exchanges"]
    assert [(e["by"], e["served"], e["input_tokens"], e["output_tokens"], e["cost"]) for e in exchanges] == [
        (f"Anthropic API {HAIKU}", HAIKU, 1200, 100, "0.000152")
    ] * 3 + [(f"OpenAI API {LUNA}", LUNA, 1200, 100, "0.000152")], exchanges
    assert ledger() == [("anthropic", HAIKU, "settled", 152, 1200, 200, 100)] * 3 + [
        ("openai", LUNA, "settled", 152, 1200, 200, 100)
    ]
    first, second = seen[0], seen[-1]
    assert first["headers"]["x-api-key"] == KEYS["anthropic"] and "authorization" not in str(first["headers"]).lower()
    assert second["headers"]["authorization"] == f"Bearer {KEYS['openai']}"
    assert first["body"]["max_tokens"] == second["body"]["max_output_tokens"] == 32000
    assert first["body"]["service_tier"] == "standard_only" and second["body"]["service_tier"] == "default"
    assert second["body"]["store"] is False and not {"tools", "system", "metadata"} & (
        set(first["body"]) | set(second["body"])
    )
    sent = json.dumps([r["body"] for r in seen])
    assert "SENTINEL" not in sent and str(home) not in sent

    # ---- One model reached two ways is one opinion.
    own = begin()
    own = cyc.reply(env, own["id"], own["step"], "Matt", **EVIDENCE)[0]
    own = cyc.reply(env, own["id"], own["step"], "Matt", **TRIPLE)[0]
    own = cyc.reply(env, own["id"], own["step"], f"Claude Code {HAIKU}", **change(GOOD))[0]
    assert own["ask"]["ask"] == "review", own
    refuse(env, "cannot review its own change", action="consult", run=own["id"], step=own["step"], advisor=A)

    # ---- A refusal is free and is never retried. Money trouble pauses it.
    Provider.text = {"anthropic": EVIDENCE, "openai": EVIDENCE}

    def refused(advisor, status, error, needle):
        Provider.plan = {"mode": status, "error": {"error": error}}
        before = len(seen)
        exchange = failed(view, advisor, needle)
        assert len(seen) == before + 1 and exchange["cost"] == "0.00", exchange
        assert ledger()[-1][2:4] == ("released", None), ledger()[-1]

    refused(O, 429, {"code": "slow_down", "message": "SECRET_BODY"}, "busy or rate limited")
    refused(A, 400, {"type": "invalid_request_error", "message": "SECRET_BODY"}, "refused the request")
    refused(O, 429, {"code": "credit_balance_exhausted"}, "no credit or quota left")
    refused(A, 401, {"type": "authentication_error"}, "refused the key")
    before = len(seen)
    Provider.plan = {"mode": "ok"}
    assert not failed(view, O, "OpenAI API is paused.")["sent"]
    assert not failed(view, A, "Anthropic API is paused.")["sent"]
    # The other route was not tried in its place.
    assert len(seen) == before and accounts()["openai"]["blocked"]
    save("openai", key=f"{shared}#OPENAI_API_KEY")
    save("anthropic")
    assert "blocked" not in accounts()["openai"]
    refused(O, 429, {"code": "slow_down"}, "busy or rate limited")
    assert seen[-1]["headers"]["authorization"] == f"Bearer {KEYS['openai']}"

    # ---- An unknown outcome keeps its whole hold: a dropped stream, a
    # timeout, a server error, a stop and a lost worker.
    def held(advisor, needle, **plan):
        Provider.plan = plan
        exchange = failed(view, advisor, needle)
        assert exchange["sent"] and "cost" not in exchange and float(exchange["held"]) > 0, exchange
        assert ledger()[-1][2] == "uncertain", ledger()[-1]

    held(A, "connection ended", mode="drop")
    began = time.monotonic()
    held(O, "took too long", mode="hold")
    assert 2 < time.monotonic() - began < 8
    save("openai", monthly="0.20")
    held(O, "failed while answering", mode=500, error={})
    held(A, "Another model answered", mode="ok", served="claude-opus-5-6")
    assert accounts()["anthropic"]["blocked"]

    save("openai", monthly="0.30")
    Provider.plan = {"mode": "hold"}
    slow = {**env, "FORMATION_SYNTHETIC_API": f"{port}:60"}

    def leave():
        before = len(seen)
        waiting = start(slow, action="consult", run=view["id"], step=view["step"], advisor=O)
        wait_for(lambda: len(seen) > before, "the request to arrive")
        return waiting

    waiting = leave()
    ask(env, action="halt", run=view["id"])
    stopped = cyc.finish(waiting, seconds=20)[0]
    assert stopped["state"] == "stopped", stopped
    assert ledger()[-1][2] == "uncertain"
    assert ask(env, action="resume", run=view["id"])["step"] == view["step"]

    lost = leave()
    os.kill(lost.pid, signal.SIGKILL)
    lost.wait()
    count = len(seen)
    assert ledger()[-1][2] == "started"
    holding = accounts()["openai"]["held"]
    after = ask(env, action="run", run=view["id"])
    assert after.get("unconfirmed") == f"OpenAI API {LUNA}", after
    worker(op="history", id=None)
    assert ledger()[-1][2] == "uncertain" and accounts()["openai"]["held"] == holding
    ask(env, action="resume", run=view["id"])
    assert len(seen) == count
    Provider.release.set()

    # ---- The ceiling counts what is held, and stops before anything leaves.
    Provider.plan = {"mode": "ok"}
    account = accounts()["openai"]
    save("openai", monthly=account["held"])
    exchange = failed(view, O, "over the OpenAI API monthly ceiling. Nothing was sent.")
    assert not exchange["sent"] and len(seen) == count
    # A key that is not synthetic never goes to a synthetic provider.
    (home / "real.key").write_text("sk-looks-real-SENTINEL\n")
    (home / "real.key").chmod(0o600)
    save("openai", monthly="1", key=home / "real.key")
    assert not failed(view, O, "only use a synthetic key")["sent"]
    assert len(seen) == count and ledger()[-1][2] == "released"

    # ---- A provider's words and a key appear nowhere Formation writes.
    for path in profile.rglob("*"):
        if path.is_file():
            raw = path.read_bytes()
            assert b"SENTINEL" not in raw and b"SECRET_BODY" not in raw, path
    assert "SENTINEL" not in "".join(printed) and "SECRET_BODY" not in "".join(printed)
    print(
        "Synthetic OpenAI and Anthropic accounts: off by default, private key files, three ceilings, exact settlement, "
        "cross-provider review, refusals, pauses, timeout, stop and restart passed. No live request was made."
    )


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", 0), Provider)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory(prefix="formation-api-") as tmp:
        try:
            test(Path(tmp), server.server_address[1])
        finally:
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
    sys.exit(0)
