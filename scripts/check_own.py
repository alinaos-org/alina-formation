"""Answer development runs with a model on this computer, and prove the limits.

Ollama is a small server here with synthetic models. No model, account or
outside network is used. The check covers a run from its goal to a verified
change, the shape each reply is held to, a request that leaves out what the
model cannot hold, a cut and a useless reply, a stop, a lost worker, cloud
models, one model under two names, an automatic choice and a missing Ollama.
Ollama has one fixed address, so nothing else may use its port meanwhile.
"""

import base64
import json
import os
import signal
import sqlite3
import subprocess
import sys
import tempfile
import threading
from contextlib import suppress
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import check_cycle as cyc
from check_attach import png
from check_cycle import EVIDENCE, GOAL, GOOD, ROOT, TRIPLE, WORKER, ask, call, change, git, refuse, start, wait_for

ACCEPT = {"answer": "review", "verdict": "accept", "findings": ["It meets the criteria."]}
CODER, OTHER, TWIN, CLOUD = "coder:7b", "other:3b", "coder:copy", "big:cloud"
ME = {"client": "ollama", "model": CODER}


def wanted(body):
    return body["format"]["properties"]["answer"]["enum"][0]


class Ollama(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        s = self.server
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}")
        self.send_response(200)
        self.end_headers()

        def send(data):
            # A worker that was stopped has hung up.
            with suppress(BrokenPipeError, ConnectionResetError):
                self.wfile.write(json.dumps(data).encode() + b"\n")
                self.wfile.flush()

        if self.path == "/api/status":
            send({"cloud": {"disabled": s.offline}})
        elif self.path == "/api/tags":
            send({"models": [{"name": n, "digest": d * 64} for n, d in s.models.items()]})
        elif self.path == "/api/show":
            send({"capabilities": ["completion", *(["vision"] if s.sees else [])], "model_info": {"general.architecture": "test", "test.context_length": s.holds}})
        elif self.path == "/api/chat":
            s.asked.append(body)
            if s.hold.is_set():
                s.free.wait(60)
            answer = s.answers[wanted(body)]
            text = answer if isinstance(answer, str) else json.dumps(answer)
            for i in range(0, len(text), 40):
                send({"model": body["model"], "message": {"role": "assistant", "content": text[i : i + 40]}, "done": False})
            send({"model": body["model"], "message": {"role": "assistant", "content": ""}, "done": True, "done_reason": s.reason, "prompt_eval_count": 900, "eval_count": 70, "total_duration": 1000})

    do_POST = do_GET


def test(home, s):
    data = home / "data"
    env = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": "/nonexistent"}
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(cyc.CALC)
    (source / "src/large.py").write_text("# A long file.\n" * 4000)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    made = subprocess.run([WORKER], input=json.dumps({"v": 1, "command": {"op": "create_project", "name": "Calculator"}}) + "\n", env=env, capture_output=True, text=True, check=True)
    assert made.stdout, made
    with sqlite3.connect(data / "formation/chats.sqlite3") as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Calculator'")
    ask(env, action="link", project=project, root=str(source))
    found = ask({**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])}, action="toolchain", programs=["python3", "sh", "env"])
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    syntax = ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"]
    checks = [{"name": n, "argv": a, "limits": cyc.limits()} for n, a in (("unit", unit), ("syntax", syntax))]
    ask(env, action="save_runner", project=project, previous=0, runner={"schema": "formation.runner/1", "roots": found["roots"], "path": found["path"], "checks": checks})

    def begin(**policy):
        return call(env, action="begin", project=project, goal=GOAL, policy=policy)[0]

    def consult(view, advisor=ME, **more):
        return call(env, action="consult", run=view["id"], step=view["step"], advisor=advisor, **more)[0]

    def journal(run):
        return [line["summary"] for line in ask(env, action="run", run=run)["journal"]]

    def exchanges(run):
        return ask(env, action="evidence", run=run)["bundle"]["exchanges"]

    def needs():
        return {n["key"]: n for n in ask(env, action="ready")["needs"]}

    # ---- One model writes and another reviews. Nobody has signed in anywhere.
    ready = needs()
    assert ready["model"]["done"] and ready["ollama"]["done"] and not ready["claude"]["done"], ready
    assert ready["ollama"]["detail"] == "Ollama has 3 models.", ready
    view = consult(begin(consults=6), reviewer={"client": "ollama", "model": OTHER}, rounds=6)
    assert view["state"] == "verified" and view["consults"] == 4 and not view["simulated"], view
    assert [(e["by"], e["served"], e["sent"], e["used"], e["input_tokens"], e["output_tokens"], "cost" in e) for e in exchanges(view["id"])] == [
        (f"Ollama {who}", who, True, True, 900, 70, False) for who in (CODER, CODER, CODER, OTHER)
    ]
    assert [b["model"] for b in s.asked] == [CODER, CODER, CODER, OTHER]
    for body in s.asked:
        # Too long is refused by Ollama. Nothing may be cut where nobody sees it.
        assert body["truncate"] is False and body["shift"] is False and body["stream"] is True
        size, answer = body["options"]["num_ctx"], body["options"]["num_predict"]
        text = body["messages"][0]["content"]
        assert size <= 32768 and len(text.encode()) / 3 + answer <= size, (size, answer, len(text))
        kind = wanted(body)
        # A small model hands an example back, so there is none.
        assert "SHAPE" not in text and f'"answer":"{kind}"' not in text, text
        assert text.endswith(f"GOAL\n{GOAL}\n"), text
        assert str(home) not in text
    files = s.asked[0]["format"]["properties"]["paths"]["items"]["enum"]
    assert files == ["src/calc.py", "src/large.py", "tests/test_calc.py"], files

    # ---- A file the model cannot hold is left out whole, and that is said.
    s.asked.clear()
    s.answers["evidence"] = {"answer": "evidence", "paths": ["src/calc.py", "src/large.py"]}
    s.holds = 8192
    view = consult(begin(consults=6), rounds=2)
    assert view["ask"]["ask"] == "change", view
    assert exchanges(view["id"])[1]["unseen"] == ["src/large.py"], exchanges(view["id"])
    assert "# A long file." not in s.asked[1]["messages"][0]["content"] and s.asked[1]["options"]["num_ctx"] == 8192
    s.answers["evidence"], s.holds = EVIDENCE, 131072

    # ---- A cut reply and one that is no answer are lost whole. The next
    # request says so, and is not the same words at the same temperature.
    s.asked.clear()
    s.reason = "length"
    view = consult(view)
    assert view["ask"]["ask"] == "change" and "output limit" in journal(view["id"])[-1], journal(view["id"])
    s.reason, s.answers["change"] = "stop", "Here is the change."
    view = consult(view)
    assert "not one JSON answer" in journal(view["id"])[-1], journal(view["id"])
    texts = [b["messages"][0]["content"] for b in s.asked]
    assert "LAST TIME" not in texts[0] and "output limit" in texts[1] and [b["options"]["temperature"] for b in s.asked] == [0.0, 0.6]
    s.answers["change"] = change(GOOD)
    view = consult(view)
    assert view["ask"]["ask"] == "review" and view["consults"] == 5, view

    # ---- It cannot review its own change, not even under another name.
    asked = len(s.asked)
    for who in (ME, {"client": "ollama"}):
        refuse(env, "cannot review its own change", action="consult", run=view["id"], step=view["step"], advisor=who)
    view = consult(view, {"client": "ollama", "model": TWIN})
    assert view["ask"]["ask"] == "review" and "under another name" in journal(view["id"])[-1], journal(view["id"])
    assert len(s.asked) == asked

    # ---- Models that are missing, unclear or answered elsewhere are not asked.
    view = begin(consults=8)
    for advisor, said in [
        ({"client": "ollama", "model": "missing:1b"}, "no model called missing:1b"),
        ({"client": "ollama", "model": CLOUD}, "no model called big:cloud"),
        ({"client": "ollama"}, "Name one of them"),
    ]:
        assert consult(view, advisor)["ask"]["ask"] == "evidence" and said in journal(view["id"])[-1], (said, journal(view["id"]))
    s.offline = s.sees = False
    assert consult(view)["ask"]["ask"] == "evidence" and "Cloud access is enabled" in journal(view["id"])[-1], journal(view["id"])
    s.offline = True
    assert len(s.asked) == asked and not any(e["sent"] for e in exchanges(view["id"]))

    # ---- A stop does not wait for a silent model, and a lost worker is said.
    s.hold.set()
    waiting = start(env, action="consult", run=view["id"], step=view["step"], advisor=ME)
    wait_for(lambda: len(s.asked) == asked + 1, "the request")
    ask(env, action="halt", run=view["id"])
    view = cyc.finish(waiting, seconds=10)[0]
    assert view["state"] == "stopped", view
    assert "Nothing counts requests on this computer." in journal(view["id"])[-2], journal(view["id"])
    view = ask(env, action="resume", run=view["id"])
    lost = start(env, action="consult", run=view["id"], step=view["step"], advisor=ME)
    wait_for(lambda: len(s.asked) == asked + 2, "the second request")
    os.kill(lost.pid, signal.SIGKILL)
    lost.wait()
    view = ask(env, action="run", run=view["id"])
    assert view.get("unconfirmed") == f"Ollama {CODER}" and len(s.asked) == asked + 2, view
    s.hold.clear()
    s.free.set()

    # ---- A picture goes only to a model that says it can see, or nothing goes.
    shot = base64.b64encode(png(320, 200)).decode()
    files = ask(env, action="attach", files=[{"name": "wrong.png", "data": shot}])["files"]
    view, asked = begin(consults=6, attached=files), len(s.asked)
    view = consult(view)
    assert len(s.asked) == asked and "cannot see pictures" in journal(view["id"])[-1], journal(view["id"])
    s.sees = True
    view = consult(view)
    message = s.asked[-1]["messages"][0]
    assert len(s.asked) == asked + 1 and view["ask"]["ask"] == "criteria", view
    assert len(message["images"]) == 1 and "ATTACHED PICTURE 1: wrong.png" in message["content"], message["content"][:500]
    s.sees = False

    # ---- An automatic choice takes such a model only where its owner said so.
    auto = {"client": "auto"}
    asked = len(s.asked)
    shut = consult(begin(consults=6), auto)
    assert shut["ask"]["ask"] == "evidence" and len(s.asked) == asked, shut
    assert "Nobody can be chosen" in journal(shut["id"])[-1] and "Ollama" not in journal(shut["id"])[-1], journal(shut["id"])
    view = consult(begin(consults=6, choosing={"among": ["ollama"]}), auto, reviewer=auto, rounds=6)
    assert view["state"] == "verified", (view, journal(view["id"]))
    by = [e["by"] for e in exchanges(view["id"])]
    assert len(by) == 4 and by[2] != by[3] and all(b.startswith("Ollama ") for b in by), by

    # ---- With one model there is no need to name it. Without Ollama, nobody.
    s.models = {CODER: "a"}
    view = consult(begin(consults=6), {"client": "ollama"}, rounds=6)
    assert view["ask"]["ask"] == "review" and {e["served"] for e in exchanges(view["id"])} == {CODER}, view
    s.shutdown()
    s.server_close()
    ready = needs()
    assert not ready["ollama"]["done"] and not ready["model"]["done"], ready
    view = begin(consults=6)
    assert consult(view)["ask"]["ask"] == "evidence" and "No verified local Ollama." in journal(view["id"])[-1], journal(view["id"])
    assert not exchanges(view["id"])[0]["sent"]


if __name__ == "__main__":
    with ThreadingHTTPServer(("127.0.0.1", 11434), Ollama) as server, tempfile.TemporaryDirectory() as temp:
        server.daemon_threads = True
        server.models = {CODER: "a", OTHER: "b", TWIN: "a", CLOUD: "c"}
        server.answers = {"evidence": EVIDENCE, "criteria": TRIPLE, "change": change(GOOD), "review": ACCEPT}
        server.offline, server.holds, server.reason, server.asked = True, 131072, "stop", []
        server.sees = False
        server.hold, server.free = threading.Event(), threading.Event()
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            test(Path(temp), server)
        finally:
            server.free.set()
            for worker in cyc.STARTED:
                if worker.poll() is None:
                    worker.kill()
    print("PASS: models on this computer answered runs to verified patches, within what they can hold and what their owner allowed.")
