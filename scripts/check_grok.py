"""Check questions to Grok Build, one included plan with models of several makers.

The client is a synthetic script. No model, account or outside network is used.
The check covers the sign-in Formation needs, the list of models, a whole run
with a reviewer of another maker, a model the owner prefers before and after it
is offered, and every case in which nothing may be sent because the plan could
go on into pay-as-you-go. A run waits for a full plan and goes on by itself. It also covers an answer from another model, a tool
that was used, a stopped question and what a question leaves behind.
"""

import json
import os
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import check_cycle as cyc
from check_choose import ACCEPT, ANSWERS, AUTO
from check_cycle import GOAL, ROOT, ask, call, git, refuse, start, wait_for

GROK, OPUS, SOL, NEXT = "grok-4.7", "claude-opus-5-6", "gpt-6.2-sol", "grok-5-beta"
CLIENT = f"""#!{sys.executable}
import json,os,sys,time
from pathlib import Path
a=sys.argv[1:]
home=Path(os.environ["GROK_HOME"])
state=home/"synthetic"
assert a.pop(0)=="--no-auto-update"
assert set(os.environ)>={{"HOME","PATH","GROK_MEMORY"}} and os.environ["GROK_CLAUDE_MCPS_ENABLED"]=="0"
assert "SENTINEL" not in json.dumps(dict(os.environ)) and not any("API_KEY" in k for k in os.environ)
def log(name,what):
    with (state/name).open("a") as f:print(what,file=f)
if a==["models"]:
    log("listed","x")
    print("You are logged in with grok.com.\\n\\nDefault model: {GROK}\\n\\nAvailable models:\\n  - default")
    for m in json.loads((state/"models").read_text()):print("  *" if m=="{GROK}" else "  -",m)
    sys.exit()
if a==["usage","--json"]:
    log("usage","x")
    print((state/"plan").read_text())
    sys.exit()
def flag(name):return a[a.index(name)+1]
assert "-p" in a and flag("--deny")=="*" and flag("--max-turns")=="1" and flag("--permission-mode")=="dontAsk",a
assert "--no-subagents" in a and "--no-memory" in a and "--disable-web-search" in a and "--yolo" not in a,a
assert not list(Path.cwd().iterdir()) and Path.cwd().parent==home.parent,Path.cwd()
prompt=sys.stdin.read()
model,sid=flag("--model"),flag("--session-id")
assert prompt not in " ".join(a)
log("asked",model)
# What the real client keeps about a question.
kept=home/"agent-host/sessions"/sid;kept.mkdir(parents=True)
(kept/"session.sqlite").write_text(prompt)
history=home/"sessions"/str(Path.cwd()).replace("/","%2F");history.mkdir(parents=True)
(history/"prompt_history.jsonl").write_text(prompt)
if (state/"hold").exists():time.sleep(60)
said=json.loads(prompt.split("REQUEST\\n")[1])
text=(state/("answer-"+said["ask"])).read_text()
out={{"type":"result","subtype":"success","is_error":False,"num_turns":1,"stopReason":"end_turn","text":text,
 "usage":{{"input_tokens":100,"cache_read_input_tokens":20,"cache_creation_input_tokens":3,"output_tokens":7}},"modelUsage":{{model:{{}}}}}}
wrong=state/"wrong"
if wrong.exists():out|=json.loads(wrong.read_text())
print(json.dumps(out))
"""


def test(home):
    data = home / "data"
    profile = data / "formation"
    config = profile / "grok/config"
    state = config / "synthetic"
    for folder in (profile, profile / "grok", config, state):
        folder.mkdir(parents=True, exist_ok=True, mode=0o700)
    (home / "grok").write_text(CLIENT)
    (home / "grok").chmod(0o700)
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(data),
        "LANG": "C.UTF-8",
        "PATH": str(home),
        "XAI_API_KEY": "SENTINEL",
    }

    def offers(*models):
        (state / "models").write_text(json.dumps(models))

    def plan(used=0.28, mode="unlimited", cents=0, **more):
        said = {"status": "ok", "usedPercent": used, "payAsYouGo": {"mode": mode, "usedCents": cents}, "partialFailure": None}
        (state / "plan").write_text(json.dumps(said | more))

    def lines(name):
        path = state / name
        return path.read_text().split() if path.exists() else []

    offers(GROK, OPUS, SOL, "composer-2.5")
    plan()
    for key, answer in {**ANSWERS, "review": ACCEPT}.items():
        (state / f"answer-{key}").write_text(json.dumps(answer))

    tools = {**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])}
    found = ask(tools, action="toolchain", programs=["python3", "sh", "env"])
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(cyc.CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    project = ask(env, action="adopt", root=str(source))["project"]
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    syntax = ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"]
    small = cyc.limits(memory_mib=256, cpus=1)
    checks = [{"name": "unit", "argv": unit, "limits": small}, {"name": "syntax", "argv": syntax, "limits": small}]
    runner = {"schema": "formation.runner/1", "roots": found["roots"], "path": found["path"], "checks": checks}
    ask(env, action="save_runner", project=project, previous=0, runner=runner)

    def begin(**choosing):
        return ask(env, action="begin", project=project, goal=GOAL, policy={"consults": 8, "choosing": choosing})

    def consult(view, rounds=8, advisor=AUTO, reviewer=AUTO):
        who = dict(advisor=advisor) | (dict(reviewer=reviewer) if reviewer else {})
        return call(env, action="consult", run=view["id"], step=view["step"], rounds=rounds, **who)

    def exchanges(view):
        return ask(env, action="evidence", run=view["id"])["bundle"]["exchanges"]

    def choices(refresh=False, **choosing):
        view, _, _ = call(env, action="choices", project=project, refresh=refresh, policy={"choosing": choosing})
        return {o["client"]: o for o in view["offers"]}["grok"], {c["request"]: c for c in view["choices"]}

    def one(model=GROK):
        """One question to a named model, and what the run says about it."""
        view, _, _ = consult(begin(), rounds=1, advisor={"client": "grok", "model": model}, reviewer=None)
        [only] = exchanges(view)
        said = " ".join(line["summary"] for line in ask(env, action="run", run=view["id"])["journal"])
        ask(env, action="discard", run=view["id"], confirmed=True)
        return only, said

    def clean():
        left = [*(config / "agent-host/sessions").glob("*"), *(config / "sessions").glob("*"), *(profile / "grok").glob("question-*")]
        assert not left, left

    # ---- Without a sign-in of its own, the client is not even started.
    offer, _ = choices(refresh=True)
    assert not offer["ready"] and "not signed in" in offer["note"] and not lines("listed"), offer
    ready = {n["key"]: n for n in ask(env, action="ready")["needs"]}
    assert not ready["grok"]["done"] and ready["grok"]["command"] == "formation-grok connect", ready
    (config / "auth.json").write_text("{}")
    assert {n["key"]: n for n in ask(env, action="ready")["needs"]}["grok"]["done"]

    # ---- A plan's own list, without the name that stands for any of them.
    offer, choice = choices(refresh=True)
    assert offer["models"] == [GROK, OPUS, SOL, "composer-2.5"] and offer["ready"], offer
    assert not lines("asked") and not lines("usage"), "Reading a list sent something."
    assert choice["change"]["advisor"]["client"] == "grok", choice

    # ---- A whole run. The reviewer is another maker's model of the same plan.
    view, _, say = consult(begin())
    assert view["state"] == "verified", (say, [line["summary"] for line in view["journal"]])
    done = {e["request"]: e for e in exchanges(view)}
    maker = {GROK: "xai", OPUS: "anthropic", SOL: "openai"}
    assert maker[done["change"]["served"]] != maker[done["review"]["served"]], done
    assert all(e["by"] == f"Grok Build {e['served']}" and e["sent"] for e in done.values()), done
    assert (done["change"]["input_tokens"], done["change"]["cached_tokens"], done["change"]["output_tokens"]) == (123, 20, 7), done
    assert len(lines("usage")) == len(lines("asked")), "The plan is read before every question."
    clean()

    # ---- A preferred model is used from the day it is offered.
    prefer = [{"request": "evidence", "model": "grok-5"}]
    for bad in ([{"request": "poem", "model": "grok-5"}], [{"request": "change", "model": ""}], prefer * 2):
        refuse(env, "Prefer a model", action="begin", project=project, goal=GOAL, policy={"choosing": {"prefer": bad}})
    _, choice = choices(prefer=prefer)
    assert choice["evidence"]["advisor"]["model"] != NEXT, choice
    offers(GROK, OPUS, SOL, NEXT)
    _, choice = choices(refresh=True, prefer=prefer)
    assert choice["evidence"]["advisor"] == {"client": "grok", "model": NEXT}, choice
    assert "you prefer it" in choice["evidence"]["why"] and choice["criteria"]["advisor"]["model"] != NEXT, choice
    view, _, _ = consult(begin(prefer=prefer), rounds=1)
    assert exchanges(view)[0]["served"] == NEXT, exchanges(view)

    # ---- Nothing leaves when it could cost more than the plan.
    before = len(lines("asked"))
    for needle, setting in [
        ("nearly used", dict(used=90)),
        ("used up", dict(used=100, mode="disabled")),
        ("billed extra", dict(cents=1)),
        ("did not say", dict(mode="unknown")),
        ("did not say", dict(partialFailure="timeout")),
        ("could cost money", dict(status="apiKey")),
    ]:
        plan(**setting)
        only, said = one()
        assert not only["sent"] and needle in said, (needle, only, said)
    (state / "plan").write_text("not json")
    assert not one()[0]["sent"]
    assert len(lines("asked")) == before, "A question left although the plan did not allow it."
    plan(used=95, mode="disabled")
    assert one()[0]["sent"], "Without pay-as-you-go the whole plan can be used."
    plan()

    # ---- A run waits for a full plan, and goes on by itself. Extra usage that
    # was billed waits for the owner.
    def until():
        with sqlite3.connect(profile / "chats.sqlite3") as db:
            return db.execute("SELECT grok FROM native_policy").fetchone()[0]

    before = len(lines("asked"))
    plan(used=92)
    view, _, _ = consult(begin())
    assert view["state"] == "waiting" and view["consults"] == 0 and view["resumes"] == until(), view
    assert 3500 < until() - time.time() <= 3600 and len(lines("asked")) == before, until()
    offer, _ = choices()
    assert not offer["ready"] and "asked again after" in offer["note"], offer
    plan()
    with sqlite3.connect(profile / "chats.sqlite3") as db:
        db.execute("UPDATE native_policy SET grok=1")
    cyc.finish(start(env, action="attend"), seconds=90)
    view = ask(env, action="run", run=view["id"])
    assert view["state"] == "verified" and until() is None, view
    plan(cents=1)
    view, _, _ = consult(begin())
    assert view["state"] == "waiting" and not view.get("resumes") and until() is None, view
    ask(env, action="discard", run=view["id"], confirmed=True)
    plan()

    # ---- An answer that is not exactly what was asked for counts as sent.
    for needle, wrong in [
        ("another model", {"modelUsage": {"composer-2.5": {}}}),
        ("which model", {"modelUsage": {GROK: {}, OPUS: {}}}),
        ("one turn", {"stopReason": "max_turn_requests"}),
        ("one turn", {"num_turns": 2}),
        ("did not answer", {"type": "error", "message": "SENTINEL"}),
    ]:
        (state / "wrong").write_text(json.dumps(wrong))
        only, said = one()
        assert only["sent"] and not only["used"] and needle in said and "SENTINEL" not in said, (needle, only, said)
    (state / "wrong").unlink()
    clean()

    # ---- A stopped question is not repeated, and leaves nothing running.
    (state / "hold").touch()
    run = begin()
    before = len(lines("asked"))
    lost = start(env, action="consult", run=run["id"], step=run["step"], rounds=8, advisor=AUTO, reviewer=AUTO)
    wait_for(lambda: len(lines("asked")) == before + 1, "the question to leave")
    os.kill(lost.pid, signal.SIGKILL)
    lost.wait()
    (state / "hold").unlink()
    view = ask(env, action="resume", run=run["id"])
    assert view["state"] == "waiting" and view["unconfirmed"] and len(lines("asked")) == before + 1, view
    wait_for(lambda: subprocess.run(["pgrep", "-f", str(home / "grok")], stdout=subprocess.DEVNULL).returncode, "the client to end")
    # What a lost worker could not remove goes with a later question.
    traces = [*(config / "agent-host/sessions").glob("*"), *(config / "sessions").glob("*")]
    assert len(traces) == 2, traces
    for path in traces:
        os.utime(path, (1, 1))
    assert one()[0]["used"]
    assert not any(path.exists() for path in traces), traces
    print("PASS Grok Build: synthetic client only")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-grok-") as tmp:
        try:
            test(Path(tmp))
        finally:
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
