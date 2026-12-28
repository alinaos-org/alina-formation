"""Save, quit during approval, reopen and continue on a private Wayland seat."""

import json
import sqlite3
import tempfile
from pathlib import Path
from time import sleep

import check_live
import check_local
import check_native
from accessible import display
from bench import HOSTS, ROOT, host_env, process
from check_develop_compare_ui import FIRST, SECOND
from check_develop_ui import ready, submit
from check_local_ui import states
from check_native import Walkthrough
from check_scheduler import counts

OUT = ROOT / "target/tasks-check"


def shifted(p, key):
    p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", key, "-m", "shift", "-m", "ctrl")
    sleep(0.4)


def test(home, seat, log):
    profile = home / "profile"
    root = profile / "DATA/formation"
    db = root / "chats.sqlite3"
    check_live.setup(home, root.parent)
    env = host_env(seat, "gpui", profile)
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    check_local.call(env, op="create_project", name="Queue service · Simulation")
    (root / "claude/synthesis").write_text(FIRST)
    (root / "antigravity/synthesis").write_text(SECOND)
    launch = [*HOSTS["gpui"], "--develop"]

    def query(sql):
        with sqlite3.connect(db) as con:
            return con.execute(sql).fetchall()

    def tasks():
        return query("SELECT id,revision FROM dev_tasks ORDER BY id")

    def capture(label):
        sleep(0.6)
        p.capture("task-" + label)
        print("Verified", label, flush=True)
        assert proc.poll() is None

    with process(launch, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        ready(p)
        p.shortcut("e")
        p.shortcut("m")
        p.shortcut("s")
        p.until(lambda: tasks() == [(1, 1)], "first local task", 8)
        capture("saved")
        p.shortcut("Return")
        sleep(0.5)
        p.shortcut("u")
        sleep(1.1)
        p.shortcut("y")
        capture("before-quit")
        assert counts(root) == [0] * 3 and not states(db)
    raw = query("SELECT document FROM dev_tasks")[0][0]
    assert set(json.loads(raw)) == {"schema", "member", "brief", "also"}
    assert json.loads(raw)["also"] == ["gemini"]
    assert str(home) not in raw and "confirmed" not in raw

    with process(launch, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        try:
            ready(p)
            p.shortcut("b")
            sleep(0.6)
            p.type_text("crash")
            p.shortcut("Return")
            capture("list")
            p.shortcut("1")
            capture("detail")
            p.shortcut("Return")
            capture("resumed")
            p.shortcut("Return")
            capture("fresh")
            submit(p)
            assert counts(root) == [0] * 3 and not states(db)
            p.shortcut("u")
            sleep(1.2)
            p.shortcut("y")
            submit(p)
            p.until(lambda: states(db) == ["complete"] * 2, "two simulated replies", 14)
            assert counts(root) == [0, 1, 1] and query(
                "SELECT task,revision FROM task_runs"
            ) == [(1, 1)]
            capture("answers")
            p.shortcut("6")
            ready(p)
            p.shortcut("b")
            sleep(0.6)
            p.shortcut("1")
            capture("activity")
            p.shortcut("h")
            sleep(0.55)
            p.shortcut("1")
            p.shortcut("2")
            capture("items")
            p.shortcut("Return")
            sleep(0.55)
            p.shortcut("s")
            p.until(
                lambda: query("SELECT width FROM role_reviews") == [(2,)],
                "saved pair",
                10,
            )
            capture("pair")
            p.shortcut("6")
            ready(p)
            p.shortcut("b")
            sleep(0.6)
            p.shortcut("1")
            sleep(0.5)
            p.shortcut("Return")
            sleep(0.6)
            p.shortcut("l")
            p.shortcut("a")
            p.type_text("Review recovery when cancellation races with restart.")
            p.shortcut("s")
            p.until(lambda: tasks() == [(1, 2)], "task update", 8)
            sleep(0.4)
            shifted(p, "s")
            p.until(lambda: tasks() == [(1, 2), (2, 1)], "independent copy", 8)
            p.shortcut("b")
            sleep(0.65)
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "740x760")
            capture("narrow")
            p.shortcut("1")
            sleep(0.6)
            p.shortcut("Delete")
            capture("delete")
            p.press("Escape")
            assert tasks() == [(1, 2), (2, 1)]
            p.shortcut("Delete")
            sleep(0.35)
            shifted(p, "Delete")
            p.until(lambda: tasks() == [(1, 2)], "task removal", 8)
            assert counts(root) == [0, 1, 1] and query(
                "SELECT count(*) FROM role_runs"
            ) == [(1,)]
            assert query("SELECT count(*) FROM role_reviews") == [(1,)]
        except Exception:
            if proc.poll() is None:
                p.capture("task-failure")
            raise
    print(
        "Save, restart without approval, search, resume, fresh check, grouped replies, new comparison, update, copy and narrow deletion passed."
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "ui.log").open("w") as log,
        display(log) as seat,
    ):
        test(Path(tmp), seat, log)
