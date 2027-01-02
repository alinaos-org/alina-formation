"""Check that a larger goal is done as several runs, each on top of the last.

Every client is a synthetic script. No model, account or network is used. The
check covers the owner's approval, what one part may not do to another, a part
that fails, a stop, a lost worker, one shared request ceiling, a review that
rejects the whole, the queue and delivery as one commit for each part.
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
from check_cycle import CALC, GOOD, ROOT, ask, call, change, criteria, exchange, git, refuse, start, wait_for, write
from check_live import CLIENT

GOAL = "Give the calculator triple and quadruple functions."
PARTS = ["calc.triple(n) returns 3 * n.", "calc.quadruple(n) returns 4 * n."]
QUAD_TEST = cyc.TRIPLE_TEST.replace("Tripling", "Quadrupling").replace("triple", "quadruple").replace("12", "16").replace("-3", "-4")
BOTH = GOOD + "\n\ndef quadruple(n):\n    return 4 * n\n"
WHOLE = BOTH + "\n\ndef half(n):\n    return n / 2\n"


def needs(name, test):
    return {
        "answer": "criteria",
        "criteria": criteria([("unit", "fails"), ("syntax", "passes")], tests=[write(f"tests/test_{name}.py", test)]),
    }


ACCEPT = {"answer": "review", "verdict": "accept", "findings": ["It meets the criteria."]}
REJECT = {"answer": "review", "verdict": "reject", "findings": ["The calculator still has no half function."]}
SPLIT = {"answer": "split", "parts": PARTS}
# One answer for each kind of request, by the part that asks. 0 is the whole.
ANSWERS = {
    "evidence-0": cyc.EVIDENCE,
    "split-0": SPLIT,
    "review-0": ACCEPT,
    "change-0": change(WHOLE, "Add half"),
    "evidence-1": cyc.EVIDENCE,
    "criteria-1": needs("triple", cyc.TRIPLE_TEST),
    "change-1": change(GOOD),
    "review-1": ACCEPT,
    "evidence-2": cyc.EVIDENCE,
    "criteria-2": needs("quadruple", QUAD_TEST),
    "change-2": change(BOTH, "Add quadruple"),
    "review-2": ACCEPT,
}


def test(home):
    data = home / "data"
    profile = data / "formation"
    fake = CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}")
    name = """    import re
    ask=json.loads(asked[-1].split("REQUEST\\n")[1])
    part=re.search(r"This is part (\\d)",ask["goal"])
    file=root/("answer-%s-%s"%(ask["ask"],part[1] if part else 0))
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
                (profile / client / f"answer-{key}").write_text(json.dumps(answer))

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
        policy = {"parts": 4, "consults": 30, "rehearse": True, **policy}
        return ask(env, action="begin", project=project, goal=GOAL, policy=policy)

    def look(run):
        return ask(env, action="run", run=run)

    def asking(run, **more):
        view = look(run)
        return dict(
            action="consult",
            run=run,
            step=view["step"],
            advisor={"client": "claude"},
            reviewer={"client": "codex"},
            rounds=64,
            **more,
        )

    def approve(run, parts=None, **more):
        action = dict(action="approve", run=run, step=look(run)["step"], confirmed=True, **more)
        return action if parts is None else {**action, "parts": parts}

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

    refuse(env, "at most 8 parts", action="begin", project=project, goal=GOAL, policy={"parts": 9})

    # ---- The parts are proposed, and nothing starts before the owner agrees.
    run = begin()["id"]
    view, _, say = call(env, **asking(run))
    assert view["state"] == "waiting" and view["ask"] == {"ask": "approve", "goal": GOAL, "parts": PARTS}, view
    assert "proposes 2 parts" in say and view["consults"] == 2 and sent() == 2, (say, view["consults"])
    assert [p["goal"] for p in view["parts"]] == PARTS and not any(p["done"] for p in view["parts"]), view["parts"]
    refuse(env, "No model can approve", **asking(run))
    answer = {"step": view["step"], "by": "someone", "answer": SPLIT}
    refuse(env, "does not answer", action="reply", run=run, reply=answer)
    refuse(env, "Confirm the parts", **{**approve(run), "confirmed": False})
    refuse(env, "no longer waiting", **{**approve(run), "step": view["step"] - 1})
    refuse(env, "at least one part", **approve(run, []))
    refuse(env, "more parts", **approve(run, [f"Part {n}." for n in range(9)]))
    refuse(env, "each part once", **approve(run, ["Same.", "Same."]))
    refuse(env, "400 characters", **approve(run, ["Two\nlines."]))
    assert rows("SELECT count(*) FROM runs") == [(1,)] and sent() == 2

    # ---- Approved, each part is one run, and the whole is checked once more.
    view, _, say = call(env, **approve(run))
    assert view["state"] == "waiting" and "on part 1 of 2" in say, say
    part = view["current"]
    assert part["whole"] == run and view["ask"]["run"] == part["id"] and part["goal"] == PARTS[0], view["ask"]
    assert "This is part 1 of 2" in part["ask"]["goal"] and PARTS[1] in part["ask"]["goal"], part["ask"]["goal"]
    refuse(env, "larger goal", action="discard", run=part["id"], confirmed=True)
    view, stages, say = call(env, **asking(run))
    assert view["state"] == "verified" and "is verified" in say, (say, journal(run))
    assert [p["done"] for p in view["parts"]] == [True, True] and "current" not in view, view["parts"]
    # Two for the split, four for each part and one review of the whole.
    assert view["consults"] == 11 == sent(), (view["consults"], sent())
    # Each of them carries the project's rules, also in a run inside this one.
    asked = [profile / c / "requests" for c in ("claude", "codex")]
    asked = [json.loads(line) for p in asked if p.exists() for line in p.read_text().splitlines()]
    assert len(asked) == 11 and all("OWNER'S RULES\n" in a and '"Use plain names.\\n"' in a for a in asked), asked
    assert any("Model request 11 of 30." in line for line in journal(run)), "the last request must count every part"
    listed = ask(env, action="runs", project=project)["runs"]
    assert [r["id"] for r in listed] == [run], "a part is not a run of its own in the list"
    second = look(view["parts"][1]["run"])
    # The second part starts from the first one, and leaves its test alone.
    assert "tests/test_triple.py" in second["policy"]["deny"], second["policy"]
    assert not any("On the untouched code" in line for line in journal(second["id"])), "a known result was measured again"
    bundle = evidence(run)
    assert {f["path"] for f in bundle["files"]} == {"src/calc.py", "tests/test_triple.py", "tests/test_quadruple.py"}
    assert {r["check"]: (r["before"], r["after"]) for r in bundle["table"]} == {n: ("passed", "passed") for n in checks}
    assert {f["path"] for f in evidence(second["id"])["files"]} == {"src/calc.py", "tests/test_quadruple.py"}

    # ---- Delivered as one branch with a commit for each part.
    refuse(env, "Deliver the whole", action="deliver", run=second["id"], branch="", confirmed=True)
    assert git(source, "branch", "--list", "formation/*") == ""
    there = ask(env, action="deliver", run=run, branch="", confirmed=True)["delivered"]
    again = ask(env, action="deliver", run=run, branch="", confirmed=True)["delivered"]
    assert there == again, again
    log = git(source, "log", "--reverse", "--format=%s", f"{first}..{there['branch']}").splitlines()
    assert log == ["Add triple", "Add quadruple"], log
    assert git(source, "show", f"{there['branch']}~1:src/calc.py") == GOOD
    assert git(source, "show", f"{there['branch']}:src/calc.py") == BOTH
    assert git(source, "rev-parse", f"{there['branch']}~2").strip() == first
    assert git(source, "status", "--porcelain") == "" and git(source, "rev-parse", "HEAD").strip() == first
    git(source, "fsck", "--strict")
    discard(run)
    git(source, "branch", "-D", there["branch"])

    # ---- A part cannot rewrite an earlier part's test, and one that fails
    # stops the whole there. The owner tries again, or ends with what is done.
    answers(change_2=change(cyc.WEAK_TEST, "Relax the test", "tests/test_triple.py"))
    run = begin(attempts=1, preapproved=True)["id"]
    view, _, say = call(env, **asking(run))
    assert view["state"] == "stopped" and [p["done"] for p in view["parts"]] == [True, False], (say, view["parts"])
    failed = view["parts"][1]["failed"]
    assert len(failed) == 1 and "policy closes" in evidence(failed[0])["attempts"][0]["reason"], failed
    assert "in advance" in " ".join(journal(run)) and "ended without a verified change" in journal(run)[-1]
    refuse(env, "parts that are left", **approve(run))
    view = ask(env, action="resume", run=run)
    retry = view["current"]
    assert view["state"] == "waiting" and retry["id"] != failed[0], view["parts"]
    assert "An earlier run of this part did not stand" in retry["ask"]["goal"], retry["ask"]["goal"]
    ask(env, action="halt", run=run)
    assert look(run)["state"] == "stopped" and look(retry["id"])["state"] == "stopped"
    before = look(run)["consults"]
    view = ask(env, **approve(run, []))
    assert look(retry["id"])["state"] == "unverified" and len(view["parts"]) == 1, view["parts"]
    assert view["state"] == "waiting" and view["ask"]["ask"] == "review", view["ask"]["ask"]
    assert not any("result" in key for row in view["ask"]["results"] for key in row), view["ask"]["results"]
    refuse(env, "cannot review its own", **{**asking(run), "reviewer": {"client": "claude"}})
    view = ask(env, **asking(run))
    assert view["state"] == "verified" and view["consults"] == before + 1, view["state"]
    discard(run)

    # ---- A stop reaches the part's request, and says so only once it ended.
    answers()
    run = begin(preapproved=True)["id"]
    call(env, **{**asking(run), "rounds": 2})
    hold.touch()
    worker = start(env, **asking(run))
    wait_for(lambda: look(run).get("asking"), "a request from the part")
    view = look(run)
    assert view["active"] or view["asking"] == "Claude Code", view["asking"]
    view, _, say = call(env, action="halt", run=run)
    assert view["halting"] or view["state"] == "stopped", say
    cyc.finish(worker)
    view = look(run)
    assert view["state"] == view["current"]["state"] == "stopped" and not view["halting"], (view["state"], view["current"]["state"])
    hold.unlink()

    # ---- A worker lost with a request in flight is reported, never resent.
    ask(env, action="resume", run=run)
    hold.touch()
    worker = start(env, **asking(run))
    wait_for(lambda: look(run).get("asking"), "a request to lose")
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    hold.unlink()
    wait_for(lambda: not look(run).get("asking"), "the lost request")
    count = sent()
    view, _, say = call(env, action="resume", run=run)
    assert view["state"] == "waiting" and view["unconfirmed"] == "Claude Code" and "not known" in say, say
    assert sent() == count, "an uncertain request was sent again"
    view = ask(env, **asking(run))
    assert view["state"] == "verified", journal(run)
    discard(run)

    # ---- One ceiling covers every part.
    run = begin(preapproved=True, consults=7)["id"]
    before = sent()
    view = ask(env, **asking(run))
    assert view["state"] == "waiting" and view["consults"] == 6 == sent() - before, view["consults"]
    # What is left is kept for the review of the whole. The owner can answer.
    part = view["current"]
    assert part["policy"]["consults"] == part["consults"], part["policy"]
    refuse(env, "allows no model requests" if not part["consults"] else "has used its", **asking(run))
    raised = dict(action="allow", run=run, consults=20, confirmed=True)
    refuse(env, "Confirm the new ceiling", **{**raised, "confirmed": False})
    refuse(env, "higher ceiling", **{**raised, "consults": 7})
    refuse(env, "at most 64", **{**raised, "consults": 65})
    refuse(env, "ceiling of the whole", **{**raised, "run": part["id"]})
    assert ask(env, **raised)["policy"]["consults"] == 20 and sent() == before + 6
    view = ask(env, **asking(run))
    assert view["state"] == "verified" and view["consults"] == 11 == sent() - before, view["consults"]
    refuse(env, "has finished", **{**raised, "consults": 30})
    discard(run)

    # ---- The whole is judged against the whole goal, and corrected as one.
    answers(review_0=REJECT)
    run = begin(preapproved=True, attempts=2)["id"]
    view = ask(env, **{**asking(run), "rounds": 11})
    assert view["state"] == "waiting" and view["ask"]["ask"] == "change" and view["ask"]["attempt"] == 2, view["ask"]["ask"]
    assert BOTH in [e["text"] for e in view["ask"]["evidence"]], "the correction must see the joined files"
    answers()
    view = ask(env, **asking(run))
    assert view["state"] == "verified", journal(run)
    there = ask(env, action="deliver", run=run, branch="formation/whole", confirmed=True)["delivered"]
    log = git(source, "log", "--reverse", "--format=%s", f"{first}..{there['branch']}").splitlines()
    assert log == ["Add triple", "Add quadruple", "Add half"], log
    discard(run)

    # ---- The queue waits for the approval, then goes on by itself.
    ask(
        env,
        action="enqueue",
        project=project,
        goal=GOAL,
        policy={"parts": 4, "consults": 30},
        advisor={"client": "claude"},
        reviewer={"client": "codex"},
    )
    view = cyc.finish(start(env, action="work_queue"), seconds=90)[0]
    [item] = view["items"]
    assert item["state"] == "done" and "approval" in item["note"], item
    ask(env, **approve(item["run"]))
    [item] = ask(env, action="queue")["items"]
    assert item["state"] == "queued" and "approved parts" in item["note"], item
    [item] = cyc.finish(start(env, action="work_queue"), seconds=90)[0]["items"]
    assert item["outcome"] == "verified", item
    discard(item["run"])

    # ---- Recorded replies can carry a split goal, and say so.
    say_as = lambda *replies: [{"by": f"script: {by}", "answer": answer} for by, answer in replies]
    part = lambda n: say_as(
        ("scout", ANSWERS[f"evidence-{n}"]),
        ("planner", ANSWERS[f"criteria-{n}"]),
        ("builder", ANSWERS[f"change-{n}"]),
        ("reviewer", ACCEPT),
    )
    script = {
        "schema": "formation.script/1",
        "replies": say_as(("scout", cyc.EVIDENCE), ("planner", SPLIT), ("reviewer", ACCEPT)),
        "parts": [part(1), part(2)],
    }
    before = sent()
    view = ask(env, action="begin", project=project, goal=GOAL, policy={"parts": 2}, script=script)
    assert view["ask"]["ask"] == "approve" and view["simulated"], view["ask"]
    view, _, say = call(env, **approve(view["id"]))
    assert view["state"] == "verified" and "simulated" in say and sent() == before, (say, journal(view["id"]))
    discard(view["id"])

    # ---- A worker killed again and again loses nothing and repeats nothing.
    policy = {"parts": 2, "preapproved": True}
    begun = start(env, action="begin", project=project, goal=GOAL, policy=policy, script=script)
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
    assert view["state"] == "verified" and kills >= 3, (kills, journal(run))
    assert rows("SELECT part,count(*) FROM runs WHERE whole=? GROUP BY part", run) == [(1, 1), (2, 1)]
    assert rows("SELECT count(*) FROM marks WHERE space=?", view["space"]) == [(2,)]
    there = ask(env, action="deliver", run=run, branch="formation/lost", confirmed=True)["delivered"]
    assert git(source, "show", f"{there['branch']}:src/calc.py") == BOTH
    discard(run)

    # ---- A check that already failed and no part has to pass. Each part is
    # compared with the code it started from, and the whole with the original.
    names = "import re,sys; f=re.findall(r'def (\\w+)',open('src/calc.py').read()); print('\\n'.join(n+' has no docstring' for n in f)); sys.exit(bool(f))"
    style = {"name": "style", "argv": ["python3", "-B", "-c", names], "limits": small}
    ask(env, action="save_runner", project=project, previous=1, runner={**runner, "checks": [*runner["checks"], style]})
    view = ask(env, action="begin", project=project, goal=GOAL, policy={**policy, "rehearse": True}, script=script)
    assert view["state"] == "verified", journal(view["id"])
    new = [look(p["run"])["beside"][0]["added"] for p in view["parts"]] + [view["beside"][0]["added"]]
    triple, quadruple = "triple has no docstring", "quadruple has no docstring"
    assert new == [[triple], [quadruple], [triple, quadruple]], new
    assert [r["check"] for r in view["table"]] == ["unit", "syntax"], view["table"]
    discard(view["id"])

    # Only the branches asked for were added, and no check outlived its run.
    assert git(source, "status", "--porcelain") == "" and git(source, "rev-parse", "HEAD").strip() == first
    assert git(source, "for-each-ref", "--format=%(refname)").split() == ["refs/heads/formation/lost", "refs/heads/formation/whole", "refs/heads/main"]
    assert rows("SELECT count(*) FROM spaces") == [(0,)]
    assert not [p for p in (profile / "workbench").iterdir()] if (profile / "workbench").exists() else True
    deadline = time.monotonic() + 5
    while cyc.scopes() - scopes and time.monotonic() < deadline:
        time.sleep(0.1)
    assert cyc.scopes() <= scopes, "a check scope was left behind"
    assert exchange(env, {"action": "queue"})[0] == 0
    print(
        "Synthetic clients did a larger goal in parts: approval, one run for each part, closed tests, a failed part, an early end, "
        "a stop, a lost worker, one request ceiling, a rejected whole and its correction, the queue, recorded replies and "
        "one commit for each part passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-parts-") as tmp:
        try:
            test(Path(tmp))
        finally:
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
