"""Check that Formation can pick who answers, within what its owner allows.

Every client is a synthetic script and the paid provider is a small server on
this computer. No model, account or outside network is used. The check covers
the lists of models, one choice for each request and its reason, a review by
someone else, models the owner fixed, a client that refuses, the rule that a
subscription never turns into a bill, a stronger model after a poor reply, a
request that did leave and is never moved, and shifts and queued work.
"""

import json
import os
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time
import threading
from http.server import ThreadingHTTPServer
from pathlib import Path

import check_api
import check_cycle as cyc
from check_cycle import GOAL, GOOD, ROOT, TRIPLE, WORKER, ask, call, change, git, refuse, start, wait_for
from check_live import CLIENT

ACCEPT = {"answer": "review", "verdict": "accept", "findings": ["It meets the criteria."]}
SURVEY = {"answer": "survey", "ideas": [{"goal": GOAL, "why": "The calculator cannot triple a number."}]}
ANSWERS = {
    "evidence": cyc.EVIDENCE,
    "criteria": TRIPLE,
    "change": change(GOOD),
    "review": ACCEPT,
    "survey": SURVEY,
    "survey-again": {"answer": "survey", "ideas": []},
}
HAIKU, SONNET, OPUS = "claude-haiku-5-5", "claude-sonnet-5-6", "claude-opus-5-6"
LUNA, TERRA, SOL = "gpt-6-luna", "gpt-6.1-terra", "gpt-6.2-sol"
AUTO = {"client": "auto"}


class Provider(check_api.Provider):
    """The same paid provider, which also lists its models."""

    lists = []

    def do_GET(self):
        who = "anthropic" if "x-api-key" in {k.lower() for k in self.headers} else "openai"
        assert self.path == ("/v1/models?limit=1000" if who == "anthropic" else "/v1/models"), self.path
        self.lists.append(who)
        names = [OPUS, SONNET, HAIKU, "claude-unpriced-9"] if who == "anthropic" else [LUNA, TERRA, "gpt-unpriced-9"]
        said = json.dumps({"data": [{"id": n} for n in names]}).encode()
        self.send_response(200)
        self.send_header("content-length", str(len(said)))
        self.end_headers()
        self.wfile.write(said)


def client():
    """The usual synthetic client, which also lists models and takes a name."""
    fake = CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}")
    names = """    ask=json.loads(asked[-1].split("REQUEST\\n")[1])
    name=ask["ask"]+("-again" if ask["ask"]=="survey" and "Done already" in ask["goal"] else "")
    return (root/("answer-"+name)).read_text()
"""
    listing = """    if "--input-format" in a:
        asked_for=read()
        assert asked_for["type"]=="control_request" and asked_for["request"]=={"subtype":"initialize"}
        (root/"listed").open("a").write("x")
        rows=[{"value":m,"resolvedModel":m} for m in json.loads((root/"models").read_text())]
        emit(type="control_response",response={"subtype":"success","request_id":asked_for["request_id"],"response":{"models":rows}})
        sys.exit()
"""
    codex = """    if json.loads(line)["method"]=="model/list":
        (root/"listed").open("a").write("x")
        rows=[{"id":m,"model":m,"hidden":False} for m in json.loads((root/"models").read_text())]
        emit(id=4,result={"data":[*rows,{"id":"gpt-6.2-sol-hidden","model":"gpt-6.2-sol-hidden","hidden":True}],"nextCursor":None})
        sys.exit()
"""
    for old, new in [
        ("def record(prompt):\n", "asked=[]\nserved=None\ndef record(prompt):\n    asked.append(prompt)\n    with (root/'asked').open('a') as f:print(served,file=f)\n"),
        ('    file=root/"synthesis"\n', names),
        ('    assert "-p" in a and flag', listing + '    assert "-p" in a and flag'),
        ('    if "--model" in a:assert flag("--model")=="claude-example"\n', '    served=flag("--model")\n'),
        ('message={"model":"claude-example"}', 'message={"model":served}'),
        ('    req=json.loads(line)["params"]\n', codex + '    req=json.loads(line)["params"]\n'),
        ('    if "model" in req:assert req["model"]=="codex-example"\n', '    served=req["model"]\n'),
        ('"model":"codex-example"', '"model":served'),
        ("utilization=0.23", 'utilization=float((root/"share").read_text()) if (root/"share").exists() else 0.23'),
    ]:
        assert fake.count(old) == 1, (fake.count(old), old)
        fake = fake.replace(old, new)
    return fake


def test(home, port):
    data = home / "data"
    profile = data / "formation"
    fake = client()
    for name in ("codex", "claude"):
        (home / name).write_text(fake)
        (home / name).chmod(0o700)
    for sub in ("", "codex", "claude", "claude/config"):
        (profile / sub).mkdir(parents=True, exist_ok=True, mode=0o700)
    (profile / "claude/claude").symlink_to(home / "claude")
    # What a sign-in leaves behind. Formation looks only at whether it is there.
    signs = {"claude": profile / "claude/config/.credentials.json", "codex": profile / "codex/auth.json"}
    for sign in signs.values():
        sign.write_text("{}")
    room = home / "room"
    (room / "proc/pressure").mkdir(parents=True)
    (room / "proc/meminfo").write_text("MemTotal: 64000000 kB\nMemAvailable: 32000000 kB\n")
    (room / "proc/loadavg").write_text("0.10 0.10 0.10 1/100 1\n")
    (room / "proc/pressure/memory").write_text("some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n")
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(data),
        "LANG": "C.UTF-8",
        "PATH": str(home),
        "FORMATION_SYNTHETIC_API": f"{port}:3",
        "FORMATION_SYNTHETIC_ROOM": str(room),
    }

    def offers(name, *models):
        (profile / name / "models").write_text(json.dumps(models))

    def answers(**changed):
        for key, answer in {**ANSWERS, **changed}.items():
            for name in ("codex", "claude"):
                text = answer if isinstance(answer, str) else json.dumps(answer)
                (profile / name / f"answer-{key}").write_text(text)

    offers("claude", SONNET, OPUS, HAIKU, "claude-example")
    offers("codex", SOL, TERRA, LUNA)
    answers()

    def main(**command):
        run = subprocess.run(
            [WORKER],
            input=(json.dumps({"v": 1, "command": command}) + "\n").encode(),
            env=env,
            capture_output=True,
            check=True,
        )
        return [json.loads(line) for line in run.stdout.splitlines()][-1]

    def asked(name=None):
        """The models the clients were really started with, in order."""
        paths = [profile / n / "asked" for n in ([name] if name else ["claude", "codex"])]
        return [m for p in paths if p.exists() for m in p.read_text().splitlines()]

    def listed(name):
        path = profile / name / "listed"
        return len(path.read_text()) if path.exists() else 0

    def daily(*limits):
        policy = main(op="subscriptions")["policy"]
        main(
            op="set_subscriptions",
            revision=policy["revision"],
            settings=policy["settings"] | {"daily": list(limits)},
            clear_blocks=[False] * 3,
        )

    def forget():
        """As if the last lists and allowances were read days ago."""
        with sqlite3.connect(profile / "workbench.sqlite3") as db:
            db.execute("UPDATE offers SET read=0,tried=0,used=NULL")

    found = ask(
        {**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])},
        action="toolchain",
        programs=["python3", "sh", "env"],
    )
    small = cyc.limits(memory_mib=256, cpus=1)
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    syntax = ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"]
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(cyc.CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    project = ask(env, action="adopt", root=str(source))["project"]
    ask(
        env,
        action="save_runner",
        project=project,
        previous=0,
        runner={
            "schema": "formation.runner/1",
            "roots": found["roots"],
            "path": found["path"],
            "checks": [{"name": "unit", "argv": unit, "limits": small}, {"name": "syntax", "argv": syntax, "limits": small}],
        },
    )
    scopes = cyc.scopes()

    def begin(**policy):
        return ask(env, action="begin", project=project, goal=GOAL, policy={"consults": 8, **policy})

    def consult(view, rounds=8, advisor=AUTO, reviewer=AUTO):
        who = dict(advisor=advisor) | (dict(reviewer=reviewer) if reviewer else {})
        return call(env, action="consult", run=view["id"], step=view["step"], rounds=rounds, **who)

    def exchanges(view):
        return ask(env, action="evidence", run=view["id"])["bundle"]["exchanges"]

    def journal(view):
        return [line["summary"] for line in ask(env, action="run", run=view["id"])["journal"]]

    def by(view):
        return [(e["request"], e["by"]) for e in exchanges(view)]

    def choices(refresh=False, **choosing):
        view, _, say = call(env, action="choices", project=project, refresh=refresh, policy={"choosing": choosing})
        return {o["client"]: o for o in view["offers"]}, {c["request"]: c for c in view["choices"]}, say

    # ---- Bounds that make no sense are refused before anything starts.
    opening = dict(action="begin", project=project, goal=GOAL)
    for needle, choosing in [
        ("may take once", {"among": ["claude", "claude"]}),
        ("may take once", {"among": ["auto"]}),
        ("Fix one exact model", {"fixed": [{"request": "review", "advisor": AUTO}]}),
        ("Fix one exact model", {"fixed": [{"request": "poem", "advisor": {"client": "claude", "model": OPUS}}]}),
        ("Invalid workbench request", {"among": ["free"]}),
    ]:
        refuse(env, needle, **opening, policy={"choosing": choosing})

    # ---- Looking contacts nobody. Asking for the lists sends no prompt.
    offer, choice, say = choices()
    assert not offer["claude"]["ready"] and "not been listed" in offer["claude"]["note"], offer
    assert "not signed in" in offer["gemini"]["note"] and "off" in offer["openai_api"]["note"], offer
    assert "advisor" not in choice["change"] and "nobody" in say and not listed("claude"), (choice, say)
    offer, choice, say = choices(refresh=True)
    assert offer["claude"]["models"] == [SONNET, OPUS, HAIKU, "claude-example"], offer
    # A model the client hides is left out.
    assert offer["codex"]["models"] == [SOL, TERRA, LUNA] and offer["codex"]["ready"], offer
    assert listed("claude") == listed("codex") == 1 and not asked(), (listed("claude"), asked())
    assert not Provider.lists, "A paid account was asked although it is off."
    assert choice["change"]["advisor"] == {"client": "codex", "model": TERRA}, choice
    assert choice["review"]["advisor"] == {"client": "claude", "model": HAIKU}, choice
    assert say == f"Automatic would ask Codex {TERRA} for a change and Claude Code {HAIKU} for its review.", say

    # ---- One run, answered from start to finish by whoever was picked.
    view, stages, say = consult(begin())
    assert view["state"] == "verified", (say, journal(view))
    who = dict(by(view))
    assert who == {
        "evidence": f"Claude Code {HAIKU}",
        "criteria": f"Codex {TERRA}",
        "change": f"Codex {TERRA}",
        "review": f"Claude Code {HAIKU}",
    }, by(view)
    # What was asked for is what the clients were started with.
    assert (asked("claude"), asked("codex")) == ([HAIKU] * 2, [TERRA] * 2), asked()
    # Every choice says why, in the record and in the journal.
    for e in exchanges(view):
        assert e["chosen"].startswith("Chosen") and any(e["chosen"] in line for line in journal(view)), e
    assert listed("claude") == 1, "The list is kept for a day."
    offer, _, _ = choices()
    assert (offer["claude"]["used"], offer["codex"]["used"]) == (23, 12), offer
    # An owner who names someone is not second-guessed, and no reason is given.
    named = {"client": "claude", "model": OPUS}
    view, _, _ = consult(begin(), rounds=1, advisor=named, reviewer=None)
    assert by(view) == [("evidence", f"Claude Code {OPUS}")] and "chosen" not in exchanges(view)[0], exchanges(view)

    # ---- A fixed model is used for its request, and only there.
    fixed = [{"request": "change", "advisor": {"client": "claude", "model": OPUS}}]
    view, _, say = consult(begin(choosing={"fixed": fixed}))
    who = dict(by(view))
    assert view["state"] == "verified" and who["change"] == f"Claude Code {OPUS}", (say, who)
    assert who["review"] == f"Codex {LUNA}" and "You fixed it for a change." in exchanges(view)[2]["chosen"], who
    # A route the owner left out is not used, even when it is the only reviewer.
    view, _, _ = consult(begin(choosing={"among": ["claude"]}))
    assert view["state"] == "verified" and {b.split()[0] for _, b in by(view)} == {"Claude"}, by(view)
    assert dict(by(view))["change"] != dict(by(view))["review"], by(view)

    # ---- A plan that is nearly used is spared while another will do.
    (profile / "claude/share").write_text("0.91")
    consult(begin(), rounds=1, advisor={"client": "claude", "model": HAIKU}, reviewer=None)
    offer, choice, _ = choices()
    assert offer["claude"]["used"] == 91 and choice["evidence"]["advisor"]["client"] == "codex", choice
    (profile / "claude/share").unlink()
    forget()

    # ---- A client that refuses before anything leaves gives way to another one.
    choices(refresh=True)
    (profile / "claude/deny").touch()
    before = len(asked("claude"))
    view, _, say = consult(begin(), rounds=2)
    assert [(e["by"].split()[0], e["sent"], e["used"]) for e in exchanges(view)] == [
        ("Claude", False, False),
        ("Codex", True, True),
    ], exchanges(view)
    assert len(asked("claude")) == before and view["consults"] == 2, view
    (profile / "claude/deny").unlink()

    # ---- Running out never turns into a bill. Both accounts are on, with
    # money left, and the owner named neither.
    for provider, key in check_api.KEYS.items():
        path = home / f"{provider}.key"
        path.write_text(key + "\n")
        path.chmod(0o600)
        old = {a["provider"]: a for a in ask(env, action="accounts")["accounts"]}[provider]["revision"]
        ask(env, action="save_account", provider=provider, previous=old, enabled=True, key_file=str(path), monthly="1")
    limits = main(op="limits", project=project)
    caps = {"profile": "1", "project": "1", "comparison": "0"}
    main(op="set_limits", project=project, revision=limits["revision"], caps=caps)
    daily(0, 0, 0)
    before = len(asked())
    waiting = begin()
    view, _, say = consult(waiting)
    assert view["state"] == "waiting" and view["step"] == waiting["step"] and view["consults"] == 0, view
    note = journal(view)[-1]
    assert note.startswith("Nobody can be chosen for finding the files.") and "No API account was used in its place." in note, note
    assert "Provider paused" in note and len(asked()) == before, note
    assert not Provider.seen and not Provider.lists, (Provider.seen, Provider.lists)
    # The same when the only client left refuses in the middle of a start.
    daily(0, None, 0)
    (profile / "claude/deny").touch()
    view, _, _ = consult(view)
    assert view["consults"] == 1 and "Nobody can be chosen" in journal(view)[-1], journal(view)
    assert not Provider.seen and not Provider.lists and len(asked()) == before, Provider.lists
    (profile / "claude/deny").unlink()

    # ---- A plan that refuses a request gives way to another subscription.
    # When none has room, the run waits for the first and no bill begins.
    daily(None, None, None)
    forget()
    choices(refresh=True)
    later = int(time.time()) + 3600
    (profile / "claude/reject").touch()
    (profile / "claude/resets").write_text(str(later))
    moved, _, _ = consult(begin(), rounds=2)
    assert [(e["by"].split()[0], e["sent"], e["used"], e.get("until")) for e in exchanges(moved)] == [
        ("Claude", True, False, later + 60),
        ("Codex", True, True, None),
    ], exchanges(moved)
    (profile / "codex/full").touch()
    (profile / "codex/resets").write_text(str(later + 600))
    before = len(asked())
    waiting = begin()
    view, _, say = consult(waiting)
    assert view["state"] == "waiting" and view["step"] == waiting["step"] and view["consults"] == 0, view
    assert view["resumes"] == later + 60, (view.get("resumes"), later, journal(view))
    assert "No API account was used in its place." in journal(view)[-1], journal(view)
    assert len(asked()) == before and not Provider.seen and not Provider.lists, Provider.seen
    ask(env, action="halt", run=view["id"])
    for entry in ask(env, action="queue")["items"]:
        if entry.get("run") == view["id"]:
            ask(env, action="dequeue", item=entry["id"])
    for run in (moved, view):
        ask(env, action="discard", run=run["id"], confirmed=True)
    for name in ("claude/reject", "claude/resets", "codex/full", "codex/resets"):
        (profile / name).unlink()
    policy = main(op="subscriptions")["policy"]
    main(
        op="set_subscriptions",
        revision=policy["revision"],
        settings=policy["settings"],
        clear_blocks=[True] * 3,
    )
    # What Codex said about its full plan is old now.
    forget()
    choices(refresh=True)

    # ---- Named, a paid account answers, and the reason gives its price.
    daily(0, 0, 0)
    Provider.text = {"anthropic": cyc.EVIDENCE, "openai": cyc.EVIDENCE}
    view, _, _ = consult(begin(choosing={"among": ["claude", "anthropic_api"]}), rounds=1)
    [paid] = exchanges(view)
    assert paid["by"] == f"Anthropic API {HAIKU}" and "costs money, at most $0." in paid["chosen"], paid
    assert Provider.lists == ["anthropic"] and [r["who"] for r in Provider.seen] == ["anthropic"], Provider.lists
    offer, _, _ = choices(among=["anthropic_api"])
    assert offer["anthropic_api"]["models"] == [OPUS, SONNET, HAIKU], offer
    # With a subscription open again, that one is used first.
    daily(0, None, 0)
    view, _, _ = consult(begin(choosing={"among": ["claude", "anthropic_api"]}), rounds=1)
    assert by(view) == [("evidence", f"Claude Code {HAIKU}")] and len(Provider.seen) == 1, by(view)
    daily(None, None, None)

    # ---- A reply that left and was no use is not sent again by itself. The
    # next start looks for a stronger model.
    answers(criteria="I would start with a test.")
    view, _, _ = consult(begin())
    first = exchanges(view)
    assert view["ask"]["ask"] == "criteria" and [e["request"] for e in first] == ["evidence", "criteria"], first
    answers()
    view, _, _ = consult(view, rounds=1)
    again = exchanges(view)[-1]
    assert first[-1]["by"] == f"Codex {TERRA}" and again["by"].split()[-1] in (OPUS, SOL), again
    assert "An earlier try did not work" in again["chosen"], again

    # ---- A worker lost with a request in flight moves it to nobody.
    for name in ("claude", "codex"):
        (profile / name / "hold").touch()
    run = begin()
    before = len(asked())
    lost = start(env, action="consult", run=run["id"], step=run["step"], rounds=8, advisor=AUTO, reviewer=AUTO)
    wait_for(lambda: len(asked()) == before + 1, "the request to leave")
    os.kill(lost.pid, signal.SIGKILL)
    lost.wait()
    for name in ("claude", "codex"):
        (profile / name / "hold").unlink()
    view = ask(env, action="resume", run=run["id"])
    assert view["state"] == "waiting" and view["unconfirmed"] and len(asked()) == before + 1, view

    # A project holds only so many unfinished runs.
    for run in ask(env, action="runs", project=project)["runs"]:
        if run["state"] == "waiting":
            ask(env, action="discard", run=run["id"], confirmed=True)

    # ---- A shift works on its own, and its improvements inherit the bounds.
    bounds = {"among": ["claude"]}
    policy = {"shift": {"most": 2, "minutes": 0}, "consults": 30, "rehearse": True, "preapproved": True, "choosing": bounds}
    view, _, say = consult(ask(env, action="begin", project=project, goal=GOAL, policy=policy), rounds=30)
    assert view["state"] == "verified" and [p["done"] for p in view["parts"]] == [True], (say, journal(view))
    part = ask(env, action="run", run=view["parts"][0]["run"])
    assert part["policy"]["choosing"] == bounds, part["policy"]
    whole = exchanges(view) + exchanges(part)
    assert all(e["chosen"] and e["by"].startswith("Claude Code") for e in whole), whole
    assert dict(by(view))["survey"] == f"Claude Code {SONNET}" and dict(by(part))["review"] == f"Claude Code {HAIKU}", by(part)

    # ---- Queued work keeps the choice open until it runs.
    refuse(
        env,
        "no price for that model",
        action="enqueue",
        project=project,
        goal=GOAL,
        policy={"consults": 6, "choosing": {"fixed": [{"request": "change", "advisor": {"client": "openai_api", "model": "gpt-unknown"}}]}},
        advisor=AUTO,
        reviewer=AUTO,
    )
    ask(env, action="enqueue", project=project, goal=GOAL, policy={"consults": 6}, advisor=AUTO, reviewer=AUTO)
    view, _, _ = cyc.finish(start(env, action="work_queue"), seconds=90)
    [entry] = [i for i in view["items"] if i["advisor"] == {"client": "auto", "model": ""} or i["advisor"] == AUTO]
    assert entry["outcome"] == "verified", entry
    assert all(e["chosen"] for e in exchanges({"id": entry["run"]})), entry

    # ---- When no route can be asked at night, the work waits and Formation
    # tries again later, less and less often.
    def night(minutes):
        with sqlite3.connect(profile / "workbench.sqlite3", timeout=20) as db:
            db.execute("UPDATE queue SET cleared=1 WHERE state='queued'")
            db.execute("UPDATE runs SET updated=updated-? WHERE id=(SELECT run FROM queue ORDER BY id DESC LIMIT 1)", [minutes * 60])
        return max(ask(env, action="attend")["items"], key=lambda i: i["id"])

    ask(env, action="enqueue", project=project, goal=GOAL, policy={"consults": 6}, advisor=AUTO, reviewer=AUTO)
    for sign in signs.values():
        sign.rename(sign.with_suffix(".away"))
    before = len(asked())
    entry = night(0)
    assert entry["state"] == "queued" and "again in about 15 minutes" in entry["note"], entry
    steps = len(journal({"id": entry["run"]}))
    assert night(10)["state"] == "queued" and len(journal({"id": entry["run"]})) == steps
    entry = night(10)
    assert "again in about 30 minutes" in entry["note"] and len(asked()) == before, entry
    for sign in signs.values():
        sign.with_suffix(".away").rename(sign)
    entry = night(40)
    assert entry["outcome"] == "verified", entry

    # ---- Nothing of the owner's is in what a client or the record was given.
    assert len(Provider.seen) == 1 and git(source, "status", "--porcelain") == ""
    with sqlite3.connect(profile / "workbench.sqlite3") as db:
        kept = json.dumps(db.execute("SELECT * FROM offers").fetchall())
    assert "SENTINEL" not in kept and str(home) not in kept, kept
    left = cyc.scopes() - scopes
    assert not left, f"a check scope was left behind: {left}"
    print("PASS automatic choice: synthetic clients and provider only")


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", 0), Provider)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory(prefix="formation-choose-") as tmp:
        try:
            test(Path(tmp), server.server_address[1])
        finally:
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
    sys.exit(0)
