"""Edit live with an agent in the packaged desktop on a private display.

The owner types, steers, comments on lines, goes back, checks and delivers by
keyboard. The agent is a synthetic script, in a synthetic repository. No model,
account or network is used. The check reads what the window says through an
isolated accessibility bus and compares it with the headless worker. It saves
screenshots under target/talk-check. Pass a package root to check a build other
than ./result.
"""

import json
import os
import sys
from pathlib import Path
from time import monotonic, sleep

import check_cycle as fx
import check_native
import dbus
from accessible import display
from bench import ROOT, host_env, process
from check_accessibility import TOOLS, accessibility_bus, inspect, isolated
from check_native import Walkthrough
from check_talk import CLIENT

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
OUT = ROOT / "target/talk-check"
HELPER = "def triple(n):\n    return n + n + n\n"


def run():
    OUT.mkdir(parents=True, exist_ok=True)
    home = Path.home()
    data = home / "profile/DATA"
    path = os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])
    worker = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": path}

    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(fx.CALC)
    (source / "tests/test_calc.py").write_text(fx.UNIT)
    fx.git(source, "init", "-q", "-b", "main")
    fx.git(source, "add", "-A")
    fx.git(source, "commit", "-q", "-m", "First")
    first = fx.git(source, "rev-parse", "HEAD").strip()

    client = data / "formation/claude"
    (client / "config").mkdir(parents=True, mode=0o700)
    (client / "config/.credentials.json").write_text("{}")
    for folder in (client, client.parent):
        folder.chmod(0o700)
    (home / "claude").write_text(CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}"))
    (home / "claude").chmod(0o700)
    (client / "claude").symlink_to(home / "claude")

    def plays(*turns):
        (client / "plan").write_text(json.dumps(turns))
        for old in [client / "log", *client.glob("at-*"), *client.glob("go-*")]:
            old.unlink(missing_ok=True)

    def got():
        rows = [json.loads(line) for line in (client / "log").read_text().splitlines()]
        return [row["got"] for row in rows if "got" in row]

    def wait(condition, what, seconds=30):
        end = monotonic() + seconds
        while not condition():
            assert monotonic() < end, f"timed out waiting for {what}"
            sleep(0.1)

    fx.ask(worker, action="adopt", root=str(source))
    [project] = [p["project"] for p in fx.ask(worker, action="projects")["projects"]]
    found = fx.ask(worker, action="toolchain", programs=["python3", "sh", "env"])
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [{"name": "unit", "argv": unit, "limits": fx.limits()}],
    }
    fx.ask(worker, action="save_runner", project=project, previous=0, runner=runner)
    scopes = fx.scopes()

    def talk():
        [brief] = fx.ask(worker, action="talks", project=project)["talks"]
        return fx.ask(worker, action="talk", talk=brief["id"])["talk"]

    def files():
        return {f["path"] for f in talk()["files"]}

    addr, bus = accessibility_bus()
    with (
        (OUT / "session.log").open("w") as log,
        display(log) as seat,
        process([TOOLS / "libexec/at-spi2-registryd"], dict(seat, AT_SPI_BUS_ADDRESS=addr), log),
        process(["formation-test-pointer"], seat, log),
    ):
        env = dict(host_env(seat, "gpui", home / "profile"), PATH=os.pathsep.join([path, seat["PATH"]]))

        def names():
            try:
                return [name for name, _ in inspect(bus) if name]
            except dbus.DBusException:
                return []

        def said(text, seconds=20):
            end = monotonic() + seconds
            while not any(text in name for name in names()):
                assert monotonic() < end, (text, [n[:110] for n in names()][:70])
                sleep(0.1)

        def unsaid(text):
            assert not any(text in name for name in names()), text

        with process([PACKAGE / "bin/formation-desktop", "--edit"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)

            def shot(name):
                sleep(0.5)
                assert proc.poll() is None
                p.capture("talk-" + name)

            def shifted(key):
                p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", key, "-m", "shift", "-m", "ctrl")

            def send(text):
                p.type_text(text)
                p.press("Return")

            said("Edit live with an agent")
            said("Say what you want changed, and watch it happen.")
            said("Project calculator, selected")
            unsaid("Nobody who can edit")
            shot("home")

            # The agent works, and the owner says more meanwhile.
            plays(
                [
                    ["say", "I will add it beside double, and then run the check."],
                    ["tool", "read_file", {"path": "src/calc.py"}],
                    ["tool", "write_file", {"path": "src/helper.py", "text": HELPER}],
                    ["gate", "one"],
                    ["tool", "edit_file", {"path": "src/calc.py", "find": "return n + n", "with": "return 2 * n"}],
                    ["say", "Both are done."],
                ]
            )
            send("Add a function that triples a number.")
            wait((client / "at-one").exists, "the agent to begin")
            said("You: Add a function that triples a number.")
            said("Claude Code: I will add it beside double, and then run the check.")
            said("Stop   Ctrl .")
            said("1 file changed.")
            send("Also multiply in double.")
            said("You: Also multiply in double.")
            shot("working")
            (client / "go-one").touch()
            said("Claude Code: Both are done.")
            said("2 files changed.")
            wait(lambda: not talk()["active"], "the agent to end")
            assert got()[1:] == ["The owner says:\nAlso multiply in double."], got()
            said("Check unit not run on these files")
            shot("done")

            # A comment on a line goes along with its quote.
            p.tap("Comment on lines of src/helper.py")
            sleep(0.4)
            p.shortcut("a")
            p.type_text("src/helper.py:2")
            p.press("Tab")
            p.type_text("Multiply here too.")
            p.shortcut("Return")
            said("Your comment on src/helper.py, line 2: Multiply here too.")
            said("1 comment goes along.")
            shot("comment")
            plays(
                [
                    ["tool", "edit_file", {"path": "src/helper.py", "find": "n + n + n", "with": "3 * n"}],
                    ["tool", "run_check", {"name": "unit"}],
                    ["say", "It multiplies now, and the check passed."],
                ]
            )
            p.tap("Send")
            said("Claude Code: It multiplies now, and the check passed.")
            said("Check unit passed")
            sent = got()[-1].split("This is new.\n")[1]
            assert "return n + n + n" in sent and "Multiply here too." in sent, sent
            unsaid("Your comment on")
            shot("answered")

            # Back to before the comment, and forward again.
            wait(lambda: not talk()["active"], "the agent to end")
            head = talk()["head"]
            p.shortcut("r")
            said("The files go back to what they were before this message")
            shot("back")
            p.shortcut("Return")
            said("You went back to before your comment on src/helper.py, line 2.")
            wait(lambda: talk()["head"] != head, "the files to go back")
            unsaid("It multiplies now")
            shifted("r")
            said("Claude Code: It multiplies now, and the check passed.")
            assert talk()["head"] == head

            # Stopping keeps what there is.
            plays([["tool", "write_file", {"path": "notes.md", "text": "x\n"}], ["gate", "two"]])
            send("Write notes.")
            wait((client / "at-two").exists, "the agent to write")
            p.shortcut("period")
            said("Claude Code did not finish. You stopped it.")
            assert "notes.md" in files()
            p.shortcut("r")
            said("The files go back to what they were before this message")
            p.shortcut("Return")
            wait(lambda: talk()["head"] == head, "the files to go back")
            said("Check unit passed")

            # On a branch, only after a second key.
            branches = fx.git(source, "branch")
            p.shortcut("p")
            said("Every check has passed on these files. This adds a branch to your repository.")
            assert fx.git(source, "branch") == branches
            shot("branch")
            branch = talk()["branch"]
            p.shortcut("Return")
            said(f"These files are on branch {branch}.")
            assert fx.git(source, "show", f"{branch}:src/helper.py") == "def triple(n):\n    return 3 * n\n"
            shot("delivered")

            # A narrow window shows one side at a time.
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "480x800")
            sleep(0.6)
            said("Conversation   Ctrl J")
            shot("narrow-change")
            p.shortcut("j")
            said("2 files   Ctrl J")
            shot("narrow")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            sleep(0.6)

            # The work goes on without the window.
            plays([["gate", "three"], ["tool", "write_file", {"path": "later.md", "text": "x\n"}], ["say", "Finished alone."]])
            send("Go on without me.")
            wait((client / "at-three").exists, "the agent to begin")
        (client / "go-three").touch()
        wait(lambda: not talk()["active"], "the agent to end without a window")
        assert "later.md" in files()

        with process([PACKAGE / "bin/formation-desktop"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)
            said("Improve a project. Describe a change.")
            p.shortcut("7")
            p.tap(f"Add a function that triples a number. Claude Code. On {branch}.")
            said("Claude Code: Finished alone.")
            said(f"Branch {branch} holds an earlier state.")
            p.shortcut("Delete")
            said("It cannot be taken back. A branch you made stays.")
            assert talk()["files"]
            p.shortcut("Return")
            said("Removed. A branch you made stays.")
            assert fx.ask(worker, action="talks", project=project)["talks"] == []

    assert branch in fx.git(source, "branch")
    assert fx.git(source, "rev-parse", "HEAD").strip() == first and not fx.git(source, "status", "--porcelain")
    assert fx.scopes() == scopes, "a check scope was left behind"
    print(
        "The owner talked with a synthetic agent in the window, steered it, commented on a line, went back and "
        "forward, stopped it and put the result on a branch by keyboard. The work outlived its window, and the "
        "repository changed only by that branch."
    )


if __name__ == "__main__":
    check_native.OUT = OUT
    isolated(run, __file__, sys.argv[1:])
