"""Check that several models race for one goal and the best tested change is kept.

Every client is a synthetic script. No model, account or network is used. The
check covers the choice between changes that stand, the owner's own choice, a
model that fails, is taken out, is stopped or is lost, tests that are in the
way, one shared request ceiling, a race where nothing stands, the queue and
delivery.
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
from check_cycle import CALC, GOOD, ROOT, WORKER, WRONG, ask, call, change, exchange, git, refuse, start, wait_for
from check_live import CLIENT

GOAL = cyc.GOAL
# Both are right. The second one changes fewer lines.
LONG = CALC + "\n\ndef triple(n):\n    result = n + n\n    result = result + n\n    return result\n"
CHANGES = {"claude": change(LONG, "Add triple in steps"), "codex": change(GOOD, "Add triple")}
ACCEPT = {"answer": "review", "verdict": "accept", "findings": ["It meets the criteria."]}
DECLINE = {"answer": "decline", "reason": "The frozen test contradicts the goal."}
ANSWERS = {"evidence": cyc.EVIDENCE, "criteria": cyc.TRIPLE, "review": ACCEPT}
RACE = [{"client": "claude"}, {"client": "codex"}]
CLAUDE, CODEX = 0, 1


def test(home):
    data = home / "data"
    profile = data / "formation"
    fake = CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}")
    for old, new in [
        ("def record(prompt):\n", "asked=[]\ndef record(prompt):\n    asked.append(prompt)\n"),
        ('    file=root/"synthesis"\n', '    file=root/("answer-"+json.loads(asked[-1].split("REQUEST\\n")[1])["ask"])\n'),
    ]:
        assert fake.count(old) == 1, old
        fake = fake.replace(old, new)
    for client in ("codex", "claude"):
        (home / client).write_text(fake)
        (home / client).chmod(0o700)
    for sub in ("", "codex", "claude", "claude/config"):
        (profile / sub).mkdir(parents=True, exist_ok=True, mode=0o700)
    (profile / "claude/claude").symlink_to(home / "claude")
    env = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": str(home)}

    def hold(client):
        return profile / client / "hold"

    def answers(claude=None, codex=None):
        """The usual answers, with some replaced for one client each."""
        for client, changed in [("claude", claude or {}), ("codex", codex or {})]:
            for ask_, answer in {**ANSWERS, "change": CHANGES[client], **changed}.items():
                (profile / client / f"answer-{ask_}").write_text(json.dumps(answer))

    def sent():
        paths = [profile / c / "requests" for c in ("claude", "codex")]
        return sum(len(p.read_text().splitlines()) for p in paths if p.exists())

    answers()
    room = home / "room"
    (room / "proc/pressure").mkdir(parents=True)
    (room / "proc/meminfo").write_text("MemTotal: 64000000 kB\nMemAvailable: 32000000 kB\n")
    (room / "proc/loadavg").write_text("0.10 0.10 0.10 1/100 1\n")
    (room / "proc/pressure/memory").write_text("some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n")
    env["FORMATION_SYNTHETIC_ROOM"] = str(room)

    found = ask(
        {**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])},
        action="toolchain",
        programs=["python3", "sh", "env"],
    )
    small = cyc.limits(memory_mib=256, cpus=1)
    checks = {
        "unit": ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"],
        "syntax": ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"],
    }
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    (source / "AGENTS.md").write_text("Use plain names.\n")
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    first = git(source, "rev-parse", "HEAD").strip()
    project = ask(env, action="adopt", root=str(source))["project"]
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [{"name": name, "argv": argv, "limits": small} for name, argv in checks.items()],
    }
    ask(env, action="save_runner", project=project, previous=0, runner=runner)
    [rule] = ask(env, action="rules", project=project)["rules"]["files"]
    follow = [{"path": rule["path"], "sha256": rule["sha256"]}]
    ask(env, action="save_rules", project=project, previous=0, rules={"files": follow, "closed": [], "must": []})
    scopes = cyc.scopes()

    def begin(**policy):
        policy = {"race": RACE, "consults": 20, "attempts": 2, **policy}
        return ask(env, action="begin", project=project, goal=GOAL, policy=policy)["id"]

    def look(run):
        return ask(env, action="run", run=run)

    def asking(run, **more):
        return {
            **dict(
                action="consult",
                run=run,
                step=look(run)["step"],
                advisor={"client": "claude"},
                reviewer={"client": "codex"},
                rounds=64,
            ),
            **more,
        }

    def evidence(run):
        return ask(env, action="evidence", run=run)["bundle"]

    def journal(run):
        return [line["summary"] for line in look(run)["journal"]]

    def rows(sql, *args):
        with sqlite3.connect(profile / "workbench.sqlite3") as db:
            return db.execute(sql, args).fetchall()

    def discard(run):
        ask(env, action="discard", run=run, confirmed=True)
        assert rows("SELECT count(*) FROM runs WHERE id=?1 OR whole=?1", run) == [(0,)]

    def states(view):
        return [r.get("state") for r in view["racers"]]

    def kept(view):
        return [r["kept"] for r in view["racers"]]

    def text(run):
        return evidence(run)["patch"]

    # ---- What a race may be.
    for needle, policy in [
        ("2 to 4 exact models", {"race": RACE[:1]}),
        ("2 to 4 exact models", {"race": [RACE[0], RACE[0]]}),
        ("2 to 4 exact models", {"race": [RACE[0], {"client": "auto"}]}),
        ("one change", {"parts": 3}),
        ("more model requests", {"consults": 5}),
    ]:
        refuse(env, needle, action="begin", project=project, goal=GOAL, policy={"race": RACE, "consults": 20, **policy})
    refuse(env, "recorded", action="begin", project=project, goal=GOAL, policy={"race": RACE, "consults": 20}, script=cyc.scripted())
    assert rows("SELECT count(*) FROM runs") == [(0,)]

    # ---- Both changes stand, and the smaller one is kept.
    run = begin()
    view, stages, say = call(env, **asking(run))
    assert view["state"] == "verified" and kept(view) == [False, True], (say, view["racers"], journal(run))
    claude, codex = view["racers"]
    assert states(view) == ["verified"] * 2 and "smallest change" in codex["why"] and "Codex" in say, (say, codex)
    assert claude["lines"] > codex["lines"] > 0 and claude["accepted"] == "Codex" and codex["accepted"] == "Claude Code", view["racers"]
    # The files and the criteria once, then a change and a review for each.
    assert view["consults"] == 6 == sent(), (view["consults"], sent())
    # Each of them carries the project's rules, also in a run inside this one.
    asked = [profile / c / "requests" for c in ("claude", "codex")]
    asked = [json.loads(line) for p in asked if p.exists() for line in p.read_text().splitlines()]
    assert len(asked) == 6 and all("OWNER'S RULES\n" in a and '"Use plain names.\\n"' in a for a in asked), asked
    assert sum("Before the change, check " in line for line in journal(run)) == len(checks)
    assert not any("Before the change, check " in line for r in view["racers"] for line in journal(r["run"])), "it was measured again"
    assert [r["id"] for r in ask(env, action="runs", project=project)["runs"]] == [run], "a racer is not a run of its own in the list"
    assert "return 3 * n" in text(run) and text(run) == text(codex["run"]), "the kept patch is not the one that was tested"
    first_digest = evidence(run)["patch"]
    assert evidence(run)["racers"] == view["racers"]
    refuse(env, "whole", action="deliver", run=claude["run"], branch="", confirmed=True)
    refuse(env, "larger goal", action="discard", run=claude["run"], confirmed=True)

    # ---- The owner can keep the other one, and change that again.
    keep = dict(action="keep", run=run, number=1, confirmed=True)
    refuse(env, "Confirm which", **{**keep, "confirmed": False})
    refuse(env, "No model in this race", **{**keep, "number": 3})
    refuse(env, "No model in this race", **{**keep, "number": 0})
    refuse(env, "is the one that is kept", **{**keep, "number": 2})
    before = sent()
    view, _, say = call(env, **keep)
    assert view["state"] == "verified" and kept(view) == [True, False] and view["racers"][CLAUDE]["why"] == "You chose it.", (say, view["racers"])
    assert text(run) == text(claude["run"]) and "result = n + n" in text(run)
    view = ask(env, **{**keep, "number": 2})
    assert kept(view) == [False, True] and text(run) == first_digest and sent() == before
    ask(env, **keep)
    there = ask(env, action="deliver", run=run, branch="formation/race", confirmed=True)["delivered"]
    assert git(source, "show", f"{there['branch']}:src/calc.py") == LONG
    assert git(source, "log", "--format=%s", f"{first}..{there['branch']}").splitlines() == ["Add triple in steps"]
    refuse(env, "already on a branch", **{**keep, "number": 2})
    git(source, "fsck", "--strict")
    discard(run)

    # ---- One model fails. The other is kept, whatever its size.
    answers(codex={"change": change(WRONG, "Add triple")})
    run = begin()
    view, _, say = call(env, **asking(run))
    assert view["state"] == "verified" and kept(view) == [True, False], (say, view["racers"])
    assert states(view) == ["verified", "unverified"] and "only one of 2" in view["racers"][CLAUDE]["why"], view["racers"]
    assert view["racers"][CODEX]["attempt"] == 2 and text(run) == text(view["racers"][CLAUDE]["run"])
    refuse(env, "Only a change that stands", action="keep", run=run, number=2, confirmed=True)
    discard(run)

    # ---- None stands, so nothing is verified.
    answers(*[{"change": change(WRONG, "Add triple")}] * 2)
    run = begin(attempts=1)
    view, _, say = call(env, **asking(run))
    assert view["state"] == "unverified" and kept(view) == [False, False], (say, view["racers"])
    assert not evidence(run)["patch"] and "nothing verified" in say, say
    refuse(env, "verified", action="deliver", run=run, branch="", confirmed=True)
    discard(run)

    # ---- The tests are in everybody's way. New ones are asked for once.
    answers(*[{"change": DECLINE}] * 2)
    run = begin(consults=40, attempts=3)
    view, _, say = call(env, **asking(run))
    assert view["state"] == "unverified", (say, journal(run))
    assert sum("Asked once for the criteria again" in line for line in journal(run)) == 1, journal(run)
    discard(run)

    # ---- They work at the same time. One can be taken out while it is asked.
    answers()
    run = begin()
    call(env, **asking(run, rounds=2))
    view = look(run)
    assert view["state"] == "waiting" and view["ask"] == {"ask": "race", "of": 2} and view["consults"] == 2, view["ask"]
    child = look(view["racers"][CODEX]["run"])
    refuse(env, "Codex makes the changes", action="reply", run=child["id"], reply={"step": child["step"], "by": "someone", "answer": CHANGES["codex"]})
    for client in ("claude", "codex"):
        hold(client).touch()
    worker = start(env, **asking(run))
    wait_for(lambda: look(run).get("asking") == "Claude Code and Codex", "both requests at once")
    hold("codex").unlink()
    view, _, say = call(env, action="run", run=run)
    assert view["active"] or view["asking"], view
    ask(env, action="halt", run=view["racers"][CLAUDE]["run"])
    cyc.finish(worker, seconds=90)
    hold("claude").unlink()
    view, _, say = call(env, **asking(run)) if look(run)["state"] == "waiting" else call(env, action="run", run=run)
    assert view["state"] == "verified" and kept(view) == [False, True], (say, view["racers"], journal(run))
    assert "took it out" in view["racers"][CLAUDE]["doing"], view["racers"][CLAUDE]
    discard(run)

    # ---- A stop reaches everyone, and says so only once all have ended.
    run = begin()
    call(env, **asking(run, rounds=2))
    for client in ("claude", "codex"):
        hold(client).touch()
    worker = start(env, **asking(run))
    wait_for(lambda: look(run).get("asking") == "Claude Code and Codex", "both requests at once")
    view, _, say = call(env, action="halt", run=run)
    assert view["halting"] or view["state"] == "stopped", say
    cyc.finish(worker)
    view = look(run)
    assert view["state"] == "stopped" and not view["halting"] and states(view) == ["stopped"] * 2, (view["state"], view["racers"])
    for client in ("claude", "codex"):
        hold(client).unlink()
    count = sent()
    view = ask(env, action="resume", run=run)
    assert view["state"] == "waiting" and states(view) == ["waiting"] * 2 and sent() == count, view["racers"]
    view = ask(env, **asking(run))
    assert view["state"] == "verified" and kept(view) == [False, True], journal(run)
    discard(run)

    # ---- A worker lost with requests in flight is reported, never resent.
    run = begin()
    call(env, **asking(run, rounds=2))
    hold("claude").touch()
    hold("codex").touch()
    worker = start(env, **asking(run))
    wait_for(lambda: look(run).get("asking") == "Claude Code and Codex", "two requests to lose")
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    hold("claude").unlink()
    hold("codex").unlink()
    wait_for(lambda: not look(run).get("asking"), "the lost requests")
    count = sent()
    view, _, say = call(env, action="resume", run=run)
    assert view["state"] == "waiting" and view["unconfirmed"] == "Claude Code and Codex" and "not known" in say, (say, view)
    assert sent() == count, "an uncertain request was sent again"
    # Asking is the owner's decision, and it goes on from there.
    view = ask(env, **asking(run))
    assert view["state"] == "verified", journal(run)
    discard(run)

    # ---- While one is in doubt the other goes on, and its change is enough.
    run = begin()
    call(env, **asking(run, rounds=2))
    hold("claude").touch()
    # Two requests may leave. Claude Code also reviews for Codex, and that one must not be lost as well.
    worker = start(env, **asking(run, rounds=2))
    wait_for(lambda: (look(look(run)["racers"][CODEX]["run"]).get("ask") or {}).get("ask") == "review", "the change by Codex")
    wait_for(lambda: "Claude Code" in look(run).get("asking", ""), "a request to lose")
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    hold("claude").unlink()
    wait_for(lambda: not look(run).get("asking"), "the lost request")
    ask(env, action="resume", run=run)
    view = ask(env, **asking(run))
    assert view["state"] == "verified" and kept(view) == [False, True], (view["racers"], journal(run))
    assert view["racers"][CLAUDE]["state"] == "unverified" and view["racers"][CLAUDE]["consults"] <= 2, view["racers"]
    discard(run)

    # ---- Workers killed during checks lose nothing and measure the same.
    run = begin()
    call(env, **asking(run, rounds=2))
    kills = 0
    for at, by in ((CLAUDE, "Claude Code"), (CODEX, "Codex")):
        child = look(look(run)["racers"][at]["run"])
        reply = {"step": child["step"], "by": by, "answer": CHANGES["claude" if at == CLAUDE else "codex"]}
        worker = start(env, action="reply", run=child["id"], reply=reply)
        for pause in (0.3, 0.15, 0.3):
            time.sleep(pause)
            if worker.poll() is None:
                worker.send_signal(signal.SIGKILL)
                kills += 1
            worker.wait()
            worker = start(env, action="resume", run=run)
        worker.wait(timeout=60)
    if look(run)["state"] != "waiting":
        ask(env, action="resume", run=run)
    for racer in look(run)["racers"]:
        child = look(racer["run"])
        if child["state"] == "waiting" and child["ask"]["ask"] == "change":
            by = racer["by"]
            ask(env, action="reply", run=child["id"], reply={"step": child["step"], "by": by, "answer": CHANGES["claude" if "Claude" in by else "codex"]})
    view = ask(env, **asking(run))
    assert view["state"] == "verified" and kept(view) == [False, True] and kills >= 2, (kills, view["racers"], journal(run))
    assert rows("SELECT count(*) FROM runs WHERE whole=?", run) == [(2,)]
    discard(run)

    # ---- One ceiling covers everyone, in equal shares, and can be raised.
    answers(*[{"review": {"answer": "review", "verdict": "reject", "findings": ["Name it better."]}}] * 2)
    run = begin(consults=6)
    before = sent()
    view = ask(env, **asking(run))
    assert view["state"] == "waiting" and view["consults"] == 6 == sent() - before, (view["state"], view["consults"])
    refuse(env, "has used its", **asking(run))
    answers()
    view = ask(env, action="allow", run=run, consults=16, confirmed=True)
    shares = [look(r["run"])["policy"]["consults"] for r in view["racers"]]
    assert view["policy"]["consults"] == 16 and shares == [7, 7], shares
    view = ask(env, **asking(run))
    assert view["state"] == "verified" and view["consults"] <= 16, (view["state"], journal(run))
    discard(run)

    # ---- The owner can end a race early by choosing a change that stands.
    run = begin()
    call(env, **asking(run, rounds=2))
    child = look(look(run)["racers"][CLAUDE]["run"])
    ask(env, action="reply", run=child["id"], reply={"step": child["step"], "by": "Claude Code", "answer": CHANGES["claude"]})
    child = look(child["id"])
    ask(env, action="reply", run=child["id"], reply={"step": child["step"], "by": "Codex", "answer": ACCEPT})
    refuse(env, "Only a change that stands", action="keep", run=run, number=2, confirmed=True)
    view = ask(env, action="keep", run=run, number=1, confirmed=True)
    assert view["state"] == "verified" and kept(view) == [True, False], (view["state"], journal(run))
    discard(run)

    # ---- The queue races by itself.
    ask(
        env,
        action="enqueue",
        project=project,
        goal=GOAL,
        policy={"race": RACE, "consults": 20},
        advisor={"client": "claude"},
        reviewer={"client": "codex"},
    )
    [item] = cyc.finish(start(env, action="work_queue"), seconds=90)[0]["items"]
    assert item["outcome"] == "verified", item
    view = look(item["run"])
    assert kept(view) == [False, True], view["racers"]

    # ---- A change to the result is one run, and holds the kept change.
    answers(claude={"change": change(GOOD.replace("3 * n", "n * 3"), "Turn it round"), "criteria": {"answer": "criteria", "criteria": cyc.criteria([("unit", "passes"), ("syntax", "passes")])}})
    view = ask(env, action="revise", run=item["run"], note="Write n first.")
    assert "racers" not in view and not view["policy"].get("race"), view["policy"]
    view = ask(env, **asking(view["id"]))
    assert view["state"] == "verified" and "n * 3" in text(view["id"]), journal(view["id"])
    discard(view["id"])
    discard(item["run"])

    # ---- The same from a terminal. It names everyone before it asks.
    answers()

    def formation(*args, code=0):
        done = subprocess.run(
            [WORKER.with_name("formation"), *args], env=env, cwd=source, stdin=subprocess.DEVNULL, capture_output=True, text=True,
            timeout=120, check=False,
        )  # fmt: skip
        assert done.returncode == code, (args, done.returncode, done.stdout[-3000:], done.stderr)
        return done.stdout + done.stderr

    known = {r["id"] for r in ask(env, action="runs", project=project)["runs"]}
    improve = ("improve", "--race", "claude,codex", "--answers", "claude", GOAL)
    refused = formation(*improve, code=2)
    assert "Nothing was done. Add --yes" in refused and "Claude Code and Codex each make the change" in refused, refused
    for needle, *wrong in [
        ("2 to 4", "improve", "--race", "claude", GOAL),
        ("auto", "improve", "--race", "auto,codex", GOAL),
        ("split", "improve", "--race", "claude,codex", "--split", "3", GOAL),
        ("number", "keep"),
    ]:
        assert needle in formation(*wrong, "--yes", code=2), wrong
    shown = formation(*improve, "--yes")
    assert "Codex" in shown and "smallest change" in shown, shown
    [run] = {r["id"] for r in ask(env, action="runs", project=project)["runs"]} - known
    assert kept(look(run)) == [False, True]
    shown = formation("show", run)
    assert "1  Claude Code" in shown and "2  Codex" in shown and "accepted by" in shown, shown
    assert "return 3 * n" in formation("show", run, "--patch")
    assert "result = n + n" in formation("show", run, "--model", "1", "--patch")
    assert "no such model" in formation("show", run, "--model", "3", code=1)
    assert "Nothing was done" in formation("keep", run, "1", code=2)
    formation("keep", run, "1", "--yes")
    assert kept(look(run)) == [True, False]
    discard(run)
    formation("improve", "--queue", "--race", "claude,codex", "--answers", "claude", GOAL)
    assert "It races Claude Code and Codex" in formation("queue")
    for item in ask(env, action="queue")["items"]:
        ask(env, action="dequeue", item=item["id"])

    # Only the branches asked for were added, and no check outlived its run.
    assert git(source, "status", "--porcelain") == "" and git(source, "rev-parse", "HEAD").strip() == first
    assert git(source, "for-each-ref", "--format=%(refname)").split() == ["refs/heads/formation/race", "refs/heads/main"]
    assert rows("SELECT count(*) FROM spaces") == [(0,)]
    assert not [p for p in (profile / "workbench").iterdir()] if (profile / "workbench").exists() else True
    deadline = time.monotonic() + 5
    while cyc.scopes() - scopes and time.monotonic() < deadline:
        time.sleep(0.1)
    assert cyc.scopes() <= scopes, "a check scope was left behind"
    assert exchange(env, {"action": "queue"})[0] == 0
    print(
        "Synthetic clients raced for one goal: the smaller of two sound changes, the owner's own choice, a model that failed, "
        "nobody passing, tests in the way, one taken out, a stop of all, lost workers, uncertain requests, one request ceiling, "
        "an early end, the queue, a later change, delivery and the same from a terminal passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-race-") as tmp:
        try:
            test(Path(tmp))
        finally:
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
