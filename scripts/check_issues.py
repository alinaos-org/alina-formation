"""Check that issues and failed checks on GitHub become goals, and nothing else does.

GitHub is a stand-in: a program called gh that answers from one file and
refuses to write. Every client is a synthetic script. No account, model or
network is used. The check covers reading issues, the owner's own label,
labels that others or a form put on, words changed after the label, one start
for each labelling, the daily limit, a stop, a lost worker, two workers at
once, another account, another repository, GitHub being away, failed checks
with their records, commits this computer lacks, and the formation command.
"""

import json
import os
import signal
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path

import check_cycle as cyc
from check_cycle import GOAL, GOOD, ROOT, TRIPLE, ask, call, change, exchange, git, refuse, start, wait_for
from check_live import CLIENT

NAME = "acme/calculator"
ACCEPT = {"answer": "review", "verdict": "accept", "findings": ["It meets the criteria."]}
ANSWERS = {"evidence": cyc.EVIDENCE, "criteria": TRIPLE, "change": change(GOOD), "review": ACCEPT}
CLAUDE, CODEX = {"client": "claude"}, {"client": "codex"}
WHO = {"policy": {"consults": 6}, "advisor": CLAUDE, "reviewer": CODEX}

# What the worker uses of gh. It reads, and anything else ends the check.
GH = r"""#!PYTHON -IB
import json, sys
from pathlib import Path

home = Path(HOME)
a = sys.argv[1:]
with (home / "gh.log").open("a") as log:
    log.write(json.dumps(a) + "\n")
hub = json.loads((home / "hub.json").read_text())


def missing():
    print(json.dumps({"message": "Not Found", "status": "404"}))
    sys.exit(1)


if hub.get("down"):
    sys.exit(1)
top = "repos/NAME"
if a[:2] == ["api", "graphql"]:
    given = dict(v.split("=", 1) for v in a[3::2])
    query = given["query"]
    assert query.startswith("query(") and "mutation" not in query, query
    if [given["owner"], given["name"]] != "NAME".split("/") or hub.get("hidden"):
        print(json.dumps({"data": {"repository": None}, "errors": [{"type": "NOT_FOUND"}]}))
        sys.exit(1)
    if "issue(number:" in query:
        number = int(query.split("issue(number:")[1].split(")")[0])
        found = next((i for i in hub["issues"] if i["number"] == number), None)
        answer = {"data": {"repository": {"issue": found}}}
        if not found:
            answer["errors"] = [{"type": "NOT_FOUND"}]
        print(json.dumps(answer))
        sys.exit(0 if found else 1)
    label = given.get("label", "").lower()
    found = [
        i for i in hub["issues"]
        if i["state"] == "OPEN" and (not label or label in [n["name"].lower() for n in i["labels"]["nodes"]])
    ]
    answer = {"issues": {"pageInfo": {"hasNextPage": False}, "nodes": found}}
    print(json.dumps({"data": {"viewer": {"login": hub["viewer"]}, "repository": answer}}))
else:
    assert a[:3] == ["api", "--method", "GET"] and len(a) == 4, a
    where = a[3].split("?")[0]
    if where == top:
        print(json.dumps({"default_branch": "main", "private": False, "archived": False, "permissions": {"push": True}}))
    elif where == top + "/git/ref/heads/main" and hub["tip"]:
        print(json.dumps({"object": {"sha": hub["tip"]}}))
    elif where.startswith(top + "/compare/"):
        print(json.dumps({"status": "identical"}))
    elif where == top + "/commits/" + hub["tip"] + "/check-runs":
        print(json.dumps({"check_runs": hub["runs"]}))
    elif where == top + "/commits/" + hub["tip"] + "/status":
        print(json.dumps({"statuses": hub["statuses"]}))
    elif where.startswith(top + "/actions/jobs/") and where.split("/")[-2] in hub["logs"]:
        sys.stdout.write(hub["logs"][where.split("/")[-2]])
    else:
        missing()
"""


def at(minute):
    return f"2027-01-01T10:{minute:02}:00Z"


def label(minute, by="matt", name="formation"):
    return {"createdAt": at(minute), "actor": by and {"login": by}, "label": {"name": name}}


def issue(number, title, *events, body="It is taken today.", by="eve", edited=None, state="OPEN", labels=("formation",)):
    return {
        "number": number, "title": title, "bodyText": body, "state": state, "lastEditedAt": edited,
        "author": {"login": by}, "labels": {"nodes": [{"name": n} for n in labels]},
        "timelineItems": {"nodes": list(events)},
    }  # fmt: skip


def test(home):
    data = home / "data"
    profile = data / "formation"
    fake = CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}")
    for old, new in [
        ("def record(prompt):\n", "asked=[]\ndef record(prompt):\n    asked.append(prompt)\n"),
        (
            '    file=root/"synthesis"\n',
            '    file=root/("answer-"+json.loads(asked[-1].split("REQUEST\\n")[1])["ask"])\n',
        ),
    ]:
        assert fake.count(old) == 1, old
        fake = fake.replace(old, new)
    tools = home / "bin"
    tools.mkdir()
    gh = GH.replace("PYTHON", sys.executable, 1).replace("HOME", repr(str(home)), 1).replace("NAME", NAME)
    for name, text in (("codex", fake), ("claude", fake), ("gh", gh)):
        (tools / name).write_text(text)
        (tools / name).chmod(0o700)
    real = str(Path(cyc.shutil.which("git")).resolve())
    (tools / "git").symlink_to(real)
    for sub in ("", "codex", "claude", "claude/config"):
        (profile / sub).mkdir(parents=True, exist_ok=True, mode=0o700)
    (profile / "claude/claude").symlink_to(tools / "claude")
    for name in ("codex", "claude"):
        for kind, answer in ANSWERS.items():
            (profile / name / f"answer-{kind}").write_text(json.dumps(answer))
    room = home / "room"
    battery = room / "sys/class/power_supply/BAT0"
    for folder in (room / "proc/pressure", battery):
        folder.mkdir(parents=True)
    (room / "proc/meminfo").write_text(f"MemTotal: 64000000 kB\nMemAvailable: {32_000 * 1024} kB\n")
    (room / "proc/loadavg").write_text("0.10 0.10 0.10 1/100 1\n")
    (room / "proc/pressure/memory").write_text("some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n")
    for name, value in [("type", "Battery"), ("status", "Discharging"), ("capacity", 90)]:
        (battery / name).write_text(f"{value}\n")
    env = {
        "HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": str(tools),
        "FORMATION_SYNTHETIC_ROOM": str(room),
    }  # fmt: skip

    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(cyc.CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    first = git(source, "rev-parse", "HEAD").strip()
    git(source, "commit", "-q", "--allow-empty", "-m", "Second")
    second = git(source, "rev-parse", "HEAD").strip()
    git(source, "commit", "-q", "--allow-empty", "-m", "Not pushed yet")
    project = ask(env, action="adopt", root=str(source))["project"]
    found = ask(
        {**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])},
        action="toolchain", programs=["python3", "sh", "env"],
    )  # fmt: skip
    small = cyc.limits(memory_mib=256, cpus=1)
    checks = {
        "unit": ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"],
        "syntax": ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"],
    }
    runner = {
        "schema": "formation.runner/1", "roots": found["roots"], "path": found["path"],
        "checks": [{"name": name, "argv": argv, "limits": small} for name, argv in checks.items()],
    }  # fmt: skip
    ask(env, action="save_runner", project=project, previous=0, runner=runner)

    def hub(**changed):
        path = home / "hub.json"
        now = json.loads(path.read_text()) if path.exists() else {}
        now.update(changed)
        path.write_text(json.dumps(now))
        return now

    def issues(*all):
        hub(issues=list(all))

    def asked():
        path = home / "gh.log"
        return len(path.read_text().splitlines()) if path.exists() else 0

    def sent():
        path = profile / "claude/requests"
        return path.read_text() if path.exists() else ""

    def queue():
        return ask(env, action="queue")

    def items():
        return sorted(queue()["items"], key=lambda i: i["id"])

    def numbers():
        return [i["origin"]["number"] for i in items() if "number" in i.get("origin", {})]

    def old():
        """Let the last look be long ago."""
        with sqlite3.connect(profile / "workbench.sqlite3") as db:
            db.execute("UPDATE watches SET looked=1")

    def attend():
        old()
        return cyc.finish(start(env, action="attend"), seconds=90)[0]

    def only():
        [w] = queue()["watches"]
        return {"note": "", "stuck": False, **w}

    def views():
        return [ask(env, action="run", run=r["id"]) for r in ask(env, action="runs", project=project)["runs"]]

    hub(viewer="matt", tip=second, runs=[], statuses=[], logs={})
    seven = issue(7, "Refuse a negative price", label(5), edited=at(1))
    issues(
        seven,
        issue(8, "Somebody else's idea", label(5, by="eve")),
        issue(9, "Edited afterwards", label(5), edited=at(9)),
        issue(10, "Renamed afterwards", label(5), {"renamed": at(9)}),
        issue(11, "Nobody labelled this", labels=("bug",)),
        issue(12, "Closed", state="CLOSED"),
    )

    # ---- Without a repository on GitHub there is nothing to read.
    refuse(env, "github.com only", action="issues", project=project)
    git(source, "remote", "add", "origin", f"git@github.com:{NAME}.git")

    # ---- Reading issues starts nothing.
    seen = ask(env, action="issues", project=project)
    assert seen["repository"] == NAME and [i["number"] for i in seen["issues"]] == [7, 8, 9, 10, 11], seen
    goal = seen["issues"][0]["goal"]
    assert goal.startswith("Refuse a negative price\n\n") and "written by eve" in goal and "It is taken today." in goal
    bugs = ask(env, action="issues", project=project, label="bug")["issues"]
    assert [i["number"] for i in bugs] == [11] and bugs[0]["labels"] == ["bug"]
    [one] = ask(env, action="issues", project=project, number=7)["issues"]
    assert one["goal"] == goal and one["by"] == "eve"
    refuse(env, "is closed", action="issues", project=project, number=12)
    refuse(env, "no issue 99", action="issues", project=project, number=99)
    refuse(env, "name of a label", action="issues", project=project, label="a\nb")
    hub(hidden=True)
    refuse(env, "does not show", action="issues", project=project)
    hub(hidden=False, down=True)
    assert exchange(env, dict(action="issues", project=project))[0] == 1
    hub(down=False)
    (tools / "gh").rename(tools / "gone")
    refuse(env, "gh", action="issues", project=project)
    (tools / "gone").rename(tools / "gh")
    assert not views() and not items() and not sent()

    # ---- The owner starts one by hand. It keeps where it came from.
    for odd in ("acme/../other", "acme", "-x/y", "a/b?c"):
        wrong = dict(action="enqueue", project=project, goal=GOAL, origin={"from": "issue", "repository": odd, "number": 1}, **WHO)
        assert exchange(env, wrong)[0] == 1, odd
    mine = {"from": "issue", "repository": NAME, "number": 11}
    [entry] = ask(env, action="enqueue", project=project, goal=bugs[0]["goal"], origin=mine, **WHO)["items"]
    assert entry["origin"] == mine and not sent()
    ask(env, action="dequeue", item=entry["id"])

    # ---- Who may be asked is settled before anything can start.
    def watch(ok=None, **more):
        action = {"action": "watch", "project": project, "source": {"on": "issues", "label": "formation"}, "daily": 2, **WHO, **more}
        return refuse(env, ok, **action) if ok else ask(env, **action)

    watch("goals a day", daily=0)
    watch("goals a day", daily=13)
    watch("label or branch", source={"on": "issues", "label": " x"})
    watch("label or branch", source={"on": "checks", "branch": "-x"})
    watch("no branch", source={"on": "checks", "branch": "gone"})
    watch("look for work itself", policy={"consults": 6, "shift": {"most": 1, "minutes": 0}})
    assert exchange(env, {"action": "watch", "project": project, "source": {"on": "issues", "label": "x"}, "daily": 1, "policy": {"consults": 6}, "advisor": CLAUDE})[0] != 0  # fmt: skip
    assert not queue().get("watches")
    watch()
    w = only()
    assert (w["account"], w["repository"], w["daily"], w["used"], w["looked"]) == ("matt", NAME, 2, 0, 0), w
    assert not items() and not sent(), "saving it started something"

    # ---- Only the owner's label on the words as they are starts work.
    attend()
    assert numbers() == [7], items()
    [entry] = items()
    assert entry["outcome"] == "verified" and entry["goal"] == goal, entry
    [run] = views()
    assert run["origin"] == {"from": "issue", "repository": NAME, "number": 7} and run["goal"] == goal
    assert "It is taken today." in sent() and "Somebody else's idea" not in sent()
    w = only()
    assert w["used"] == 1 and w["stuck"] and "edited after you labelled it" in w["note"] and "1 more" in w["note"], w
    offer = ask(env, action="pull_request", run=run["id"])["offer"]
    assert offer["body"].rstrip().endswith("Closes #7."), offer["body"]

    # ---- One labelling starts one run, whatever happens to the issue later.
    attend()
    issues(issue(7, "Refuse a negative price, and more", label(5), {"renamed": at(20)}, edited=at(21)))
    attend()
    assert numbers() == [7] and not only()["stuck"], only()
    # Somebody else's label after the owner's does not count, and neither does
    # one whose author GitHub no longer knows.
    issues(issue(7, "Changed", label(5), label(25, by="eve")), issue(8, "No author", label(5, by=None)))
    attend()
    assert numbers() == [7] and "not labelled by matt" in only()["note"] and not only()["stuck"], only()

    # ---- The owner's next label asks again, up to the daily limit.
    issues(issue(7, "Changed", label(5), label(30), edited=at(29)), issue(13, "One too many", label(31)))
    attend()
    assert numbers() == [7, 7] and "one day are used" in only()["note"], (items(), only())
    watch(daily=6)
    attend()
    assert numbers() == [7, 7, 13] and only()["used"] == 3, only()

    # ---- A stop holds. Nothing is even read until the owner ends it.
    issues(issue(14, "After a stop", label(40)))
    ask(env, action="stop_queue")
    before = asked()
    attend()
    assert asked() == before and numbers() == [7, 7, 13]
    policy = queue()["policy"]
    ask(env, action="set_queue", previous=policy["revision"], paused=False, slots=1)

    # ---- Another account, another repository and no answer start nothing.
    hub(viewer="mallory")
    attend()
    assert only()["stuck"] and "another account" in only()["note"]
    hub(viewer="matt", down=True)
    attend()
    assert only()["stuck"] and len(numbers()) == 3
    hub(down=False)
    git(source, "remote", "set-url", "origin", "https://github.com/acme/other.git")
    attend()
    assert only()["stuck"] and "another repository" in only()["note"]
    git(source, "remote", "set-url", "origin", f"https://github.com/{NAME}")

    # ---- Two workers at once take it once, and a lost one is replaced.
    old()
    both = [start(env, action="attend") for _ in range(2)]
    for worker in both:
        cyc.finish(worker, seconds=90)
    assert numbers() == [7, 7, 13, 14] and not only()["stuck"], (items(), only())
    hold = profile / "claude/hold"
    hold.write_text("")
    issues(issue(15, "A lost worker", label(41)))
    before = len(sent().splitlines())
    old()
    worker = start(env, action="attend")
    wait_for(lambda: len(sent().splitlines()) > before, "the request")
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    hold.unlink()
    attend()
    assert numbers() == [7, 7, 13, 14, 15], "a lost worker started it twice"

    # ---- Nothing looks by itself unless it is woken, and the owner can look.
    issues(issue(16, "By hand", label(42)))
    old()
    before = asked()
    queue()
    assert asked() == before
    refuse(env, "Confirm", action="watch_now", watch=only()["id"])
    cyc.finish(start(env, action="watch_now", watch=only()["id"], confirmed=True), seconds=90)
    assert numbers()[-1] == 16 and items()[-1]["outcome"] == "verified", items()

    # ---- Ending it takes back what waits, and setting it up again repeats nothing.
    ask(env, action="end_watch", watch=only()["id"])
    assert not queue().get("watches")
    refuse(env, "no longer listed", action="end_watch", watch=1)
    count = len(numbers())
    watch(daily=12)
    attend()
    assert len(numbers()) == count, "an old label started work again"
    ask(env, action="end_watch", watch=only()["id"])

    # ---- Failed checks. The owner has a newer commit that is not there yet.
    for r in views():
        ask(env, action="discard", run=r["id"], confirmed=True)
    hub(tip=first)
    watch(source={"on": "checks"}, daily=12)
    assert only()["source"] == {"on": "checks", "branch": "main"}, only()

    def job(number, name, conclusion, status="completed", app="github-actions"):
        return {"id": number, "name": name, "status": status, "conclusion": conclusion, "app": {"slug": app}}

    def repairs():
        return [i for i in items() if i.get("origin", {}).get("from") == "checks"]

    hub(runs=[job(1, "build", "success"), job(2, "test", None, "in_progress")])
    attend()
    assert not repairs() and "still running" in only()["note"] and not only()["stuck"]
    hub(runs=[job(1, "build", "success"), job(2, "skipped", "skipped"), job(3, "old", "cancelled")])
    attend()
    assert not repairs() and not only()["note"], only()
    log = "".join(f"2027-01-01T10:00:00.0000000Z {line}\n" for line in (
        "An early line " + "x" * 1200, "\x1b[31mFAILED\x1b[0m tests/test_calc.py", "##[error]Process completed with exit code 1.", "Post job cleanup.",
    ))  # fmt: skip
    hub(runs=[job(1, "build", "success"), job(2, "test", "failure"), job(4, "scan", "failure", app="other")],
        statuses=[{"context": "deploy", "state": "error"}], logs={"2": log, "4": "never read"})  # fmt: skip
    attend()
    [entry] = repairs()
    assert entry["outcome"] == "verified", entry
    assert entry["origin"] == {"from": "checks", "repository": NAME, "branch": "main", "commit": first}
    text = entry["goal"]
    assert text.startswith("Correct what fails on GitHub: test, scan, deploy\n"), text
    assert "FAILED tests/test_calc.py\n##[error]Process completed" in text, text
    for never in ("early line", "cleanup", "never read", "\x1b", "0000000Z"):
        assert never not in text, text
    # The run starts from the commit that failed, not from the owner's newest.
    done = ask(env, action="deliver", run=entry["run"], branch="repair", confirmed=True)
    assert git(source, "rev-parse", "repair~1").strip() == first, done
    assert "Closes" not in ask(env, action="pull_request", run=entry["run"])["offer"]["body"]
    attend()
    assert len(repairs()) == 1, "one commit was repaired twice"

    # ---- A newer commit that fails asks again. A result nobody took up does not.
    hub(tip="d" * 40)
    attend()
    assert only()["stuck"] and "git fetch" in only()["note"] and len(repairs()) == 1, only()
    hub(tip=second)
    attend()
    assert len(repairs()) == 2 and repairs()[-1]["origin"]["commit"] == second, (repairs(), only())
    third = git(source, "rev-parse", "HEAD").strip()
    hub(tip=third)
    attend()
    assert only()["stuck"] and "waits for you" in only()["note"] and len(repairs()) == 2, only()
    ask(env, action="discard", run=repairs()[-1]["run"], confirmed=True)
    attend()
    assert [i["origin"]["commit"] for i in repairs()][-1] == third
    ask(env, action="end_watch", watch=only()["id"])

    # ---- The same with the command.
    package = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve() / "bin"
    typed = {**env, "PATH": ":".join([str(package), str(tools), os.environ["PATH"]]), "TERM": "dumb"}

    def formation(*args, code=0):
        run = subprocess.run(
            [str(package / "formation"), *args], env=typed, cwd=source, stdin=subprocess.DEVNULL,
            capture_output=True, text=True, timeout=120, check=False,
        )  # fmt: skip
        assert run.returncode == code, (args, run.returncode, run.stdout[-3000:], run.stderr)
        return run.stdout + run.stderr

    who = ("--answers", "claude", "--reviews", "codex", "--requests", "6")
    issues(issue(20, "From the terminal", label(50), body="Say why."), issue(21, "Another", labels=()))
    told = formation("issues")
    assert "20  From the terminal  [formation]" in told and "21  Another" in told, told
    told = formation("issues", "20")
    assert "Say why." in told and "formation improve --issue 20" in told, told
    assert json.loads(formation("issues", "20", "--json").splitlines()[-1])["view"]["issues"][0]["number"] == 20
    told = formation("improve", "--issue", "20", *who, code=2)
    assert "This is what the models get" in told and "Say why." in told and "Add --yes" in told, told
    assert "by its number" in formation("improve", "--issue", "x", *who, code=2)
    told = formation("improve", "--issue", "20", "--queue", "--yes", *who, "Keep the old order")
    last = items()[-1]
    assert last["goal"].startswith("Keep the old order\n\nFrom the terminal") and last["origin"]["number"] == 20, last
    ask(env, action="dequeue", item=last["id"])
    assert "Nothing on GitHub starts work" in formation("watch")
    told = formation("watch", "issues", "--daily", "3", *who, code=2)
    assert "1 open issue has it" in told and "Up to 3 goals a day" in told and "Add --yes" in told, told
    assert not queue().get("watches")
    assert "goes with" in formation("watch", "issues", "--branch", "main", *who, "--yes", code=2)
    told = formation("watch", "issues", "--daily", "3", *who, "--yes")
    assert "issues you label formation" in told and "formation queue background on" in told, told
    number = str(only()["id"])
    assert "GitHub starts work" in formation("queue")
    assert "Add --yes" in formation("watch", "now", number, code=2)
    # Setting it up again does not begin a new day.
    assert only()["used"] > 3 and "one day are used" in formation("watch", "now", number, "--yes")
    formation("watch", "issues", "--daily", "12", *who, "--yes")
    assert str(only()["id"]) == number
    told = formation("watch", "now", number, "--yes", "--follow")
    last = items()[-1]
    assert last["origin"].get("number") == 20 and last["outcome"] == "verified", (last, told, only())
    assert f"From issue 20 of {NAME}: https://github.com/{NAME}/issues/20" in formation("show", last["run"])
    assert "starts nothing more" in formation("watch", "end", number) and not queue().get("watches")

    # ---- Everything that was asked of GitHub only read.
    for line in (home / "gh.log").read_text().splitlines():
        a = json.loads(line)
        assert a[:3] == ["api", "--method", "GET"] or a[:4:3] == ["api", a[3]] and a[1] == "graphql", a
    print(
        "A stand-in for GitHub turned issues and failed checks into goals: only the owner's label on unchanged words, "
        "once each, within a daily limit, through stops, lost workers, other accounts and repositories, failed checks "
        "with their records, and the formation command passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-issues-") as tmp:
        try:
            test(Path(tmp))
        finally:
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
