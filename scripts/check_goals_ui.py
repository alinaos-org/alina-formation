"""Exercise the packaged goals panel on a private Wayland display."""

import argparse
import json
import sqlite3
import sys
import tempfile
from pathlib import Path
from time import sleep

import check_live
import check_local
import check_native
from accessible import display
from bench import HOSTS, ROOT, host_env, process
from check_develop_ui import ready
from check_goals import BOOK, GOAL, save
from check_native import Walkthrough
from check_scheduler import counts

OUT = ROOT / "target/goals-check"


def test(home, seat, log):
    profile = home / "profile"
    root = profile / "DATA/formation"
    db = root / "chats.sqlite3"
    check_live.setup(home, root.parent)
    env = host_env(seat, "gpui", profile)
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    project = check_local.call(env, op="create_project", name="Logbook")[-1]["project"]
    first = GOAL | {
        "outcome": "Reduce cold start time",
        "verify": "Open 500 records without dropping any.",
        "feedback": "",
    }
    save(env, BOOK | {"goals": [first], "target": "unknown"}, project=project)

    def state():
        with sqlite3.connect(db) as con:
            rev, payload = con.execute(
                "SELECT revision,document FROM project_goals"
            ).fetchone()
            return rev, json.loads(payload)

    def saved(n):
        p.until(lambda: state()[0] == n, f"goal revision {n}", 6)
        sleep(0.5)
        return state()[1]

    def capture(name):
        sleep(0.56)
        p.capture("goals-" + name)
        assert proc.poll() is None

    with process([*HOSTS["gpui"], "--goals"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        try:
            ready(p, "Save & use")
            p.shortcut("n")
            sleep(0.35)
            p.type_text("Make the log parser faster")
            p.shortcut("2")
            p.type_text(
                "Cut p95 latency by 20% on new logs. Preserve every parse error."
            )
            p.shortcut("3")
            p.type_text(
                "Keep peak memory under 128 MiB, including deeply nested records."
            )
            p.shortcut("t")
            capture("options")
            p.shortcut("s")
            plan = saved(2)
            assert (
                plan["active"] == 1
                and plan["target"] == "linux_x64"
                and plan["rattle"] == "auto"
            )
            entry = plan["goals"][1]
            assert entry["outcome"] == "Make the log parser faster"
            assert "20%" in entry["verify"] and "128 MiB" in entry["feedback"]
            p.shortcut("i")
            capture("optimization")
            p.shortcut("Return")
            sleep(0.4)
            p.shortcut("s")

            def selected_team():
                with sqlite3.connect(db) as con:
                    row = con.execute("SELECT definition FROM teams").fetchone()
                    return row and json.loads(row[0])["name"] == "Optimize a kernel"

            p.until(selected_team, "optimization team for active parser goal", 6)
            sleep(0.4)
            p.press("Escape")
            sleep(0.4)
            p.shortcut("e")
            sleep(0.3)
            p.shortcut("Return")
            sleep(0.6)
            p.press("Page_Down")
            capture("handoff")
            assert counts(root) == [0] * 3
        except Exception:
            if proc.poll() is None:
                p.capture("goal-first-failure")
            raise
    with process([*HOSTS["gpui"], "--develop"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        try:
            ready(p)
            capture("brief")
            p.press("F7")
            capture("restart")
            p.shortcut("3")
            p.shortcut("a")
            p.type_text("Include repeated keys in the error cases.")
            p.shortcut("s")
            plan = saved(3)
            assert (
                plan["goals"][1]["feedback"]
                == "Include repeated keys in the error cases."
            )
            p.press("F7")
            sleep(0.5)
            p.shortcut("Page_Up")
            sleep(0.35)
            p.shortcut("r")
            p.shortcut("r")
            p.shortcut("s")
            plan = saved(4)
            assert plan["active"] == 0 and plan["rattle"] == "off"
            p.press("F7")
            sleep(0.5)
            p.shortcut("0")
            assert saved(5)["active"] is None
            p.press("F7")
            sleep(0.6)
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "640x780")
            capture("narrow")
            p.shortcut("d")
            p.press("Escape")
            assert state()[0] == 5
            p.shortcut("d")
            p.shortcut("d")
            last = saved(6)
            assert len(last["goals"]) == 1 and last["active"] is None
            assert last["goals"][0]["outcome"] == entry["outcome"]
        except Exception:
            if proc.poll() is None:
                p.capture("goal-restart-failure")
            raise
    assert counts(root) == [0] * 3
    with sqlite3.connect(db) as con:
        assert not con.execute("SELECT 1 FROM role_runs").fetchone()
    print(
        "Goals saved, reopened, switched, edited, paused and removed by keyboard. No role runs."
    )


def demo(home, seat, log, measured=False, feedback=False):
    # Use the same launcher as the README, with no pre-existing database.
    cmd = [sys.executable, "-IB", ROOT / "scripts/preview_goals.py", ROOT / "result"]
    if measured:
        cmd.append("--measured")
    if feedback:
        cmd.append("--feedback")
    scratch = home / "scratch"
    scratch.mkdir()
    env = seat | {"TMPDIR": str(scratch), "XDG_DATA_HOME": str(home / "untouched")}
    with process(cmd, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        ready(p, "Save & use")
        roots = list(scratch.glob("formation-example-*/DATA/formation"))
        assert len(roots) == 1 and counts(roots[0]) == [0] * 3
        with sqlite3.connect(roots[0] / "chats.sqlite3") as con:
            book = json.loads(
                con.execute("SELECT document FROM project_goals").fetchone()[0]
            )
            assert (
                len(book["goals"]) == (1 if feedback else 4 if measured else 2)
                and book["active"] == 0
            )
            if measured:
                assert all(
                    goal["synthetic_trial"]["pairs"] == 21 for goal in book["goals"]
                )
        if feedback:
            from check_rattle_feedback import example

            (_, latest), team, task = example()
            assert book == latest and task["member"] == team["members"][-1]
            p.press("Escape")
            sleep(0.6)
            p.shortcut("b")
            sleep(0.6)
            p.shortcut("1")
            sleep(0.65)
            p.capture("goals-feedback")
            p.shortcut("Return")
            sleep(0.6)
            p.shortcut("Return")
            sleep(0.6)
            p.capture("goals-feedback-brief")
            with sqlite3.connect(roots[0] / "chats.sqlite3") as con:
                assert con.execute("SELECT revision FROM project_goals").fetchall() == [
                    (2,)
                ]
                (raw,) = con.execute("SELECT document FROM dev_tasks").fetchone()
                assert json.loads(raw) == task
                assert not con.execute("SELECT 1 FROM role_runs").fetchone()
                assert counts(roots[0]) == [0] * 3
        else:
            p.shortcut("p")
            sleep(0.5)
            p.capture("goals-measured" if measured else "goals-demo")
        if measured:
            p.shortcut("Page_Down")
            sleep(0.35)
            p.shortcut("s")
            sleep(0.55)
            p.shortcut("e")
            p.shortcut("Return")
            sleep(0.55)
            p.press("Page_Down")
            sleep(0.4)
            p.capture("goals-measured-brief")
            with sqlite3.connect(roots[0] / "chats.sqlite3") as con:
                plan = json.loads(
                    con.execute("SELECT document FROM project_goals").fetchone()[0]
                )
                assert plan["active"] == 1 and plan["goals"] == book["goals"]
                assert not con.execute("SELECT 1 FROM role_runs").fetchone()

            def after(n):
                with sqlite3.connect(roots[0] / "chats.sqlite3") as con:
                    record = con.execute(
                        "SELECT revision,document FROM project_goals"
                    ).fetchone()
                    return json.loads(record[1]) if record[0] == n else None

            p.press("Escape")
            sleep(0.45)
            p.press("F7")
            sleep(0.6)
            p.shortcut("3")
            p.shortcut("a")
            p.type_text("Use different record lengths.")
            p.shortcut("s")
            p.until(lambda: after(3), "discard old measurement on feedback", 8)
            assert ["synthetic_trial" in x for x in after(3)["goals"]] == [
                True,
                False,
                True,
                True,
            ]
            sleep(0.45)
            p.press("F7")
            sleep(0.6)
            p.shortcut("t")
            p.shortcut("s")
            p.until(lambda: after(4), "discard all measurements on target change", 8)
            assert after(4)["target"] == "other"
            assert not any("synthetic_trial" in x for x in after(4)["goals"])
        p.call("swaymsg", "kill")
        assert proc.wait(timeout=10) == 0
    assert (
        not list(scratch.glob("formation-example-*"))
        and not (home / "untouched/formation").exists()
    )
    print("Disposable example opened offline and cleaned up on close.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--measured", action="store_true", help="Also replay measured fixture evidence."
    )
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "ui.log").open("w") as log,
        display(log) as seat,
    ):
        test(Path(tmp), seat, log)
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "demo.log").open("w") as log,
        display(log) as seat,
    ):
        demo(Path(tmp), seat, log)
    if args.measured:
        with (
            tempfile.TemporaryDirectory() as tmp,
            (OUT / "measured.log").open("w") as log,
            display(log) as seat,
        ):
            demo(Path(tmp), seat, log, measured=True)
        with (
            tempfile.TemporaryDirectory() as tmp,
            (OUT / "feedback.log").open("w") as log,
            display(log) as seat,
        ):
            demo(Path(tmp), seat, log, feedback=True)
