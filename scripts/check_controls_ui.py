"""Walk through the packaged controls on a private Wayland display with disposable data."""

import json
import sqlite3
import subprocess
import sys
import tempfile
from contextlib import closing
from pathlib import Path
from time import sleep

import check_native
from accessible import display
from bench import HOSTS, ROOT, host_env, process
from check_native import Walkthrough

OUT = ROOT / "target/controls-check"


def locked(p):
    p.until(
        lambda: p.filled(p.find("Start private session", role="button")), "private controls", 18
    )
    sleep(0.4)


def result(p, lens):
    """Whether a result is drawn, as a narrow glasses card or as a desktop panel."""
    card = next((e for e in p.elements() if e.role == "panel" and e.name), None)
    return bool(card and p.seen(card) and p.filled(card) and (card.w <= 560) == lens)


def workflow(root, seat, log):
    env = host_env(seat, "gpui", root / "profile")
    env.update(HOME=str(root))
    path = root / "profile/DATA/formation/chats.sqlite3"

    def state():
        with closing(sqlite3.connect(path)) as db:
            changes = db.execute(
                "SELECT operation,revision,surface FROM control_changes ORDER BY id"
            ).fetchall()
            goals = db.execute("SELECT document FROM project_goals").fetchone()
            assert db.execute("SELECT count(*) FROM turns").fetchone()[0] == 0
            return changes, json.loads(goals[0]) if goals else None

    with process([*HOSTS["gpui"], "--controls"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)

        def shot(name):
            sleep(0.4)
            assert proc.poll() is None
            p.capture("controls-" + name)

        def command_bar():
            p.until(
                lambda: (
                    p.shows("Project command", role="entry")
                    and p.filled(p.find("Review", role="button"))
                ),
                "open session with command bar",
            )

        def ask(text):
            p.shortcut("k")
            p.type_text(text)
            p.shortcut("Return")
            p.until(
                lambda: result(p, lens=True), "AR result", 7
            )
            sleep(0.25)

        def saved(n):
            p.shortcut("y")
            p.until(lambda: len(state()[0]) == n, "one confirmed edit")
            sleep(0.35)

        try:
            locked(p)
            assert not path.exists()
            p.press("F5")
            p.shortcut("3")
            shot("permissions")
            p.shortcut("Return")
            p.until(path.is_file, "session open")
            sleep(0.55)
            shot("project")
            ask("New project Logbook")
            shot("create")
            assert state() == ([], None)
            saved(1)
            ask(
                "New goal Reduce parser latency verify with Preserve every invalid record"
            )
            saved(2)
            ask("Set feedback Keep peak memory below 128 MiB.")
            saved(3)
            ask("Set feedback Keep peak memory below 69 MiB.")
            p.shortcut("e")
            sleep(0.45)
            p.shortcut("y")
            assert len(state()[0]) == 3
            p.shortcut("a")
            p.type_text("Set feedback Keep peak memory below 96 MiB.")
            p.shortcut("Return")
            p.until(
                lambda: result(p, lens=True) and "96 MiB" in p.find("Replace the feedback").name,
                "corrected AR review",
            )
            shot("review")
            assert "128 MiB" in state()[1]["goals"][0]["feedback"]
            saved(4)
            p.shortcut("y")
            p.press("F8")
            shot("saved")
            assert state()[0] == [
                (op, n, "ar_glasses")
                for n, op in enumerate(("create", "add", "feedback", "feedback"))
            ]
            assert (
                state()[1]["goals"][0]["feedback"] == "Keep peak memory below 96 MiB."
            )
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "420x720")
            shot("narrow")
            p.press("Page_Down")
            p.press("Escape")
            sleep(0.4)
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            ask("Set goal Unconfirmed text")
            p.call("swaymsg", "workspace", "number", "2")
            sleep(0.45)
            p.call("swaymsg", "workspace", "number", "1")
            sleep(0.45)
            p.shortcut("y")
            shot("locked")
            assert len(state()[0]) == 4
            assert p.shows("Start private session") and not result(p, lens=True)
            assert not any("Unconfirmed text" in e.name for e in p.elements())
            p.press("F4")
            p.shortcut("Return")
            command_bar()
            p.press("F7")
            p.until(
                lambda: result(p, lens=False),
                "silent readback",
            )
            shot("audio")
            p.shortcut("l")
            locked(p)
            p.press("F3")
            p.shortcut("2")
            p.shortcut("Return")
            command_bar()
            p.type_text("Set feedback Discard this")
            p.shortcut("Return")
            p.until(
                lambda: (
                    not p.shows("Project command", role="entry")
                    and p.shows("Replace the feedback")
                    and result(p, lens=False)
                ),
                "voice change pending",
            )
            p.press("Escape")
            command_bar()
            p.shortcut("y")
            shot("voice")
            assert len(state()[0]) == 4
            p.shortcut("l")
        except Exception:
            if proc.poll() is None:
                p.capture("controls-failed")
            raise
    print(
        "Create, goal, edit, correction, separate confirmation, duplicate key, narrow AR preview, focus loss, silent readback and discard passed."
    )


def entry(root, seat, log):
    env = host_env(seat, "gpui", root / "entry")
    env.update(HOME=str(root))
    with process([*HOSTS["gpui"], "--develop"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        from check_develop_ui import ready

        ready(p)
        p.call(
            "wtype", "-M", "ctrl", "-M", "shift", "-k", "g", "-m", "shift", "-m", "ctrl"
        )

        def windows():
            screen = json.loads(
                subprocess.check_output(
                    ["swaymsg", "-t", "get_tree"], env=env, timeout=4
                )
            )

            def count(node):
                return (node.get("pid") == proc.pid) + sum(
                    count(child) for child in node["nodes"] + node["floating_nodes"]
                )

            return count(screen)

        p.until(lambda: windows() >= 2, "controls from Develop")
        p.call("swaymsg", "kill")
        p.until(lambda: windows() == 1, "return to Develop")
        assert proc.poll() is None
    with process(
        [
            sys.executable,
            "-IB",
            ROOT / "scripts/preview_goals.py",
            ROOT / "result",
            "--controls",
        ],
        env,
        log,
    ) as proc:
        p = Walkthrough(env, "gpui", proc)
        locked(p)
        p.press("F5")
        p.shortcut("2")
        p.shortcut("Return")
        sleep(0.55)
        p.press("F8")
        p.until(
            lambda: result(p, lens=True), "demo private result"
        )
        p.call("swaymsg", "kill")
        assert proc.wait(timeout=6) == 0
    print("Develop keyboard entry, return and separate offline preview passed.")


if __name__ == "__main__":
    check_native.OUT = OUT
    OUT.mkdir(parents=True, exist_ok=True)
    with (
        tempfile.TemporaryDirectory() as home,
        (OUT / "session.log").open("w") as log,
        display(log) as seat,
    ):
        workflow(Path(home), seat, log)
        entry(Path(home), seat, log)
