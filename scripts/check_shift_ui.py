"""Let Formation find the work in the packaged desktop, by keyboard.

A synthetic repository, a private display and recorded replies. No model,
account or network is used. The owner chooses the limits, reads what was found
and why, starts it with a second key and puts what stood on one branch. The
check reads what the window says through an isolated accessibility bus and
compares it with the headless worker. Pass a package root to check a build
other than ./result.
"""

import json
import os
import shutil
import sys
from pathlib import Path
from time import monotonic, sleep

import check_cycle as fx
import check_choose as clients
import check_native
import dbus
from bench import ROOT, display, host_env, process
from check_accessibility import TOOLS, accessibility_bus, inspect, isolated
from check_native import Walkthrough
from check_parts import ACCEPT, BOTH
from check_shift import ANSWERS, IDEAS, needs, survey

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
OUT = ROOT / "target/shift-check"
GOAL = "Find and fix what matters most in this project."
TRIPLE, HALF = IDEAS["triple"], IDEAS["half"]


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
    path = os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])
    found = fx.ask({**worker, "PATH": path}, action="toolchain", programs=["python3", "sh", "env"])
    checks = {
        "unit": ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"],
        "small": ["python3", "-B", "-c", "import sys; sys.exit('half' in open('src/calc.py').read())"],
    }
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [{"name": name, "argv": argv, "limits": fx.limits()} for name, argv in checks.items()],
    }
    project = fx.ask(worker, action="adopt", root=str(source))["project"]
    fx.ask(worker, action="save_runner", project=project, previous=0, runner=runner)
    scopes = fx.scopes()

    def piece(name, *rest):
        planned = (("recorded: scout", fx.EVIDENCE), ("recorded: planner", needs(name)))
        return fx.scripted(*planned, *rest)["replies"]

    # Halving breaks a check that works, so it can never stand.
    broken = [("recorded: builder", ANSWERS["change-half"])] * 3
    looks = [
        ("recorded: scout", fx.EVIDENCE),
        ("recorded: planner", survey("triple", "half")),
        ("recorded: scout", fx.EVIDENCE),
        ("recorded: planner", survey()),
    ]
    made = [("recorded: builder", ANSWERS["change-triple"]), ("recorded: reviewer", ACCEPT)]
    # The second also rewrites a line of the first.
    twist = fx.change(BOTH.replace("return 3 * n", "return n * 3"), "Add quadruple")
    more = [("recorded: builder", twist), ("recorded: reviewer", ACCEPT)]
    two = [
        ("recorded: scout", fx.EVIDENCE),
        ("recorded: planner", survey("triple", "quadruple")),
        ("recorded: scout", fx.EVIDENCE),
        ("recorded: planner", survey()),
    ]
    both = {**fx.scripted(*two), "parts": [piece("triple", *made), piece("quadruple", *more)]}
    fx.ask(
        worker,
        action="begin",
        project=project,
        goal="Finished before.",
        policy={"shift": {"most": 4, "minutes": 0}, "consults": 40, "rehearse": True, "preapproved": True},
        script=both,
    )
    script = home / "replies.json"
    script.write_text(json.dumps({**fx.scripted(*looks), "parts": [piece("triple", *made), piece("half", *broken)]}))

    def latest():
        brief = fx.ask(worker, action="runs", project=project)["runs"][0]
        return fx.ask(worker, action="run", run=brief["id"])

    addr, bus = accessibility_bus()
    # The window's own units go to a folder. This computer's service manager is
    # never asked.
    services = home / "services"
    services.mkdir()
    worker["FORMATION_SYNTHETIC_SERVICES"] = str(services)
    with (
        (OUT / "session.log").open("w") as log,
        display(log) as seat,
        process([TOOLS / "libexec/at-spi2-registryd"], dict(seat, AT_SPI_BUS_ADDRESS=addr), log),
    ):
        env = host_env(seat, "gpui", home / "profile") | {"FORMATION_SYNTHETIC_SERVICES": str(services)}

        def names():
            try:
                return [name for name, _ in inspect(bus) if name]
            except dbus.DBusException:
                return []

        def said(text, seconds=15):
            try:
                wait(lambda: any(text in name for name in names()), text, seconds)
            except AssertionError:
                print("The window said:", [name[:110] for name in names()][:50])
                raise

        def unsaid(text):
            assert not any(text in name for name in names()), text

        with process([PACKAGE / "bin/formation-desktop", "--runs"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)

            def shot(name):
                sleep(0.5)
                assert proc.poll() is None
                p.capture("shift-" + name)

            def shifted(key):
                p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", key, "-m", "shift", "-m", "ctrl")

            # One improvement of finished work can go while the rest stays. It
            # takes two keys, and nothing changes when the rest needs it.
            said("Open run 1. Finished before. Verified.")
            p.shortcut("1")
            said("It made 2 improvements.")
            said("Leave out improvement 1")
            shifted("x")
            p.shortcut("1")
            said("Leave out improvement 1? Formation puts the others together again")
            p.shortcut("2")
            said("At least one improvement has to stay.")
            shifted("x")
            said("Improvement 2 changes the same lines as improvement 1")
            # The refusal shows a moment before its worker has ended, and only
            # then does the window offer this again.
            said("Leave out improvement 2")
            p.shortcut("2")
            said("Leave out improvement 2?")
            p.press("Escape")
            said("Every improvement stays.")
            p.shortcut("2")
            shot("leave")
            shifted("x")
            wait(lambda: [q["done"] for q in latest()["parts"]] == [True, False] and latest()["state"] == "verified", "the rest to pass")
            said("It made 1 improvement and left out 1.")
            said("Left out. Why: The calculator cannot quadruple a number. Add quadruple. You left it out of the finished work.")
            shot("left")
            p.press("Escape")
            finished = latest()["id"]

            # Finding the work is a choice. The window says what it may do.
            said("Find the work itself: off   Ctrl F")
            said("Require check small, off")
            p.shortcut("f")
            said("Find the work itself: on   Ctrl F")
            said("It tries up to 6 improvements, starts none after 2 hours and makes at most 56 model requests.")
            said("You approve what it finds before anything is written.")
            p.shortcut("e")
            sleep(0.4)
            p.type_text(str(script))
            shot("start")
            p.shortcut("Return")

            # What it found waits for the owner, with the reasons.
            said("Formation proposes these improvements, one on each line.")
            said(f"Why, in the same order. {TRIPLE[1]} {HALF[1]}")
            said("Make none of them")
            view = latest()
            assert view["ask"] == {"ask": "approve", "goal": GOAL, "parts": [TRIPLE[0], HALF[0]]}, view["ask"]
            assert view["policy"]["shift"] == {"most": 6, "minutes": 120} and view["policy"]["consults"] == 56, view["policy"]
            shot("approve")
            shifted("s")
            wait(lambda: latest()["state"] == "verified", "the shift to finish", 90)
            view = latest()
            assert [q["done"] for q in view["parts"]] == [True, False] and view["simulated"], view["parts"]

            # What stood, what did not and why, then one branch.
            said("It made 1 improvement and left out 1.")
            said(f"Improvement 1. {TRIPLE[0]} Done. Why: {TRIPLE[1]} Add triple.")
            said(f"Improvement 2. {HALF[0]} Left out. Why: {HALF[1]} Its checks did not pass.")
            shot("finished")
            p.shortcut("p")
            said("It adds one commit for each improvement, on top of the commit this run started from.")
            shifted("p")
            branches = lambda: fx.git(source, "branch", "--format=%(refname:short)").split()
            wait(lambda: len(branches()) == 2, "the new branch")
            [added] = set(branches()) - {"main"}
            said(f"The change is on branch {added} in your repository")
            assert fx.git(source, "show", f"{added}:src/calc.py") == fx.GOOD
            assert fx.git(source, "rev-list", "--count", f"{first}..{added}").strip() == "1"

            # A question about the result, answered by a synthetic client that
            # is taken away again afterwards. The run stays as it was.
            client = data / "formation/claude"
            (client / "config").mkdir(parents=True, mode=0o700)
            for folder in (client, client.parent):
                folder.chmod(0o700)
            (client / "config/.credentials.json").write_text("{}")
            (home / "claude").write_text(clients.client())
            (home / "claude").chmod(0o700)
            (client / "claude").symlink_to(home / "claude")
            (client / "models").write_text(json.dumps([clients.HAIKU, clients.OPUS]))
            told = {
                "answer": "told",
                "short": "It adds triple, and no check covers a fraction.",
                "more": ["The unit tests only use whole numbers."],
                "files": ["src/calc.py"],
                "known": True,
            }
            (client / "answer-question").write_text(json.dumps(told))
            before = fx.ask(worker, action="run", run=latest()["id"])
            said("Ask a question…   Ctrl J")
            p.shortcut("j")
            p.type_text("What was not tested?")
            shot("question")
            p.shortcut("Return")
            said(told["short"])
            said(told["more"][0])
            shot("answer")
            [asked] = fx.ask(worker, action="questions", run=before["id"])["questions"]
            assert asked["state"] == "answered" and asked["question"] == "What was not tested?", asked
            said(f"The opinion of {asked['by']}")
            assert fx.ask(worker, action="run", run=before["id"]) == before
            shutil.rmtree(client)
            # Escape closes the question first, and then leaves the run.
            p.press("Escape")
            said("Ask a question…   Ctrl J")

            # The same shift again, every night. Saving it starts nothing, and
            # nothing goes on by itself until the owner says so.
            p.press("Escape")
            said("Find the work itself: on   Ctrl F")
            shifted("f")
            said("It repeats every day at 02:00, once the project has a new commit.")
            shifted("Return")
            said("Repeats every day at 02:00. Calculator: " + GOAL)
            said("Go on by itself: off   Ctrl Shift H")
            said("That work would send each project's text to Claude Code")
            listed = lambda: fx.ask(worker, action="queue")
            assert len(listed()["repeats"]) == 1 and listed()["items"] == [] and not list(services.iterdir())
            shifted("h")
            said("Go on by itself: on   Ctrl Shift H")
            assert listed()["background"] == {"on": True}
            shot("repeats")
            shifted("h")
            said("Go on by itself: off   Ctrl Shift H")
            assert [f.name for f in services.iterdir()] == ["asked"]

            # One notice when it is done, and one now to show that it works.
            said("Tell me when it is done: off")
            shifted("t")
            said("Tell me when it is done: on")
            assert listed()["policy"]["tell"] and "Formation will tell you here" in (services / "asked").read_text()
            shot("notice")
            shifted("t")
            said("Tell me when it is done: off")

            # New goals from a private session are off until the owner allows
            # them, with whom they ask and how many a day.
            said("New goals by voice and glasses: off   Ctrl Shift N")
            shifted("n")
            said("New goals by voice and glasses: on   Ctrl Shift N")
            said("Claude Code claude-haiku-5-5 reviews, with at most 12 requests for each goal.")
            [allowed] = listed()["allowed"]
            assert allowed["daily"] == 3 and "shift" not in allowed["policy"], allowed

            # Repeated work can also be done once now. Work that cannot reach
            # its client waits and says so. No client is set up here, so
            # nothing is sent. Starting it ends a stop, and so does a key.
            def choose(start):
                for _ in range(60):
                    if any(focus and name.startswith(start) for name, focus in inspect(bus)):
                        return p.press("Return")
                    p.press("Tab")
                    sleep(0.3)
                raise AssertionError(f"no focus on {start}")

            held = listed()["policy"]
            fx.ask(worker, action="set_queue", previous=held["revision"], paused=True, slots=held["slots"])
            said("End the stop, so that what repeats can start again")
            shifted("j")
            wait(lambda: not listed()["policy"]["paused"], "the stop to end")
            held = listed()["policy"]
            fx.ask(worker, action="set_queue", previous=held["revision"], paused=True, slots=held["slots"])
            choose("Do this once now, sending the project's text to Claude Code")
            shot("allowed")
            wait(lambda: [i.get("outcome") for i in listed()["items"]] == ["waiting"], "the work to wait")
            said("Set up the personal Claude Code client")
            assert not listed()["policy"]["paused"]
            # Questions by voice are a permission of their own.
            said("Questions about results: off")
            choose("Questions about results: off")
            said("Questions about results: up to 8 a day")
            assert listed()["allowed"][0]["questions"] == 8
            shifted("n")
            said("New goals by voice and glasses: off   Ctrl Shift N")

    assert fx.git(source, "rev-parse", "HEAD").strip() == first and fx.git(source, "status", "--porcelain") == ""
    assert fx.scopes() <= scopes, "a check scope was left behind"
    print(
        "The run window let Formation find the work by keyboard: the limits, what it found and why, the second key that starts it, "
        "what stood, what was left out and one branch. It then repeated the shift every night and turned going on by itself on and off "
        "with a synthetic service manager. What it said matched the headless worker."
    )


if __name__ == "__main__":
    check_native.OUT = OUT
    isolated(run, __file__, sys.argv[1:])
