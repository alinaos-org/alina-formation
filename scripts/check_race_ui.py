"""Race two models for one goal in the packaged desktop, on a private display.

Synthetic clients and a synthetic repository. No model, account or network is
used. The owner turns the race on by keyboard, reads who is asked and the most
requests, sees how far each model is and which change was kept, keeps the other
one, takes one model out of a second race and puts a result on a branch. What
the window says is compared with the headless worker. Pass a package root to
check a build other than ./result.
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
from check_choose import ANSWERS, HAIKU, SONNET, client
from check_native import Walkthrough
from check_parts_ui import wait
from check_race import LONG

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
OUT = ROOT / "target/race-check"


def run():
    OUT.mkdir(parents=True, exist_ok=True)
    home = Path.home()
    data = home / "profile/DATA"
    profile = data / "formation"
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

    # One signed-in client whose two models answer differently. Each model can
    # be held, so the check sees them while they work.
    (profile / "claude/config").mkdir(parents=True, exist_ok=True, mode=0o700)
    (profile / "claude").chmod(0o700)
    fake = client()
    for old, new in [
        ('    return (root/("answer-"+name)).read_text()\n', '    file=root/("answer-"+name+"-"+served)\n    return (file if file.exists() else root/("answer-"+name)).read_text()\n'),
        ('    if (root/"hold").exists():time.sleep(20)\n', '    while (root/("hold-"+str(served))).exists():time.sleep(.05)\n'),
    ]:
        assert fake.count(old) == 1, old
        fake = fake.replace(old, new)
    (home / "claude").write_text(fake)
    (home / "claude").chmod(0o700)
    (profile / "claude/claude").symlink_to(home / "claude")
    (profile / "claude/config/.credentials.json").write_text("{}")
    answers = {**ANSWERS, f"change-{SONNET}": fx.change(LONG, "Add triple in steps")}
    for key, answer in answers.items():
        (profile / f"claude/answer-{key}").write_text(json.dumps(answer))
    hold = {m: profile / f"claude/hold-{m}" for m in (SONNET, HAIKU)}

    def asked():
        path = profile / "claude/asked"
        return path.read_text().splitlines() if path.exists() else []

    def latest():
        briefs = fx.ask(worker, action="runs", project=project)["runs"]
        return fx.ask(worker, action="run", run=briefs[0]["id"]) if briefs else {"state": "none"}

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
                p.capture("race-" + name)

            def shifted(key):
                p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", key, "-m", "shift", "-m", "ctrl")

            # One run is the default. A race is a choice, and says what it does.
            said("Race several models: off   Ctrl Y")
            p.shortcut("y")
            said("Race several models: on   Ctrl Y")
            said(f"Race Claude Code {SONNET}, chosen")
            said(f"Race Claude Code {HAIKU}, chosen")
            said(f"Claude Code {SONNET} and Claude Code {HAIKU} each make the change in a copy of their own.")
            # Fewer than two models is no race.
            p.tap(f"Race Claude Code {HAIKU}, chosen")
            said("Choose 2 to 4 models for the race first.")
            p.tap(f"Race Claude Code {HAIKU}")
            said(f"Race Claude Code {HAIKU}, chosen")
            shot("plan")
            assert not asked()

            # Starting names everyone who is asked, and asks nobody yet.
            p.shortcut("k")
            p.type_text(fx.GOAL)
            p.shortcut("Return")
            said(f"Claude Code {SONNET} and Claude Code {HAIKU} each make the change, and another model reviews each one")
            assert [a["model"] for a in latest()["policy"]["race"]] == [SONNET, HAIKU] and not asked()
            shot("ask")
            for file in hold.values():
                file.touch()
            shifted("g")
            # Only the named model reads the files and writes the criteria.
            wait(lambda: asked() == [SONNET], "the first request")
            hold[SONNET].unlink()
            wait(lambda: HAIKU in asked(), "the race")
            said("Models in this race")
            said(f"Model 2. Claude Code {HAIKU}. In progress.")
            said(f"Take Claude Code {HAIKU} out of the race for good")
            shot("racing")
            hold[HAIKU].unlink()
            wait(lambda: latest()["state"] == "verified", "the race to end", 120)

            # The smaller change is kept, and the window says why.
            view = latest()
            assert [r["kept"] for r in view["racers"]] == [False, True], view["racers"]
            said(f"Model 1. Claude Code {SONNET}. Passed.")
            said(f"Model 2. Claude Code {HAIKU}. Kept.")
            said("Why it was kept: " + view["racers"][1]["why"])
            shot("kept")
            before = len(asked())
            said(f"Keep the change by Claude Code {SONNET} instead")
            p.shortcut("1")
            wait(lambda: latest()["racers"][0]["kept"], "the other change")
            said(f"Model 1. Claude Code {SONNET}. Kept.")
            said("Why it was kept: You chose it.")
            said(f"Keep the change by Claude Code {HAIKU} instead")
            shot("chosen")
            assert len(asked()) == before
            p.shortcut("p")
            said("Ctrl Shift P")
            shifted("p")
            branches = lambda: fx.git(source, "branch", "--format=%(refname:short)").split()
            wait(lambda: len(branches()) == 2, "the new branch")
            [added] = set(branches()) - {"main"}
            assert fx.git(source, "show", f"{added}:src/calc.py") == LONG
            said(f"The change is on branch {added} in your repository")
            unsaid(f"Keep the change by Claude Code {HAIKU} instead")
            p.press("Escape")
            said("Project Calculator, selected. 0 open of 1 development runs.")

            # One model is taken out of a second race, and the other goes on.
            p.shortcut("k")
            p.type_text("Add a triple function again.")
            p.shortcut("Return")
            said("each make the change, and another model reviews each one")
            shifted("g")
            hold[HAIKU].touch()
            wait(lambda: len(latest().get("racers", [])) == 2, "the second race", 60)
            said(f"Take Claude Code {HAIKU} out of the race for good")
            p.tap(f"Take Claude Code {HAIKU} out of the race for good")
            wait(lambda: latest()["racers"][1].get("state") == "unverified", "one to be out")
            hold[HAIKU].unlink()
            wait(lambda: latest()["state"] == "verified", "the other to pass", 120)
            said(f"Model 2. Claude Code {HAIKU}. Out.")
            said(f"Model 1. Claude Code {SONNET}. Kept.")
            shot("out")

    assert fx.git(source, "status", "--porcelain") == ""
    assert fx.scopes() <= scopes, "a check scope was left behind"
    print(
        "The runs page raced two models: who takes part, the warning before anything is sent, how far each one is, the kept "
        "change and why, the other one kept by keyboard, a branch with it and one model taken out of a second race."
    )


if __name__ == "__main__":
    check_native.OUT = OUT
    isolated(run, __file__, sys.argv[1:])
