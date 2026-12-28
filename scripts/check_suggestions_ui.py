"""Route a synthetic role using an invented history on a private Wayland seat."""

import json
import sqlite3
import tempfile
from pathlib import Path
from time import sleep

import check_local
import check_native
from accessible import display
from bench import HOSTS, ROOT, host_env, process
from check_develop_ui import ready, submit
from check_native import Walkthrough
from check_scheduler import counts
from score_demo import seed

OUT = ROOT / "target/suggestions-check"
GOAL = "Implement a Rust iterator for a queue."


def test(home, seat, log, server):
    _, db = seed(home)
    root = db.parent
    for tool in ("claude", "codex", "agy"):
        exe = home / tool
        exe.write_text(
            exe.read_text().replace(
                "root=Path.home()", "root=Path.home()\n(root/'opened').touch()"
            )
        )
    preference = root / "route-tasks-v1.json"
    profile = root / "route-mode-v1.json"
    rule = json.dumps([{"task": "code", "mode": "quality"}])
    preference.write_text(rule)
    env = host_env(seat, "gpui", home / "profile")
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    launch = [*HOSTS["gpui"], "--develop"]

    def query(sql):
        with sqlite3.connect(db) as con:
            return con.execute(sql).fetchall()

    def notes():
        return query(
            "SELECT note,task,origin FROM route_notes JOIN turn_metrics USING(turn) JOIN live_routes USING(turn) ORDER BY turn"
        )

    def runs():
        return query("SELECT count(*) FROM role_runs")[0][0]

    def capture(label):
        sleep(0.55)
        p.capture("suggest-" + label)
        assert proc.poll() is None
        print("Verified", label, flush=True)

    def open_advice():
        ready(p)
        p.shortcut("l")
        p.type_text(GOAL)
        p.shortcut("u")
        sleep(0.35)

    def confirm():
        p.shortcut("Return")
        sleep(0.6)
        submit(p)
        before = counts(root)
        p.shortcut("u")
        sleep(1.15)
        assert counts(root) == before
        p.shortcut("y")
        submit(p)

    def complete(n):
        p.until(
            lambda: (
                runs() == n
                and query("SELECT state FROM turns ORDER BY id DESC LIMIT 1")
                == [("complete",)]
            ),
            "completed role",
            12,
        )

    with process(launch, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        try:
            open_advice()
            p.shortcut("t")
            p.shortcut("r")
            p.shortcut("1")
            capture("selection")
            assert not list(root.glob("*/opened")) and not server.seen
            p.shortcut("Return")
            sleep(1.2)
            capture("quality")
            assert len(list(root.glob("*/opened"))) == 3 and not server.seen
            assert counts(root) == [0] * 3 and not notes() and not runs()
            p.shortcut("p")
            p.shortcut("Return")
            sleep(1.2)
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "740x760")
            capture("speed-narrow")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            p.shortcut("r")
            p.shortcut("Return")
            sleep(1.35)
            p.shortcut("s")
            capture("applied")
            assert not notes() and not runs() and counts(root) == [0] * 3
            confirm()
            complete(1)
            assert counts(root) == [0, 0, 1] and not server.seen
            assert len(notes()) == 1 and notes()[0][1:] == ("code", "gemini")
            assert json.loads(notes()[0][0]) == {
                "baseline": "codex",
                "mode": "quality",
                "manual_task": False,
                "paired": 12,
                "used_history": True,
            }
            assert (
                not query("SELECT id FROM teams")
                and preference.read_text() == rule
                and not profile.exists()
            )
        except Exception:
            if proc.poll() is None:
                p.capture("suggest-failure")
            raise
    # Changing a chosen draft must remove its automatic routing annotation.
    with process(launch, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        open_advice()
        p.shortcut("Return")
        sleep(1.2)
        p.shortcut("s")
        sleep(0.45)
        p.shortcut("l")
        p.shortcut("a")
        p.type_text(GOAL + " Include a test.")
        confirm()
        complete(2)
        assert counts(root) == [0, 0, 2] and len(notes()) == 1 and not server.seen
        assert "Include a test." in (root / "antigravity/requests").read_text()
    for marker in root.glob("*/opened"):
        marker.unlink()
    with process(launch, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        open_advice()
        profile.write_text('"local_only"')
        p.shortcut("Return")
        sleep(0.9)
        capture("changed")
        p.shortcut("Return")
        sleep(0.6)
        assert not list(root.glob("*/opened")) and not server.seen
    for saved in (True, False):
        profile.write_text('"local_only"' if saved else "broken")
        with process(launch, env, log) as proc:
            p = Walkthrough(env, "gpui", proc)
            open_advice()
            p.shortcut("p")
            p.shortcut("1")
            p.shortcut("l")
            sleep(0.7)
            p.shortcut("4")
            p.shortcut("Return")
            sleep(0.7)
            capture("local" if saved else "invalid")
            assert not list(root.glob("*/opened")) and server.seen
            p.shortcut("s")
            sleep(0.5)
            p.shortcut("Return")
            sleep(0.65)
            if saved:
                submit(p)
                complete(3)
                assert notes()[-1][1:] == ("code", "ollama")
                assert json.loads(notes()[-1][0])["mode"] == "local_only"
    assert sum(url == "/api/chat" for url, _ in server.seen) == 1
    assert not list(root.glob("*/opened")) and len(notes()) == 2 and runs() == 3
    print(
        "Task preference, matched history, narrow screen, explicit approval, manual edit, local-only and unreadable preference passed on simulated clients."
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "ui.log").open("w") as log,
        display(log) as seat,
    ):
        server = check_local.fixture()
        try:
            test(Path(tmp), seat, log, server)
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
