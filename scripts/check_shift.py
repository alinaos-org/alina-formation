"""Check that Formation can find and do work by itself, within its owner's limits.

Every client is a synthetic script. No model, account or network is used. The
check covers the owner's approval, improvements that stand and ones that are
left out, checks that must go on passing, useless and uncertain replies, each
limit, a stop, lost workers, the queue and delivery as one branch.
"""

import json
import os
import signal
import sqlite3
import sys
import tempfile
import time
from pathlib import Path

import check_cycle as cyc
from check_cycle import CALC, GOOD, ROOT, ask, call, change, criteria, git, refuse, start, wait_for, write
from check_live import CLIENT
from check_parts import ACCEPT, BOTH, QUAD_TEST, REJECT, WHOLE

GOAL = "Find and fix what matters most in this calculator."
IDEAS = {
    "triple": ("calc.triple(n) returns 3 * n.", "The calculator cannot triple a number."),
    "quadruple": ("calc.quadruple(n) returns 4 * n.", "The calculator cannot quadruple a number."),
    "half": ("calc.half(n) returns n / 2.", "The calculator cannot halve a number."),
}
HALF_TEST = cyc.TRIPLE_TEST.replace("Tripling", "Halving").replace("triple", "half").replace("12", "2").replace("(-1), -3", "(-4), -2")
TESTS = {"triple": cyc.TRIPLE_TEST, "quadruple": QUAD_TEST, "half": HALF_TEST}


def survey(*names):
    return {"answer": "survey", "ideas": [dict(zip(("goal", "why"), IDEAS[n])) for n in names]}


def needs(name, *more):
    tests = [write(f"tests/test_{name}.py", TESTS[name])]
    return {"answer": "criteria", "criteria": criteria([("unit", "fails"), *more], tests=tests)}


# One answer for each kind of request. "whole" is a shift's first look, "again"
# any later one, and the rest are named after the function they add.
ANSWERS = {
    "evidence-whole": cyc.EVIDENCE,
    "evidence-again": cyc.EVIDENCE,
    "survey-whole": survey("triple", "quadruple"),
    "survey-again": survey(),
    "change-triple": change(GOOD),
    "change-quadruple": change(BOTH, "Add quadruple"),
    "change-half": change(WHOLE, "Add half"),
    **{f"evidence-{n}": cyc.EVIDENCE for n in TESTS},
    **{f"criteria-{n}": needs(n) for n in TESTS},
    **{f"review-{n}": ACCEPT for n in TESTS},
}


def test(home):
    data = home / "data"
    profile = data / "formation"
    fake = CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}")
    name = """    import re
    ask=json.loads(asked[-1].split("REQUEST\\n")[1])
    piece=re.search(r"calc\\.(\\w+)\\(",ask["goal"].split("\\n")[0])
    later="Done already" in ask["goal"] or "Tried and left out" in ask["goal"]
    file=root/("answer-%s-%s"%(ask["ask"],piece[1] if piece else "again" if later else "whole"))
    once,used=root/(file.name+".once"),root/("%s.%d"%(file.name,os.getpid()))
    if once.exists():once.rename(used)
    if used.exists():return used.read_text()
"""
    for old, new in [
        ("def record(prompt):\n", "asked=[]\ndef record(prompt):\n    asked.append(prompt)\n"),
        ('    file=root/"synthesis"\n', name),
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
    hold = profile / "claude/hold"

    def answers(**changed):
        """The usual answers, with some replaced for one test."""
        for key, answer in {**ANSWERS, **{k.replace("_", "-"): v for k, v in changed.items()}}.items():
            for client in ("codex", "claude"):
                (profile / client / f"answer-{key}").write_text(answer if isinstance(answer, str) else json.dumps(answer))

    def once(key, text):
        (profile / f"claude/answer-{key}.once").write_text(text)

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
    # `small` passes until someone adds a halve that is too long. `style` never passes.
    checks = {
        "unit": ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"],
        "small": ["python3", "-B", "-c", "import sys; sys.exit('half' in open('src/calc.py').read())"],
        "style": ["python3", "-B", "-c", "import sys; sys.exit('no docstrings')"],
    }
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT + "\n# TODO: test a negative number\n")
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    first = git(source, "rev-parse", "HEAD").strip()
    project = ask(env, action="adopt", root=str(source))["project"]
    small = cyc.limits(memory_mib=256, cpus=1)
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [{"name": name, "argv": argv, "limits": small} for name, argv in checks.items()],
    }
    ask(env, action="save_runner", project=project, previous=0, runner=runner)
    scopes = cyc.scopes()

    def policy(most=8, minutes=0, **more):
        return {"shift": {"most": most, "minutes": minutes}, "consults": 60, "rehearse": True, "preapproved": True, **more}

    def begin(**more):
        return ask(env, action="begin", project=project, goal=GOAL, policy=policy(**more))["id"]

    def look(run):
        return ask(env, action="run", run=run)

    def asking(run, rounds=256):
        return dict(
            action="consult",
            run=run,
            step=look(run)["step"],
            advisor={"client": "claude"},
            reviewer={"client": "codex"},
            rounds=rounds,
        )

    def approve(run, parts=None):
        action = dict(action="approve", run=run, step=look(run)["step"], confirmed=True)
        return action if parts is None else {**action, "parts": parts}

    def journal(run):
        return [line["summary"] for line in look(run)["journal"]]

    def rows(sql, *args):
        with sqlite3.connect(profile / "workbench.sqlite3") as db:
            return db.execute(sql, args).fetchall()

    def discard(run):
        ask(env, action="discard", run=run, confirmed=True)
        assert rows("SELECT count(*) FROM runs WHERE id=?1 OR whole=?1", run) == [(0,)]

    def kept(view):
        return [p["goal"] for p in view.get("parts", []) if p["done"]]

    def left(view):
        return {p["goal"]: p["left"] for p in view.get("parts", []) if p.get("left")}

    goals = {name: idea[0] for name, idea in IDEAS.items()}

    # ---- What a shift may be.
    opening = dict(action="begin", project=project, goal=GOAL)
    for needle, bad in [
        ("1 to 24", policy(most=0)),
        ("1 to 24", policy(most=25)),
        ("24 hours", policy(minutes=1441)),
        ("at most 256", policy(consults=257)),
        ("at least 6", policy(consults=5)),
        ("Turn off splitting", policy(parts=2)),
        ("untouched code first", policy(rehearse=False)),
        ("no check named speed", policy(must=["speed"])),
        ("each once", policy(must=["unit", "unit"])),
    ]:
        refuse(env, needle, **opening, policy=bad)
    refuse(env, "at most 64", **opening, policy={"consults": 65})
    assert rows("SELECT count(*) FROM runs") == [(0,)]

    # ---- What it finds waits for the owner, who may change it.
    run = begin(preapproved=False)
    view, _, say = call(env, **asking(run))
    assert view["ask"] == {"ask": "approve", "goal": GOAL, "parts": [goals["triple"], goals["quadruple"]]}, view["ask"]
    assert "found 2 improvements" in say and view["consults"] == 2 == sent(), (say, view["consults"])
    assert view["parts"][0]["why"] == IDEAS["triple"][1] and not kept(view), view["parts"]
    refuse(env, "No model can approve", **asking(run))
    view, _, say = call(env, **approve(run, [goals["quadruple"], goals["triple"]]))
    assert "on improvement 1" in say and view["parts"][1]["why"] == IDEAS["triple"][1], (say, view["parts"])
    ask(env, action="halt", run=run)
    # An owner can also end it there.
    view, _, say = call(env, **approve(run, []))
    assert view["state"] == "unverified" and "nothing worth changing" in say, (say, view["parts"])
    discard(run)

    # ---- By itself: two improvements, a second look that finds nothing, and
    # one branch with a commit for each.
    before = sent()
    run = begin()
    view = look(run)
    assert view["ask"]["ask"] == "evidence" and "looking for improvements" in view["ask"]["goal"], view["ask"]
    view = ask(env, **asking(run, rounds=1))
    assert view["ask"]["ask"] == "survey" and view["ask"]["most"] == 8, view["ask"]
    assert view["ask"]["signs"] == ["tests/test_calc.py:12: # TODO: test a negative number"], view["ask"]["signs"]
    now = {c["name"]: c["now"] for c in view["ask"]["checks"]}
    assert now == {"unit": "passed", "small": "passed", "style": "failed"}, now
    view, _, say = call(env, **asking(run))
    assert view["state"] == "verified" and kept(view) == [goals["triple"], goals["quadruple"]], (say, journal(run))
    assert "It made 2 improvements" in say and "waits for you" in say and "left out" not in say, say
    # Two looks of two requests, and four for each improvement. No review of
    # the whole, because each was reviewed alone and nothing binds them.
    assert view["consults"] == 12 == sent() - before, (view["consults"], sent() - before)
    # Every check that passed has to go on passing. One that failed does not.
    assert {r["check"] for r in view["table"]} == {"unit", "small"}, view["table"]
    child = look(view["parts"][1]["run"])
    assert {r["check"] for r in child["table"]} == {"unit", "small"} and child["policy"]["must"] == ["unit", "small"], child["table"]
    assert child["policy"]["consults"] <= 12 and "shift" not in child["policy"], child["policy"]
    refuse(env, "Deliver the whole", action="deliver", run=child["id"], branch="", confirmed=True)
    # Work begun meanwhile is told what this one holds, as it is not in the
    # project yet.
    other = begin()
    heard = look(other)["ask"]["goal"]
    assert heard.count("Other work on this project") == 1 and all(goals[g] in heard for g in ("triple", "quadruple")), heard
    discard(other)
    there = ask(env, action="deliver", run=run, branch="", confirmed=True)["delivered"]
    log = git(source, "log", "--reverse", "--format=%B", f"{first}..{there['branch']}")
    assert "Improvement 1 of 2: " + goals["triple"] in log and "Why: " + IDEAS["quadruple"][1] in log and "Made 2 improvements" in log, log
    assert git(source, "show", f"{there['branch']}:src/calc.py") == BOTH
    assert git(source, "rev-parse", f"{there['branch']}~2").strip() == first
    assert git(source, "status", "--porcelain") == "" and git(source, "rev-parse", "HEAD").strip() == first
    git(source, "branch", "-D", there["branch"])
    discard(run)

    # ---- The owner can take one out of the finished work and keep the rest.
    # No model is asked, and everything that stays is checked again. Here the
    # second one also rewrites a line of the first.
    twist = BOTH.replace("return 3 * n", "return n * 3")
    answers(change_quadruple=change(twist, "Add quadruple"))
    def drop(run, *numbers):
        return dict(action="leave_out", run=run, numbers=list(numbers), confirmed=True)

    run = begin(preapproved=False)
    refuse(env, "once the work is finished", **drop(run, 1))
    ask(env, **asking(run))
    ask(env, **approve(run))
    view = ask(env, **asking(run))
    before = sent()
    refuse(env, "Confirm", **{**drop(run, 2), "confirmed": False})
    for wrong in ([], [0], [3], [1, 3]):
        refuse(env, "by number", **drop(run, *wrong))
    refuse(env, "Nothing would be left", **drop(run, 1, 2))
    refuse(env, "changes the same lines as improvement 1", **drop(run, 1))
    now = look(run)
    assert "The finished work is as it was." in now["journal"].pop()["summary"], now["journal"]
    view.pop("updated"), now.pop("updated")
    assert now == view, "a refusal changed the finished work"
    view, _, say = call(env, **drop(run, 2))
    assert view["state"] == "verified" and kept(view) == [goals["triple"]], (say, journal(run))
    assert left(view) == {goals["quadruple"]: "You left it out of the finished work."} and "left out 1" in say, (say, left(view))
    assert view["table"][0]["after"] == "passed" and sent() == before, "a model was asked"
    there = ask(env, action="deliver", run=run, branch="formation/fewer", confirmed=True)["delivered"]
    assert git(source, "show", f"{there['branch']}:src/calc.py") == GOOD
    assert "test_quadruple" not in git(source, "ls-tree", "-r", "--name-only", there["branch"])
    refuse(env, "already on a branch", **drop(run, 1))
    git(source, "branch", "-D", there["branch"])
    discard(run)

    # Two that only stand beside each other in one file can be separated.
    answers()
    run = begin()
    ask(env, **asking(run))
    view, _, say = call(env, **drop(run, 1))
    assert kept(view) == [goals["quadruple"]] and "left out 1" in say, (say, journal(run))
    there = ask(env, action="deliver", run=run, branch="formation/second", confirmed=True)["delivered"]
    assert git(source, "show", f"{there['branch']}:src/calc.py") == CALC + BOTH.removeprefix(GOOD)
    assert git(source, "log", "--format=%an", f"{first}..{there['branch']}").count("\n") == 1
    git(source, "branch", "-D", there["branch"])
    discard(run)

    # One that others need cannot go: they fail without it, and the finished
    # work comes back. A lost worker does not get in the way.
    uses = cyc.TRIPLE_TEST.replace("import calc", "import more").replace("Tripling", "Quadrupling")
    uses = uses.replace("calc.triple", "more.quadruple").replace("test_triple", "test_quadruple").replace("12", "16").replace("-3", "-4")
    needed = {"answer": "criteria", "criteria": criteria([("unit", "fails")], tests=[write("tests/test_quadruple.py", uses)])}
    more = "import calc\n\n\ndef quadruple(n):\n    return calc.triple(n) + n\n"
    other = "def half(n):\n    return n / 2\n"
    halves = {"answer": "criteria", "criteria": criteria([("unit", "fails")], tests=[write("tests/test_half.py", HALF_TEST.replace("calc", "other"))])}
    answers(
        survey_whole=survey("triple", "quadruple", "half"),
        criteria_quadruple=needed,
        change_quadruple=change(more, "Add quadruple", "src/more.py"),
        criteria_half=halves,
        change_half=change(other, "Add half", "src/other.py"),
    )
    run = begin()
    view = ask(env, **asking(run))
    assert len(kept(view)) == 3, journal(run)
    before = sent()
    refuse(env, "1 check does not pass without it, so nothing was left out", **drop(run, 1))
    view = look(run)
    assert view["state"] == "verified" and len(kept(view)) == 3 and not left(view), view["parts"]
    lost = start(env, **drop(run, 1, 2))
    wait_for(lambda: "The owner left out" in journal(run)[-1] or look(run)["stage"] != "prepare", "the improvements to be left out")
    lost.kill()
    lost.wait()
    if look(run)["state"] == "working":
        ask(env, action="resume", run=run)
    view = look(run)
    assert view["state"] == "verified" and kept(view) == [goals["half"]] and sent() == before, journal(run)
    there = ask(env, action="deliver", run=run, branch="formation/half", confirmed=True)["delivered"]
    names = git(source, "ls-tree", "-r", "--name-only", there["branch"]).split()
    assert "src/other.py" in names and "src/more.py" not in names and "tests/test_triple.py" not in names, names
    git(source, "branch", "-D", there["branch"])
    discard(run)
    answers()

    # ---- One that breaks a check that worked is left out, as is one the
    # reviewer rejects. The others stand, and a later look knows about both.
    answers(survey_whole=survey("half", "triple"), survey_again=survey("quadruple", "half"), review_quadruple=REJECT)
    run = begin(attempts=1)
    while not ((view := ask(env, **asking(run, rounds=1))).get("parts") and view["ask"]["ask"] == "evidence"):
        assert view["state"] == "waiting", journal(run)
    seen = view["ask"]["goal"]
    done, tried = seen.index("Done already:"), seen.index("Tried and left out")
    assert done < seen.index(goals["triple"]) < tried < seen.index(goals["half"]), seen
    assert "prefer others: src/calc.py, tests/test_calc.py" in seen, seen
    view, _, say = call(env, **asking(run))
    assert view["state"] == "verified" and kept(view) == [goals["triple"]], journal(run)
    assert left(view) == {goals["half"]: "Its checks did not pass.", goals["quadruple"]: "The reviewer rejected it."}, left(view)
    assert "made 1 improvement and left out 2" in say and len(view["parts"]) == 3, (say, view["parts"])
    half = ask(env, action="evidence", run=view["parts"][0]["run"])["bundle"]["attempts"][0]
    assert {r["check"]: r["after"] for r in half["table"]} == {"unit": "passed", "small": "failed"}, half["table"]
    there = ask(env, action="deliver", run=run, branch="formation/kept", confirmed=True)["delivered"]
    assert git(source, "show", f"{there['branch']}:src/calc.py") == GOOD
    git(source, "branch", "-D", there["branch"])
    discard(run)

    # ---- Nothing to do is an answer, and nothing that stood is one too.
    answers(survey_whole=survey())
    run = begin()
    view, _, say = call(env, **asking(run))
    assert view["state"] == "unverified" and "nothing worth changing" in say and view["consults"] == 2, say
    refuse(env, "Only a verified change", action="deliver", run=run, branch="", confirmed=True)
    discard(run)
    answers(survey_whole=survey("half"))
    run = begin(attempts=1)
    view, _, say = call(env, **asking(run))
    assert view["state"] == "unverified" and "tried 1 improvement and kept none" in say, say
    discard(run)

    # ---- A whole reply that is no use is asked for once more. A second one
    # costs that improvement, never the shift.
    answers(review_triple=ACCEPT)
    once("change-triple", "Here is my idea.")
    run = begin()
    view = ask(env, **asking(run))
    assert kept(view) == [goals["triple"], goals["quadruple"]] and view["consults"] == 13, (view["consults"], journal(run))
    discard(run)
    answers(criteria_triple="I would rather talk about it.")
    run = begin()
    view = ask(env, **asking(run))
    assert view["state"] == "verified" and kept(view) == [goals["quadruple"]], journal(run)
    assert left(view) == {goals["triple"]: "No usable answer came back for it."}, left(view)
    discard(run)
    # Looking closer, it may find no fault. It says so once and that is kept.
    answers(criteria_triple={"answer": "decline", "reason": "It triples already."})
    run = begin()
    view = ask(env, **asking(run))
    assert view["state"] == "verified" and kept(view) == [goals["quadruple"]], journal(run)
    assert left(view) == {goals["triple"]: "Looking closer, the model declined it. It triples already."}, left(view)
    discard(run)
    answers(survey_again="nothing")
    run = begin()
    view = ask(env, **asking(run))
    assert view["state"] == "verified" and len(kept(view)) == 2 and view["consults"] == 13, journal(run)
    discard(run)

    # ---- A request whose outcome is not known waits for the owner.
    answers()
    run = begin()
    ask(env, **asking(run, rounds=2))
    hold.touch()
    worker = start(env, **asking(run))
    wait_for(lambda: look(run).get("asking"), "a request to lose")
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    hold.unlink()
    wait_for(lambda: not look(run).get("asking"), "the lost request")
    count = sent()
    view, _, say = call(env, action="resume", run=run)
    assert view["unconfirmed"] == "Claude Code" and "not known" in say and sent() == count, say
    # ---- A stop is a stop, and the time it lasted is not time it worked.
    ask(env, action="halt", run=run)
    assert look(run)["state"] == look(run)["current"]["state"] == "stopped"
    rows("UPDATE runs SET updated=updated-7200 WHERE id=?", run)
    [(began,)] = rows("SELECT json_extract(memo,'$.began') FROM runs WHERE id=?", run)
    ask(env, action="resume", run=run)
    [(later,)] = rows("SELECT json_extract(memo,'$.began') FROM runs WHERE id=?", run)
    assert later - began >= 7200, (began, later)
    assert kept(ask(env, **asking(run))) == [goals["triple"], goals["quadruple"]]
    discard(run)

    # ---- Each limit ends it with what is done. The number of improvements:
    run = begin(most=1)
    view = ask(env, **asking(run))
    assert view["state"] == "verified" and kept(view) == [goals["triple"]] and view["consults"] == 6, (view["consults"], journal(run))
    discard(run)
    # The requests. Nothing starts that could not be finished.
    answers()
    run = begin(consults=11)
    view = ask(env, **asking(run))
    assert view["state"] == "verified" and kept(view) == [goals["triple"], goals["quadruple"]] and view["consults"] == 10, journal(run)
    discard(run)
    once("review-triple", "maybe")
    run = begin(consults=10, attempts=3)
    (profile / "codex/answer-review-triple").write_text(json.dumps(REJECT))
    view = ask(env, **asking(run))
    assert view["consults"] <= 10 and view["state"] == "unverified", journal(run)
    assert "requests" in " ".join(left(view).values()), left(view)
    discard(run)
    # The time.
    answers()
    run = begin(minutes=60)
    view = ask(env, **asking(run, rounds=6))
    assert kept(view) == [goals["triple"]] and view["current"]["goal"] == goals["quadruple"], view["parts"]
    rows("UPDATE runs SET memo=json_set(memo,'$.began',json_extract(memo,'$.began')-3600) WHERE id=?", run)
    view = ask(env, **asking(run))
    assert view["state"] == "verified" and len(kept(view)) == 2 and view["consults"] == 10, "one in progress is finished, and no new look"
    discard(run)
    run = begin(minutes=60)
    ask(env, **asking(run, rounds=1))
    rows("UPDATE runs SET memo=json_set(memo,'$.began',json_extract(memo,'$.began')-3600) WHERE id=?", run)
    view = ask(env, **asking(run))
    assert view["state"] == "unverified" and set(left(view).values()) == {"Not started. The time you set is over."}, left(view)
    discard(run)

    # ---- An ordinary run can name checks that must pass too.
    def single(*must):
        run = ask(env, action="begin", project=project, goal=goals["half"], policy={"must": list(must), "attempts": 1, "rehearse": True})["id"]
        return ask(env, **asking(run, rounds=64))

    view = single()
    assert view["state"] == "verified" and "small" in {a["check"] for a in view["beside"]}, view
    discard(view["id"])
    view = single("small")
    assert view["state"] == "unverified" and [r["check"] for r in view["table"]] == ["unit", "small"], view["table"]
    discard(view["id"])

    # ---- The queue does one from start to end with nobody there.
    queued = dict(
        action="enqueue",
        project=project,
        goal=GOAL,
        advisor={"client": "claude"},
        reviewer={"client": "codex"},
    )
    refuse(env, "no check named speed", **queued, policy=policy(must=["speed"]))
    ask(env, **queued, policy=policy())
    [item] = cyc.finish(start(env, action="work_queue"), seconds=120)[0]["items"]
    assert item["outcome"] == "verified" and len(kept(look(item["run"]))) == 2, item
    discard(item["run"])

    # ---- Recorded replies carry one too, and a worker killed again and again
    # loses nothing and repeats nothing.
    say_as = lambda *replies: [{"by": f"script: {by}", "answer": answer} for by, answer in replies]
    piece = lambda n: say_as(
        ("scout", cyc.EVIDENCE), ("planner", needs(n)), ("builder", ANSWERS[f"change-{n}"]), ("reviewer", ACCEPT)
    )
    looks = (("scout", cyc.EVIDENCE), ("planner", survey("triple", "quadruple")), ("scout", cyc.EVIDENCE), ("planner", survey()))
    script = {"schema": "formation.script/1", "replies": say_as(*looks), "parts": [piece("triple"), piece("quadruple")]}
    count = sent()
    begun = start(env, **opening, policy=policy(), script=script)
    wait_for(lambda: rows("SELECT count(*) FROM runs WHERE whole IS NULL") == [(1,)], "the run to open")
    [(run,)] = rows("SELECT id FROM runs WHERE whole IS NULL")
    kills = 0
    for pause in (0.1, 0.25, 0.4, 0.55, 0.7, 0.85, 1.0):
        time.sleep(pause)
        if begun.poll() is not None:
            break
        begun.send_signal(signal.SIGKILL)
        begun.wait()
        kills += 1
        begun = start(env, action="resume", run=run)
    if begun.wait(timeout=90):
        ask(env, action="resume", run=run)
    view = look(run)
    assert view["state"] == "verified" and view["simulated"] and kills >= 3 and sent() == count, (kills, journal(run))
    assert rows("SELECT part,count(*) FROM runs WHERE whole=? GROUP BY part", run) == [(1, 1), (2, 1)]
    there = ask(env, action="deliver", run=run, branch="formation/lost", confirmed=True)["delivered"]
    assert git(source, "show", f"{there['branch']}:src/calc.py") == BOTH
    discard(run)

    assert git(source, "status", "--porcelain") == "" and git(source, "rev-parse", "HEAD").strip() == first
    assert rows("SELECT count(*) FROM spaces") == [(0,)]
    deadline = time.monotonic() + 5
    while cyc.scopes() - scopes and time.monotonic() < deadline:
        time.sleep(0.1)
    assert cyc.scopes() <= scopes, "a check scope was left behind"
    print(
        "Synthetic clients found and did work by themselves: approval, two looks, improvements that stood and ones left out, "
        "checks that must pass, one taken out of finished work, useless and uncertain replies, each limit, a stop, lost workers, the queue and one branch passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-shift-") as tmp:
        try:
            test(Path(tmp))
        finally:
            for worker in cyc.STARTED:
                if worker.poll() is None:
                    worker.kill()
