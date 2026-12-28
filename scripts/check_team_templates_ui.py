"""Exercise built-in teams on a private Wayland display without client requests."""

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
from check_develop import op
from check_develop_ui import ready
from check_native import Walkthrough
from check_scheduler import counts

OUT = ROOT / "target/templates-check"


def test(home, seat, log, server):
    profile = home / "profile"
    root = profile / "DATA/formation"
    db = root / "chats.sqlite3"
    check_live.setup(home, root.parent)
    env = host_env(seat, "gpui", profile)
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    for tool in ("claude", "codex", "agy"):
        exe = home / tool
        exe.write_text(
            exe.read_text().replace(
                "root=Path.home()", "root=Path.home()\\n(root/'opened').touch()"
            )
        )

    def query(sql):
        with sqlite3.connect(db) as con:
            return con.execute(sql).fetchall()

    def teams():
        return [
            json.loads(t) for (t,) in query("SELECT definition FROM teams ORDER BY id")
        ]

    def documents():
        return [
            json.loads(t)
            for (t,) in query("SELECT document FROM dev_tasks ORDER BY id")
        ]

    def offline():
        assert not query("SELECT id FROM turns")
        assert counts(root) == [0, 0, 0] and not server.seen
        assert not list(root.glob("*/opened"))

    def capture(name):
        sleep(0.55)
        p.capture("templates-" + name)
        assert proc.poll() is None
        offline()
        print("Verified", name, flush=True)

    launch = [*HOSTS["gpui"], "--develop"]
    with process(launch, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        try:
            ready(p)
            p.shortcut("e")
            p.shortcut("m")
            p.shortcut("i")
            capture("debug")
            p.shortcut("2")
            capture("feature")
            p.shortcut("3")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "728x780")
            capture("swiftui")
            p.shortcut("4")
            capture("local")
            p.shortcut("5")
            p.press("Escape")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            capture("back")
            p.shortcut("s")
            p.until(lambda: len(documents()) == 1, "initial brief")
            original = documents()[0]
            assert original["also"] == ["gemini"] and not teams()
            sleep(0.45)
            p.shortcut("t")
            p.shortcut("i")
            p.shortcut("2")
            p.shortcut("Return")
            capture("draft")
            # A loaded, unsaved team cannot be discarded by Enter alone.
            p.shortcut("i")
            p.shortcut("3")
            p.shortcut("Return")
            capture("blocked")
            p.shortcut("e")
            p.shortcut("1")
            p.shortcut("Return")
            capture("changed")
            p.press("Escape")
            sleep(0.4)
            p.shortcut("s")
            p.until(lambda: len(teams()) == 1, "save original feature team")
            feature = teams()[0]
            assert feature["name"] == "Build a feature"
            members = feature["members"]
            assert [m["provider"] for m in members] == [
                "claude_code",
                "gemini",
                "unharnessed",
                "codex",
                "git_hub_copilot",
                "claude_code",
            ]
            capture("saved")
            p.press("Escape")
            p.shortcut("Page_Up")
            capture("last")
            p.shortcut("s")
            p.until(
                lambda: documents()[0]["member"] == members[-1], "wrap to last role"
            )
            current = documents()[0]
            assert current["brief"] == original["brief"] and "also" not in current
            sleep(0.35)
            p.shortcut("Page_Down")
            p.shortcut("s")
            p.until(lambda: documents()[0]["member"] == members[0], "first role again")
            sleep(0.4)
            p.shortcut("i")
            p.shortcut("4")
            p.shortcut("Return")
            sleep(0.45)
            p.shortcut("i")
            p.shortcut("3")
            p.shortcut("e")
            p.shortcut("Return")
            capture("accepted")
            p.shortcut("s")
            p.until(lambda: len(teams()) == 2, "save independent SwiftUI team")
            first, second = teams()
            assert first == feature and second["name"] == "SwiftUI prototype"
            assert second["members"][1]["provider"] == "grok_build"
            assert query("select version from teams order by id") == [(1,), (1,)]
            offline()
        except Exception:
            p.capture("templates-error")
            raise
    with process(launch, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        ready(p)
        p.shortcut("2")
        p.shortcut("e")
        p.shortcut("s")
        p.until(lambda: len(documents()) == 2, "restored SwiftUI role")
        assert documents()[1]["member"] == second["members"][1]
        capture("reopened")

    # Check the full supported width and every role by its saved document.
    extended = dict(
        feature,
        name="Eight roles",
        members=members
        + [
            dict(members[0], role="Documentation", provider="open_code"),
            dict(members[0], role="Release", provider="cursor"),
        ],
    )
    op(env, "save_team", project=1, team=extended)
    with process(launch, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        ready(p)
        p.shortcut("e")
        for member in reversed(extended["members"]):
            p.shortcut("Page_Up")
            p.shortcut("s")

            def saved_role(selected=member):
                tasks = documents()
                return len(tasks) == 3 and tasks[2]["member"] == selected

            p.until(saved_role, "saved selected role " + member["role"], 8)
            sleep(0.45)
        capture("eight")
        assert len(teams()) == 3 and teams()[-1] == extended
    print(
        "Preview, cancellation, replacement protection, keyboard access to eight roles, two saved templates and restart passed with zero client calls."
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    fixture = check_local.fixture()
    try:
        with (
            tempfile.TemporaryDirectory() as tmp,
            (OUT / "ui.log").open("w") as log,
            display(log) as seat,
        ):
            test(Path(tmp), seat, log, fixture)
    finally:
        fixture.release.set()
        fixture.shutdown()
        fixture.server_close()
