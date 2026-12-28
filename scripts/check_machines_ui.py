"""Use another computer from the packaged desktop, on a private display.

The other computer is the throwaway SSH server of check_remote.py on this one,
with a home and library of its own. Every repository, key and reply is
synthetic, and no model, account or outside network is used. The owner names
the computer, compares its key, runs a project's checks there, moves a run
there and back, and places a queued entry. What the window says is compared
with the headless worker. Pass a package root to check a build other than
./result.
"""

import glob
import os
import subprocess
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
from check_remote import GATE, NAME, Tower

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
OUT = ROOT / "target/machines-check"


def run(tower):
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
    path = os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])
    found = fx.ask({**worker, "PATH": path}, action="toolchain", programs=["python3", "sh", "env"])
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    gate = ["python3", "-B", "-c", GATE, "tests/test_triple.py"]
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [
            {"name": "unit", "argv": unit, "limits": fx.limits()},
            {"name": "gate", "argv": gate, "cache": "kept", "limits": fx.limits(seconds=120)},
        ],
    }
    project = fx.ask(worker, action="adopt", root=str(source))["project"]
    fx.ask(worker, action="save_runner", project=project, previous=0, runner=runner)

    def machines():
        return fx.ask(worker, action="machines")["machines"]

    # A run stopped here in the middle of its first measurement.
    planned = {
        "answer": "criteria",
        "criteria": fx.criteria(
            [("unit", "fails"), ("gate", "any")], tests=[fx.write("tests/test_triple.py", fx.TRIPLE_TEST)]
        ),
    }
    script = fx.scripted(
        ("recorded: scout", fx.EVIDENCE),
        ("recorded: planner", planned),
        ("recorded: builder", fx.change(fx.GOOD)),
        ("recorded: reviewer", {"answer": "review", "verdict": "accept"}),
    )
    begun = fx.start(
        worker, action="begin", project=project, goal=fx.GOAL, script=script, policy={"rehearse": False}
    )
    wait(lambda: glob.glob(str(data / "formation/workbench/*/cache/kept/starts")), "the run's own check", 90)
    [brief] = fx.ask(worker, action="runs", project=project)["runs"]
    fx.call(worker, action="halt", run=brief["id"])
    assert fx.finish(begun)[0]["state"] == "stopped"

    def shown():
        return fx.ask(worker, action="run", run=brief["id"])

    fx.ask(
        worker,
        action="enqueue",
        project=project,
        goal="Add a quadruple function.",
        advisor={"client": "claude", "model": "claude-sonnet-5-6"},
    )
    tower.up()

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
                p.capture("machines-" + name)

            def shifted(key):
                p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", key, "-m", "shift", "-m", "ctrl")

            # Nothing is known yet, so the form opens. It only reads a key.
            said("2 checks are granted for this project.")
            p.shortcut("t")
            said("Close other computers   Ctrl T")
            reach = tower.reach()
            sleep(0.5)
            for i, key in enumerate(("name", "host", "user", "port", "key_file", "program")):
                if i:
                    p.press("Tab")
                p.shortcut("a")
                p.type_text(str(reach[key]))
            shot("form")
            p.tap("Read its key")
            said(f"{NAME} presented this key: {tower.print()}.")
            said(f"{NAME} is {reach['user']} at 127.0.0.1, port {tower.port}. You have not confirmed its key")
            [known] = machines()
            assert not known["trusted"] and known["reach"] == reach, known
            assert not (tower.home / "data").exists(), "something ran there before the key was confirmed"
            shot("key")
            p.tap("I compared them, and they match")
            said(f"{NAME} is confirmed.")
            assert machines()[0]["trusted"]
            p.tap("Look again")
            said("When it last answered, it was ready")

            # A project's checks go there after a second press, and come back.
            p.tap("Check Calculator there…")
            said(f"Run the checks of Calculator on {NAME} from now on?")
            shot("checks")
            p.press("Escape")
            said("Nothing was changed.")
            assert machines()[0]["projects"] == []
            p.tap("Check Calculator there…")
            shifted("r")
            said(f"2 checks are granted for this project. They run on {NAME}.")
            assert machines()[0]["projects"] == [project]
            p.tap("Check Calculator on this computer again")
            wait(lambda: machines()[0]["projects"] == [], "the checks to come back")
            p.tap("Copy the tools of Calculator there…")
            said("Copy the tools that the checks of Calculator use")
            p.press("Escape")
            p.press("Escape")
            said("Other computers…   Ctrl T")

            # A queued entry has a place of its own.
            p.shortcut("j")
            p.tap(f"Do it on {NAME}…", role="button")
            said(f"Do this on {NAME}?")
            shot("queue")
            shifted("r")
            said(f"On {NAME}.")
            queued = lambda: fx.ask(worker, action="queue")["items"][0].get("place", "")
            assert queued() == NAME
            p.tap("Do it on this computer instead")
            wait(lambda: queued() == "", "the entry to come back")
            p.shortcut("j")

            # A stopped run goes on there, and stops there when asked.
            p.shortcut("1")
            said(f"Go on with it on {NAME}…   Ctrl T")
            p.shortcut("t")
            said(f"Move this run to {NAME}?")
            said("Its recorded replies go with it.")
            shot("send")
            p.press("Escape")
            unsaid("Move this run to")
            assert "away" not in shown()
            p.shortcut("t")
            said(f"Move this run to {NAME}?")
            shifted("t")
            cache = tower.home / "data/formation/remote"
            began = lambda: glob.glob(str(cache / "*/workbench" / shown()["space"] / "cache/kept/starts"))
            wait(began, "the run's check there", 90)
            said(f"{NAME} has this run. What is shown here is what it last said.")
            said("Stop   Ctrl .")
            unsaid("Remove…")
            shot("away")
            p.shortcut("period")
            wait(lambda: "away" not in shown() and shown()["state"] == "stopped", "the run to come back stopped", 90)
            said(f"Go on with it on {NAME}…   Ctrl T", 30)

            # Sent again, it ends there, and the evidence names the computer.
            p.shortcut("t")
            said(f"Move this run to {NAME}?")
            shifted("t")
            wait(lambda: "away" in shown() and shown()["active"], "the run to work there", 90)
            wait(began, "the check there", 60)
            Path(began()[0]).with_name("go").touch()
            wait(lambda: shown()["state"] == "verified" and "away" not in shown(), "the run to come back", 120)
            said("Put it on a branch…   Ctrl P", 30)
            p.shortcut("d")
            said("Those results are its word.")
            results = fx.ask(worker, action="evidence", run=brief["id"])["bundle"]["results"]
            assert any(r.get("place") == NAME for r in results), results
            shot("evidence")

            # A computer nothing uses can be forgotten.
            p.press("Escape")
            p.shortcut("t")
            p.tap("Remove…", role="button")
            said(f"Forget {NAME}?")
            shifted("r")
            wait(lambda: machines() == [], "the computer to be forgotten")

    assert fx.git(source, "status", "--porcelain") == ""
    print(
        "The runs page used another computer: its key compared before anything ran there, a project's checks there and back, "
        "a queued entry's place, a run stopped there, one that ended there, and the computer named beside its results."
    )


def both():
    """Everything of the other computer lives in this check's disposable home."""
    base = Path.home() / "other"
    base.mkdir()
    tower = Tower(base)
    try:
        run(tower)
    finally:
        tower.down()
        for one in fx.STARTED:
            if one.poll() is None:
                one.kill()
                one.wait()
        # End anything a failed check left running under this sender.
        for unit in glob.glob(str(base / "tower/data/formation/remote/*/workbench/*/jobs/*")):
            for name in (f"{Path(unit).name}.scope", f"{Path(unit).name}-keeper.service"):
                subprocess.run(["systemctl", "--user", "stop", name], capture_output=True, check=False)
        for trip in glob.glob(str(base / "tower/data/formation/remote/*/runs/*.json")):
            pattern = f"formation-run-{Path(trip).stem}-*"
            subprocess.run(["systemctl", "--user", "stop", pattern], capture_output=True, check=False)


if __name__ == "__main__":
    check_native.OUT = OUT
    isolated(both, __file__, sys.argv[1:])
