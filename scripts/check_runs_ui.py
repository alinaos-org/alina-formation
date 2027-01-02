"""Walk through development runs in the packaged desktop on a private display.

A project is linked, its checks are granted and a reviewer is chosen by
keyboard. A synthetic repository and recorded replies. No model, account or network is
used. The check reads what the window says through an isolated accessibility
bus, compares it with the headless worker and saves screenshots under
target/runs-check. Pass a package root to check a build other than ./result.
"""

import json
import os
import sys
from pathlib import Path
from time import monotonic, sleep

import check_cycle as fx
import check_issues as github
import check_native
import dbus
from bench import ROOT, display, host_env, process
from check_accessibility import TOOLS, accessibility_bus, inspect, isolated
from check_live import CLIENT
from check_native import Walkthrough

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
OUT = ROOT / "target/runs-check"
# Already fails on the first commit, and prints one more line for each function.
STYLE = """
import re, sys
found = re.findall(r"def (\\w+)", open("src/calc.py").read())
print("\\n".join(f"{name} has no docstring" for name in found))
sys.exit(bool(found))
"""
REVIEW = {"answer": "review", "verdict": "accept", "findings": ["Small and tested."]}


def wait(condition, what, seconds=60):
    end = monotonic() + seconds
    while not condition():
        assert monotonic() < end, f"timed out waiting for {what}"
        sleep(0.1)


def run():
    OUT.mkdir(parents=True, exist_ok=True)
    home = Path.home()
    data = home / "profile/DATA"
    worker = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": "/nonexistent"}
    source = home / "projects/Calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(fx.CALC)
    (source / "tests/test_calc.py").write_text(fx.UNIT)
    fx.git(source, "init", "-q", "-b", "main")
    fx.git(source, "add", "-A")
    fx.git(source, "commit", "-q", "-m", "First")
    first = fx.git(source, "rev-parse", "HEAD").strip()
    # Where Formation looks for the programs a suggested check needs.
    path = os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])
    found = fx.ask(
        {**worker, "PATH": path},
        action="toolchain",
        programs=["python3", "sh", "env"],
    )
    assert not found["missing"], found
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [
            {"name": "unit", "argv": unit, "limits": fx.limits()},
            {"name": "style", "argv": ["python3", "-B", "-c", STYLE], "limits": fx.limits()},
        ],
    }
    soak = {"name": "soak", "argv": ["python3", "-B", "-c", fx.SOAK], "cache": "kept", "limits": fx.limits(seconds=120)}
    scopes = fx.scopes()
    script = home / "replies.json"
    tests = [fx.write("tests/test_triple.py", fx.TRIPLE_TEST)]

    def runs():
        return fx.ask(worker, action="runs", project=project)["runs"]

    def latest(state):
        found = runs()
        return bool(found) and found[0]["state"] == state

    def consults():
        return fx.ask(worker, action="run", run=runs()[0]["id"])["consults"]

    # A synthetic Claude Code client in this profile. It answers every
    # request with the same evidence choice and records what it was sent.
    client = data / "formation/claude"
    (client / "config").mkdir(parents=True, mode=0o700)
    client.chmod(0o700)
    # It serves whichever model it was asked for.
    fake = CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}")
    for old, new in [
        ('assert flag("--model")=="claude-example"', 'assert flag("--model").startswith("claude-")'),
        ('message={"model":"claude-example"}', 'message={"model":flag("--model") if "--model" in a else "claude-example"}'),
    ]:
        assert fake.count(old) == 1, old
        fake = fake.replace(old, new)
    (home / "claude").write_text(fake)
    (home / "claude").chmod(0o700)
    (client / "claude").symlink_to(home / "claude")
    (client / "synthesis").write_text(json.dumps(fx.EVIDENCE))

    def asked():
        sent = client / "requests"
        return [json.loads(line) for line in sent.read_text().splitlines()] if sent.exists() else []

    addr, bus = accessibility_bus()
    with (
        (OUT / "session.log").open("w") as log,
        display(log) as seat,
        process([TOOLS / "libexec/at-spi2-registryd"], dict(seat, AT_SPI_BUS_ADDRESS=addr), log),
    ):
        # A stand-in for GitHub's command line. It is asked once the project has a remote.
        tools = home / "bin"
        tools.mkdir()
        gh = github.GH.replace("PYTHON", sys.executable, 1).replace("HOME", repr(str(home)), 1)
        (tools / "gh").write_text(gh.replace("NAME", github.NAME))
        (tools / "gh").chmod(0o700)
        seven = github.issue(7, "Refuse a negative price", github.label(5))
        hub = {"viewer": "matt", "tip": "", "runs": [], "statuses": [], "logs": {}, "issues": [seven]}
        (home / "hub.json").write_text(json.dumps(hub))
        env = dict(host_env(seat, "gpui", home / "profile"), PATH=os.pathsep.join([str(tools), path, seat["PATH"]]))

        def names():
            try:
                return [name for name, _ in inspect(bus) if name]
            except dbus.DBusException:
                # The registry is still starting, or a node went away mid-read.
                return []

        def width(text):
            """How wide the part of the window that says this is."""
            found = []

            def visit(name, path):
                node = bus.get_object(name, path, introspect=False)
                label = node.Get("org.a11y.atspi.Accessible", "Name", dbus_interface="org.freedesktop.DBus.Properties")
                if str(label).startswith(text):
                    found.append(int(node.GetExtents(dbus.UInt32(1), dbus_interface="org.a11y.atspi.Component")[2]))
                for child in node.GetChildren(dbus_interface="org.a11y.atspi.Accessible"):
                    visit(*map(str, child))

            visit("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
            assert found, text
            return found[0]

        def said(text, seconds=12):
            try:
                wait(lambda: any(text in name for name in names()), text, seconds)
            except AssertionError:
                print("The window said:", [name[:90] for name in names()][:40])
                raise

        def unsaid(text):
            assert not any(text in name for name in names()), text

        try:
            with process([PACKAGE / "bin/formation-desktop", "--runs"], env, log) as proc:
                p = Walkthrough(env, "gpui", proc)

                def shot(name):
                    sleep(0.5)
                    assert proc.poll() is None
                    p.capture("runs-" + name)

                def shifted(key):
                    p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", key, "-m", "shift", "-m", "ctrl")

                project = None

                def granted():
                    return fx.ask(worker, action="runner", project=project)

                # Nothing is linked. A folder that is not a repository is refused.
                said("Link to a new project named after the folder, selected")
                said("It writes there only when you add a branch.")
                p.shortcut("l")
                sleep(0.4)
                p.type_text(str(home))
                shifted("l")
                wait(lambda: not any("No project is linked" in n or "Reading that repository" in n for n in names()), "a refusal")
                assert fx.ask(worker, action="projects")["projects"] == []
                shot("link")
                p.shortcut("l")
                sleep(0.4)
                p.shortcut("a")
                p.type_text(str(source))
                shifted("l")

                # Linking shows checks to grant. Nothing is granted until a second key.
                said("Check python-tests. Runs python3 -B -m unittest discover -s tests. At most 600 s")
                said("with no network and no access to your files.")
                said("Grant this check   Ctrl Shift U")
                shot("grant")
                [project] = [p["project"] for p in fx.ask(worker, action="projects")["projects"]]
                assert granted()["revision"] == 0
                p.press("Escape")
                said("No checks are granted for this project.")
                shifted("u")
                sleep(0.5)
                assert granted()["revision"] == 0, "a closed grant was saved"

                # The owner's own command takes the place of the suggestion.
                p.shortcut("u")
                said("Grant this check   Ctrl Shift U")
                shifted("d")
                said("Write the command that tests this project.")
                p.type_text("python3 -m compileall -q .")
                shifted("d")
                said("Check own-tests. Runs sh -c \"python3 -m compileall -q .\"")
                shot("command")
                p.press("Escape")
                said("No checks are granted for this project.")
                assert granted()["revision"] == 0, "a closed command was saved"
                p.shortcut("u")
                said("Grant this check   Ctrl Shift U")
                shifted("u")
                wait(lambda: granted()["revision"] == 1, "the grant")
                said("1 check is granted for this project.")
                assert [c["name"] for c in granted()["runner"]["checks"]] == ["python-tests"]

                # Tests that already fail can be left out. These stand in for pytest.
                def pretend(before, seconds):
                    told = "import sys,time;ok='--deselect=tests/a.py::test_old' in sys.argv;"
                    told += f"time.sleep(0 if ok else {seconds});ok or print('FAILED tests/a.py::test_old - no');sys.exit(not ok)"
                    checks = [{**runner["checks"][0], "name": "tests", "argv": ["python3", "-c", told, "-m", "pytest"]}]
                    fx.ask(worker, action="save_runner", project=project, previous=before, runner={**runner, "checks": checks})

                pretend(1, 300)
                p.shortcut("u")
                said("Leave out tests that already fail. Tries the granted test checks first and grants nothing")
                shifted("o")
                said("Trying the check tests on the untouched code.")
                shot("trying")
                p.shortcut("period")
                said("Stopped on request. Nothing changed.")
                pretend(2, 1)
                p.shortcut("u")
                said("Leave out tests that already fail. Tries the granted test checks first and grants nothing")
                shifted("o")
                said("Without 1 test that already fails, the check tests passes: tests/a.py::test_old.")
                shot("left-out")
                assert granted()["revision"] == 3, "trying changed the grant"
                shifted("u")
                wait(lambda: granted()["revision"] == 4, "the grant without the failing test")
                assert granted()["runner"]["checks"][0]["argv"][-1] == "--deselect=tests/a.py::test_old"

                # A host replaces the grant with the checks the rest of this walk needs.
                fx.ask(worker, action="save_runner", project=project, previous=4, runner=runner)
                p.press("F5")
                said("2 checks are granted for this project.")

                # Home: the linked project is chosen and nothing has run.
                said("Project Calculator, selected")
                said("1 linked project. 0 development runs are open.")
                said("This project has no development runs yet.")
                said("No model has proposed a change in this project yet.")
                shot("home")

                # An API account is off until the owner names a private key file
                # and a ceiling. The window never shows the key, and a paid
                # model is offered only after that. Nothing is sent here.
                key = home / "openai.key"
                key.write_text("synthetic-window-key-SENTINEL\n")
                key.chmod(0o600)

                def account():
                    found = fx.ask(worker, action="accounts")["accounts"]
                    return next(a for a in found if a["provider"] == "openai")

                p.shortcut("b")
                said("Anthropic API is off. Used $0.00 of $0.00 this month")
                p.press("Escape")
                p.shortcut("b")
                said("a subscription never falls back to one.")
                # The seven provider buttons come before the two fields, and
                # OpenAI's is the second.
                sleep(0.4)
                for _ in range(6):
                    p.call("wtype", "-M", "shift", "-k", "Tab", "-m", "shift")
                p.press("Return")
                said("OpenAI API is off.")
                for _ in range(6):
                    p.press("Tab")
                p.shortcut("a")
                p.type_text(str(key))
                shifted("b")
                said("Set a monthly ceiling above zero for this account.")
                assert not account()["enabled"]
                p.press("Tab")
                p.shortcut("a")
                p.type_text("0.50")
                shot("accounts")
                shifted("b")
                wait(lambda: account()["enabled"], "the account to be on")
                said("OpenAI API is on. Its models can be chosen to answer or review.")
                assert account()["monthly"] == "0.50" and account()["requests"] == 0
                unsaid("SENTINEL")

                # No model answers yet. A run without recorded replies says so and waits.
                p.shortcut("k")
                p.type_text(fx.GOAL)
                p.shortcut("Return")
                wait(lambda: latest("waiting"), "a run waiting for evidence")
                said("It needs to know which files matter for this goal.")
                said("No model answers by itself.")
                # A new run shows what asking would send, and asks nobody.
                said("Send to Claude Code claude-sonnet-5-6   Ctrl Shift G")
                assert not asked()
                p.press("Escape")
                # It starts with two models of one subscription. The owner can
                # name others. Nothing is asked.
                said("Answers: Claude Code claude-sonnet-5-6   Ctrl M")
                said("Reviews: Claude Code claude-haiku-5-5   Ctrl Shift M")
                # Past the other models to the client's own default, which
                # could be any of them, so no Claude reviewer is left.
                for _ in range(20):
                    if any("Answers: Claude Code   Ctrl M" in n for n in names()):
                        break
                    p.shortcut("m")
                    sleep(0.4)
                said("Answers: Claude Code   Ctrl M")
                for _ in range(20):
                    if any("Reviews: wait for me   Ctrl Shift M" in n for n in names()):
                        break
                    shifted("m")
                    sleep(0.4)
                said("Reviews: wait for me   Ctrl Shift M")
                # Three reviewers on: the two included ones, then the account's.
                shifted("m")
                said("Reviews: Codex   Ctrl Shift M")
                shifted("m")
                said("Reviews: Grok Build grok-4.7   Ctrl Shift M")
                shifted("m")
                said("Reviews: OpenAI API gpt-6-luna   Ctrl Shift M")
                p.shortcut("g")
                said("OpenAI API bills for each request. It has used $0.00 of its $0.50 ceiling this month.")
                p.press("Escape")
                assert not asked() and account()["requests"] == 0
                # The account's other two models, Ollama, then Automatic.
                for _ in range(5):
                    shifted("m")
                    sleep(0.2)
                said("Reviews: wait for me   Ctrl Shift M")
                p.shortcut("m")
                said("Answers: Claude Code claude-haiku-5-5   Ctrl M")
                p.shortcut("m")
                said("Answers: Claude Code claude-sonnet-5-6   Ctrl M")
                shifted("m")
                said("Claude Code claude-sonnet-5-6 answers when you ask. Claude Code claude-haiku-5-5 reviews the change.")
                assert not asked()
                said("Stage 3 of 13")
                unsaid("Stop   Ctrl .")
                shot("waiting")
                # Asking a subscription client says what it sends, needs a
                # second key and can be cancelled. The client is synthetic.
                said("Ask Claude Code claude-sonnet-5-6…   Ctrl G")
                p.shortcut("g")
                said("Each request sends this project's text to your Claude Code and counts toward that subscription.")
                said("Send to Claude Code claude-sonnet-5-6   Ctrl Shift G")
                shot("ask")
                p.press("Escape")
                said("Ask Claude Code claude-sonnet-5-6…   Ctrl G")
                unsaid("Send to Claude Code")
                assert not asked() and consults() == 0
                p.shortcut("g")
                said("Send to Claude Code claude-sonnet-5-6   Ctrl Shift G")
                shifted("g")
                # It answers the first request. Its next reply does not fit
                # the next request, so Formation sets it aside and waits.
                wait(lambda: len(asked()) == 2, "two requests to the synthetic client", 40)
                said("It needs acceptance criteria. They are frozen before any change.")
                wait(lambda: consults() == 2, "both requests to be counted")
                shot("asked")
                spent = fx.ask(worker, action="evidence", run=runs()[0]["id"])["bundle"]["exchanges"]
                assert [e["by"] for e in spent] == ["Claude Code claude-sonnet-5-6"] * 2, spent
                brief = asked()[0]
                assert brief.startswith("You are answering one request from Formation") and fx.GOAL in brief
                # Removal needs a second, distinct key.
                p.shortcut("Delete")
                said("Remove this run and its private copy")
                assert len(runs()) == 1
                p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", "Delete", "-m", "shift", "-m", "ctrl")
                wait(lambda: not runs(), "the run to be removed")
                said("This project has no development runs yet.")

                # The queue says who it would ask, starts with a second key and
                # leaves a run that needs the owner. The client is synthetic.
                before = len(asked())
                p.shortcut("k")
                p.type_text(fx.GOAL)
                shifted("Return")
                said("Added. Nothing starts until you start the queue. 1 queued and 0 running.")
                said("Queued. Calculator: " + fx.GOAL)
                said("Starting sends each project's text to Claude Code claude-sonnet-5-6, Claude Code claude-haiku-5-5")
                shot("queue")
                # A long entry wraps inside its card, which has a 1 pixel edge.
                entry, card = width("Queued. Calculator: "), width("Starting sends each project's text")
                assert 0 < entry <= card + 1, (entry, card)
                assert len(asked()) == before and not runs()
                shifted("j")
                said("Working through the queue. It continues if you close this window.")
                wait(lambda: len(asked()) == before + 2, "the queued run's two requests", 60)
                said("Needs you. Calculator: " + fx.GOAL)
                said("The queue is empty.")
                shot("queue-done")
                ended = fx.ask(worker, action="queue")
                assert not ended["working"] and ended["items"][0]["outcome"] == "waiting", ended
                fx.ask(worker, action="discard", run=runs()[0]["id"], confirmed=True)
                fx.ask(worker, action="dequeue", item=ended["items"][0]["id"])
                p.press("F5")

                # A time of its own: what is no time is refused, then whom it
                # will ask is read before it is added. It can be taken back.
                p.shortcut("k")
                p.type_text(fx.GOAL)
                shifted("e")
                said("Without a time it waits in the queue for you.")
                p.type_text("25:00")
                said("Write a time such as 22:30")
                for _ in range(5):
                    p.press("BackSpace")
                p.type_text("tomorrow 06:00")
                said("it starts by itself tomorrow at 06:00 and sends this project's text to Claude Code claude-sonnet-5-6")
                shot("set-time")
                shifted("Return")
                said("Added. It starts by itself at 06:00")
                [waits] = fx.ask(worker, action="queue")["items"]
                assert "06:00" in waits["due"]["say"], waits
                wait(lambda: fx.ask(worker, action="queue")["working"], "a worker that waits for the time")
                said(f"It starts by itself at {waits['due']['say']}.")
                said(f"The next one starts at {waits['due']['say']}.")
                unsaid("nothing is there to start it")
                shot("queue-set-time")
                fx.ask(worker, action="start_at", item=waits["id"])
                wait(lambda: not fx.ask(worker, action="queue")["working"], "that worker to end", 90)
                fx.ask(worker, action="dequeue", item=waits["id"])
                assert len(asked()) == before + 2
                p.press("F5")
                p.press("Escape")
                p.press("F5")
                said("This project has no development runs yet.")

                # An issue on GitHub fills the field and starts nothing.
                p.shortcut("g")
                said("Formation works with github.com only")
                p.shortcut("g")
                fx.git(source, "remote", "add", "origin", f"https://github.com/{github.NAME}.git")
                p.shortcut("g")
                said("1 open issue. Nothing was started.")
                said("Use issue 7: Refuse a negative price. By eve, formation")
                shot("issues")
                p.shortcut("1")
                said(f"From issue 7 of {github.NAME}. Somebody else may have written these words")
                shot("issue")
                p.shortcut("j")
                said("Work on issues I label: off")
                said("Repair failed checks: off")
                said("Nothing is posted on GitHub, and you decide what is delivered.")
                shot("github")
                p.shortcut("j")
                assert not runs() and len(asked()) == before + 2
                p.shortcut("k")
                p.shortcut("a")
                p.press("BackSpace")
                sleep(0.5)
                unsaid("Somebody else may have written these words")

                # Recorded replies: a wrong change is rolled back, then a good one is verified.
                script.write_text(
                    json.dumps(
                        fx.scripted(
                            ("recorded: scout", fx.EVIDENCE),
                            ("recorded: planner", {"answer": "criteria", "criteria": fx.criteria([("unit", "fails")], tests, ["tests"])}),
                            ("recorded: builder", fx.change(fx.WRONG)),
                            ("recorded: builder", fx.change(fx.GOOD)),
                            ("recorded: reviewer", REVIEW),
                        )
                    )
                )
                p.shortcut("k")
                p.type_text(fx.GOAL)
                p.shortcut("e")
                sleep(0.4)
                p.type_text(str(script))
                p.shortcut("Return")
                wait(lambda: latest("verified"), "a verified run")
                said("Its replies are simulated.")
                said("Check unit. Before the change: failed")
                said("After the change: passed")
                # A check outside the criteria shows what is new and decides nothing.
                said("Check style. Before the change: failed. After the change: failed. It printed 1 line it did not print before. triple has no docstring")
                said("1 check outside the criteria may be worse than before.")
                said("Stage 13 of 13")
                unsaid("Resume   Ctrl R")
                # The change is there without asking, by file and in words.
                said("The change. 2 files, 15 lines added and 0 lines removed.")
                said("src/calc.py. 4 lines added, 0 lines removed.")
                said("tests/test_triple.py. New file. 11 lines added, 0 lines removed.")
                shot("verified")
                p.shortcut("d")
                said("Attempt 1 by recorded: builder: failed its checks")
                said("Attempt 2 by recorded: builder: verified")
                said("recorded: reviewer on attempt 2: accepted. Small and tested.")
                said("Frozen before any change.")
                shot("details")

                # The change reaches the repository only after a second key, on
                # a new branch. Everything that was there stays as it was.
                branches = lambda: fx.git(source, "branch", "--format=%(refname:short)").split()
                p.shortcut("p")
                said("Add branch formation/")
                assert branches() == ["main"]
                shot("deliver")
                p.press("Escape")
                said("Put it on a branch…   Ctrl P")
                shifted("p")
                sleep(0.5)
                assert branches() == ["main"], "one key added a branch"
                p.shortcut("p")
                said("Add the branch   Ctrl Shift P")
                shifted("p")
                wait(lambda: len(branches()) == 2, "the new branch")
                [added] = set(branches()) - {"main"}
                said(f"The change is on branch {added} in your repository")
                assert fx.git(source, "rev-parse", f"{added}^").strip() == first
                assert "triple" in fx.git(source, "show", f"{added}:src/calc.py")
                assert fx.git(source, "rev-parse", "HEAD").strip() == first and fx.git(source, "status", "--porcelain") == ""
                unsaid("Put it on a branch…")
                shot("delivered")

                # Changes to a finished result make a new run, and ask nobody.
                before = len(asked())
                p.shortcut("k")
                said("This run stays as it is, and so does its branch.")
                p.press("Escape")
                said("Ask for changes…   Ctrl K")
                p.shortcut("k")
                said("Start from this result   Ctrl Enter")
                sleep(0.4)
                p.type_text("Refuse fractions")
                shot("revise")
                p.shortcut("Return")
                wait(lambda: len(runs()) == 2 and latest("waiting"), "the run that changes it")
                newer = fx.ask(worker, action="run", run=runs()[0]["id"])
                assert newer["goal"] == "Refuse fractions" and newer["revises"]["goals"] == [fx.GOAL], newer
                said("This changes a finished result and holds both. Asked for before: " + fx.GOAL)
                said("It needs to know which files matter for this goal.")
                said("Send to Claude Code")
                assert len(asked()) == before and len(branches()) == 2
                shot("revised")
                p.press("Escape")
                p.shortcut("Delete")
                said("Remove this run and its private copy")
                p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", "Delete", "-m", "shift", "-m", "ctrl")
                wait(lambda: len(runs()) == 1, "the changed run to be removed")
                said("Open run 1. " + fx.GOAL + " Verified. Stage 13 of 13, ")
                said("Its replies are simulated.")
                said("1 linked project. 0 development runs are open.")
                shot("list")

                # Once the project has moved on, one key makes the same change
                # on the newest commit, and again asks nobody.
                # The list offers it for all results that are not on a branch.
                second = fx.ask(worker, action="begin", project=project, goal=fx.GOAL, script=json.loads(script.read_text()))
                assert second["state"] == "verified", second["state"]
                (source / "moved.md").write_text("Moved on.\n")
                fx.git(source, "add", "-A")
                fx.git(source, "commit", "-q", "-m", "Move on")
                newest = fx.git(source, "rev-parse", "HEAD").strip()
                p.press("F5")
                said("Your project has moved on since 1 finished result.")
                said("Bring it up to date   Ctrl P")
                shot("late")
                p.shortcut("p")
                wait(lambda: len(runs()) == 3 and latest("verified"), "every result on the newest commit")
                said("Brought 1 of 1 finished result up to date.")
                said(fx.GOAL.rstrip(".") + ". Up to date")
                assert len(asked()) == before
                shot("followed")
                p.shortcut("1")
                said("This makes a finished change again on a newer commit of your project.")
                p.shortcut("Delete")
                said("Remove this run and its private copy")
                p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", "Delete", "-m", "shift", "-m", "ctrl")
                wait(lambda: len(runs()) == 2, "that run to be removed")
                said("Your project has moved on since 1 finished result.")
                fx.ask(worker, action="discard", run=second["id"], confirmed=True)
                p.press("F5")
                wait(lambda: not any("moved on since 1 finished" in name for name in names()), "the offer to go")
                p.shortcut("1")
                said("Your project has moved on since this result.")
                said("Bring it up to date   Ctrl U")
                shot("behind")
                p.shortcut("u")
                wait(lambda: len(runs()) == 2 and latest("verified"), "the change on the newest commit")
                said("This makes a finished change again on a newer commit of your project.")
                unsaid("Your project has moved on since this result.")
                fresh = fx.ask(worker, action="evidence", run=runs()[0]["id"])["bundle"]
                assert fresh["base"] == newest and len(asked()) == before, fresh["base"]
                shot("moved")
                p.shortcut("Delete")
                said("Remove this run and its private copy")
                p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", "Delete", "-m", "shift", "-m", "ctrl")
                wait(lambda: len(runs()) == 1, "the moved run to be removed")
                fx.git(source, "reset", "-q", "--hard", first)
                said("1 linked project. 0 development runs are open.")

                # A slow check holds the next run so it can be stopped from another window.
                fx.ask(worker, action="save_runner", project=project, previous=5, runner={**runner, "checks": [runner["checks"][0], soak]})
                script.write_text(
                    json.dumps(
                        fx.scripted(
                            ("recorded: scout", fx.EVIDENCE),
                            (
                                "recorded: planner",
                                {"answer": "criteria", "criteria": fx.criteria([("unit", "fails"), ("soak", "any")], tests, ["tests"])},
                            ),
                            ("recorded: builder", fx.change(fx.GOOD)),
                            ("recorded: reviewer", REVIEW),
                        )
                    )
                )
                p.shortcut("k")
                p.type_text("Add triple again behind a slow check.")
                p.shortcut("Return")
                wait(lambda: latest("working"), "a working run")
                held = runs()[0]["id"]
                cache = data / "formation/workbench" / fx.ask(worker, action="run", run=held)["space"] / "cache/kept"
                wait(lambda: (cache / "ready").exists(), "the slow check")
                said("Stop   Ctrl .")
                said("What Formation is doing. ")
                said("Stage 4 of 13")
                shot("working")

            # The window is gone. The run is not: its worker keeps going.
            sleep(1.0)
            during = fx.ask(worker, action="run", run=held)
            assert during["state"] == "working" and during["active"] is True, during

            with process([PACKAGE / "bin/formation-desktop", "--runs"], env, log) as proc:
                p = Walkthrough(env, "gpui", proc)

                def shot(name):
                    sleep(0.5)
                    assert proc.poll() is None
                    p.capture("runs-" + name)

                said("Open run 1. Add triple again behind a slow check. Working.")
                said("1 linked project. 1 development run is open.")
                p.shortcut("1")
                said("Stop   Ctrl .")
                p.shortcut("period")
                wait(lambda: latest("stopped"), "the run to stop", 30)
                said("Resume   Ctrl R")
                unsaid("Stop   Ctrl .")
                assert not (cache / "ready").exists(), "a stopped check kept its cache"
                shot("stopped")
                p.shortcut("r")
                wait(lambda: (cache / "ready").exists(), "the slow check after resuming")
                (cache / "go").write_text("")
                wait(lambda: latest("verified"), "the resumed run to be verified")
                said("Check soak. Before the change: passed")
                said("Stage 13 of 13")
                unsaid("Resume   Ctrl R")
                shot("resumed")
        finally:
            # Never leave a worker behind, whatever failed above.
            for left in runs():
                if left["state"] == "working":
                    fx.ask(worker, action="halt", run=left["id"])
            wait(lambda: not any(fx.ask(worker, action="run", run=r["id"])["active"] for r in runs()), "workers to end", 45)

    done = runs()
    assert [(r["state"], r["simulated"]) for r in done] == [("verified", True)] * 2, done
    assert fx.git(source, "rev-parse", "HEAD").strip() == first and fx.git(source, "status", "--porcelain") == ""
    assert fx.scopes() == scopes, "a check scope was left behind"
    print(
        "The run window linked a repository, granted suggested checks, set up an API account and named a reviewer. It began, showed, stopped, resumed and removed runs by keyboard. A run outlived its window. "
        "What it said matched the headless worker. A verified change went on one new branch after a second key, changes to it made a new run, and nothing else in the repository changed."
    )


if __name__ == "__main__":
    check_native.OUT = OUT
    isolated(run, __file__, sys.argv[1:])
