"""Settle a project's rules in the packaged desktop on a private display.

A synthetic repository, no model, no account and no network. The owner reads a
rules file by keyboard, approves exactly those words, sees only what changed
after a later commit, closes a folder, requires a check and takes one back.
What the window says is compared with the headless worker. Pass a package root
to check a build other than ./result.
"""

import json
import os
import sys
from pathlib import Path
from time import sleep

import check_cycle as fx
import check_native
import dbus
from bench import ROOT, display, host_env, process
from check_accessibility import TOOLS, accessibility_bus, inspect, isolated
from check_native import Walkthrough
from check_parts_ui import wait

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
OUT = ROOT / "target/rules-check"


def run():
    OUT.mkdir(parents=True, exist_ok=True)
    home = Path.home()
    data = home / "profile/DATA"
    worker = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": "/nonexistent"}
    source = home / "projects/Calculator"
    (source / "src").mkdir(parents=True)
    (source / "src/calc.py").write_text(fx.CALC)
    (source / "AGENTS.md").write_text("# Working here\n\nUse plain names.\nWrite a test first.\n")
    proposal = {"schema": "formation.project/1", "closed": ["migrations"]}
    (source / "formation.json").write_text(json.dumps(proposal))

    def commit(say):
        fx.git(source, "add", "-A")
        fx.git(source, "commit", "-q", "-m", say)

    fx.git(source, "init", "-q", "-b", "main")
    commit("First")
    path = os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])
    found = fx.ask({**worker, "PATH": path}, action="toolchain", programs=["python3", "sh", "env"])
    syntax = ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"]
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [{"name": "syntax", "argv": syntax, "limits": fx.limits()}],
    }
    project = fx.ask(worker, action="adopt", root=str(source))["project"]
    fx.ask(worker, action="save_runner", project=project, previous=0, runner=runner)

    def rules():
        return fx.ask(worker, action="rules", project=project)["rules"]

    def state():
        return rules()["files"][0]["state"]

    addr, bus = accessibility_bus()
    with (
        (OUT / "session.log").open("w") as log,
        display(log) as seat,
        process([TOOLS / "libexec/at-spi2-registryd"], dict(seat, AT_SPI_BUS_ADDRESS=addr), log),
        process(["formation-test-pointer"], seat, log),
    ):
        env = dict(host_env(seat, "gpui", home / "profile"), PATH=os.pathsep.join([str(home), path, seat["PATH"]]))

        def names():
            try:
                return [name for name, _ in inspect(bus) if name]
            except dbus.DBusException:
                return []

        def said(text, seconds=15):
            try:
                wait(lambda: any(text in name for name in names()), text, seconds)
            except AssertionError:
                print("The window said:", [name[:160] for name in names()][:70])
                raise

        def unsaid(text):
            assert not any(text in name for name in names()), text

        with process([PACKAGE / "bin/formation-desktop", "--runs"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)
            p.bus = bus

            def shot(name):
                sleep(0.5)
                assert proc.poll() is None
                p.capture("rules-" + name)

            def shifted(key):
                p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", key, "-m", "shift", "-m", "ctrl")

            # The page says that something waits. Opening it follows nothing.
            said("This project follows no rules files. One more waits for you to read it.")
            p.shortcut("o")
            said("AGENTS.md. Not followed.")
            said("formation.json in this project proposes to close migrations.")
            unsaid("Use plain names.")
            shifted("o")
            said("Use plain names.\nWrite a test first.")
            assert state() == "waiting" and rules()["revision"] == 0
            shot("read")
            shifted("o")
            said("AGENTS.md. Followed.")
            assert state() == "followed"

            # A later commit asks again and shows only what changed.
            (source / "AGENTS.md").write_text("# Working here\n\nUse short names.\nWrite a test first.\n")
            commit("Shorter")
            p.shortcut("o")
            p.shortcut("o")
            said("AGENTS.md. Changed since you approved it. Runs follow the words you approved.")
            shifted("o")
            said("- Use plain names.\n+ Use short names.")
            unsaid("Write a test first.")
            shot("changed")
            shifted("o")
            said("AGENTS.md. Followed.")

            # What the project proposes, a required check, and back again.
            p.tap("Take what the project proposes")
            said("migrations is closed to every change")
            p.tap("Require the check syntax")
            said("Require the check syntax, selected")
            now = rules()
            assert now["closed"] == ["migrations"] and now["must"] == ["syntax"], now
            shot("settled")
            p.tap("Open migrations again")
            wait(lambda: rules()["closed"] == [], "the folder to be open again")
            p.tap("Stop following AGENTS.md")
            said("AGENTS.md. Not followed.")
            assert state() == "waiting"
            p.press("Escape")
            said("Read the rules   Ctrl O")

    assert fx.git(source, "status", "--porcelain") == ""
    print("The runs page showed a rules file, followed exactly the words on screen, and asked again after they changed.")


if __name__ == "__main__":
    check_native.OUT = OUT
    isolated(run, __file__, sys.argv[1:])
