"""Talk with an agent while it edits a private copy.

Both clients here are synthetic scripts that speak the parts of the real
protocols Formation uses: Claude Code's control messages with an in-band tool
server, and Codex's dynamic tools. No model, account or network is used. The
check covers editing through Formation's tools, messages sent while the agent
works, comments on lines, going back and forward, stopping, lost workers,
subscription limits, clients that reach for something else, and branches.
"""

import json
import os
import signal
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path

import check_controls as controls
import check_cycle as cyc
from check_cycle import ROOT, WORKER, ask, git, refuse, start, wait_for

SECRET = "PRIVATE_SENTINEL"

# It plays `plan`: a list of turns, each a list of moves. What it was given
# and what each tool answered goes to `log`, one JSON object on each line.
CLIENT = r"""#!/usr/bin/env python3
import json, os, queue, sys, threading, time
from pathlib import Path
a = sys.argv[1:]
root = Path.home()
who = root.name
assert not any(k.startswith(("ANTHROPIC", "OPENAI", "GEMINI", "GOOGLE")) for k in os.environ)
lines = queue.Queue()
def emit(**kw):
    print(json.dumps(kw), flush=True)
def log(**kw):
    with (root / "log").open("a") as f:
        print(json.dumps(kw), file=f)
def has(name):
    return (root / name).exists()
def listen():
    for line in sys.stdin:
        lines.put(json.loads(line))
    lines.put(None)
def get():
    msg = lines.get(timeout=60)
    if msg is None:
        sys.exit()
    return msg
turns = json.loads((root / "plan").read_text()) if has("plan") else []

class Claude:
    def __init__(self):
        self.inbox, self.n, self.answers = [], 0, {}
    def pump(self, until):
        while not until():
            msg = get()
            if msg["type"] == "user":
                self.inbox.append(msg)
            elif msg["type"] == "control_response":
                self.answers[msg["response"]["request_id"]] = msg["response"]["response"]["mcp_response"]
            elif msg["type"] == "control_request":
                log(interrupted=msg["request"]["subtype"])
                emit(type="result", subtype="error_during_execution", is_error=True)
                sys.exit()
    def rpc(self, method, params=None, notify=False):
        self.n += 1
        key = f"r{self.n}"
        message = dict(jsonrpc="2.0", method=method, params=params or {})
        if not notify:
            message["id"] = self.n
        emit(type="control_request", request_id=key,
             request=dict(subtype="mcp_message", server_name="formation", message=message))
        self.pump(lambda: key in self.answers)
        return self.answers.pop(key)
    def event(self, kind, **kw):
        emit(type="stream_event", event=dict(type=kind, **kw))
    def begin(self):
        self.pump(lambda: self.inbox)
        for msg in self.inbox:
            log(got=msg["message"]["content"])
            emit(type="user", isReplay=True, message=msg["message"])
        self.inbox = []
        names = ["mcp__formation__" + t["name"] for t in self.tools] + (["Bash"] if has("extra-tool") else [])
        emit(type="system", subtype="init", tools=names, apiKeySource="none",
             mcp_servers=[dict(name="formation", status="connected")])
        emit(type="rate_limit_event", rate_limit_info=dict(status="rejected" if has("reject") else "allowed_warning" if has("warn") else "allowed",
             isUsingOverage=False, rateLimitType="seven_day", utilization=0.2))
        self.message()
    def message(self):
        self.event("message_start", message=dict(model="claude-example",
            usage=dict(input_tokens=10, cache_read_input_tokens=5)))
    def open(self):
        first = get()
        assert first["request"]["subtype"] == "initialize", first
        emit(type="control_response", response=dict(subtype="success", request_id=first["request_id"], response={}))
        self.pump(lambda: self.inbox)
        self.rpc("initialize", dict(protocolVersion="2025-06-18"))
        self.rpc("notifications/initialized", notify=True)
        self.tools = self.rpc("tools/list")["result"]["tools"]
        assert "error" in self.rpc("resources/list")
        log(tools=[t["name"] for t in self.tools])
    def say(self, text):
        self.event("content_block_start", content_block=dict(type="text"))
        for i in range(0, len(text), 9):
            self.event("content_block_delta", delta=dict(type="text_delta", text=text[i:i + 9]))
        self.event("content_block_stop")
    def half(self, text):
        self.event("content_block_start", content_block=dict(type="text"))
        self.event("content_block_delta", delta=dict(type="text_delta", text=text))
    def tool(self, name, args):
        self.event("content_block_start", content_block=dict(type="tool_use", name="mcp__formation__" + name))
        self.event("content_block_stop")
        got = self.rpc("tools/call", dict(name=name, arguments=args))["result"]
        for msg in self.inbox:
            log(got=msg["message"]["content"])
            emit(type="user", isReplay=True, message=msg["message"])
        self.inbox = []
        self.message()
        return not got["isError"], got["content"][0]["text"]
    def native(self):
        self.event("content_block_start", content_block=dict(type="tool_use", name="Bash"))
    def end(self):
        self.event("message_delta", usage=dict(output_tokens=7))
        emit(type="result", subtype="success", is_error=False)
    def wait(self, gate):
        while not gate():
            try:
                self.inbox.append(lines.get(timeout=.05))
            except queue.Empty:
                continue
            if self.inbox[-1] is None:
                sys.exit()
            if self.inbox[-1]["type"] == "control_request":
                lines.put(self.inbox.pop())
                self.pump(lambda: False)

class Codex:
    def __init__(self):
        self.inbox, self.n, self.answers, self.turn, self.late = [], 500, {}, 0, has("late")
    def event(self, method, **kw):
        emit(method=method, params=dict(threadId="th", turnId=f"t{self.turn}", **kw))
    def take(self, msg):
        if msg is None:
            sys.exit()
        method = msg.get("method")
        if method == "turn/steer":
            assert msg["params"]["expectedTurnId"] == f"t{self.turn}"
            if self.late:
                self.late = False
                emit(id=msg["id"], error=dict(code=-32600, message="no active turn"))
            else:
                self.inbox.append(msg["params"]["input"][0]["text"])
                emit(id=msg["id"], result=dict(turnId=f"t{self.turn}"))
        elif method == "turn/interrupt":
            log(interrupted="turn")
            self.event("turn/completed", turn=dict(id=f"t{self.turn}", status="interrupted"))
            sys.exit()
        elif method == "turn/start":
            self.turn += 1
            self.inbox.append(msg["params"]["input"][0]["text"])
            emit(id=msg["id"], result=dict(turn=dict(id=f"t{self.turn}")))
        else:
            self.answers[msg["id"]] = msg["result"]
    def open(self):
        first = get()
        assert first["method"] == "initialize" and first["params"]["capabilities"]["experimentalApi"]
        emit(id=1, result={})
        assert get()["method"] == "initialized"
        assert get()["method"] == "account/read"
        emit(id=2, result=dict(account=dict(type="chatgpt", planType="pro", email="PRIVATE_SENTINEL")))
        assert get()["method"] == "account/rateLimits/read"
        emit(id=3, result=dict(ordinaryUsageAllowed=True, rateLimits=dict(limitId="codex",
            primary=dict(usedPercent=12), credits=dict(hasCredits=False, unlimited=False))))
        msg = get()
        p = msg["params"]
        assert p["approvalPolicy"] == "never" and p["sandbox"] == "read-only" and p["environments"] == []
        log(tools=[t["name"] for t in p["dynamicTools"]])
        emit(id=msg["id"], result=dict(serviceTier=None, thread=dict(id="th", modelProvider="openai",
            ephemeral=True), model="codex-example", sandbox=dict(type="readOnly", networkAccess=False),
            approvalPolicy="never"))
    def given(self):
        for text in self.inbox:
            log(got=text)
            self.event("item/started", item=dict(type="userMessage", id="u", content=[dict(type="text", text=text)]))
        self.inbox = []
    def begin(self):
        while not self.inbox:
            self.take(get())
        self.given()
        self.event("item/started", item=dict(type="reasoning", text="PRIVATE_SENTINEL"))
    def say(self, text):
        item = dict(type="agentMessage", id="a")
        self.event("item/started", item=item)
        self.event("item/agentMessage/delta", itemId="a", delta=text)
        self.event("item/completed", item=dict(item, text=text))
    def half(self, text):
        self.event("item/agentMessage/delta", itemId="a", delta=text)
    def tool(self, name, args):
        self.n += 1
        item = dict(type="dynamicToolCall", id="d", tool=name)
        self.event("item/started", item=item)
        emit(id=self.n, method="item/tool/call", params=dict(threadId="th", turnId=f"t{self.turn}",
            callId="d", tool=name, arguments=args))
        while self.n not in self.answers:
            self.take(get())
        got = self.answers.pop(self.n)
        self.event("item/completed", item=item)
        self.given()
        return got["success"], got["contentItems"][0]["text"]
    def native(self):
        self.event("item/started", item=dict(type="commandExecution", command="id"))
    def end(self):
        emit(method="thread/tokenUsage/updated", params=dict(threadId="th", turnId="t", tokenUsage=dict(
            total=dict(inputTokens=20, cachedInputTokens=4, outputTokens=6))))
        self.event("turn/completed", turn=dict(id=f"t{self.turn}", status="completed"))
    def wait(self, gate):
        while not gate():
            try:
                self.take(lines.get(timeout=.05))
            except queue.Empty:
                pass

if a == ["auth", "status", "--json"]:
    emit(email="PRIVATE_SENTINEL", orgId="PRIVATE_SENTINEL", subscriptionType="max", authMethod="claude.ai",
         loggedIn=True, apiProvider="firstParty", configDirectory=str(root / "config"))
    sys.exit()
log(argv=a, cwd=os.listdir())
threading.Thread(target=listen, daemon=True).start()
client = Claude() if who == "claude" else Codex()
client.open()
for moves in turns:
    client.begin()
    for move in moves:
        kind, *rest = move
        if kind == "tool":
            ok, text = client.tool(rest[0], rest[1] if len(rest) > 1 else {})
            log(tool=rest[0], ok=ok, text=text)
        elif kind == "gate":
            (root / f"at-{rest[0]}").touch()
            client.wait(lambda: has(f"go-{rest[0]}"))
        else:
            getattr(client, kind)(*rest)
    client.end()
client.wait(lambda: False)
"""

HELPED = "def helper(n):\n    return 3 * n\n"


def test(home):
    data = home / "data"
    profile = data / "formation"
    for name in ("codex", "claude"):
        exe = home / name
        exe.write_text(CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}"))
        exe.chmod(0o700)
    for sub in ("", "codex", "claude", "claude/config"):
        (profile / sub).mkdir(parents=True, exist_ok=True, mode=0o700)
    (profile / "claude/claude").symlink_to(home / "claude")
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(data),
        "LANG": "C.UTF-8",
        "PATH": str(home),
        "ANTHROPIC_API_KEY": "KEY_SENTINEL",
        "OPENAI_API_KEY": "KEY_SENTINEL",
    }

    def main(**command):
        run = subprocess.run(
            [WORKER],
            input=(json.dumps({"v": 1, "command": command}) + "\n").encode(),
            env=env,
            capture_output=True,
            check=True,
        )
        return [json.loads(line) for line in run.stdout.splitlines()][-1]

    def plays(name, *turns):
        folder = profile / name
        (folder / "plan").write_text(json.dumps(turns))
        for old in [folder / "log", *folder.glob("at-*"), *folder.glob("go-*")]:
            old.unlink(missing_ok=True)

    def log(name, key):
        path = profile / name / "log"
        if not path.exists():
            return []
        rows = [json.loads(line) for line in path.read_text().splitlines()]
        return [row for row in rows if key in row]

    def got(name):
        return [row["got"] for row in log(name, "got")]

    def told(code, events):
        assert code == 0 and events[-1]["event"] == "view", (code, events[-3:])
        assert all(e["event"] in ("said", "typing", "progress") for e in events[:-1]), events
        cyc.spoken(events[-1]["say"])
        view = events[-1]["view"]
        return view.get("talk", view), events[:-1], events[-1]["say"]

    def talk(**action):
        return told(*cyc.exchange(env, action))

    def ended(worker):
        code = worker.wait(timeout=90)
        return told(code, [json.loads(line) for line in worker.stdout.read().splitlines()])

    def at(name, gate):
        wait_for(lambda: (profile / name / f"at-{gate}").exists(), f"{name} at {gate}")

    def go(name, gate):
        (profile / name / f"go-{gate}").touch()

    def starts():
        with sqlite3.connect(profile / "chats.sqlite3") as db:
            return dict(db.execute("SELECT origin,sum(starts) FROM native_usage GROUP BY origin"))

    def kinds(view):
        return [i["said"]["kind"] for i in view["items"] if not i.get("undone")]

    def asks(view):
        return [i for i in view["items"] if i["said"]["kind"] == "ask"]

    def files(view):
        return {f["path"]: f["status"] for f in view["files"]}

    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(cyc.CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    first = git(source, "rev-parse", "HEAD").strip()
    main(op="create_project", name="Calculator")
    with sqlite3.connect(profile / "chats.sqlite3") as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Calculator'")
    ask(env, action="link", project=project, root=str(source))
    claude, codex = {"client": "claude"}, {"client": "codex"}
    scopes = cyc.scopes()

    def begin(text, advisor=claude):
        return talk(action="talk_start", project=project, text=text, advisor=advisor)

    def say(view, text="", **more):
        return talk(action="talk_say", talk=view["id"], text=text, **more)

    # ---- Nothing is made, counted or sent for a request that is wrong.
    opening = dict(action="talk_start", project=project, text="Hello", advisor=claude)
    refuse(env, "Write a message first", **{**opening, "text": " \n"})
    refuse(env, "32 KiB of plain text", **{**opening, "text": "a\x1b[2J"})
    refuse(env, "32 KiB of plain text", **{**opening, "text": "a" * 33000})
    refuse(env, "Choose Claude Code or Codex", **{**opening, "advisor": {"client": "gemini"}})
    refuse(env, "no longer exists", action="talk", talk="0" * 32)
    assert ask(env, action="talks", project=project)["talks"] == [] and not starts()

    # ---- Before any check is granted, the agent has seven tools.
    plays(
        "claude",
        [
            ["say", "I will read it first."],
            ["tool", "list_files"],
            ["tool", "list_files", {"path": "src"}],
            ["tool", "read_file", {"path": "src/calc.py", "from": 2, "lines": 1}],
            ["tool", "search", {"text": "double", "folder": "src"}],
            ["tool", "search", {"text": "d.uble\\(", "pattern": True}],
            ["tool", "run_check", {"name": "unit"}],
            ["tool", "read_file", {"path": "../../etc/passwd"}],
            ["tool", "write_file", {"path": ".git/config", "text": "x"}],
            ["tool", "write_file", {"path": "/tmp/x", "text": "x"}],
            ["tool", "edit_file", {"path": "src/calc.py", "find": "nowhere", "with": "x"}],
            ["tool", "shell", {"path": "id"}],
            ["tool", "show_change"],
            ["say", "It has one function."],
        ],
    )
    view, events, said = begin("/compact is what I would type.\nWhat is in here?")
    assert view["title"] == "/compact is what I would type. What is in here?", view["title"]
    steps = [(r["tool"], r["ok"], r["text"]) for r in log("claude", "tool")]
    assert steps[0][2] == "src/calc.py\ntests/test_calc.py" and steps[1][2] == "calc.py", steps
    assert steps[2][2] == "Lines 2 to 2 of 2:\n    return n + n\n", steps[2]
    assert steps[3][2] == "src/calc.py:1:def double(n):" or steps[3][2].startswith("src/calc.py:1"), steps[3]
    assert steps[4][1] and "tests/test_calc.py" in steps[4][2], steps[4]
    assert [ok for _, ok, _ in steps[5:11]] == [False] * 6, steps
    assert steps[11] == ("show_change", True, "Nothing is changed yet."), steps
    [tools] = log("claude", "tools")
    assert "run_check" not in tools["tools"] and len(tools["tools"]) == 7, tools
    # The client is started bare, in an empty folder, and the owner's words
    # are not among its arguments, where other programs could list them.
    [run] = log("claude", "argv")
    assert run["cwd"] == [] and run["argv"][run["argv"].index("--tools") + 1] == "", run
    assert "What is in here" not in json.dumps(run["argv"]) and "--safe-mode" in run["argv"]
    assert got("claude") == ["The owner says:\n/compact is what I would type.\nWhat is in here?"], got("claude")
    assert view["files"] == [] and not view["active"] and asks(view)[0]["fate"] == "read", view
    assert view["items"][1]["said"] == {"kind": "reply", "text": "I will read it first."}, view["items"][1]
    last = view["items"][-1]["said"]
    assert last["kind"] == "ended" and last["served"] == "claude-example" and not last.get("why"), last
    assert (last["cached_tokens"], last["output_tokens"]) == (65, 7), last
    typed = "".join(e["text"] for e in events if e["event"] == "typing")
    assert typed == "I will read it first.It has one function.", typed
    assert said == "Claude Code has answered. No file is changed.", said
    assert starts() == {"claude_code": 1}
    looked = view

    # ---- Grant two checks.
    found = ask(
        {**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])},
        action="toolchain",
        programs=["python3", "sh", "env"],
    )
    assert not found["missing"], found
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    slow = "import pathlib,time\nif 'slow' in pathlib.Path('src/calc.py').read_text(): time.sleep(50)"
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [
            {"name": "unit", "argv": unit, "limits": cyc.limits()},
            {"name": "wait", "argv": ["python3", "-B", "-c", slow], "limits": cyc.limits()},
        ],
    }
    ask(env, action="save_runner", project=project, previous=0, runner=runner)

    # ---- A change, a check, and a message the agent gets while it works.
    plays(
        "claude",
        [
            ["tool", "write_file", {"path": "src/helper.py", "text": HELPED}],
            ["gate", "one"],
            ["tool", "edit_file", {"path": "src/calc.py", "find": "return n + n", "with": "return 2 * n"}],
            ["tool", "run_check", {"name": "unit"}],
            ["tool", "show_change"],
            ["say", "Both are done."],
        ],
    )
    worker = start(env, action="talk_start", project=project, text="Add a helper.", advisor=claude)
    at("claude", "one")
    id = ask(env, action="talks", project=project)["talks"][0]["id"]
    now, _, said = talk(action="talk", talk=id)
    assert now["active"] and files(now) == {"src/helper.py": "A"} and said.startswith("Claude Code is working."), said
    steered, _, _ = talk(action="talk_say", talk=id, text="Also multiply in double.")
    assert steered["active"], steered
    for action in (
        dict(action="talk_rewind", item=1),
        dict(action="talk_check"),
        dict(action="talk_deliver", confirmed=True, unchecked=True),
        dict(action="talk_discard", confirmed=True),
        dict(action="talk_say", text="x", advisor=codex),
    ):
        refuse(env, "still working", talk=id, **action)
    wait_for(lambda: asks(ask(env, action="talk", talk=id)["talk"])[1]["fate"] == "sent", "the message to leave")
    go("claude", "one")
    view, events, _ = ended(worker)
    assert got("claude")[1:] == ["The owner says:\nAlso multiply in double."], got("claude")
    assert [i["fate"] for i in asks(view)] == ["read", "read"], asks(view)
    assert files(view) == {"src/helper.py": "A", "src/calc.py": "M"}, view["files"]
    assert view["checks"] == [{"name": "unit", "outcome": "passed"}, {"name": "wait"}], view["checks"]
    rows = log("claude", "tool")
    assert rows[2]["ok"] and "+    return 2 * n" in rows[3]["text"], rows
    assert starts() == {"claude_code": 3}, starts()
    # The checkout itself was only read.
    assert (source / "src/calc.py").read_text() == cyc.CALC and not git(source, "status", "--porcelain")

    # ---- Comments on lines quote exactly those lines.
    plays("claude", [["tool", "edit_file", {"path": "src/helper.py", "find": "helper", "with": "triple"}], ["say", "Renamed."]])
    remark = {"path": "src/helper.py", "line": 1, "lines": 2, "text": "Call it triple."}
    taken = {"path": "src/calc.py", "line": 2, "removed": True, "text": "Why not keep this?"}
    wrong = dict(action="talk_say", talk=id, text="")
    for bad in (
        {**remark, "path": "src/none.py"},
        {**remark, "line": 9},
        {**remark, "lines": 0},
        {**remark, "text": " "},
    ):
        refuse(env, "", **wrong, remarks=[bad], seen=view["head"])
    refuse(env, "", **wrong, remarks=[remark], seen="0" * 40)
    before = view["head"]
    view, _, _ = say(view, remarks=[remark, taken], seen=view["head"])
    sent = got("claude")[-1].split("This is new.\n")
    assert "def helper(n):" in sent[1] and "return 3 * n" in sent[1] and "Call it triple." in sent[1], sent
    assert "return n + n" in sent[1] and "Why not keep this?" in sent[1], sent
    # The conversation so far went along, in order and as data.
    record = [json.loads(line) for line in sent[0].splitlines()[1:] if line]
    assert [r["who"] for r in record][:3] == ["owner", "you did", "owner"], record
    assert record[0]["text"] == "Add a helper." and record[-1]["text"] == "Both are done.", record
    assert view["checks"][0] == {"name": "unit"}, "a check counts only for the files it ran on"
    patch = ask(env, action="talk_patch", talk=id, item=asks(view)[-1]["seq"])["patch"]
    assert "+def triple(n):" in patch and "calc.py" not in patch, patch

    # ---- Go back, forward, and back again with something new said.
    commented = asks(view)[-1]["seq"]
    later = view["head"]
    back, _, _ = talk(action="talk_rewind", talk=id, item=commented)
    assert back["head"] == before and back["forward"] and back["items"][-1]["said"]["kind"] == "back", back
    assert sum(bool(i.get("undone")) for i in back["items"]) == 4, back["items"]
    refuse(env, "still counts", action="talk_rewind", talk=id, item=commented)
    refuse(env, "", action="talk_rewind", talk=id, item=999)
    further, _, _ = talk(action="talk_rewind", talk=id, item=1)
    assert further["files"] == [], further
    again, _, _ = talk(action="talk_forward", talk=id)
    assert again["head"] == before and again["forward"], again
    again, _, _ = talk(action="talk_forward", talk=id)
    assert again["head"] == later and not again["forward"] and kinds(again) == kinds(view), again
    refuse(env, "nothing to take back", action="talk_forward", talk=id)
    talk(action="talk_rewind", talk=id, item=commented)
    plays("codex", [["say", "Hello from Codex."]])
    view, _, _ = say(view, "Go on without the comment.", advisor=codex)
    refuse(env, "nothing to take back", action="talk_forward", talk=id)
    text = got("codex")[-1]
    assert "Call it triple" not in text and "Renamed" not in text and "went back to this point" in text, text
    assert view["advisor"]["client"] == "codex" and view["items"][-1]["said"]["by"] == "Codex", view
    assert len(log("codex", "tools")[0]["tools"]) == 8
    assert view["items"][-1]["said"]["input_tokens"] == 20, view["items"][-1]

    # ---- Codex is steered too. One message comes as its turn ends, and goes
    # with the next turn instead.
    plays(
        "codex",
        [
            ["gate", "one"],
            ["tool", "read_file", {"path": "src/helper.py"}],
            ["gate", "two"],
            ["say", "First."],
        ],
        [["tool", "write_file", {"path": "notes.md", "text": "Seen\n"}], ["say", "Second."]],
    )
    worker = start(env, action="talk_say", talk=id, text="Work.")
    at("codex", "one")
    say(view, "Steer one.")
    go("codex", "one")
    at("codex", "two")
    wait_for(lambda: asks(ask(env, action="talk", talk=id)["talk"])[-1]["fate"] == "read", "the first message")
    (profile / "codex/late").touch()
    go("codex", "two")
    view, _, _ = ended(worker)
    assert got("codex")[1:] == ["The owner says:\nSteer one."], got("codex")
    (profile / "codex/late").unlink()
    plays("codex", [["gate", "one"], ["say", "First."]], [["say", "Second."]])
    (profile / "codex/late").touch()
    worker = start(env, action="talk_say", talk=id, text="Work again.")
    at("codex", "one")
    say(view, "Too late for this turn.")
    wait_for(lambda: asks(ask(env, action="talk", talk=id)["talk"])[-1]["fate"] == "waiting", "the refusal")
    go("codex", "one")
    view, _, _ = ended(worker)
    (profile / "codex/late").unlink()
    assert got("codex")[1:] == ["The owner says:\nToo late for this turn."], got("codex")
    assert asks(view)[-1]["fate"] == "read" and kinds(view)[-3:] == ["reply", "reply", "ended"], kinds(view)

    # ---- Stop keeps what was written and what is not sent stays here.
    for name, advisor in (("claude", claude), ("codex", codex)):
        plays(name, [["tool", "write_file", {"path": "kept.txt", "text": name}], ["half", "I was say"], ["gate", "one"]])
        worker = start(env, action="talk_say", talk=id, text="Keep going.", advisor=advisor)
        at(name, "one")
        talk(action="talk_stop", talk=id)
        view, _, said = ended(worker)
        assert log(name, "interrupted"), name
        assert view["items"][-1]["said"]["why"] == "You stopped it." and "did not finish" in said, said
        cut = [i for i in view["items"] if i["fate"] == "cut"][-1]
        assert cut["said"]["text"] == "I was say" and files(view)["kept.txt"] == "A", cut
    # It works the same while a check runs, and ends the check.
    plays(
        "claude",
        [["tool", "write_file", {"path": "src/calc.py", "text": "# slow\n"}], ["tool", "run_check", {"name": "wait"}]],
    )
    worker = start(env, action="talk_say", talk=id, text="Check it.", advisor=claude)
    wait_for(lambda: cyc.scopes() - scopes, "the check to begin")
    talk(action="talk_stop", talk=id)
    view, _, _ = ended(worker)
    assert view["items"][-1]["said"]["why"] == "You stopped it.", view["items"][-1]
    assert cyc.scopes() == scopes
    # A stop with nobody at work changes nothing, and does not end the next.
    idle, _, _ = talk(action="talk_stop", talk=id)
    assert len(idle["items"]) == len(view["items"])

    # ---- A lost worker is noticed, and nothing is sent again.
    plays("claude", [["tool", "write_file", {"path": "lost.txt", "text": "x"}], ["gate", "one"]])
    worker = start(env, action="talk_say", talk=id, text="Go.")
    at("claude", "one")
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    counted = starts()
    view, _, said = talk(action="talk", talk=id)
    assert "worker was lost" in view["items"][-1]["said"]["why"] and not view["active"], view["items"][-1]
    assert files(view)["lost.txt"] == "A" and starts() == counted, files(view)
    plays("claude", [["say", "Here again."]])
    view, _, _ = say(view, "Are you there?")
    assert "worker was lost" in got("claude")[0] and kinds(view)[-2:] == ["reply", "ended"], got("claude")

    # ---- The owner's limits come first, and a message that never left says so.
    policy = main(op="subscriptions")["policy"]
    paused = main(
        op="set_subscriptions",
        revision=policy["revision"],
        settings=policy["settings"] | {"daily": [None, 0, None]},
        clear_blocks=[False] * 3,
    )["policy"]
    plays("claude", [["say", "Never."]])
    counted = starts()
    view, _, said = say(view, "Anyone?")
    assert asks(view)[-1]["fate"] == "unsent" and not got("claude") and starts() == counted, view["items"][-2:]
    assert "paused" in view["items"][-1]["said"]["why"].lower(), view["items"][-1]
    main(
        op="set_subscriptions",
        revision=paused["revision"],
        settings=paused["settings"] | {"daily": [None, None, None]},
        clear_blocks=[False] * 3,
    )
    # It is not in what the agent gets next either.
    plays("claude", [["say", "Yes."]])
    view, _, _ = say(view, "And now?")
    assert "Anyone?" not in got("claude")[0], got("claude")

    # ---- A full plan ends it with the time of the reset, and so does one that
    # is nearly used. A conversation asks often, and more could then be paid for.
    for sign in ("reject", "warn"):
        (profile / "claude" / sign).touch()
        plays("claude", [["tool", "write_file", {"path": "late.txt", "text": "x"}]])
        view, _, _ = say(view, "One more.")
        why = view["items"][-1]["said"]["why"]
        assert "can be asked again" in why and "late.txt" not in files(view), why
        (profile / "claude" / sign).unlink()
        counted = starts()
        view, _, _ = say(view, "And another.")
        assert asks(view)[-1]["fate"] == "unsent" and starts() == counted, view["items"][-2:]
        policy = main(op="subscriptions")["policy"]
        main(
            op="set_subscriptions",
            revision=policy["revision"],
            settings=policy["settings"],
            clear_blocks=[False, True, False],
        )

    # ---- A client that has or uses anything else is ended at once.
    (profile / "claude/extra-tool").touch()
    plays("claude", [["say", "Never."]])
    view, _, _ = say(view, "Hm.")
    assert "only Formation's tools" in view["items"][-1]["said"]["why"], view["items"][-1]
    (profile / "claude/extra-tool").unlink()
    for name, advisor, needle in (("claude", claude, "requested an action"), ("codex", codex, "other than Formation")):
        plays(name, [["native"], ["tool", "write_file", {"path": "bad.txt", "text": "x"}]])
        view, _, _ = say(view, "Hm.", advisor=advisor)
        assert needle in view["items"][-1]["said"]["why"] and "bad.txt" not in files(view), view["items"][-1]

    # ---- Nothing else moves this copy.
    for action in (
        dict(action="rollback", checkpoint=before),
        dict(action="close", confirmed=True),
        dict(action="check", name="unit"),
    ):
        refuse(env, "conversation owns this copy", space=view["space"], **action)

    # ---- A branch needs every check on exactly these files, or a plain yes.
    view, _, _ = talk(action="talk_rewind", talk=id, item=asks(view)[3]["seq"])
    assert files(view) == {"src/helper.py": "A", "src/calc.py": "M"}, files(view)
    deliver = dict(action="talk_deliver", talk=id)
    refuse(env, "Confirm", **deliver)
    refuse(env, "Not every check has passed", **deliver, confirmed=True)
    refuse(env, "no check with that name", action="talk_check", talk=id, name="nope")
    view, events, _ = talk(action="talk_check", talk=id)
    assert [c["outcome"] for c in view["checks"]] == ["passed", "passed"], view["checks"]
    refuse(env, "Name the branch", **deliver, branch="a b", confirmed=True)
    view, _, said = talk(**deliver, confirmed=True)
    branch = view["delivered"]["branch"]
    assert view["current"] and said.endswith("They are on a branch."), said
    assert git(source, "show", f"{branch}:src/helper.py") == HELPED
    message = git(source, "log", "-1", "--format=%B", branch)
    assert "Checks passed on these files: unit, wait" in message, message
    assert git(source, "rev-parse", f"{branch}~1").strip() == first
    refuse(env, "already on a branch", **deliver, confirmed=True)
    view, _, _ = talk(action="talk_undeliver", talk=id, confirmed=True)
    assert "delivered" not in view or view["delivered"] is None, view
    assert branch not in git(source, "branch")
    plays("codex", [["tool", "write_file", {"path": "more.txt", "text": "x\n"}], ["say", "More."]])
    view, _, _ = say(view, "One more file.")
    view, _, _ = talk(**deliver, confirmed=True, unchecked=True, branch="talk/more")
    assert "unit (not run)" in git(source, "log", "-1", "--format=%B", "talk/more")

    # ---- The same comments work on a finished run.
    wanted = {
        "answer": "criteria",
        "criteria": cyc.criteria(
            [("unit", "fails")], tests=[cyc.write("tests/test_triple.py", cyc.TRIPLE_TEST)], protect=["tests"]
        ),
    }
    done = ask(
        env,
        action="begin",
        project=project,
        goal=cyc.GOAL,
        policy={"review": "off"},
        script=cyc.scripted(
            ("Recorded", cyc.EVIDENCE), ("Recorded", wanted), ("Recorded", cyc.change(cyc.GOOD))
        ),
    )
    assert done["state"] == "verified", done
    revise = dict(action="revise", run=done["id"])
    refuse(env, "", **revise, remarks=[{"path": "src/calc.py", "line": 99, "text": "x"}])
    refuse(env, "", **revise)
    revised = ask(env, **revise, remarks=[{"path": "src/calc.py", "line": 5, "text": "Say what it returns."}])
    assert "Say what it returns." in revised["goal"] and "def triple(n):" in revised["goal"], revised["goal"]
    ask(env, action="discard", run=revised["id"], confirmed=True)

    # ---- The same conversation without a screen. Its owner hears everything
    # before it happens, and words alone do nothing.
    controls.local.WORKER = WORKER
    # The host passes on this PATH, which must lead to no real client.
    os.environ["PATH"] = str(home)

    def session(grant="projects"):
        h = controls.host(env)
        return h, lambda: controls.start(h, "ai_glasses", grant)

    def quiet():
        wait_for(lambda: not talk(action="talk", talk=id)[0]["active"], "the detached worker")
        return talk(action="talk", talk=id)[0]

    h, opens = session("goals")
    with h:
        opens()
        for words in ("tell the agent: go on", "undo my last message", "check the edit", "put the edit on a branch"):
            controls.reason(h.review(words), "denied")
    plays("codex", [["say", "Shorter now."], ["gate", "spoken"]])
    h, opens = session()
    with h:
        opens()
        card = h.review("what is the agent doing")
        fields = dict(card.fields)
        assert not card.review and fields["Answer"] == "More." and "on a branch" in fields["State"], card
        assert not any(name in json.dumps(fields["State"]) for name in ("more.txt", "calc.py", "unit")), fields
        controls.reason(h.review("put the edit on a branch"), "unchanged")
        controls.reason(h.review("stop the agent"), "unchanged")
        item = h.review("Tell the agent: Say it shorter, please.")
        assert item.review and dict(item.fields)["Message"] == "Say it shorter, please.", item
        assert not got("codex") and h.confirm(item) == {"kind": "talk_requested"}
        at("codex", "spoken")
        assert "Say it shorter, please." in got("codex")[0], got("codex")
        controls.reason(h.review("undo my last message"), "unchanged")
        assert "is working" in dict(h.review("agent status").fields)["State"]
        item = h.review("stop the agent")
        assert item.review and h.confirm(item) == {"kind": "stop_requested"}
        view = quiet()
        assert view["items"][-1]["said"]["why"] == "You stopped it.", view["items"][-1]
        # What was read out is what goes back, and only that.
        heard = h.review("take back my last message")
        assert dict(heard.fields)["Message"] == "Say it shorter, please.", heard
        plays("codex", [["tool", "delete_file", {"path": "more.txt"}], ["say", "Gone."]])
        view, _, _ = say(view, "Drop that file.")
        controls.reason(h.confirm(heard), "stale", end=True)
    h, opens = session()
    with h:
        opens()
        item = h.review("take back my last message")
        assert dict(item.fields)["Message"] == "Drop that file.", item
        assert h.confirm(item) == {"kind": "talk_requested"}
        wait_for(lambda: "more.txt" in files(talk(action="talk", talk=id)[0]), "the file to come back")
        quiet()
        item = h.review("check the edit")
        assert item.review and h.confirm(item) == {"kind": "talk_requested"}
        wait_for(
            lambda: [c.get("outcome") for c in talk(action="talk", talk=id)[0]["checks"]] == ["passed"] * 2,
            "the checks",
        )
        view = quiet()
    talk(action="talk_undeliver", talk=id, confirmed=True)
    h, opens = session()
    with h:
        opens()
        item = h.review("put the edit on a branch")
        assert dict(item.fields)["Branch"] == view["branch"], item
        assert h.confirm(item) == {"kind": "talk_requested"}
        wait_for(lambda: view["branch"] in git(source, "branch"), "the branch")
    view = quiet()
    branch = view["delivered"]["branch"]

    # ---- Removal takes the copy along and leaves the branch.
    talks = ask(env, action="talks", project=project)["talks"]
    assert [t["id"] for t in talks] == [id, looked["id"]] and talks[0]["branch"] == branch, talks
    refuse(env, "Confirm", action="talk_discard", talk=id)
    left = ask(env, action="talk_discard", talk=id, confirmed=True)["talks"]
    assert [t["id"] for t in left] == [looked["id"]]
    assert not any(view["space"] in str(p) for p in profile.rglob("*")), view["space"]
    assert branch in git(source, "branch")

    for name in ("workbench.sqlite3", "chats.sqlite3"):
        assert SECRET.encode() not in (profile / name).read_bytes(), name
    assert git(source, "rev-parse", "HEAD").strip() == first and not git(source, "status", "--porcelain")
    assert cyc.scopes() == scopes


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        try:
            test(Path(temp))
        finally:
            for worker in cyc.STARTED:
                if worker.poll() is None:
                    worker.kill()
    print(
        "Two synthetic clients edited a private copy through Formation's tools. Messages sent while they "
        "worked arrived in order, comments quoted their lines, and going back restored the files. Stopped, "
        "lost, paused and disobedient clients left a true record, and nothing was sent twice."
    )
