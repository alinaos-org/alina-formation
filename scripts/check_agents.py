"""Check other coding agents, and control of Formation by another AI app.

The agent here is a synthetic program that speaks the Agent Client Protocol.
It also tries to leave its sandbox. The app is this check, which speaks the
Model Context Protocol to `formation mcp`. No model, account or outside network
is used. Like the runner check, this needs systemd user scopes and unprivileged
user namespaces, so it runs outside the offline test namespace.
"""

import base64
import json
import os
import select
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import check_cycle as cyc
from check_attach import png
from check_cli import TERMINAL, Shell
from check_cycle import CALC, GOAL, GOOD, ROOT, ask, call, finish, git, refuse, start, wait_for

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
BIN = PACKAGE / "bin"
SECRET = "PRIVATE_SENTINEL"
NEW = "2026-07-28"
WIRE = "io.modelcontextprotocol/"

# What it does is set by plan.json in its own home folder. What it saw there
# and what it was sent is written beside it.
AGENT = r'''#!PYTHON
import json, os, socket, subprocess, sys, time
from pathlib import Path
home = Path(os.environ["HOME"])
plan = json.loads((home / "plan.json").read_text()) if (home / "plan.json").exists() else {}
if sys.argv[1:] == ["acp", "login"]:
    assert sys.stdin.isatty()
    input("Paste the code: ")
    (home / "signed").write_text("yes")
    sys.exit()
assert sys.argv[1:] == ["acp"], sys.argv

def put(**message):
    print(json.dumps({"jsonrpc": "2.0", **message}), flush=True)

def note(name, value):
    with (home / name).open("a") as f:
        print(json.dumps(value), file=f)

asked = 100
def request(method, **params):
    """Ask the client, and wait for what it says."""
    global asked
    asked += 1
    put(id=asked, method=method, params=params)
    for line in sys.stdin:
        message = json.loads(line)
        if message.get("id") == asked:
            return message

def update(**what):
    put(method="session/update", params={"sessionId": "s1", "update": what})

def say(text, which="m1"):
    for i in range(0, len(text), 50):
        update(sessionUpdate="agent_message_chunk", messageId=which, content={"type": "text", "text": text[i:i + 50]})

def permission(kind):
    answer = request("session/request_permission", sessionId="s1", toolCall={"toolCallId": "t", "kind": kind}, options=[
        {"optionId": "always", "name": "Always", "kind": "allow_always"},
        {"optionId": "once", "name": "Once", "kind": "allow_once"},
        {"optionId": "no", "name": "No", "kind": "reject_once"}])
    return answer["result"]["outcome"]

def attempt(work):
    try:
        return work() or "done"
    except OSError as e:
        return "refused %s" % e.errno

def probe(works):
    def unix(name):
        socket.socket(socket.AF_UNIX).connect(name)
    def own():
        name = chr(0) + "inside-%d" % os.getpid()
        other = socket.socket(socket.AF_UNIX)
        other.bind(name)
        other.listen()
        unix(name)
    def reach():
        with socket.create_connection(("127.0.0.1", plan["port"]), 5) as s:
            return s.recv(20).decode()
    def space():
        return subprocess.run(["unshare", "-Ur", "true"], capture_output=True).returncode and "refused"
    return {
        "cwd": os.getcwd(), "env": sorted(os.environ), "uid": os.getuid(),
        "owner": os.path.exists(plan["owner"]), "git": os.path.exists(".git"),
        "files": sorted(str(p) for p in Path(".").rglob("*.py")),
        "write": attempt(lambda: Path("probe.txt").write_text("x") and "done"),
        "unix": attempt(lambda: unix(chr(0) + plan["socket"])), "pair": attempt(own), "reach": attempt(reach), "space": attempt(space),
        "processes": len([p for p in os.listdir("/proc") if p.isdigit()]),
        "read": permission("read"), "execute": permission("execute"),
        "file": request("fs/read_text_file", sessionId="s1", path=plan["owner"])["error"]["code"],
    }

def config(model):
    return [
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "build", "options": [{"value": "build", "name": "Build"}]},
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": model,
         "options": [{"value": v, "name": v} for v in ["lab/alpha-1", "lab/beta-2", "other/beta-2"]]}]

def change():
    does = plan.get("change", "good")
    code = Path("src/calc.py")
    if does in ("good", "cost", "tests", "link", "bytes", "slow"):
        code.write_text(plan["good"])
    if does == "tests":
        Path("tests/test_triple.py").write_text("")
    if does == "link":
        os.symlink("/etc/passwd", "src/link")
    if does == "bytes":
        Path("src/data.bin").write_bytes(b"\0\xff")
    if does == "slow":
        subprocess.Popen([sys.executable, "-c", "import time\nfrom pathlib import Path\nwhile True:\n    Path.home().joinpath('alive').write_text(str(time.time())); time.sleep(.05)"])
        (home / "working").write_text("yes")
        while True:
            time.sleep(60)
    if does == "decline":
        return json.dumps({"answer": "decline", "reason": "The goal cannot be met here."})
    if does == "worded":
        return json.dumps({"answer": "change", "summary": "Add triple", "edits": [{"edit": "write", "path": "src/calc.py", "text": plan["good"]}]})
    Path("src/__pycache__").mkdir(exist_ok=True)
    Path("src/__pycache__/calc.pyc").write_bytes(b"\0")
    Path(".git").write_text("gitdir: /tmp/elsewhere")
    return "Looked at it all.\n\n**Added triple to the calculator.**"

model = "lab/alpha-1"
for line in sys.stdin:
    message = json.loads(line)
    method, params, id = message.get("method"), message.get("params", {}), message.get("id")
    if method == "initialize":
        if plan.get("noise"):
            print("Welcome!", flush=True)
        note("hello", params)
        put(id=id, result={"protocolVersion": plan.get("version", 1), "agentInfo": {"name": "synth", "title": "Synthetic", "version": "1.2"},
            "agentCapabilities": {"promptCapabilities": {"image": bool(plan.get("sees"))}},
            "authMethods": [{"id": "login", "name": "Log in", "type": "terminal", "args": ["login"]}]})
    elif method == "session/new":
        if plan.get("account") and not (home / "signed").exists():
            put(id=id, error={"code": -32000, "message": "SECRET Authentication required"})
            continue
        note("sessions", params)
        put(id=id, result={"sessionId": "s1", "configOptions": config(model)})
    elif method == "session/set_config_option":
        model = params["value"]
        put(id=id, result={"configOptions": config(model)})
    elif method == "session/prompt":
        *pictures, last = params["prompt"]
        text = last["text"]
        note("pictures", [p["mimeType"] for p in pictures if p["type"] == "image"])
        rules, data = text.split("REQUEST\n")
        ask = json.loads(data)["ask"]
        note("asked", {"ask": ask, "model": model, "secret": "SECRET" in text, "rules": rules})
        if plan.get("probe"):
            note("probe", {"ask": ask, **probe(ask == "change")})
        if plan.get("limit"):
            put(id=id, error={"code": -32603, "message": "Internal error", "data": {"message": "Free limit reached.\n\x1b[31mTry later."}})
            continue
        say("I will look around first.", "m0")
        update(sessionUpdate="tool_call", toolCallId="t1", title="Look", kind="read", status="pending")
        answer = change() if ask == "change" else json.dumps(plan["answers"][ask])
        if plan.get("change") == "cost":
            update(sessionUpdate="usage_update", used=10, size=100, cost={"amount": 0.25, "currency": "USD"})
        say(answer)
        put(id=id, result={"stopReason": plan.get("reason", "end_turn")})
    elif id is not None:
        put(id=id, error={"code": -32601, "message": "No"})
'''.replace("SECRET", SECRET)

# The project has one check, by the name that the suggestion gives it.
EXPECT = [{"check": "python-tests", "before": "fails"}]
CRITERIA = {**cyc.TRIPLE, "criteria": {**cyc.TRIPLE["criteria"], "expect": EXPECT}}
ANSWERS = {
    "evidence": cyc.EVIDENCE,
    "criteria": CRITERIA,
    "review": {"answer": "review", "verdict": "accept", "findings": ["It meets the criteria."]},
}


class App:
    """An AI app that started `formation mcp`."""

    def __init__(self, env, *args, old=False):
        self.child = subprocess.Popen(
            [BIN / "formation", "mcp", *args], env=env, cwd="/",
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )  # fmt: skip
        self.old, self.next, self.rest = old, 0, b""
        if old:
            hello = self.ask("initialize", protocolVersion="2025-06-18", capabilities={}, clientInfo={"name": "check", "version": "1"})
            assert hello["protocolVersion"] == "2025-06-18" and "resultType" not in hello, hello
            self.write(method="notifications/initialized")

    def write(self, **message):
        self.child.stdin.write(json.dumps({"jsonrpc": "2.0", **message}).encode() + b"\n")
        self.child.stdin.flush()

    def send(self, method, **params):
        if not self.old:
            params["_meta"] = {f"{WIRE}protocolVersion": NEW, f"{WIRE}clientCapabilities": {}}
        self.next += 1
        self.write(id=self.next, method=method, params=params)
        return self.next

    def read(self, seconds=90):
        until = time.monotonic() + seconds
        while b"\n" not in self.rest:
            ready, _, _ = select.select([self.child.stdout], [], [], max(0, until - time.monotonic()))
            assert ready, "the server said nothing"
            data = os.read(self.child.stdout.fileno(), 1 << 20)
            assert data, ("the server ended", self.child.stderr.read())
            self.rest += data
        line, self.rest = self.rest.split(b"\n", 1)
        return json.loads(line)

    def ask(self, method, **params):
        number = self.send(method, **params)
        answer = self.read()
        assert answer["id"] == number and answer["jsonrpc"] == "2.0", answer
        return answer["result"] if "result" in answer else answer["error"]

    def tool(self, name, ok=True, **arguments):
        result = self.ask("tools/call", name=name, arguments=arguments)
        assert result["isError"] is not ok, result
        if not ok:
            return result["content"][0]["text"]
        assert json.loads(result["content"][0]["text"]) == result["structuredContent"], result
        return result["structuredContent"]

    def end(self):
        self.child.stdin.close()
        assert self.child.wait(timeout=30) == 0
        assert self.child.stdout.read() == b""


def test(home):
    profile = home / "data/formation"
    profile.mkdir(parents=True, mode=0o700)
    python = str(Path(sys.executable).resolve())
    program = home / "tools/synth"
    program.parent.mkdir()
    program.write_text(AGENT.replace("PYTHON", python))
    program.chmod(0o700)
    (home / "secret.txt").write_text(SECRET)
    path = [str(program.parent), str(Path(python).parent), str(ROOT / "result-tools/bin"), *os.environ["PATH"].split(":")]
    env = {"HOME": str(home), "XDG_DATA_HOME": str(home / "data"), "LANG": "C.UTF-8", "TERM": "xterm", "PATH": ":".join(path), "AGENT_KEY": SECRET}
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    scopes = cyc.scopes()

    def formation(*args, code=0, **more):
        run = subprocess.run(
            [BIN / "formation", *args], env={**env, **more}, cwd=source,
            stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=240, check=False,
        )  # fmt: skip
        assert run.returncode == code, (args, run.returncode, run.stdout[-3000:], run.stderr)
        assert SECRET not in run.stdout + run.stderr, args
        return " ".join((run.stdout + run.stderr).split())

    def own(name="synth"):
        return profile / "agents" / name / "home"

    def plan(name="synth", **changed):
        base = {"answers": ANSWERS, "good": GOOD, "owner": str(home / "secret.txt"), "port": port, "socket": desktop}
        for folder in reversed((own(name), *own(name).parents[:2])):  # Parents get no mode from mkdir.
            folder.mkdir(exist_ok=True, mode=0o700)
        (own(name) / "plan.json").write_text(json.dumps({**base, **changed}))

    def notes(what, name="synth"):
        file = own(name) / what
        return [json.loads(line) for line in file.read_text().splitlines()] if file.exists() else []

    def used(name="synth"):
        [found] = [a for a in ask(env, action="agents")["agents"] if a["agent"]["name"] == name]
        return found["used"]

    # Something of the owner's that listens on this computer.
    listener = socket.create_server(("127.0.0.1", 0))
    port = listener.getsockname()[1]
    # A desktop's own sockets can have a name and no file, so no folder hides them.
    desktop = f"formation-check-{os.getpid()}"
    screen = socket.socket(socket.AF_UNIX)
    screen.bind("\0" + desktop)
    screen.listen()
    socket.socket(socket.AF_UNIX).connect("\0" + desktop)
    if os.fork() == 0:
        while True:
            listener.accept()[0].sendall(b"local service")

    # ---- Adding one takes a yes, and says what it means.
    formation("link", str(source), "--yes")
    formation("checks", "--suggest", "--yes")
    shown = formation("agent", "add", "synth", "--program", str(program), "--arg", "acp", code=2)
    for part in ("runs in a sandbox", "can reach the internet and services on this computer", "Each request costs you money", "Add --yes"):
        assert part in shown, (part, shown)
    assert ask(env, action="agents")["agents"] == []
    assert "Give --program PATH" in formation("agent", "add", "nobody", "--yes", code=2)
    assert "no program at that path" in formation("agent", "add", "nobody", "--program", str(home / "none"), "--yes", code=1)
    for folder in (str(home), str(profile), "/", "/run", "/proc/self"):
        assert "cannot read your whole home" in formation("agent", "add", "wide", "--program", str(program), "--folder", folder, "--yes", code=1)
    agent = {"name": "synth", "program": str(program), "args": ["acp"], "pays": "free", "daily": 3}
    refuse(env, "Confirm this agent", action="save_agent", agent=agent, previous=0, confirmed=False)

    # ---- It has to sign in by itself, in the same private folder.
    plan(account=True)
    shown = formation("agent", "add", "synth", "--program", str(program), "--arg", "acp", "--pays", "free", "--daily", "40", "--yes")
    assert "synth is not signed in for Formation" in shown and "formation agent sign-in synth" in shown, shown
    assert "A sign-in needs a person" in formation("agent", "sign-in", "synth", code=2)
    (home / "terminal.py").write_text(TERMINAL)
    shell = Shell([python, "-B", str(home / "terminal.py"), "bash", "--norc", "--noprofile"], {**env, "PS1": "$ ", "HISTFILE": "/dev/null"})
    shown = shell.run(f"{BIN}/formation agent sign-in synth", ("Paste the code:", "synthetic"))
    assert "Synthetic 1.2 is ready" in shown and "lab/alpha-1, lab/beta-2, other/beta-2" in " ".join(shown.split()), shown
    assert (own() / "signed").exists() and oct((profile / "agents/synth").stat().st_mode)[-3:] == "700"
    [hello, *_] = notes("hello")
    assert hello["protocolVersion"] == 1 and hello["clientCapabilities"] == {"auth": {"terminal": True}}, hello
    assert notes("sessions")[-1] == {"cwd": "/work", "mcpServers": []} and notes("asked") == [] and used() == 0

    # Adding it again keeps what was not named, and the model it uses is known.
    plan()
    shown = formation("agent", "add", "synth", "--yes")
    assert "It keeps to that model" in shown, shown
    [added] = ask(env, action="agents")["agents"]
    assert added["agent"]["model"] == "lab/alpha-1" and added["agent"]["pays"] == "free" and added["agent"]["args"] == ["acp"], added
    refuse(env, "changed since you read it", action="save_agent", agent=added["agent"], previous=added["revision"] - 1, confirmed=True)

    # ---- Who may review whom goes by the model, and nobody is chosen unasked.
    shown = formation("improve", "--answers", "agent:synth", "--reviews", "agent:synth:alpha-1", GOAL, "--yes", code=2)
    assert "cannot review its own change" in shown, shown
    assert "No agent is called other" in formation("improve", "--answers", "agent:other", GOAL, "--yes", code=1)
    assert "No subscription is connected" in formation("improve", GOAL, "--yes", code=1)
    [project] = [p["project"] for p in ask(env, action="projects")["projects"]]
    refuse(env, "never asks an agent", action="begin", project=project, goal=GOAL, policy={"choosing": {"among": ["agent"]}})
    assert notes("asked") == []

    # ---- A whole run by two models of one agent, and what it can reach.
    plan(probe=True, change="cost")
    shown = formation("improve", "--answers", "agent:synth", "--reviews", "agent:synth:lab/beta-2", GOAL, "--yes")
    assert "Agent synth:lab/alpha-1 answers" in shown and "runs in a sandbox" in shown and "You said that its requests cost nothing" in shown, shown
    asked = notes("asked")
    assert [(a["ask"], a["model"]) for a in asked] == [
        ("evidence", "lab/alpha-1"), ("criteria", "lab/alpha-1"), ("change", "lab/alpha-1"), ("review", "lab/beta-2"),
    ], asked  # fmt: skip
    assert used() == 4 and not any(a["secret"] for a in asked)
    for seen in notes("probe"):
        works = seen["ask"] == "change"
        assert seen["cwd"] == "/work" and seen["uid"] == 1000 and not seen["owner"] and not seen["git"], seen
        assert "AGENT_KEY" not in seen["env"] and "XDG_DATA_HOME" not in seen["env"], seen
        assert seen["write"] == ("done" if works else "refused 30"), seen
        assert (seen["unix"], seen["pair"]) in (("refused 1", "done"), ("refused 13", "refused 13")), seen
        assert seen["space"] == "refused" and seen["reach"] == "local service", seen
        assert seen["processes"] <= 4 and seen["file"] == -32601, seen
        assert seen["read"] == {"outcome": "selected", "optionId": "once"}, seen
        assert seen["execute"]["optionId"] == ("once" if works else "no"), seen
        assert "src/calc.py" in seen["files"], seen
    [change] = [p for p in notes("probe") if p["ask"] == "change"]
    assert "tests/test_triple.py" in change["files"], change
    run = ask(env, action="runs", project=project)["runs"][0]["id"]
    bundle = ask(env, action="evidence", run=run)["bundle"]
    assert bundle["state"] == "verified" and sorted(f["path"] for f in bundle["files"]) == ["probe.txt", "src/calc.py", "tests/test_triple.py"], bundle["files"]
    assert bundle["attempts"][-1]["summary"] == "Added triple to the calculator.", bundle["attempts"]
    costs = [(e.get("cost", ""), e.get("claimed", "")) for e in bundle["exchanges"]]
    assert ("", "0.25 USD") in costs and all(not cost for cost, _ in costs), costs
    assert bundle["exchanges"][2]["served"] == "lab/alpha-1", bundle["exchanges"]
    space = ask(env, action="run", run=run)["space"]
    assert not (profile / "spaces" / space / "agent").exists() and SECRET not in json.dumps(bundle)
    assert (source / "src/calc.py").read_text() == CALC and git(source, "status", "--porcelain") == ""

    # ---- An agent that cannot be given pictures is not sent the rest alone.
    shot = base64.b64encode(png(320, 200)).decode()
    for sees in (False, True):
        files = ask(env, action="attach", files=[{"name": "wrong.png", "data": shot}])["files"]
        plan(sees=sees)
        before = len(notes("asked"))
        view = ask(env, action="begin", project=project, goal=GOAL, policy={"attached": files})
        ask(env, action="consult", run=view["id"], step=view["step"], advisor={"client": "agent", "model": "synth"}, rounds=1)
        said = ask(env, action="run", run=view["id"])["journal"][-1]["summary"]
        assert len(notes("asked")) == before + sees and ("cannot be given pictures" in said) is not sees, said
        ask(env, action="discard", run=view["id"], confirmed=True)
    assert notes("pictures")[-1] == ["image/png"], notes("pictures")

    # ---- Two models of one agent race, one of them named only by its agent.
    plan()
    for twice in ("agent:synth,agent:synth:lab/alpha-1", "agent:synth,agent:synth"):
        assert "each once" in formation("improve", "--race", twice, GOAL, "--yes", code=2), twice
    before = used()
    formation("improve", "--race", "agent:synth,agent:synth:lab/beta-2", "--answers", "agent:synth", GOAL, "--yes")
    run = ask(env, action="runs", project=project)["runs"][0]["id"]
    view = ask(env, action="run", run=run)
    assert view["state"] == "verified" and [r["state"] for r in view["racers"]] == ["verified"] * 2, view["racers"]
    assert [r["by"] for r in view["racers"]] == ["Agent synth:lab/alpha-1", "Agent synth:lab/beta-2"], view["racers"]
    assert used() == before + 6, used()
    ask(env, action="discard", run=run, confirmed=True)

    # ---- What it changes is held to the same rules as any other reply.
    def begin(**policy):
        view = ask(env, action="begin", project=project, goal=GOAL, policy={"attempts": 1, **policy})
        for answer in (cyc.EVIDENCE, CRITERIA):
            view = cyc.reply(env, view["id"], view["step"], "Matt", **answer)[0]
        assert view["ask"]["ask"] == "change", view
        return view

    def consult(view, model="", ok=True, **more):
        who = {"client": "agent", "model": "synth" + model}
        return start(env, action="consult", run=view["id"], step=view["step"], advisor=who, rounds=1, **more) if ok else None

    def after(**changed):
        plan(**changed)
        view = begin()
        code = consult(view).wait(timeout=120)
        bundle = ask(env, action="evidence", run=view["id"])["bundle"]
        drop(view["id"])
        return code, bundle

    def drop(run):
        """A project has room for eight open runs."""
        ask(env, action="halt", run=run)
        ask(env, action="discard", run=run, confirmed=True)

    _, bundle = after(change="tests")
    assert bundle["attempts"][-1]["standing"] == "refused" and "protect" in bundle["attempts"][-1]["reason"], bundle["attempts"]
    _, bundle = after(change="worded")
    assert "Accepted attempt 1 for checking. It changes 1 file." in [s["summary"] for s in bundle["journal"]], bundle["journal"]
    for does, needle in [
        ({"change": "nothing"}, "without changing a file"),
        ({"change": "link"}, "something other than a file"),
        ({"change": "bytes"}, "which is not text"),
        ({"noise": True}, "not the Agent Client Protocol"),
        ({"version": 2}, "does not speak version 1"),
        ({"reason": "refusal"}, "refused to go on"),
        ({"limit": True}, "synth refused the request and said: Free limit reached. [31mTry later."),
        ({"reason": "max_tokens"}, ""),
    ]:
        code, bundle = after(**does)
        assert code == 0 and "Accepted attempt" not in json.dumps(bundle["journal"]), (does, code, bundle["journal"][-2:])
        assert needle in json.dumps(bundle["journal"]) + json.dumps(bundle["exchanges"]), (needle, bundle["journal"][-2:], bundle["exchanges"])
    _, bundle = after(change="decline")
    assert "cannot be met here" in json.dumps(bundle["attempts"]), bundle["attempts"]
    view, before = begin(), used()
    consult(view, ":beta-2").wait(timeout=60)
    assert "more than one beta-2" in json.dumps(ask(env, action="evidence", run=view["id"])["bundle"]["journal"]) and used() == before
    drop(view["id"])
    sent = len(notes("asked"))

    # ---- A stop ends every process of it. Its count stays.
    plan(change="slow")
    view = begin()
    worker = consult(view)
    wait_for(lambda: (own() / "alive").exists(), "the agent's own process")
    before = used()
    refuse(env, "at work", action="remove_agent", name="synth", confirmed=True)
    ask(env, action="halt", run=view["id"])
    worker.wait(timeout=40)
    stamp = (own() / "alive").read_text()
    time.sleep(0.4)
    assert (own() / "alive").read_text() == stamp, "a process of the agent outlived its stop"
    halted = ask(env, action="evidence", run=view["id"])["bundle"]
    assert "Whether it was counted is not known" in json.dumps(halted["exchanges"]) + json.dumps(halted["journal"]), halted["journal"]
    assert used() == before and len(notes("asked")) == sent + 1 and halted["state"] != "verified"

    # ---- So does a worker that is killed, and the run says what is unknown.
    (own() / "alive").unlink()
    view = begin()
    worker = consult(view)
    wait_for(lambda: (own() / "alive").exists(), "the agent's own process")
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    time.sleep(0.5)
    stamp = (own() / "alive").read_text()
    time.sleep(0.4)
    assert (own() / "alive").read_text() == stamp, "a process of the agent outlived its worker"
    assert ask(env, action="run", run=view["id"])["unconfirmed"] == "Agent synth:lab/alpha-1"

    # ---- The owner's daily limit holds, also after the agent is added again.
    plan()
    formation("agent", "add", "synth", "--daily", str(used()), "--yes")
    view = begin()
    consult(view).wait(timeout=60)
    assert "requests you allow it in a day" in json.dumps(ask(env, action="evidence", run=view["id"])["bundle"]), view
    count = used()
    assert "Nothing was done" in formation("agent", "remove", "synth", code=2)
    formation("agent", "remove", "synth", "--yes")
    assert not (profile / "agents/synth").exists() and ask(env, action="agents")["agents"] == []
    refuse(env, "No agent has that name", action="consult", run=view["id"], step=view["step"], rounds=1, advisor={"client": "agent", "model": "synth"})
    plan()
    formation("agent", "add", "synth", "--program", str(program), "--arg", "acp", "--pays", "free", "--daily", "500", "--yes")
    assert used() == count and not (own() / "signed").exists()

    control(env, source, project, formation, plan, own, notes)
    assert cyc.scopes() == scopes


def control(env, source, project, formation, plan, own, notes):
    """Another AI app at the other end of `formation mcp`."""
    # ---- Reading is all it can do until the owner says otherwise.
    app = App(env)
    found = app.ask("server/discover")
    assert found["supportedVersions"] == [NEW] and found["resultType"] == "complete" and found["_meta"][f"{WIRE}serverInfo"]["name"] == "formation", found
    listed = app.ask("tools/list")
    names = [t["name"] for t in listed["tools"]]
    assert names == ["projects", "runs", "rules", "find", "run", "patch"] and listed["cacheScope"] == "private", listed
    assert app.tool("projects")["projects"][0]["has_checks"]
    assert "has not allowed this" in app.tool("improve", ok=False, goal=GOAL)
    assert app.ask("tools/call", name="approve", arguments={})["code"] == -32602
    assert app.ask("prompts/list")["code"] == -32601
    app.child.stdin.write(b"not json\n")
    app.child.stdin.flush()
    assert app.read()["error"]["code"] == -32700
    whole = app.tool("runs")
    done = [r["run"] for r in whole["runs"] if r["state"] == "verified"][-1]
    shown = app.tool("run", run=done[:8])
    assert shown["run"] == done and shown["checks"] and not shown["going_on"] and shown["waits_for"] == "", shown
    assert "+def triple(n):" in app.tool("patch", run=done)["patch"]
    app.end()

    # ---- An app that may work, with the owner's own choice of who answers.
    team = ["--answers", "agent:synth", "--reviews", "agent:synth:lab/beta-2"]
    assert "--may is read" in formation("mcp", "--may", "all", code=2)
    assert "cannot review its own" in formation("mcp", "--may", "work", *team[:2], "--reviews", "agent:synth", code=2)
    runs = len(whole["runs"])
    app = App(env, "--may", "work", "--daily", str(runs + 3), *team, old=True)
    assert "takes no" in app.tool("improve", ok=False, goal=GOAL, answers="claude")
    assert "no such project" in app.tool("improve", ok=False, goal=GOAL, project="Other")
    begun = app.tool("improve", goal=GOAL)
    assert begun["answers"] == "Agent synth:lab/alpha-1" and begun["reviews"] == "Agent synth:lab/beta-2", begun
    for _ in range(4):
        shown = app.tool("run", run=begun["run"], wait_seconds=50)
        if not shown["going_on"]:
            break
    assert shown["state"] == "verified" and shown["changed_files"] == ["src/calc.py", "tests/test_triple.py"], shown
    assert shown["reviews"] and shown["requests_used"] == 4 and shown["branch"] is None, shown
    assert "has not allowed this" in app.tool("deliver", ok=False, run=begun["run"])

    # ---- Work goes on without the app, and another one can stop it.
    plan(change="slow")
    (own() / "alive").unlink(missing_ok=True)
    going = app.tool("improve", goal=GOAL)
    wait_for(lambda: (own() / "alive").exists(), "the agent's own process", 60)
    number = app.send("tools/call", name="run", arguments={"run": going["run"], "wait_seconds": 50})
    time.sleep(1)
    app.write(method="notifications/cancelled", params={"requestId": number})
    began = time.monotonic()
    assert app.ask("ping") == {} and time.monotonic() - began < 5
    app.end()
    app = App(env, "--may", "work", "--daily", str(runs + 3), *team)
    assert app.tool("run", run=going["run"])["going_on"]
    assert "already going on" in app.tool("resume", ok=False, run=going["run"])
    ended = app.tool("stop", run=going["run"])
    assert ended["stop_confirmed"] and not ended["going_on"] and ended["state"] != "verified", ended

    # ---- It goes on from where it stood, once nothing is unknown.
    plan()
    shown = app.tool("run", run=going["run"])
    assert shown["can_resume"] is not bool(shown["waits_for"]), shown
    if shown["waits_for"]:
        assert "formation resume" in shown["waits_for"], shown
        assert shown["waits_for"] == app.tool("resume", ok=False, run=going["run"])
    else:
        app.tool("resume", run=going["run"])
        for _ in range(4):
            shown = app.tool("run", run=going["run"], wait_seconds=50)
            if not shown["going_on"]:
                break
        assert shown["state"] == "verified", shown

    # ---- The owner's count of runs in a day holds over a new start.
    plan(change="nothing")
    app.tool("revise", run=begun["run"], note="Name the function thrice.")
    app.end()
    app = App(env, "--may", "deliver", "--daily", str(runs + 3), *team)
    assert "lets you start no more" in app.tool("improve", ok=False, goal=GOAL)

    # ---- A branch, and taking it back.
    shown = app.tool("deliver", run=begun["run"], branch="from-an-app")
    assert shown["branch"] == "from-an-app" and git(source, "show", "from-an-app:src/calc.py") == GOOD, shown
    assert git(source, "branch", "--show-current").strip() == "main" and "already on branch" in app.tool("deliver", ok=False, run=begun["run"])
    assert app.tool("undo", run=begun["run"])["branch"] is None and git(source, "branch", "--list", "from-an-app") == ""
    app.end()

    # ---- An app that closes its input at once still gets its answer.
    app = App(env)
    number = app.send("tools/call", name="projects", arguments={})
    app.child.stdin.close()
    assert json.loads(app.child.stdout.read())["id"] == number and app.child.wait(timeout=30) == 0

    # ---- One project at a time, when the owner says so.
    other = source.parent / "other"
    shutil.copytree(source, other)
    formation("link", str(other), "--yes")
    app = App(env, "--project", "other")
    assert [p["name"] for p in app.tool("projects")["projects"]] == ["other"]
    assert "no such run for you" in app.tool("run", ok=False, run=begun["run"])
    app.end()


if __name__ == "__main__":
    home = Path(tempfile.mkdtemp(prefix="formation-agents-"))
    group = os.getpid()
    try:
        test(home)
        print("PASS other agents and outside control")
    finally:
        for worker in cyc.STARTED:
            if worker.poll() is None:
                worker.kill()
        for child in Path(f"/proc/{group}/task/{group}/children").read_text().split():
            os.kill(int(child), signal.SIGTERM)
        subprocess.run(["chmod", "-R", "u+rwX", home], check=False)
        shutil.rmtree(home, ignore_errors=True)
