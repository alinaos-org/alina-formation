"""Check that a finished result can follow a project that has moved on.

Every repository, profile and reply here is synthetic. No model, account or
network is used. The same change is made again on the newer commit and its
checks run there. The check covers a clean move, a change that comes out
different, the same place on both sides, a check that then fails, a change the
project already holds, results in parts, a chain, and a lost worker.
"""

import os
import signal
import sqlite3
import tempfile
import time
from pathlib import Path

import check_cycle as cyc
import check_revise as rev
from check_cycle import CALC, GOAL, GOOD, ROOT, TRIPLE_TEST, ask, change, git, refuse, start, wait_for, write
from check_revise import ACCEPT, FIRST, NOTE, STRICT, STRICT_TEST, needs, replies

MOVED = "still at the commit"


def test(home):
    data = home / "data"
    env = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": "/nonexistent"}
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    first = git(source, "rev-parse", "HEAD").strip()
    project = ask(env, action="adopt", root=str(source))["project"]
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
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [{"name": name, "argv": argv, "limits": small} for name, argv in checks.items()],
    }
    ask(env, action="save_runner", project=project, previous=0, runner=runner)
    scopes = cyc.scopes()

    def look(run):
        return ask(env, action="run", run=run)

    def bundle(run):
        return ask(env, action="evidence", run=run)["bundle"]

    def journal(run):
        return [line["summary"] for line in look(run)["journal"]]

    def rows(sql, *args):
        with sqlite3.connect(data / "formation/workbench.sqlite3") as db:
            return db.execute(sql, args).fetchall()

    def begin(script=FIRST, **policy):
        view = ask(env, action="begin", project=project, goal=GOAL, policy=policy, script=script)
        assert view["state"] == "verified", journal(view["id"])
        return view["id"]

    def refresh(run, **more):
        return ask(env, action="refresh", run=run, **more)

    def drop(*runs):
        for run in runs:
            ask(env, action="discard", run=run, confirmed=True)

    def move(files, message="Move on"):
        for path, text in files.items():
            (source / path).write_text(text)
        git(source, "add", "-A")
        git(source, "commit", "-q", "-m", message)
        return git(source, "rev-parse", "HEAD").strip()

    def back():
        git(source, "reset", "-q", "--hard", first)
        git(source, "clean", "-fdq")

    # ---- Only a finished result, and only once the project has moved.
    waiting = ask(env, action="begin", project=project, goal=GOAL)["id"]
    refuse(env, "Only a verified change", action="refresh", run=waiting)
    drop(waiting)
    one = begin(attempts=2)
    refuse(env, MOVED, action="refresh", run=one)
    refuse(env, "no longer exists", action="refresh", run="0" * 32)
    refuse(env, "Only doing it again", action="refresh", run=one, script=FIRST)
    assert rows("SELECT count(*) FROM runs") == [(1,)] == rows("SELECT count(*) FROM spaces")

    # ---- The same change on the newer commit. Its checks run there first
    # without it and then with it, and nobody is asked.
    before = (look(one), bundle(one))
    newer = move({"README.md": "A calculator.\n", "src/other.py": "ONE = 1\n"})
    two = refresh(one)
    assert two["state"] == "verified" and two["goal"] == GOAL and not two["consults"], journal(two["id"])
    assert two["revises"]["run"] == one and two["revises"]["how"] == "move" and not two["revises"]["goals"], two["revises"]
    lines = journal(two["id"])
    assert any("line for line" in line for line in lines), lines
    assert any("Made the finished change again" in line for line in lines), lines
    after = bundle(two["id"])
    assert after["base"] == newer and not after["moved"] and before[1]["moved"] is False
    assert after["patch"] == before[1]["patch"] and not after.get("exchanges") and not after.get("authors")
    assert [o["by"] for o in after["opinions"]] == ["script: reviewer"], after["opinions"]
    assert {r["check"]: (r["before"], r["after"]) for r in after["table"]} == {"unit": ("passed", "passed"), "syntax": ("passed", "passed")}
    assert look(one)["state"] == "verified" and bundle(one)["patch_sha256"] == before[1]["patch_sha256"]
    there = ask(env, action="deliver", run=two["id"], branch="fresh", confirmed=True)["delivered"]
    assert git(source, "rev-parse", "fresh~1").strip() == newer
    message = git(source, "log", "-1", "--format=%B", "fresh")
    assert message.startswith("Add triple") and one in message and two["id"] in message, message

    # ---- What the project already holds is not brought over again.
    assert bundle(two["id"])["moved"] is False and bundle(one)["moved"] is True
    git(source, "merge", "-q", "--ff-only", "fresh")
    assert bundle(two["id"])["moved"] is False, "a merged result still counts as behind"
    refuse(env, "already holds this change", action="refresh", run=one)
    refuse(env, "already holds this change", action="refresh", run=two["id"])
    assert rows("SELECT count(*) FROM spaces") == [(2,)] and there
    git(source, "branch", "-D", "fresh")
    drop(two["id"])
    back()

    # ---- The project changed right beside it. Git joins the two, but the
    # change no longer reads the same, so the reviewer is asked again.
    move({"src/calc.py": CALC.replace("(n):", "(n):  # kept", 1)})
    three = refresh(one)
    assert three["state"] == "waiting" and three["ask"]["ask"] == "review", journal(three["id"])
    assert "# kept" in three["ask"]["patch"], three["ask"]["patch"]
    done = ask(env, action="reply", run=three["id"], reply={"step": three["step"], "by": "someone else", "answer": ACCEPT})
    assert done["state"] == "verified", journal(three["id"])
    # The proposer of the first change still may not review it.
    drop(three["id"])
    four = refresh(one)
    refuse(env, "", action="reply", run=four["id"], reply={"step": four["step"], "by": "script: builder", "answer": ACCEPT})
    drop(four["id"])
    back()

    # ---- Both added something at the same place. Nothing is kept of the try, and a
    # model may do it again with the earlier change in front of it.
    move({"src/calc.py": CALC + "\n\ndef half(n):\n    return n / 2\n"})
    refuse(env, "the same place in src/calc.py", action="refresh", run=one)
    refuse(env, "Have it done again", action="refresh", run=one)
    assert rows("SELECT count(*) FROM runs") == [(1,)] == rows("SELECT count(*) FROM spaces")
    opened = refresh(one, redo=True)
    said = opened["ask"]["goal"]
    assert opened["state"] == "waiting" and said.startswith(GOAL) and "+    return 3 * n" in said, said
    assert "older commit" in said and opened["revises"]["how"] == "redo", said
    drop(opened["id"])
    five = refresh(one, redo=True, script=FIRST)
    assert five["state"] == "verified", journal(five["id"])
    assert bundle(five["id"])["base"] == git(source, "rev-parse", "HEAD").strip()
    drop(five["id"])
    back()

    # ---- It fits, and a newer test does not accept it. The earlier result
    # stays and nothing is called verified.
    guard = TRIPLE_TEST.replace("Tripling", "Nothing").replace("test_triple", "test_none")
    guard = guard[: guard.index("        self.assert")] + '        self.assertFalse(hasattr(calc, "triple"))\n'
    move({"tests/test_guard.py": guard})
    six = refresh(one)
    assert six["state"] == "unverified", journal(six["id"])
    assert any("earlier result is as it was" in line for line in journal(six["id"])), journal(six["id"])
    refuse(env, "Only a verified change", action="refresh", run=six["id"])
    assert look(one)["state"] == "verified"

    # ---- All of them in one request. What was tried on this commit is not
    # tried again, and one that cannot come does not hold up the others.
    def late():
        return ask(env, action="runs", project=project).get("late", [])

    def every():
        view = ask(env, action="refresh_all", project=project)
        assert view["kind"] == "followed", view
        return {r["run"]: r for r in view["results"]}

    assert late() == []
    count = rows("SELECT count(*) FROM runs")
    [again] = every().values()
    assert again["became"] == "left" and again["new"] == six["id"] and "already tried" in again["why"], again
    assert rows("SELECT count(*) FROM runs") == count
    drop(six["id"])
    assert late() == [one]
    back()
    assert late() == [] == list(every())
    beside = begin()
    assert late() == []
    on = move({"README.md": "All.\n"})
    assert late() == [one, beside]
    came = every()
    assert [r["became"] for r in came.values()] == ["moved", "moved"] and list(came) == [one, beside], came
    assert all(bundle(r["new"])["base"] == on for r in came.values()) and late() == [] == list(every())
    # Put one of them in the project. The other has nothing left to add.
    ask(env, action="deliver", run=came[one]["new"], branch="all", confirmed=True)
    git(source, "merge", "-q", "--ff-only", "all")
    git(source, "branch", "-D", "all")
    assert late() == [came[beside]["new"]]
    assert [r["became"] for r in every().values()] == ["held"]
    drop(*[r["new"] for r in came.values()], beside)
    back()

    # ---- One result moved twice, and then changed further.
    move({"README.md": "One.\n"})
    a = refresh(one)["id"]
    drop(one)
    move({"README.md": "Two.\n"})
    b = refresh(a)
    assert b["state"] == "verified" and b["revises"]["run"] == a, journal(b["id"])
    c = ask(env, action="revise", run=b["id"], note=NOTE, script=rev.SECOND)
    assert c["state"] == "verified" and c["revises"]["goals"] == [GOAL] and "how" not in c["revises"], c["revises"]
    move({"README.md": "Three.\n"})
    d = refresh(c["id"])
    assert d["state"] == "verified" and d["goal"] == NOTE and d["revises"]["goals"] == [GOAL], journal(d["id"])
    ask(env, action="deliver", run=d["id"], branch="chain", confirmed=True)
    assert git(source, "log", "--reverse", "--format=%s", "main..chain").splitlines() == ["Add triple", "Refuse fractions"]
    git(source, "fsck", "--strict")
    git(source, "branch", "-D", "chain")
    drop(a, b["id"], c["id"], d["id"])
    back()

    # ---- Work in parts keeps a commit for each, less the ones already in.
    part = lambda *replied: [{"by": f"script: {n}", "answer": a} for n, a in enumerate(replied)]
    script = {
        "schema": "formation.script/1",
        "replies": part(cyc.EVIDENCE, {"answer": "split", "parts": [GOAL, NOTE]}) + [{"by": "script: reviewer", "answer": ACCEPT}],
        "parts": [
            part(cyc.EVIDENCE, needs(write("tests/test_triple.py", TRIPLE_TEST)), change(GOOD), ACCEPT),
            part(cyc.EVIDENCE, needs(write("tests/test_strict.py", STRICT_TEST)), change(STRICT, "Refuse fractions"), ACCEPT),
        ],
    }
    whole = begin(script, parts=2, preapproved=True, consults=60)
    piece = look(whole)["parts"][0]["run"]
    refuse(env, "part of a larger goal", action="refresh", run=piece)
    move({"README.md": "Parts.\n"})
    both = refresh(whole)
    assert both["state"] == "verified" and not both.get("parts"), journal(both["id"])
    ask(env, action="deliver", run=both["id"], branch="parts", confirmed=True)
    assert git(source, "log", "--reverse", "--format=%s", "main..parts").splitlines() == ["Add triple", "Refuse fractions"]
    git(source, "merge", "-q", "--ff-only", "parts~1")
    git(source, "branch", "-D", "parts")
    left = refresh(whole)
    assert left["state"] == "waiting" and left["ask"]["ask"] == "review", journal(left["id"])
    assert "test_strict" in left["ask"]["patch"] and "test_triple" not in left["ask"]["patch"], left["ask"]["patch"]
    drop(left["id"], both["id"], whole)
    back()

    # ---- A worker killed again and again loses nothing and repeats nothing.
    one = begin()
    move({"README.md": "Again.\n"})
    begun = start(env, action="refresh", run=one)
    wait_for(lambda: len(rows("SELECT id FROM runs")) > 1, "the new run")
    [(lost,)] = rows("SELECT id FROM runs WHERE id!=?", one)
    kills = 0
    for pause in (0.05, 0.15, 0.25, 0.35, 0.45):
        time.sleep(pause)
        if begun.poll() is not None:
            break
        begun.send_signal(signal.SIGKILL)
        begun.wait()
        kills += 1
        begun = start(env, action="resume", run=lost)
    if begun.wait(timeout=60):
        ask(env, action="resume", run=lost)
    assert look(lost)["state"] == "verified" and kills >= 2, (kills, journal(lost))
    assert len(rows("SELECT 1 FROM marks WHERE space=?", look(lost)["space"])) == 1
    drop(lost, one)

    assert git(source, "status", "--porcelain") == ""
    assert rows("SELECT count(*) FROM spaces") == [(0,)] == rows("SELECT count(*) FROM runs")
    deadline = time.monotonic() + 5
    while cyc.scopes() - scopes and time.monotonic() < deadline:
        time.sleep(0.1)
    assert cyc.scopes() <= scopes, "a check scope was left behind"
    print(
        "A finished result followed its project: the same change on a newer commit, one that came out different, the same place on both "
        "sides, a failing check, a change already there, a chain, parts and a lost worker passed. All of a project's results came along in one request. No model was asked."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-refresh-") as tmp:
        try:
            test(Path(tmp))
        finally:
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
