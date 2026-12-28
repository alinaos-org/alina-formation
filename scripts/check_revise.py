"""Check that a finished result can be changed without starting over.

Every repository, profile and reply here is synthetic. No model, account or
network is used. A new run starts from the finished one's files. The check
covers what the new request says, one patch and one branch for both, tests the
change rewrites, criteria that do not hold, a chain of changes, a result in
parts, what may not be changed, a lost worker, and removal of the earlier run.
"""

import os
import signal
import sqlite3
import tempfile
import time
from pathlib import Path

import check_cycle as cyc
from check_cycle import CALC, GOAL, GOOD, ROOT, TRIPLE_TEST, ask, call, change, criteria, git, refuse, scripted, start, wait_for, write

NOTE = "Refuse anything that is not a whole number."
STRICT = GOOD.replace("    return 3 * n", '    if not isinstance(n, int):\n        raise TypeError("whole numbers only")\n    return 3 * n')
STRICT_TEST = TRIPLE_TEST.replace("Tripling", "Refusing").replace("test_triple", "test_refuses").replace(
    "        self.assertEqual(calc.triple(4), 12)\n        self.assertEqual(calc.triple(-1), -3)\n",
    "        with self.assertRaises(TypeError):\n            calc.triple(1.5)\n",
)
FOURTH = "Triple zero must stay zero, and say so in a comment."
NOTED = STRICT.replace("    return 3 * n", "    # Zero stays zero.\n    return 3 * n")
QUAD_TEST = TRIPLE_TEST.replace("Tripling", "Quadrupling").replace("triple", "quadruple").replace("12", "16").replace("-3", "-4")
WIDER = STRICT + "\n\ndef quadruple(n):\n    return 4 * n\n"
ACCEPT = {"answer": "review", "verdict": "accept", "findings": ["It does what was asked."]}


def needs(*tests, unit="fails"):
    return {"answer": "criteria", "criteria": criteria([("unit", unit), ("syntax", "passes")], tests=tests)}


def replies(needed, *changes):
    return scripted(
        ("script: scout", cyc.EVIDENCE),
        ("script: planner", needed),
        *[("script: builder", c) for c in changes],
        ("script: reviewer", ACCEPT),
    )


FIRST = replies(needs(write("tests/test_triple.py", TRIPLE_TEST)), change(GOOD))
SECOND = replies(needs(write("tests/test_strict.py", STRICT_TEST)), change(STRICT, "Refuse fractions"))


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

    def revise(run, script=SECOND, note=NOTE, **more):
        return ask(env, action="revise", run=run, note=note, script=script, **more)

    def shown(branch, *args):
        return git(source, "log", "--reverse", *args, f"{first}..{branch}").splitlines()

    # ---- Only a finished result, and only one change at a time.
    waiting = ask(env, action="begin", project=project, goal=GOAL)["id"]
    refuse(env, "Only a verified change", action="revise", run=waiting, note=NOTE)
    ask(env, action="discard", run=waiting, confirmed=True)
    one = begin(attempts=2, deny=["docs"], must=["syntax"])
    before = (look(one), bundle(one))
    refuse(env, "Say what to change", action="revise", run=one, note="  ")
    refuse(env, "Say what to change", action="revise", run=one, note="Flip \u202e this")
    refuse(env, "no longer exists", action="revise", run="0" * 32, note=NOTE)
    for policy in ({"parts": 3}, {"shift": {"most": 2, "minutes": 0}}):
        refuse(env, "one piece", action="revise", run=one, note=NOTE, policy=policy)
    refuse(env, "no check named other", action="revise", run=one, note=NOTE, policy={"must": ["other"]})
    refuse(env, "Unknown script format", action="revise", run=one, note=NOTE, script={"schema": "x", "replies": []})
    assert rows("SELECT count(*) FROM runs") == [(1,)] and rows("SELECT count(*) FROM spaces") == [(1,)]

    # ---- The new run says what was asked before, and starts from its files.
    open_run = ask(env, action="revise", run=one, note=NOTE)
    request = open_run["ask"]
    assert open_run["state"] == "waiting" and request["ask"] == "evidence", open_run
    assert request["goal"].startswith(NOTE) and GOAL in request["goal"] and "src/calc.py" in request["goal"], request["goal"]
    assert "tests/test_triple.py" in request["files"], request["files"]
    assert open_run["policy"] == before[0]["policy"], open_run["policy"]
    assert open_run["revises"] == {"run": one, "goals": [GOAL], "summary": "Add triple"}, open_run["revises"]
    ask(env, action="discard", run=open_run["id"], confirmed=True)

    two, stages, say = call(env, action="revise", run=one, note=NOTE, script=SECOND)
    assert two["state"] == "verified" and two["goal"] == NOTE and "simulated" in say, journal(two["id"])
    two = two["id"]
    assert (look(one), bundle(one)) == before, "the earlier run was changed"
    after = bundle(two)
    assert {r["check"]: (r["before"], r["after"]) for r in after["table"]} == {"unit": ("failed", "passed"), "syntax": ("passed", "passed")}
    # One patch holds both, so it applies to the commit the project is at.
    assert {f["path"] for f in after["files"]} == {"src/calc.py", "tests/test_triple.py", "tests/test_strict.py"}, after["files"]
    assert after["base"] == first and after["revises"]["run"] == one
    apply = home / "apply"
    git(home, "clone", "-q", str(source), str(apply))
    (home / "both.patch").write_text(after["patch"])
    git(apply, "apply", str(home / "both.patch"))
    assert (apply / "src/calc.py").read_text() == STRICT and (apply / "tests/test_triple.py").read_text() == TRIPLE_TEST
    assert "altered" not in after and "altered" not in look(two)

    # ---- Its branch goes on from the one the earlier run would have had.
    old = ask(env, action="deliver", run=one, branch="old", confirmed=True)["delivered"]
    new = ask(env, action="deliver", run=two, branch="new", confirmed=True)["delivered"]
    assert ask(env, action="deliver", run=two, branch="new", confirmed=True)["delivered"] == new
    assert shown("new", "--format=%s") == ["Add triple", "Refuse fractions"], shown("new", "--format=%s")
    assert git(source, "rev-parse", "new~1").strip() == old["commit"], "the earlier branch cannot move forward"
    assert git(source, "show", "new:src/calc.py") == STRICT and git(source, "show", "new~1:src/calc.py") == GOOD
    git(source, "fsck", "--strict")
    for run in (one, two):
        ask(env, action="undeliver", run=run, confirmed=True)
    assert git(source, "for-each-ref", "--format=%(refname)").split() == ["refs/heads/main"]

    # ---- A change to that change, after the first run is gone. The tests an
    # earlier run wrote may be rewritten, and the owner is told.
    ask(env, action="discard", run=one, confirmed=True)
    softer = TRIPLE_TEST.replace("(-1), -3", "(0), 0")
    three = revise(
        two,
        replies(needs(write("tests/test_triple.py", softer), unit="any"), change(NOTED, "Say that zero stays zero")),
        FOURTH,
    )
    assert three["state"] == "verified", journal(three["id"])
    assert three["revises"]["goals"] == [GOAL, NOTE] and three["revises"]["run"] == two, three["revises"]
    assert three["altered"] == ["tests/test_triple.py"] == bundle(three["id"])["altered"], three.get("altered")
    there = ask(env, action="deliver", run=three["id"], branch="third", confirmed=True)["delivered"]
    assert shown("third", "--format=%s") == ["Add triple", "Refuse fractions", "Say that zero stays zero"]
    assert there and git(source, "show", "third:tests/test_triple.py") == softer
    git(source, "branch", "-D", "third")
    ask(env, action="discard", run=three["id"], confirmed=True)

    # ---- Criteria that do not hold go back to the finished result, never to
    # the code from before it. So does every attempt that does not stand.
    fourfold = write("tests/test_quadruple.py", QUAD_TEST)
    wrong = scripted(
        ("script: scout", cyc.EVIDENCE),
        ("script: planner", needs(fourfold, unit="passes")),
        ("script: planner", needs(fourfold)),
        ("script: builder", change(NOTED, "Miss the point")),
        ("script: builder", change(WIDER, "Add quadruple")),
        ("script: reviewer", ACCEPT),
    )
    again = revise(two, wrong, "Also multiply by four.")
    assert again["state"] == "verified" and again["attempt"] == 2, journal(again["id"])
    assert any("did not hold before the change" in line for line in journal(again["id"])), journal(again["id"])
    holds = {f["path"] for f in bundle(again["id"])["files"]}
    assert holds == {"src/calc.py", "tests/test_triple.py", "tests/test_strict.py", "tests/test_quadruple.py"}, holds
    ask(env, action="discard", run=again["id"], confirmed=True)

    # ---- A run that ends without a change leaves the finished one as it was.
    kept = bundle(two)
    failed = revise(two, replies(needs(fourfold), change(CALC)), policy={"attempts": 1})
    assert failed["state"] == "unverified", journal(failed["id"])
    refuse(env, "Only a verified change", action="revise", run=failed["id"], note=NOTE)
    assert bundle(two) == kept
    ask(env, action="discard", run=failed["id"], confirmed=True)

    # ---- A worker killed again and again loses nothing and repeats nothing.
    count = len(rows("SELECT id FROM runs"))
    begun = start(env, action="revise", run=two, note=FOURTH, script=replies(needs(unit="passes"), change(NOTED, "Say it")))
    wait_for(lambda: len(rows("SELECT id FROM runs")) > count, "the new run")
    [(lost,)] = rows("SELECT id FROM runs WHERE id!=?", two)
    kills = 0
    for pause in (0.1, 0.25, 0.4, 0.55, 0.7):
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
    assert git(source, "status", "--porcelain") == ""
    ask(env, action="discard", run=lost, confirmed=True)

    ask(env, action="discard", run=two, confirmed=True)
    assert rows("SELECT count(*) FROM spaces") == [(0,)]

    # ---- A goal that was done in parts is changed as one, over every part.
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
    refuse(env, "Ask for changes to the whole", action="revise", run=piece, note=NOTE)
    more = revise(whole, replies(needs(unit="passes"), change(NOTED, "Say it")), FOURTH)
    assert more["state"] == "verified", journal(more["id"])
    policy = more["policy"]
    assert not policy.get("parts") and not policy.get("preapproved") and policy["consults"] < 60, policy
    ask(env, action="deliver", run=more["id"], branch="parts", confirmed=True)
    assert shown("parts", "--format=%s") == ["Add triple", "Refuse fractions", "Say it"], shown("parts", "--format=%s")
    git(source, "branch", "-D", "parts")
    for run in (whole, more["id"]):
        ask(env, action="discard", run=run, confirmed=True)

    assert git(source, "status", "--porcelain") == "" and git(source, "rev-parse", "HEAD").strip() == first
    assert rows("SELECT count(*) FROM spaces") == [(0,)] == rows("SELECT count(*) FROM runs")
    deadline = time.monotonic() + 5
    while cyc.scopes() - scopes and time.monotonic() < deadline:
        time.sleep(0.1)
    assert cyc.scopes() <= scopes, "a check scope was left behind"
    print(
        "Recorded replies changed a finished result: what was asked before, one patch and one branch for both, rewritten tests, "
        "criteria that did not hold, a chain, a failed change, a lost worker and a result in parts passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-revise-") as tmp:
        try:
            test(Path(tmp))
        finally:
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
