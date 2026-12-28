"""Drive Develop end to end in a private Wayland session with fake clients."""

import json
import sqlite3
import subprocess as sp
import tempfile
from pathlib import Path
from time import sleep

import check_live
import check_local
import check_native
from accessible import display
from bench import HOSTS, ROOT, host_env, process
from check_isolation import menu_commands, store_path
from check_local_ui import states
from check_native import Walkthrough
from check_scheduler import counts

OUT = ROOT / "target/develop-check"


def ready(p, action="Review handoff"):
    # The footer becomes actionable only after the active project arrives.
    # A cold compositor or shader compile can easily outlast a fixed delay.
    p.until(
        lambda: p.filled(p.find(action, role="button")),
        "active Develop project",
        18,
    )
    sleep(0.2)


def submit(p):
    p.call(
        "wtype",
        "-M",
        "ctrl",
        "-M",
        "shift",
        "-k",
        "Return",
        "-m",
        "shift",
        "-m",
        "ctrl",
    )
    sleep(0.35)


def test(home, seat, log):
    profile = home / "profile"
    data = profile / "DATA"
    check_live.setup(home, data)
    root = data / "formation"
    db = root / "chats.sqlite3"
    env = host_env(seat, "gpui", profile)
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    for client in ("claude", "agy", "codex"):
        exe = home / client
        exe.write_text(
            exe.read_text().replace(
                "root=Path.home()", "root=Path.home()\n(root/'opened').touch()"
            )
        )
    launch = menu_commands(store_path(HOSTS["gpui"][0]))["Action Develop"]
    invalid = sp.run(
        [*launch, "--live"], env=env, timeout=6, capture_output=True, check=False
    )
    assert invalid.returncode == 2 and not db.exists()

    def teams():
        with sqlite3.connect(db) as conn:
            return conn.execute("SELECT count(*) FROM teams").fetchone()[0]

    server = check_local.fixture()
    with (
        process(["formation-test-pointer"], env, log),
        process(launch, env, log) as proc,
    ):
        p = Walkthrough(env, "gpui", proc)
        try:
            p.until(lambda: db.exists() and db.stat().st_size > 0, "project opened", 15)
            ready(p)
            p.capture("develop-empty")
            assert (
                not states(db) and not list(root.glob("*/opened")) and not server.seen
            )
            p.shortcut("t")
            sleep(0.35)
            p.capture("develop-team")
            p.shortcut("s")
            p.until(lambda: teams() == 1, "saved role definitions", 8)
            sleep(0.4)
            p.capture("develop-team-saved")
            p.press("Escape")
            p.shortcut("e")
            sleep(0.35)
            p.capture("develop-task")
            p.shortcut("Return")
            sleep(0.6)
            p.capture("develop-review")
            submit(p)
            assert (
                not states(db) and not list(root.glob("*/opened")) and not server.seen
            )
            p.shortcut("u")
            p.until(lambda: (root / "claude/opened").exists(), "check only Claude")
            sleep(0.8)
            assert not states(db) and {
                f.parent.name for f in root.glob("*/opened")
            } == {"claude"}
            p.shortcut("y")
            sleep(0.25)
            p.capture("develop-included")
            submit(p)
            p.until(lambda: states(db) == ["complete"], "one supervised reply", 10)
            sleep(0.55)
            p.capture("develop-reply")
            assert counts(root) == [0, 1, 0] and not server.seen
            p.shortcut("j")
            sleep(0.35)
            p.capture("develop-handoff")
            p.shortcut("Return")
            sleep(0.5)
            p.capture("develop-second")
            p.shortcut("u")
            p.until(lambda: (root / "antigravity/opened").exists(), "check only Gemini")
            sleep(0.8)
            p.shortcut("y")
            submit(p)
            assert counts(root) == [0, 1, 0] and not server.seen
            p.shortcut("e")
            sleep(0.35)
            p.capture("develop-ready")
            submit(p)
            p.until(lambda: states(db) == ["complete"] * 2, "reviewed Gemini reply", 12)
            sleep(0.5)
            assert counts(root) == [0, 1, 1] and not server.seen
            p.shortcut("h")
            sleep(0.6)
            p.capture("develop-recent")
            p.press("Escape")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "800x720")
            sleep(0.65)
            p.capture("develop-narrow")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            sleep(0.4)
            assert proc.poll() is None
        except Exception:
            if proc.poll() is None:
                p.capture("develop-failure")
            raise
        finally:
            server.shutdown()
            server.server_close()
    with sqlite3.connect(db) as conn:
        roles = conn.execute("""SELECT prompt,answer,team_revision,input_turn FROM role_runs r
                JOIN turns t ON r.thread=t.thread ORDER BY t.id""").fetchall()
        first, second = roles
        assert first[2:] == (1, None) and second[2:] == (1, 1)
        for provider, row in zip(("claude", "antigravity"), roles, strict=True):
            assert row[0] == json.loads((root / provider / "requests").read_text())
        assert json.loads(second[0])["evidence"]["quote"] == first[1]
        assert "Planner" not in second[0]
    print(
        "Blank start, role revision, isolated usage checks, evidence confirmation, two supervised synthetic replies and narrow layout passed."
    )
    with process(launch, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        ready(p)
        p.shortcut("h")
        sleep(0.5)
        assert proc.poll() is None and counts(root) == [0, 1, 1]
        p.capture("develop-reopened")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "develop-ui.log").open("w") as log,
        display(log) as seat,
    ):
        test(Path(tmp), seat, log)
