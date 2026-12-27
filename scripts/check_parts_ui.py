"""Split a larger goal in the packaged desktop, by keyboard on a private display.

A synthetic repository and recorded replies. No model, account or network is
used. The owner reads the proposed parts, changes one, starts them with a
second key and puts the verified whole on one branch. The check reads what the
window says through an isolated accessibility bus and compares it with the
headless worker. Pass a package root to check a build other than ./result.
"""

import json
import os
import sys
from pathlib import Path
from time import monotonic, sleep

import check_cycle as fx
import check_native
import dbus
from bench import ROOT, display, host_env, process
from check_accessibility import TOOLS, accessibility_bus, inspect, isolated
from check_native import Walkthrough
from check_parts import ACCEPT, ANSWERS, BOTH, GOAL, PARTS

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
OUT = ROOT / "target/parts-check"
MORE = " Keep it small."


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
        "syntax": ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"],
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

    def part(n, change):
        return fx.scripted(
            ("recorded: scout", ANSWERS[f"evidence-{n}"]),
            ("recorded: planner", ANSWERS[f"criteria-{n}"]),
            ("recorded: builder", change),
            ("recorded: reviewer", ACCEPT),
        )["replies"]

    script = home / "replies.json"
    script.write_text(
        json.dumps(
            {
                **fx.scripted(
                    ("recorded: scout", fx.EVIDENCE),
                    ("recorded: planner", {"answer": "split", "parts": PARTS}),
                    ("recorded: reviewer", ACCEPT),
                ),
                "parts": [part(1, ANSWERS["change-1"]), part(2, ANSWERS["change-2"])],
            }
        )
    )

    def latest():
        [brief] = fx.ask(worker, action="runs", project=project)["runs"]
        return fx.ask(worker, action="run", run=brief["id"])

    addr, bus = accessibility_bus()
    with (
        (OUT / "session.log").open("w") as log,
        display(log) as seat,
        process([TOOLS / "libexec/at-spi2-registryd"], dict(seat, AT_SPI_BUS_ADDRESS=addr), log),
    ):
        env = host_env(seat, "gpui", home / "profile")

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
                p.capture("parts-" + name)

            def shifted(key):
                p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", key, "-m", "shift", "-m", "ctrl")

            # One run is the default. Splitting is a choice, and says what it does.
            said("Split into parts: off   Ctrl S")
            p.shortcut("k")
            p.type_text(GOAL)
            p.shortcut("s")
            said("Split into parts: on   Ctrl S")
            said("You approve them before any starts.")
            p.shortcut("e")
            sleep(0.4)
            p.type_text(str(script))
            shot("start")
            p.shortcut("Return")

            # The proposed parts wait for the owner. Nothing has started.
            said("Read the proposed parts and change them if you like")
            said("Start these parts   Ctrl Shift S")
            unsaid("End with the parts that are done")
            assert latest()["ask"] == {"ask": "approve", "goal": GOAL, "parts": PARTS}
            assert not any(q.get("run") for q in latest()["parts"])
            shot("approve")
            # A reply or a plain Resume does not stand in for the approval.
            p.shortcut("r")
            sleep(0.5)
            assert latest()["ask"]["ask"] == "approve"
            # The owner changes the last part in place.
            p.shortcut("s")
            sleep(0.4)
            p.shortcut("End")
            p.type_text(MORE)
            shifted("s")
            wait(lambda: latest()["state"] == "verified", "the whole to be verified", 90)
            view = latest()
            assert [q["goal"] for q in view["parts"]] == [PARTS[0], PARTS[1] + MORE], view["parts"]
            assert all(q["done"] for q in view["parts"]) and view["simulated"], view["parts"]

            # The window says the same, and offers the whole as one branch.
            said(f"Part 1. {PARTS[0]} Done.")
            said(f"Part 2. {PARTS[1]}{MORE} Done.")
            said("Stage 13 of 13")
            said("Check unit. Before the change: passed")
            unsaid("Start these parts")
            shot("verified")
            p.shortcut("p")
            said("It adds one commit for each part, on top of the commit this run started from.")
            shifted("p")
            branches = lambda: fx.git(source, "branch", "--format=%(refname:short)").split()
            wait(lambda: len(branches()) == 2, "the new branch")
            [added] = set(branches()) - {"main"}
            said(f"The change is on branch {added} in your repository")
            assert fx.git(source, "rev-list", "--count", f"{first}..{added}").strip() == "2"
            assert fx.git(source, "show", f"{added}:src/calc.py") == BOTH
            # The list has the whole and not its parts.
            p.press("Escape")
            said("Open run 1. " + GOAL.rstrip(".") + ". Verified. Stage 13 of 13, ")
            unsaid("Open run 2.")
            said("Project Calculator, selected. 0 open of 1 development runs.")
            shot("list")

    assert fx.git(source, "rev-parse", "HEAD").strip() == first and fx.git(source, "status", "--porcelain") == ""
    assert fx.scopes() <= scopes, "a check scope was left behind"
    print(
        "The run window split a goal by keyboard: the choice at the start, the proposed parts, a change to one, the second key "
        "that starts them, where each part stands and one branch with a commit for each. What it said matched the headless worker."
    )


if __name__ == "__main__":
    check_native.OUT = OUT
    isolated(run, __file__, sys.argv[1:])
