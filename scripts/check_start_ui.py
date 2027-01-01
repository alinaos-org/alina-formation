"""Open Formation as a new owner would, on a private display.

The first page says what a run needs and what is missing. It agrees with the
headless worker, contacts nobody and leads to every main area by keyboard.
Pass a package root to check a build other than ./result.
"""

import os
import sqlite3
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

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
OUT = ROOT / "target/start-check"


def run():
    OUT.mkdir(parents=True, exist_ok=True)
    home = Path.home()
    data = home / "profile/DATA"
    addr, bus = accessibility_bus()
    with (
        (OUT / "session.log").open("w") as log,
        display(log) as seat,
        process([TOOLS / "libexec/at-spi2-registryd"], dict(seat, AT_SPI_BUS_ADDRESS=addr), log),
        process(["formation-test-pointer"], seat, log),
    ):
        env = host_env(seat, "gpui", home / "profile")

        def names():
            try:
                return [name for name, _ in inspect(bus) if name]
            except dbus.DBusException:
                return []

        def said(text, seconds=15):
            end = monotonic() + seconds
            while not any(text in name for name in names()):
                assert monotonic() < end, (text, [n[:90] for n in names()][:50])
                sleep(0.1)

        def unsaid(text):
            assert not any(text in name for name in names()), text

        with process([PACKAGE / "bin/formation-desktop"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)

            def shot(name):
                sleep(0.5)
                assert proc.poll() is None
                p.capture("start-" + name)

            # A new profile. The page names the next step and scripted
            # answers are nowhere to be seen.
            said("Improve a project. Describe a change.")
            said("Next step. Choose the folder of a Git repository you want to improve.")
            said("A linked repository. Not set up.")
            said("Someone to answer. Not set up. Connect a subscription client")
            said("Claude Code. Not set up. Connect Claude Code to use your Claude subscription.")
            said("Copy")
            unsaid("Formation OS")
            unsaid("Demo workspace")
            shot("new")

            # The headless answer is the same one.
            worker = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": env["PATH"]}
            ready = fx.ask(worker, action="ready")
            assert [n["key"] for n in ready["needs"]] == ["computer", "repository", "checks", "model", "claude", "codex", "grok", "api", "ollama"]
            assert ready["next"].startswith("Choose the folder")
            for need in ready["needs"]:
                said(f"{need['title']}. {'Ready' if need['done'] else 'Not set up'}. {need['detail']}")

            # Every main area is one key away, and Escape returns here.
            p.shortcut("4")
            said("Check installed models")
            shot("chats")
            p.press("Escape")
            said("Improve a project. Describe a change.")
            p.shortcut("5")
            sleep(0.6)
            p.shortcut("1")
            said("Improve a project. Describe a change.")

            # Linking a repository moves the next step on.
            source = home / "projects/calculator"
            (source / "tests").mkdir(parents=True)
            (source / "tests/test_calc.py").write_text(fx.UNIT)
            fx.git(source, "init", "-q", "-b", "main")
            fx.git(source, "add", "-A")
            fx.git(source, "commit", "-q", "-m", "First")
            fx.ask(worker, action="adopt", root=str(source))
            p.press("F5")
            said("Next step. Allow the build and test commands that prove a change works.")
            said("A linked repository. Ready.")
            shot("linked")

            # The next step has the button that settles it, and leads to the
            # commands Formation found in that project.
            p.tap("Choose the checks…")
            said("Formation development runs")
            said("Grant this check   Ctrl Shift U")
            shot("allow")
            p.tap("Not now   Ctrl U")
            p.tap("Home")
            said("Next step. Allow the build and test commands that prove a change works.")

            p.call("swaymsg", "output", "HEADLESS-1", "mode", "480x800")
            sleep(0.5)
            shot("narrow")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            sleep(0.5)

            # Runs are a page of the same window.
            p.shortcut("2")
            said("Formation development runs")
            shot("runs")

        # The saved work is damaged. Home says so, and the last daily copy comes
        # back after the owner read what that loses and pressed twice.
        [ledger] = data.rglob("workbench.sqlite3")
        with sqlite3.connect(ledger) as db, sqlite3.connect(ledger.with_name("workbench-copy.sqlite3")) as copy:
            db.backup(copy)
        copy.close()
        db.close()
        ledger.with_name("workbench-copy.sqlite3").chmod(0o600)
        for end in ("-wal", "-shm"):
            ledger.with_name(ledger.name + end).unlink(missing_ok=True)
        ledger.write_bytes(b"not a ledger " * 500)
        with process([PACKAGE / "bin/formation-desktop"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)
            said("Saved work needs you before anything can start.")
            said("Saved work. Needs you. Formation's saved development work is damaged.")
            shot("damaged")
            p.tap("Go back to the last copy…")
            said("Work since that copy is not in it.")
            assert ledger.read_bytes().startswith(b"not a ledger"), "one press was enough"
            shot("mend")
            p.press("Escape")
            sleep(0.5)
            unsaid("Go back to it")
            p.tap("Go back to the last copy…")
            # The next Tab reaches the answer.
            p.press("Tab")
            p.press("Return")
            said("A linked repository. Ready.")
            unsaid("Needs you")
            assert ledger.read_bytes().startswith(b"SQLite format 3")
            shot("mended")
            p.shortcut("2")
            said("Project calculator, selected.")

        with process([PACKAGE / "bin/formation-desktop", "--demo"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)
            p.ready()
            said("Demo workspace")
            sleep(0.6)
            p.shortcut("0")
            said("Next step. Allow the build and test commands")
            unsaid("Demo workspace")
    print("The first page showed what is ready and what is missing, matched the headless worker, led to each main area by keyboard and kept the scripted example behind a choice.")


if __name__ == "__main__":
    check_native.OUT = OUT
    isolated(run, __file__, sys.argv[1:])
