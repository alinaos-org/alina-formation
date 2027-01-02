"""Let Formation choose the models, in the packaged desktop on a private display.

Synthetic clients and a synthetic repository. No model, account or network is
used. The owner leaves the choice to Formation by keyboard, reads whom it would
ask and why, names the routes it may take, keeps one model for the change and
reads the reasons afterwards. What the window says is compared with the
headless worker. Pass a package root to check a build other than ./result.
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
from check_choose import ANSWERS, HAIKU, LUNA, OPUS, SOL, SONNET, TERRA, client
from check_native import Walkthrough
from check_parts_ui import wait

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
OUT = ROOT / "target/choose-check"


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

    # Two signed-in clients that list their models and answer as whichever
    # they are asked for. A sign-in is only looked at, never read.
    for sub in ("codex", "claude/config"):
        (profile / sub).mkdir(parents=True, exist_ok=True, mode=0o700)
    (profile / "claude").chmod(0o700)
    for name in ("codex", "claude"):
        (home / name).write_text(client())
        (home / name).chmod(0o700)
        for key, answer in ANSWERS.items():
            (profile / name / f"answer-{key}").write_text(json.dumps(answer))
    (profile / "claude/claude").symlink_to(home / "claude")
    (profile / "claude/config/.credentials.json").write_text("{}")
    (profile / "codex/auth.json").write_text("{}")
    (profile / "claude/models").write_text(json.dumps([SONNET, OPUS, HAIKU]))
    (profile / "codex/models").write_text(json.dumps([SOL, TERRA, LUNA]))

    # An account that is on, with a file that is not a real key. Nothing in
    # this check may send a request to it.
    key = home / "key"
    key.write_text("SENTINEL-not-a-key")
    key.chmod(0o600)
    fx.ask(
        worker, action="save_account", provider="openai", previous=0, enabled=True, key_file=str(key), monthly="0.50"
    )

    def asked():
        paths = [profile / name / "asked" for name in ("claude", "codex")]
        return [m for p in paths if p.exists() for m in p.read_text().splitlines()]

    def listed():
        return any((profile / name / "listed").exists() for name in ("claude", "codex"))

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
                p.capture("choose-" + name)

            def shifted(key):
                p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", key, "-m", "shift", "-m", "ctrl")

            # Two named models are the default. One key leaves both to Formation.
            said("Answers: Claude Code claude-sonnet-5-6   Ctrl M")
            unsaid("Formation may use")
            p.shortcut("i")
            said("Answers: Automatic   Ctrl M")
            said("Reviews: Automatic   Ctrl Shift M")
            said("It never uses an API account.")
            said("The change. Nobody yet.")
            assert not listed() and not asked()

            # The lists of models are read when the owner asks, with no prompt.
            shifted("i")
            said(f"The change. Codex {TERRA}. ")
            said(f"The review. Claude Code {HAIKU}. ")
            assert listed() and not asked()
            shot("card")

            # Naming routes narrows the choice, and a paid one warns.
            p.tap("May use OpenAI API, costs money")
            said("Formation may use only OpenAI API. Every request costs money.")
            p.tap("May use Claude Code")
            said("OpenAI API costs money, and is asked only when no included model will do.")
            said(f"The change. Claude Code {SONNET}. ")
            shot("paid")
            p.tap("May use OpenAI API, costs money, selected")
            said("Formation may use only Claude Code.")

            # One kind of request keeps one model, with nothing in its place.
            # Its line can start under the bar at the bottom of the window.
            p.press("Page_Down")
            p.tap("The change: always this one")
            said(f"The change: always Claude Code {SONNET}. Nothing stands in for it.")
            p.tap("The change: next model")
            said(f"The change: always Claude Code {OPUS}. Nothing stands in for it.")
            said(f"The change. Claude Code {OPUS}. You fixed it for a change.")
            shot("fixed")
            assert not asked()

            # Starting shows what would be sent and to whom, and asks nobody.
            p.shortcut("k")
            p.type_text(fx.GOAL)
            p.shortcut("Return")
            said("Whoever Formation chooses from Claude Code answers this request and the ones that follow")
            said("Each request sends this project's text to your Claude Code and counts toward that subscription.")
            policy = latest()["policy"]
            fixed = [{"request": "change", "advisor": {"client": "claude", "model": OPUS}}]
            assert policy["choosing"] == {"among": ["claude"], "fixed": fixed}, policy
            assert not asked()
            shot("ask")
            said("Let Formation choose and send   Ctrl Shift G")
            shifted("g")
            wait(lambda: latest()["state"] == "verified", "the run to be verified", 120)

            # The evidence gives the reason for every choice, as the worker has it.
            view = latest()
            exchanges = fx.ask(worker, action="evidence", run=view["id"])["bundle"]["exchanges"]
            by = {e["request"]: e["by"] for e in exchanges}
            assert by["change"] == f"Claude Code {OPUS}" and by["review"] == f"Claude Code {HAIKU}", by
            assert all(e["chosen"] for e in exchanges) and set(asked()) <= {HAIKU, SONNET, OPUS}, exchanges
            p.shortcut("d")
            for e in exchanges:
                said(f"{e['by']}. {e['chosen']}")
            shot("reasons")
            unsaid("SENTINEL")

    accounts = {a["provider"]: a for a in fx.ask(worker, action="accounts")["accounts"]}
    assert accounts["openai"]["requests"] == 0, accounts
    assert fx.git(source, "status", "--porcelain") == ""
    assert fx.scopes() <= scopes, "a check scope was left behind"
    print(
        "The runs page left the choice of models to Formation: whom it would ask and why, the routes it may take with a warning "
        "on a paid one, one fixed model, the warning before anything is sent and the reasons afterwards. No paid route was asked."
    )


if __name__ == "__main__":
    check_native.OUT = OUT
    isolated(run, __file__, sys.argv[1:])
