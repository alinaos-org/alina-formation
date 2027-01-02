"""Drive development runs from a goal to a verified patch, and prove the limits.

Every repository, profile, reply and result here is synthetic. No model,
account or network is used. Replies come from recorded scripts, which Formation
labels simulated, or from this test acting as a person. Like the runner check,
this needs the user's systemd service manager and unprivileged user namespaces,
so it runs outside the offline test namespace.
"""

import glob
import hashlib
import json
import os
import shutil
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKER = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result") / "bin/formation-local"
GIT = str(Path(shutil.which("git")).resolve())
STAGES = [
    "understand",
    "inspect",
    "evidence",
    "criteria",
    "propose",
    "apply",
    "test",
    "evaluate",
    "defects",
    "correct",
    "compare",
    "preserve",
    "prepare",
]

CALC = "def double(n):\n    return n + n\n"
UNIT = """import sys
import unittest

sys.path.insert(0, "src")
import calc


class Doubling(unittest.TestCase):
    def test_double(self):
        self.assertEqual(calc.double(4), 8)
"""
TRIPLE_TEST = """import sys
import unittest

sys.path.insert(0, "src")
import calc


class Tripling(unittest.TestCase):
    def test_triple(self):
        self.assertEqual(calc.triple(4), 12)
        self.assertEqual(calc.triple(-1), -3)
"""
WEAK_TEST = "import unittest\n"
GOOD = CALC + "\n\ndef triple(n):\n    return 3 * n\n"
WRONG = CALC + "\n\ndef triple(n):\n    return n + n\n"
BROKEN = "def double(n)\n    return n + n\n"
# Counts its runs in the kept cache, then waits there for the test to open a
# gate, so a test can interrupt a known check and see what the cache kept.
# It has nothing to do on code without the acceptance test.
SOAK = r"""
import pathlib, sys, time
if not pathlib.Path("tests/test_triple.py").exists():
    sys.exit()
cache = pathlib.Path("/cache")
runs = cache / "runs"
n = int(runs.read_text()) + 1 if runs.exists() else 1
runs.write_text(str(n))
(cache / "ready").write_text(str(time.time_ns()))
print("soak", n, flush=True)
end = time.monotonic() + 600
while not (cache / "go").exists() and time.monotonic() < end:
    time.sleep(0.05)
"""
GOAL = "Add a triple function that returns three times its input."


def git(root, *args):
    return subprocess.run(
        [GIT, "-c", "user.name=Fixture", "-c", "user.email=test@example.invalid", *args],
        cwd=root,
        env={"HOME": str(root.parent), "PATH": os.environ.get("PATH", ""), "GIT_CONFIG_GLOBAL": "/dev/null"},
        capture_output=True,
        check=True,
        text=True,
    ).stdout


def exchange(env, action):
    # Trying the checks on the untouched code has its own tests below. Leave
    # it out elsewhere, so each test counts only the checks it is about.
    if action["action"] == "begin" and isinstance(action.get("policy", {}), dict):
        action = {**action, "policy": {"rehearse": False, **action.get("policy", {})}}
    run = subprocess.run(
        [WORKER, "--workbench"],
        input=json.dumps({"v": 1, "action": action}).encode(),
        env=env,
        capture_output=True,
        timeout=240,
        check=False,
    )
    return run.returncode, [json.loads(line) for line in run.stdout.splitlines()]


def spoken(say):
    assert say and len(say) < 300 and "/" not in say and "\n" not in say, say


def call(env, **action):
    """One request. Returns its view and the stage lines sent while it worked."""
    return told(*exchange(env, action))


def finish(worker, seconds=60):
    """The same for a request begun with start()."""
    code = worker.wait(timeout=seconds)
    return told(code, [json.loads(line) for line in worker.stdout.read().splitlines()])


def told(code, events):
    assert code == 0 and events, (code, events)
    *before, event = events
    assert event["event"] == "view" and event["v"] == 1, event
    assert all(e["event"] in ("progress", "stage") for e in before), before
    spoken(event["say"])
    stages = [e for e in before if e["event"] == "stage"]
    for stage in stages:
        assert stage["stage"] in STAGES, stage
        spoken(stage["say"])
    view = event["view"]
    return view["run"] if view["kind"] == "run" else view, stages, event["say"]


def ask(env, **action):
    return call(env, **action)[0]


def refuse(env, needle, **action):
    code, events = exchange(env, action)
    assert code == 1 and events[-1]["event"] == "error", events
    assert needle in events[-1]["message"], (needle, events[-1]["message"])


def limits(**changed):
    base = {"seconds": 60, "memory_mib": 512, "tasks": 64, "cpus": 2, "output_kib": 256, "disk_mib": 64}
    return {**base, **changed}


def scopes():
    uid = os.getuid()
    return set(
        glob.glob(f"/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service/app.slice/formation-check-*.scope")
    )


STARTED = []


def start(env, **action):
    worker = subprocess.Popen(
        [WORKER, "--workbench"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        env=env,
    )
    worker.stdin.write(json.dumps({"v": 1, "action": action}).encode())
    worker.stdin.close()
    STARTED.append(worker)
    return worker


def wait_for(condition, what, seconds=30):
    deadline = time.monotonic() + seconds
    while not condition():
        assert time.monotonic() < deadline, f"timed out waiting for {what}"
        time.sleep(0.05)


def write(path, text):
    return {"edit": "write", "path": path, "text": text}


def reply(env, run, step, by, **answer):
    return call(env, action="reply", run=run, reply={"step": step, "by": by, "answer": answer})


def criteria(expect, tests=(), protect=(), statement="calc.triple(n) returns 3 * n for whole numbers."):
    return {
        "schema": "formation.criteria/1",
        "statement": statement,
        "expect": [{"check": check, "before": before} for check, before in expect],
        "tests": list(tests),
        "protect": list(protect),
    }


def scripted(*replies):
    return {"schema": "formation.script/1", "replies": [{"by": by, "answer": answer} for by, answer in replies]}


EVIDENCE = {"answer": "evidence", "paths": ["src/calc.py", "tests/test_calc.py"]}
TRIPLE = {
    "answer": "criteria",
    "criteria": criteria(
        [("unit", "fails"), ("syntax", "passes")],
        tests=[write("tests/test_triple.py", TRIPLE_TEST)],
        protect=["tests"],
    ),
}


def change(text, summary="Add triple", path="src/calc.py"):
    return {"answer": "change", "summary": summary, "edits": [write(path, text)]}


def test(home):
    data = home / "data"
    env = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": "/nonexistent"}
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(CALC)
    (source / "tests/test_calc.py").write_text(UNIT)
    (source / "README.md").write_text("# Calculator\n")
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    first = git(source, "rev-parse", "HEAD").strip()

    subprocess.run(
        [WORKER],
        input=b'{"v":1,"command":{"op":"create_project","name":"Calculator"}}\n',
        env=env,
        capture_output=True,
        check=True,
    )
    with sqlite3.connect(data / "formation/chats.sqlite3") as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Calculator'")
    ask(env, action="link", project=project, root=str(source))
    ledger = data / "formation/workbench.sqlite3"

    def rows(sql, *args):
        with sqlite3.connect(ledger) as db:
            return db.execute(sql, args).fetchall()

    # A run needs the owner's runner first, and a bounded goal and policy.
    refuse(env, "Save a runner", action="begin", project=project, goal=GOAL)
    tools = ROOT / "result-tools/bin"
    found = ask(
        {**env, "PATH": os.pathsep.join([str(tools), os.environ.get("PATH", "")])},
        action="toolchain",
        programs=["python3", "sh", "env"],
    )
    assert not found["missing"], found
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [
            {
                "name": "unit",
                "argv": ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"],
                "limits": limits(),
            },
            {
                "name": "syntax",
                "argv": ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"],
                "limits": limits(),
            },
            {"name": "soak", "argv": ["python3", "-B", "-c", SOAK], "cache": "kept", "limits": limits(seconds=120)},
        ],
    }
    grant = ask(env, action="save_runner", project=project, previous=0, runner=runner)
    assert grant["revision"] == 1, grant
    refuse(env, "4000 plain characters", action="begin", project=project, goal="  ")
    refuse(env, "4000 plain characters", action="begin", project=project, goal="Flip \u202e this")
    refuse(env, "1 to 8 attempts", action="begin", project=project, goal=GOAL, policy={"attempts": 0})
    refuse(env, "1 to 8 attempts", action="begin", project=project, goal=GOAL, policy={"deny": ["../x"]})
    refuse(env, "Invalid workbench request", action="begin", project=project, goal=GOAL, policy={"budget": 9})
    refuse(
        env,
        "Unknown script format",
        action="begin",
        project=project,
        goal=GOAL,
        script={"schema": "formation.script/2", "replies": []},
    )
    assert rows("SELECT count(*) FROM runs") == [(0,)] and rows("SELECT count(*) FROM spaces") == [(0,)]
    baseline_scopes = scopes()

    # ---- A scripted run: every reply is recorded, so the run is simulated.
    # It recovers from a wrong change and from an attempt to weaken its tests.
    view, stages, say = call(
        env,
        action="begin",
        project=project,
        goal=GOAL,
        policy={"attempts": 3},
        script=scripted(
            ("script: scout", EVIDENCE),
            ("script: planner", TRIPLE),
            ("script: builder", change(WRONG)),
            ("script: builder", change(WEAK_TEST, "Relax the test", "tests/test_triple.py")),
            ("script: builder", change(GOOD)),
            ("script: builder", {"answer": "review", "verdict": "accept"}),
            ("script: reviewer", {"answer": "review", "verdict": "accept", "findings": ["Small and tested."]}),
        ),
    )
    assert view["state"] == "verified" and view["stage"] == "prepare" and view["attempt"] == 3, view
    assert view["simulated"] is True and "simulated" in say and "verified" in say, say
    assert view["active"] is False and view["halting"] is False and "ask" not in view, view
    done = view["id"]
    seen = [s["stage"] for s in stages]
    assert sorted(set(seen), key=STAGES.index) == STAGES, seen
    # Each stage first appears in order.
    assert [s for i, s in enumerate(seen) if s not in seen[:i]] == STAGES, seen
    assert [s["stage"] for s in view["journal"]] == seen, "the journal differs from what was said"
    assert [s["seq"] for s in view["journal"]] == list(range(1, len(seen) + 1))
    lines = [s["summary"] for s in view["journal"]]
    assert any("Refused attempt 2. It touches a path the frozen criteria protect." == line for line in lines), lines
    assert any(line.startswith("Attempt 1 does not stand. 1 check does not pass.") for line in lines), lines
    assert any("A recorded reply was refused. A change cannot be reviewed by whoever proposed it." == l for l in lines)
    assert lines[-1].startswith("Verified.") and "still at the commit this run started from" in lines[-1], lines[-1]
    table = {row["check"]: row for row in view["table"]}
    assert table["unit"]["before"] == "failed" and table["unit"]["after"] == "passed", table
    assert table["syntax"]["before"] == "passed" and table["syntax"]["after"] == "passed", table
    assert view["criteria"]["protect"] == ["tests"] and len(view["criteria_digest"]) == 64, view["criteria"]

    bundle = ask(env, action="evidence", run=done)["bundle"]
    assert bundle["schema"] == "formation.evidence/1" and bundle["simulated"] is True, bundle["schema"]
    assert bundle["state"] == "verified" and bundle["base"] == first and bundle["moved"] is False, bundle["base"]
    assert bundle["runner_digest"] == grant["digest"] and bundle["criteria_digest"] == view["criteria_digest"]
    assert [a["standing"] for a in bundle["attempts"]] == ["failed", "refused", "verified"], bundle["attempts"]
    assert [a["by"] for a in bundle["attempts"]] == ["script: builder"] * 3
    assert bundle["attempts"][1]["table"] == [] and "checkpoint" not in bundle["attempts"][1]
    assert [o["by"] for o in bundle["opinions"]] == ["script: reviewer"], bundle["opinions"]
    assert [(a["request"], a["by"]) for a in bundle["authors"]] == [
        ("evidence", "script: scout"),
        ("criteria", "script: planner"),
        ("change", "script: builder"),
        ("change", "script: builder"),
        ("change", "script: builder"),
        ("review", "script: reviewer"),
    ], bundle["authors"]
    # Deterministic results: the baseline, the failed attempt and the last.
    outcomes = [(r["name"], r["outcome"]) for r in bundle["results"]]
    assert outcomes == [
        ("unit", "failed"),
        ("syntax", "passed"),
        ("unit", "failed"),
        ("syntax", "passed"),
        ("unit", "passed"),
        ("syntax", "passed"),
    ], outcomes
    assert "AttributeError" in bundle["results"][0]["output"], bundle["results"][0]["output"]
    assert "12" in bundle["results"][2]["output"], bundle["results"][2]["output"]
    assert len({r["checkpoint"] for r in bundle["results"]}) == 3, "results are not tied to three checkpoints"
    assert sorted(f["path"] for f in bundle["files"]) == ["src/calc.py", "tests/test_triple.py"], bundle["files"]
    assert hashlib.sha256(bundle["patch"].encode()).hexdigest() == bundle["patch_sha256"]
    assert "return 3 * n" in bundle["patch"] and "+    return n + n" not in bundle["patch"]

    # Independent validation outside Formation: the preserved patch applies
    # to a fresh clone of the original and makes its tests pass there.
    clone = home / "clone"
    git(home, "clone", "-q", str(source), str(clone))
    before = subprocess.run(
        [str(tools / "python3"), "-B", "-m", "unittest", "discover", "-s", "tests", "-q"],
        cwd=clone,
        capture_output=True,
    )
    assert before.returncode == 0, "the original fixture fails its own tests"
    (home / "run.patch").write_text(bundle["patch"])
    git(clone, "apply", "--index", str(home / "run.patch"))
    after = subprocess.run(
        [str(tools / "python3"), "-B", "-m", "unittest", "discover", "-s", "tests", "-v"],
        cwd=clone,
        capture_output=True,
        text=True,
    )
    assert after.returncode == 0 and "test_triple" in after.stderr, after.stderr
    # The linked repository itself was only read.
    assert git(source, "rev-parse", "HEAD").strip() == first and git(source, "status", "--porcelain") == ""
    assert (source / "src/calc.py").read_text() == CALC and not (source / "tests/test_triple.py").exists()

    # The owner can put the change on a new branch. It adds one commit whose
    # parent is the run's starting commit. The checkout, its index, the
    # current branch, configuration and hooks are not touched.
    (source / "src/calc.py").write_text(CALC + "# unsaved work\n")
    hook = source / ".git/hooks/reference-transaction"
    hook.write_text(f"#!/bin/sh\ntouch {home}/hooked\n")
    hook.chmod(0o755)
    held = {n: (source / ".git" / n).read_bytes() for n in ("HEAD", "index", "config", "refs/heads/main")}
    refuse(env, "Confirm adding a branch", action="deliver", run=done, confirmed=False)
    for name in ("a..b", "-x", "HEAD", "a b"):
        refuse(env, "Name the branch", action="deliver", run=done, branch=name, confirmed=True)
    refuse(env, "already has a branch", action="deliver", run=done, branch="main", confirmed=True)
    refuse(env, "Choose another name", action="deliver", run=done, branch="main/below", confirmed=True)
    assert view["branch"] == "formation/add-a-triple-function-that-returns-three-" + done[:8], view["branch"]
    put, stages, say = call(env, action="deliver", run=done, confirmed=True)
    sent = put["delivered"]
    assert sent["branch"] == view["branch"] and "on its own branch" in say and len(stages) == 1, (sent, say)
    assert git(source, "rev-parse", sent["branch"], sent["branch"] + "^").split() == [sent["commit"], first]
    assert git(source, "show", sent["branch"] + ":src/calc.py") == GOOD
    message = git(source, "log", "-1", "--format=%B", sent["branch"])
    assert message.startswith("Add triple\n") and "simulated" in message and done in message, message
    git(source, "fsck", "--strict")
    assert held == {n: (source / ".git" / n).read_bytes() for n in held}, "the checkout's own state changed"
    assert not (home / "hooked").exists(), "a hook ran"
    assert (source / "src/calc.py").read_text() == CALC + "# unsaved work\n"
    # Repeating it, as after a lost worker, changes nothing. A second name is refused.
    again, stages, _ = call(env, action="deliver", run=done, confirmed=True)
    assert again["delivered"] == sent and stages == [], (again["delivered"], stages)
    refuse(env, "already on a branch", action="deliver", run=done, branch="other", confirmed=True)
    hook.unlink()
    (source / "src/calc.py").write_text(CALC)
    git(source, "merge", "-q", "--ff-only", sent["branch"])
    git(source, "reset", "-q", "--hard", first)
    git(source, "branch", "-q", "-D", sent["branch"])

    # A finished run cannot be resumed, and only the run moves its copy.
    refuse(env, "has finished", action="resume", run=done)
    space = view["space"]
    head = ask(env, action="space", space=space)["space"]["head"]
    for action in (
        {"action": "apply", "space": space, "change": {"schema": "formation.change/1", "parent": head, "summary": "x", "edits": [write("a", "b")]}},
        {"action": "rollback", "space": space, "checkpoint": head},
        {"action": "check", "space": space, "name": "unit"},
        {"action": "close", "space": space, "confirmed": True},
    ):
        refuse(env, "A development run owns this copy", **action)
    assert "return 3 * n" in ask(env, action="read", space=space, path="src/calc.py")["text"]

    # ---- A run answered by a person, one worker process per step. It is
    # killed during a check, stopped during another and resumed both times.
    view, stages, say = call(
        env, action="begin", project=project, goal=GOAL, policy={"attempts": 2, "allow": ["src", "tests"], "deny": ["src/vendor"]}
    )
    live = view["id"]
    assert view["state"] == "waiting" and view["stage"] == "evidence" and view["simulated"] is False, view
    assert "simulated" not in say and "which files matter" in say, say
    assert [s["stage"] for s in stages] == ["understand", "inspect"], stages
    request = view["ask"]
    assert request["ask"] == "evidence" and request["goal"] == GOAL and request["truncated"] is False, request
    assert request["files"] == ["README.md", "src/calc.py", "tests/test_calc.py"], request["files"]
    step = view["step"]

    def waiting(expected):
        current = ask(env, action="run", run=live)
        assert current["state"] == "waiting" and current["step"] == expected, current
        return current

    def bad(needle, at, by, **answer):
        refuse(env, needle, action="reply", run=live, reply={"step": at, "by": by, "answer": answer})

    bad("no longer waiting", step + 1, "owner", **EVIDENCE)
    bad("does not answer the open request", step, "owner", **change(GOOD))
    bad("80 plain characters", step, " owner", **EVIDENCE)
    bad("None of those files can be shown", step, "owner", answer="evidence", paths=["src/missing.py"])
    bad("at most 24 files", step, "owner", answer="evidence", paths=["src/calc.py"] * 25)
    bad("Invalid workbench request", step, "owner", answer="evidence", paths=[], extra=True)
    waiting(step)
    view, _, say = reply(env, live, step, "owner", **EVIDENCE)
    assert view["state"] == "waiting" and view["stage"] == "criteria" and view["step"] == step + 1, view
    assert "needs acceptance criteria" in say, say
    request = view["ask"]
    assert [e["path"] for e in request["evidence"]] == ["src/calc.py", "tests/test_calc.py"], request["evidence"]
    assert request["evidence"][0]["text"] == CALC
    assert request["evidence"][0]["sha256"] == hashlib.sha256(CALC.encode()).hexdigest()
    assert [c["name"] for c in request["checks"]] == ["unit", "syntax", "soak"], request["checks"]
    step += 1

    tests = [write("tests/test_triple.py", TRIPLE_TEST)]
    bad("no check named lint", step, "owner", answer="criteria", criteria=criteria([("lint", "passes")]))
    bad("Unknown criteria format", step, "owner", answer="criteria", criteria={**criteria([("unit", "any")]), "schema": "x"})
    bad("each check once", step, "owner", answer="criteria", criteria=criteria([("unit", "any"), ("unit", "any")]))
    bad("between 1 and 16 checks", step, "owner", answer="criteria", criteria=criteria([]))
    hook = [write(".git/hooks/pre-commit", "#!/bin/sh\n")]
    code, events = exchange(
        env,
        {
            "action": "reply",
            "run": live,
            "reply": {"step": step, "by": "owner", "answer": {"answer": "criteria", "criteria": criteria([("unit", "any")], hook)}},
        },
    )
    assert code == 1 and events[-1]["event"] == "error", events
    waiting(step)
    assert ask(env, action="patch", space=view["space"])["files"] == [], "a refused proposal changed the copy"

    # Tests are held to the owner's folders, whether closed or never opened.
    for place, needle in (("src/vendor/test_x.py", "policy closes"), ("setup.py", "outside the owner's allowed")):
        view, stages, _ = reply(
            env, live, step, "owner", answer="criteria", criteria=criteria([("unit", "any")], [write(place, "x = 1\n")])
        )
        step += 1
        assert view["state"] == "waiting" and view["stage"] == "criteria" and view["step"] == step, view
        assert view["ask"]["bounds"] == {"allow": ["src", "tests"], "deny": ["src/vendor"]}, view["ask"]
        [why] = view["ask"]["feedback"]
        assert why["kind"] == "refused" and needle in why["detail"], why
        assert stages[-1]["say"].startswith("Refused the acceptance tests."), stages
        assert ask(env, action="patch", space=view["space"])["files"] == [], "refused tests reached the copy"

    # Criteria that claim the tests already pass do not hold on the original,
    # so nothing is frozen and the copy returns to its start.
    view, stages, _ = reply(
        env, live, step, "owner", answer="criteria", criteria=criteria([("unit", "passes")], tests, ["tests"])
    )
    assert view["state"] == "waiting" and view["stage"] == "criteria" and view["step"] == step + 1, view
    assert "criteria" not in view and view["table"] == [], view
    # The next request says what happened, with the check's own output.
    [why] = view["ask"]["feedback"]
    assert why["name"] == "unit" and "did not" in why["detail"] and "FAILED" in why["output"], why
    assert any("did not hold before the change. Check unit failed." in s["say"] for s in stages), stages
    assert ask(env, action="patch", space=view["space"])["files"] == [], "unfrozen tests stayed in the copy"
    step += 1

    # Valid criteria. The worker is killed while it measures the original.
    cache = data / "formation/workbench" / view["space"] / "cache/kept"

    def stamp():
        try:
            return (cache / "ready").read_text()
        except FileNotFoundError:
            return ""

    def soaking(previous=""):
        """Wait for a new soak check to reach its gate. Returns how many runs its cache has seen."""
        wait_for(lambda: stamp() not in ("", previous), "a soak check")
        return (cache / "runs").read_text()

    frozen = criteria([("unit", "fails"), ("soak", "any")], tests, ["tests"])
    worker = start(env, action="reply", run=live, reply={"step": step, "by": "owner", "answer": {"answer": "criteria", "criteria": frozen}})
    assert soaking() == "1"
    held = stamp()
    # The second criteria froze the same tests. When that gives the same
    # checkpoint, the finished unit result is reused and not run again.
    ran = rows("SELECT name,outcome FROM checks WHERE space=? ORDER BY id", view["space"])
    assert ran[-1] == ("soak", "running") and ran[:-1] in ([("unit", "failed")], [("unit", "failed")] * 2), ran
    during, _, say = call(env, action="run", run=live)
    assert during["state"] == "working" and during["active"] is True and during["stage"] == "criteria", during
    assert "is defining acceptance criteria" in say, say
    refuse(env, "already working", action="resume", run=live)
    refuse(env, "already working", action="discard", run=live, confirmed=True)
    refuse(env, "already working", action="reply", run=live, reply={"step": step, "by": "owner", "answer": EVIDENCE})
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    lost, _, say = call(env, action="run", run=live)
    assert lost["state"] == "working" and lost["active"] is False, lost
    assert "lost its worker" in say and "Resume continues" in say, say
    assert lost["table"][0]["before"] == "failed" and "before" not in lost["table"][1], lost["table"]
    digest = lost["criteria_digest"]

    # A Git command killed with its worker leaves a lock file. It must not
    # refuse every later change.
    copy = data / "formation/workbench" / lost["space"] / "git"
    for left in ("index.lock", "HEAD.lock"):
        (copy / left).write_text("")
    # The interrupted check was killed mid-write, so its kept cache is gone.
    worker = start(env, action="resume", run=live)
    assert soaking(held) == "1", "an interrupted check's cache was carried forward"
    (cache / "go").write_text("")
    view, stages, say = finish(worker)
    assert view["state"] == "waiting" and view["stage"] == "propose" and view["criteria_digest"] == digest, view
    assert stages[0]["say"] == "Resumed after the worker was lost.", stages
    assert "needs a proposed change, attempt 1 of 2" in say, say
    # The interrupted check measured nothing and ran again. The finished one
    # was not repeated.
    assert rows("SELECT name,outcome FROM checks WHERE space=? ORDER BY id", view["space"])[len(ran) - 1 :] == [
        ("soak", "interrupted"),
        ("soak", "passed"),
    ]
    assert [(r["check"], r["before"]) for r in view["table"]] == [("unit", "failed"), ("soak", "passed")], view["table"]
    request = view["ask"]
    assert request["ask"] == "change" and request["attempt"] == 1 and request["attempts"] == 2, request
    assert request["feedback"] == [] and request["criteria"] == view["criteria"], request
    step = view["step"]
    assert scopes() == baseline_scopes, "a killed worker left a scope"

    # A good change. The run is stopped while its second check waits. A
    # check that finished keeps its cache for the next one.
    (cache / "go").unlink()
    second = stamp()
    worker = start(env, action="reply", run=live, reply={"step": step, "by": "model: builder", "answer": change(GOOD)})
    assert soaking(second) == "2", "a finished check's kept cache was not carried forward"
    asked, _, say = call(env, action="halt", run=live)
    assert asked["state"] == "working" and asked["halting"] is True and "is stopping after" in say, (asked, say)
    assert worker.wait(timeout=30) == 0
    events = [json.loads(line) for line in worker.stdout.read().splitlines()]
    assert events[-1]["view"]["run"]["state"] == "stopped", events[-1]
    assert events[-2]["say"] == "Check soak was stopped before it finished. Resume runs it again.", events[-2]
    assert not cache.exists() or not any(cache.iterdir()), "a stopped check's cache was carried forward"
    stopped, _, say = call(env, action="run", run=live)
    assert stopped["state"] == "stopped" and stopped["halting"] is False and stopped["stage"] == "test", stopped
    assert "is stopped while building and testing" in say, say
    assert rows("SELECT outcome FROM checks WHERE space=? ORDER BY id DESC LIMIT 1", view["space"]) == [("stopped",)]
    bad("no longer waiting", stopped["step"], "owner", **change(GOOD))
    assert scopes() == baseline_scopes, "a stopped check left a scope"
    # Stopping a stopped run changes nothing.
    assert ask(env, action="halt", run=live)["state"] == "stopped"

    worker = start(env, action="resume", run=live)
    assert soaking() == "1"
    (cache / "go").write_text("")
    view, stages, say = finish(worker)
    assert stages[0]["say"] == "Resumed." and view["state"] == "waiting" and view["stage"] == "evaluate", (stages, view)
    assert "needs an independent review" in say, say
    assert [(r["check"], r["after"]) for r in view["table"]] == [("unit", "passed"), ("soak", "passed")], view["table"]
    request = view["ask"]
    assert request["ask"] == "review" and request["author"] == "model: builder", request
    refuse(env, "Only a verified change", action="deliver", run=live, confirmed=True)
    assert "return 3 * n" in request["patch"] and "test_triple" in request["patch"], request["patch"]
    step = view["step"]

    # The proposer cannot review its own change. A required reviewer's
    # rejection sends the run back, even though every check passes.
    bad("whoever proposed it", step, "model: builder", answer="review", verdict="accept")
    bad("16 findings", step, "owner", answer="review", verdict="reject", findings=["x"] * 17)
    waiting(step)
    view, stages, say = reply(env, live, step, "owner", answer="review", verdict="reject", findings=["Handle floats too."])
    assert view["state"] == "waiting" and view["stage"] == "propose" and view["attempt"] == 1, view
    said = [s["say"] for s in stages]
    assert "Attempt 1 does not stand. A required reviewer rejected it." in said, said
    assert "Returned the copy to its frozen checkpoint. Asked for attempt 2 of 2." in said, said
    request = view["ask"]
    # The next proposer also sees the change that was rejected.
    tried, why = request["feedback"]
    assert request["attempt"] == 2 and why == {"kind": "review", "name": "owner", "detail": "Handle floats too."}, why
    assert (tried["kind"], tried["name"]) == ("tried", "attempt 1") and "+    return 3 * n" in tried["output"], tried
    assert "test_triple" not in tried["output"], tried
    patch = ask(env, action="patch", space=view["space"])
    assert [f["path"] for f in patch["files"]] == ["tests/test_triple.py"], "the rejected change stayed in the copy"
    step = view["step"]

    # The last attempt reaches outside the owner's folders, so nothing runs
    # and the run ends unverified with the copy at its frozen checkpoint.
    ran = rows("SELECT count(*) FROM checks WHERE space=?", view["space"])
    view, stages, say = reply(env, live, step, "model: builder", **change("# notes\n", "Explain", "README.md"))
    assert view["state"] == "unverified" and view["attempt"] == 2 and "ask" not in view, view
    assert "nothing verified" in say, say
    said = [s["say"] for s in stages]
    assert said[0] == "Refused attempt 2. It touches a path outside the owner's allowed folders.", said
    assert said[-1].startswith("All 2 attempts are used."), said
    assert rows("SELECT count(*) FROM checks WHERE space=?", view["space"]) == ran, "a refused change was checked"
    bundle = ask(env, action="evidence", run=live)["bundle"]
    assert bundle["state"] == "unverified" and bundle["simulated"] is False, bundle["state"]
    assert bundle["patch"] == "" and bundle["patch_sha256"] == "" and bundle["files"] == [], "an unverified patch was kept"
    assert [(a["standing"], a["by"]) for a in bundle["attempts"]] == [
        ("rejected", "model: builder"),
        ("refused", "model: builder"),
    ], bundle["attempts"]
    assert [(o["by"], o["verdict"]) for o in bundle["opinions"]] == [("owner", "reject")], bundle["opinions"]
    refuse(env, "has finished", action="resume", run=live)

    # ---- The owner's bounds hold whatever a reply says.
    def scripted_run(policy, *replies):
        view, stages, _ = call(env, action="begin", project=project, goal=GOAL, policy=policy, script=scripted(*replies))
        return view, [s["say"] for s in stages]

    # A closed path, an oversized change and a change that alters nothing.
    view, said = scripted_run(
        {"attempts": 4, "deny": ["src/calc.py"], "max_files": 1, "max_bytes": 128, "review": "off"},
        ("script: scout", EVIDENCE),
        ("script: planner", {"answer": "criteria", "criteria": criteria([("syntax", "passes")])}),
        ("script: builder", change(GOOD)),
        ("script: builder", {"answer": "change", "summary": "Two", "edits": [write("a", "1"), write("b", "2")]}),
        ("script: builder", change("x" * 129, "Big", "src/notes.txt")),
        ("script: builder", {"answer": "decline", "reason": "Out of ideas."}),
    )
    assert view["state"] == "unverified" and view["attempt"] == 4, view
    for needle in (
        "Refused attempt 1. It touches a path the owner's policy closes.",
        "Refused attempt 2. It changes 2 files. This run allows 1 to 1.",
        "Refused attempt 3. It writes 129 bytes. This run allows 128.",
        "Attempt 4 was declined.",
    ):
        assert needle in said, (needle, said)
    last = ask(env, action="evidence", run=view["id"])["bundle"]["attempts"][-1]
    assert last["reason"] == "The proposer declined. Out of ideas.", last
    assert rows("SELECT count(*) FROM checks WHERE space=?", view["space"]) == [(1,)], "a refused change was checked"

    # Without a review a passing change is verified. A change that breaks a
    # check that passed before is a regression, and an identical file is not
    # a change at all.
    view, said = scripted_run(
        {"attempts": 3, "review": "off"},
        ("script: scout", {"answer": "evidence", "paths": []}),
        ("script: planner", TRIPLE),
        ("script: builder", change(BROKEN)),
        ("script: builder", change(CALC, "Nothing")),
        ("script: builder", change(GOOD)),
    )
    assert view["state"] == "verified" and view["attempt"] == 3, (view["state"], said)
    assert "Attempt 1 does not stand. 2 checks do not pass. 1 of them passed before the change." in said, said
    assert "Attempt 2 could not be applied. This change leaves every file as it was." in said, said
    assert "Every check passes. This run asks for no review." in said, said
    bundle = ask(env, action="evidence", run=view["id"])["bundle"]
    assert bundle["opinions"] == [] and [a["standing"] for a in bundle["attempts"]] == ["failed", "refused", "verified"]

    # An edit can swap exact passages. One that is missing, ambiguous or
    # empty is refused with its reason, and nothing runs for it.
    def swap(*parts, path="src/calc.py"):
        parts = [{"find": find, "with": put} for find, put in parts]
        return {"answer": "change", "summary": "Swap", "edits": [{"edit": "replace", "path": path, "parts": parts}]}

    planned = criteria([("unit", "fails")], [{"edit": "replace", "path": "tests/test_calc.py", "parts": [
        {"find": "calc.double(4), 8)\n", "with": "calc.double(4), 8)\n        self.assertEqual(calc.triple(4), 12)\n"}
    ]}])
    view, said = scripted_run(
        {"attempts": 6, "review": "off", "max_bytes": 100},
        ("script: scout", EVIDENCE),
        ("script: planner", {"answer": "criteria", "criteria": planned}),
        ("script: builder", swap(("return n - n", "return 3 * n"))),
        ("script: builder", swap(("n", "m"))),
        ("script: builder", swap(("", "m"))),
        ("script: builder", swap(("a", "b"), path="src/missing.py")),
        ("script: builder", swap(("calc.double", "calc.single"), path="tests/test_calc.py")),
        ("script: builder", swap(("return n + n\n", "return n + n\n\n\ndef triple(n):\n    return n\n"), ("return n\n", "return 3 * n\n"))),
    )
    assert view["state"] == "verified" and view["attempt"] == 6, (view["state"], said)
    assert "Refused attempt 1. A passage it replaces could not be matched to its file." in said, said
    assert "Refused attempt 5. It touches a path the frozen criteria protect." in said, said
    bundle = ask(env, action="evidence", run=view["id"])["bundle"]
    for attempt, needle in zip(bundle["attempts"], ("not in the file", "more than once", "name each one", "cannot be edited in part")):
        assert attempt["standing"] == "refused" and needle in attempt["reason"], attempt
    assert "+    return 3 * n" in bundle["patch"] and "-    return n + n" not in bundle["patch"], bundle["patch"]
    assert "+        self.assertEqual(calc.triple(4), 12)" in bundle["patch"], bundle["patch"]
    swapped = view["id"]
    # Adding to an earlier test file is ordinary.
    assert "altered" not in view and "altered" not in bundle, view["altered"]

    # Rewriting what an earlier test expects can also make checks pass, so
    # the result says so.
    planned = criteria([("unit", "fails")], [{"edit": "replace", "path": "tests/test_calc.py", "parts": [
        {"find": "calc.double(4), 8)\n", "with": "calc.double(4), 12)\n"}
    ]}])
    view, said = scripted_run(
        {"attempts": 1, "review": "off"},
        ("script: scout", EVIDENCE),
        ("script: planner", {"answer": "criteria", "criteria": planned}),
        ("script: builder", swap(("return n + n", "return 3 * n"))),
    )
    assert view["state"] == "verified" and view["altered"] == ["tests/test_calc.py"], (view["state"], said)
    code, events = exchange(env, {"action": "run", "run": view["id"]})
    assert "removes or rewrites lines in 1 test file you already had" in events[-1]["say"], events[-1]["say"]
    assert ask(env, action="evidence", run=view["id"])["bundle"]["altered"] == view["altered"]

    # A test that searches the code passes whatever it does. Formation asks
    # once for a better one.
    hollow = criteria([("unit", "fails")], [{"edit": "write", "path": "tests/test_words.py", "text": (
        "import unittest\n\n\nclass Words(unittest.TestCase):\n"
        "    def test_words(self):\n"
        "        with open(\"src/calc.py\") as f:\n"
        "            self.assertIn(\"def triple\", f.read())\n"
    )}])
    planner = ("script: planner", {"answer": "criteria", "criteria": hollow})
    view, said = scripted_run(
        {"attempts": 1, "review": "off"},
        ("script: scout", EVIDENCE), planner, ("script: planner", TRIPLE), ("script: builder", change(GOOD)),
    )
    assert view["state"] == "verified" and "searching" not in view, (view["state"], said)
    assert "searches the code instead of running it. Asked once" in " ".join(said), said
    # If the same test comes back it is kept, and the owner is told. Here it
    # passes on a function that is wrong.
    view, said = scripted_run(
        {"attempts": 1, "review": "off"},
        ("script: scout", EVIDENCE), planner, planner, ("script: builder", change(WRONG)),
    )
    assert view["state"] == "verified" and view["searching"] == ["tests/test_words.py"], (view["state"], said)
    code, events = exchange(env, {"action": "run", "run": view["id"]})
    assert "1 of its test files searches the code and does not run it" in events[-1]["say"], events[-1]["say"]
    assert ask(env, action="evidence", run=view["id"])["bundle"]["searching"] == view["searching"]

    # An advisory opinion is recorded and changes nothing.
    view, said = scripted_run(
        {"attempts": 1, "review": "advisory"},
        ("script: scout", EVIDENCE),
        ("script: planner", TRIPLE),
        ("script: builder", change(GOOD)),
        ("script: reviewer", {"answer": "review", "verdict": "reject", "findings": ["Prefer n * 3."]}),
    )
    assert view["state"] == "verified", (view["state"], said)
    bundle = ask(env, action="evidence", run=view["id"])["bundle"]
    assert [(o["by"], o["verdict"]) for o in bundle["opinions"]] == [("script: reviewer", "reject")], bundle["opinions"]

    # Criteria that do not hold twice end the run with nothing changed.
    vacuous = {"answer": "criteria", "criteria": criteria([("unit", "fails")])}
    view, said = scripted_run({"attempts": 1}, ("script: scout", EVIDENCE), ("script: planner", vacuous), ("script: planner", vacuous))
    assert view["state"] == "unverified" and view["attempt"] == 0, view
    assert said[-1].endswith("Check unit passed. That was the second set. Nothing is verified."), said
    assert ask(env, action="patch", space=view["space"])["files"] == []

    # A script that runs out leaves the run waiting. Changing the owner's
    # runner after the criteria are frozen stops the run until it is restored.
    view, said = scripted_run({"attempts": 1, "review": "off"}, ("script: scout", EVIDENCE), ("script: planner", TRIPLE))
    pinned = view["id"]
    assert view["state"] == "waiting" and view["stage"] == "propose" and view["simulated"] is True, view
    other = {**runner, "env": {"CHANGED": "yes"}}
    assert ask(env, action="save_runner", project=project, previous=1, runner=other)["digest"] != grant["digest"]
    view, stages, _ = reply(env, pinned, view["step"], "owner", **change(GOOD))
    assert view["state"] == "stopped" and view["stage"] == "test", view
    assert stages[-1]["say"].startswith("The runner changed after the criteria were frozen."), stages
    view, stages, _ = call(env, action="resume", run=pinned)
    assert view["state"] == "stopped" and stages[-1]["say"].startswith("The runner changed"), (view, stages)
    assert ask(env, action="save_runner", project=project, previous=2, runner=runner)["digest"] == grant["digest"]
    view, stages, _ = call(env, action="resume", run=pinned)
    assert view["state"] == "verified", (view, stages)

    # ---- The grant is tried on the untouched code before anyone is asked.
    # What each check does there goes to whoever defines success.
    view, said = scripted_run({"rehearse": True, "review": "off"}, ("script: scout", EVIDENCE))
    assert said[2:5] == [f"On the untouched code, check {name} passed." for name in ("unit", "syntax", "soak")], said
    assert said[5] == "3 of 3 granted checks passed on the untouched code.", said
    assert [c["now"] for c in view["ask"]["checks"]] == ["passed"] * 3, view["ask"]["checks"]
    tried = view["id"]

    # One failing check is passed on with its output. When none passes the run
    # stops before any request. The owner can correct the grant and resume.
    def grant_only(previous, *names, broken=False):
        checks = [c for c in runner["checks"] if c["name"] in names]
        if broken:
            checks = [{**c, "argv": ["python3", "-B", "-c", "raise SystemExit('no compiler here')"]} for c in checks]
        return ask(env, action="save_runner", project=project, previous=previous, runner={**runner, "checks": checks})

    grant_only(3, "unit", "syntax", broken=True)
    view, said = scripted_run({"rehearse": True, "review": "off"}, ("script: scout", EVIDENCE))
    assert view["state"] == "stopped" and view["stage"] == "inspect" and "ask" not in view, view
    assert said[-1].startswith("None of the granted checks passes on the untouched code"), said
    broken = view["id"]
    grant_only(4, "unit", "syntax")
    view = ask(env, action="resume", run=broken)
    assert view["state"] == "waiting" and [c["now"] for c in view["ask"]["checks"]] == ["passed"] * 2, view
    grant_only(5, "unit", "syntax", broken=True)
    view, said = scripted_run({"rehearse": True, "review": "off"}, ("script: scout", EVIDENCE))
    # Resuming with the same grant goes on, and says what failed.
    view = ask(env, action="resume", run=view["id"])
    assert view["state"] == "waiting" and "no compiler here" in view["ask"]["checks"][0]["output"], view
    insisted = view["id"]
    assert ask(env, action="save_runner", project=project, previous=6, runner=runner)["digest"] == grant["digest"]
    for extra in (swapped, tried, broken, insisted):
        ask(env, action="discard", run=extra, confirmed=True)

    # ---- Granted checks outside the criteria are run again after the change.
    # One that already failed shows only what is new, and none of them decides.
    style = """
import ast, pathlib, sys
bad = 0
for path in sorted(pathlib.Path("src").glob("*.py")):
    for node in ast.walk(ast.parse(path.read_text())):
        if isinstance(node, ast.FunctionDef) and not ast.get_docstring(node):
            bad += 1
            print(f"{path}:{node.lineno}: {node.name} has no docstring")
print(f"{bad} problems")
sys.exit(bad > 0)
"""
    small = """
import pathlib, sys
sys.exit(len(pathlib.Path("src/calc.py").read_text().splitlines()) > 8)
"""
    extra = [
        {"name": name, "argv": ["python3", "-B", "-c", text], "limits": limits()}
        for name, text in (("style", style), ("small", small))
    ]
    quick = [c for c in runner["checks"] if c["name"] != "soak"]
    ask(env, action="save_runner", project=project, previous=7, runner={**runner, "checks": quick + extra})
    # Lines above the old fault move it. That is not a new fault.
    documented = "# Sums.\n" + CALC + '\n\ndef triple(n):\n    """Three times n."""\n    return 3 * n\n'
    plain = "# Sums.\n\n\n" + CALC + "\n\ndef triple(n):\n    return 3 * n\n"
    opening = [("script: scout", EVIDENCE), ("script: planner", TRIPLE)]
    view, said = scripted_run(
        {"rehearse": True, "review": "off"}, *opening, ("script: builder", change(documented))
    )
    asides = {a["check"]: a for a in view["beside"]}
    assert view["state"] == "verified" and set(asides) == {"style", "small"}, view
    assert (asides["style"]["before"], asides["style"]["after"]) == ("failed", "failed"), asides
    assert "added" not in asides["style"] and "partial" not in asides["style"], asides
    assert "Outside the criteria, check style still fails as it did before the change." in said, said
    assert "Outside the criteria, check small passed." in said, said
    same = view["id"]
    # A rejected change goes back with the new lines. Only then are they sent.
    view, said = scripted_run(
        {"rehearse": True, "review": "required"}, *opening, ("script: builder", change(plain))
    )
    assert view["state"] == "waiting" and view["ask"]["ask"] == "review", view
    shown = {a["check"]: a for a in view["ask"]["beside"]}
    assert shown["style"]["added"] == ["src/calc.py:8: triple has no docstring"], shown
    assert (shown["small"]["before"], shown["small"]["after"]) == ("passed", "failed"), shown
    assert "after_result" not in shown["style"], shown
    view, _, _ = reply(env, view["id"], view["step"], "Matt", answer="review", verdict="reject", findings=["Add a docstring."])
    assert view["ask"]["ask"] == "change" and "beside" not in view, view
    lessons = [(f["kind"], f["name"], f.get("output", "")) for f in view["ask"]["feedback"]]
    assert [k for k, *_ in lessons[:2]] == ["tried", "review"] and ("beside", "style", "src/calc.py:8: triple has no docstring") in lessons, lessons
    view, _, _ = reply(env, view["id"], view["step"], "Ada", **change(plain, "Add triple again"))
    # A third try hears both reviews, and sees only the last change.
    view, _, _ = reply(env, view["id"], view["step"], "Matt", answer="review", verdict="reject", findings=["Say why."])
    lessons = [(f["kind"], f["name"], f["detail"]) for f in view["ask"]["feedback"]]
    assert lessons[0] == ("earlier", "attempt 1", "Add a docstring.") and lessons[1][:2] == ("tried", "attempt 2"), lessons
    assert lessons[2] == ("review", "Matt", "Say why."), lessons
    view, _, _ = reply(env, view["id"], view["step"], "Ada", **change(plain, "Add triple once more"))
    view, _, say = reply(env, view["id"], view["step"], "Matt", answer="review", verdict="accept", findings=[])
    assert view["state"] == "verified" and "2 checks outside the criteria may be worse than before" in say, say
    bundle = ask(env, action="evidence", run=view["id"])["bundle"]
    kept = {r["id"] for r in bundle["results"]}
    assert {a["after_result"] for a in bundle["beside"]} | {a["before_result"] for a in bundle["beside"]} <= kept, bundle["beside"]
    assert ask(env, action="save_runner", project=project, previous=8, runner=runner)["digest"] == grant["digest"]
    for extra_run in (same, view["id"]):
        ask(env, action="discard", run=extra_run, confirmed=True)

    # ---- The list, removal and the ledger.
    linked, _, say = call(env, action="projects")
    assert linked["kind"] == "projects" and [p["project"] for p in linked["projects"]] == [project], linked
    assert say.startswith("1 linked project. ") and say.endswith(" open."), say
    listed = ask(env, action="runs", project=project)["runs"]
    unsettled = sum(r["state"] in ("working", "waiting", "stopped") for r in listed)
    checks = len(ask(env, action="runner", project=project)["runner"]["checks"])
    assert linked["projects"][0] == {"project": project, "name": "Calculator", "runs": len(listed), "open": unsettled, "checks": checks}
    assert len(listed) == 10 and {r["id"] for r in listed} >= {done, live, pinned}, listed
    assert sorted(r["state"] for r in listed) == ["unverified"] * 3 + ["verified"] * 7, listed
    assert sum(r["simulated"] for r in listed) == 9
    assert rows("PRAGMA user_version") == [(21,)]
    assert rows("SELECT count(*) FROM checks WHERE settled=0") == [(0,)]
    refuse(env, "private copies", action="unlink", project=project, confirmed=True)
    refuse(env, "Confirm removal", action="discard", run=done, confirmed=False)
    refuse(env, "no longer exists", action="run", run="0" * 32)
    refuse(env, "no longer exists", action="run", run="../" + "0" * 29)
    spaces = data / "formation/workbench"
    for brief in listed:
        gone = ask(env, action="run", run=brief["id"])["space"]
        assert (spaces / gone).is_dir()
        ask(env, action="discard", run=brief["id"], confirmed=True)
        assert not (spaces / gone).exists(), "a discarded run left its copy"
    for table in ("runs", "steps", "spaces", "marks", "checks"):
        assert rows(f"SELECT count(*) FROM {table}") == [(0,)], table
    ask(env, action="unlink", project=project, confirmed=True)
    assert git(source, "rev-parse", "HEAD").strip() == first and git(source, "status", "--porcelain") == ""
    assert scopes() == baseline_scopes, "a check scope was left behind"


if __name__ == "__main__":
    home = Path(tempfile.mkdtemp(prefix="formation-cycle-"))
    try:
        test(home)
    finally:
        for worker in STARTED:
            if worker.poll() is None:
                worker.kill()
        subprocess.run(["chmod", "-R", "u+rwX", str(home)], check=False)
        shutil.rmtree(home, ignore_errors=True)
    print(
        "Scripted and answered runs reached verified patches through all thirteen stages. "
        "Wrong, protected, oversized and out-of-policy changes were refused or rolled back. "
        "A killed worker and a stopped check both resumed. The linked files were left alone."
    )
