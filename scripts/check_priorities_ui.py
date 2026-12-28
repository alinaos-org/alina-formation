"""Exercise task-specific routing on private Wayland and count even read-only probes."""

import json
import os
import sqlite3
import tempfile
from pathlib import Path
from time import sleep
from unittest.mock import patch

import check_native
from check_history_ui import tabs
from check_local import fixture
from check_local_ui import OUT, desktop
from check_preferences_ui import preview
from check_scheduler import counts
from score_demo import seed


def exercise(home, log, server):
    env, db = seed(home)
    root = db.parent
    prefs = root / "route-tasks-v1.json"
    profile = root / "route-mode-v1.json"
    profile.write_text('"balanced"')
    trace = home / "observed-probes"
    for client in ("codex", "claude", "agy"):
        exe = home / client
        exe.write_text(
            exe.read_text().replace(
                "a=sys.argv[1:]",
                f"with Path({str(trace)!r}).open('a') as log: print({client!r},file=log)\na=sys.argv[1:]",
            )
        )
    draft = "Research options for offline collaboration."
    code = "Implement a Rust iterator that groups consecutive duplicates."

    def saved():
        return {row["task"]: row["mode"] for row in json.loads(prefs.read_bytes())}

    def idle():
        assert counts(root) == [0, 0, 0]
        assert not [v for url, v in server.seen if url == "/api/chat"]
        assert not list(root.glob("*/requests"))

    with patch.dict(os.environ, PATH=env["PATH"]):
        with desktop(home, log) as p:
            p.shortcut("l")
            sleep(0.6)
            p.type_text(draft)
            tabs(p, -2)
            p.press("Return")
            sleep(0.45)
            p.capture("rule-first")
            # Heading, eight tasks, "Use profile" then the six priorities.
            tabs(p, 15)
            p.press("Return")
            sleep(0.35)
            p.capture("rule-local")
            assert saved() == {"research": "local_only"}
            tabs(p, -13)
            p.press("Return")
            tabs(p, 8)
            p.press("Return")
            sleep(0.3)
            p.capture("rule-saved")
            assert saved() == {"code": "quality", "research": "local_only"}
            assert profile.read_text() == '"balanced"'
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "580x940")
            sleep(0.45)
            p.capture("rule-narrow")
            p.press("Escape")
            sleep(0.4)
            p.capture("rule-back")
            idle()
            assert not trace.exists()
            print(
                "Keyboard setup persisted two tasks and left profile, draft and clients alone."
            )
        with desktop(home, log) as p:
            preview(p, draft)
            p.capture("rule-research")
            # Confirm local, then replace the task with Code. No remote probe yet.
            tabs(p, 3)
            p.press("Return")
            sleep(0.35)
            p.capture("rule-confirm")
            p.tap("Code task")
            sleep(0.5)
            p.capture("rule-stop")
            # Repeat the task click. Only Check again can lift the pause.
            p.tap("Code task")
            sleep(0.45)
            idle()
            assert not trace.exists()
            # From the new result heading, tab to "Check again".
            tabs(p, 2)
            p.press("Return")
            p.until(lambda: trace.exists(), "explicit client probe")
            sleep(1)
            p.capture("rule-code")
            idle()
            assert "codex" in trace.read_text().splitlines()
            assert "agy" in trace.read_text().splitlines()
            print(
                "Local-only restart, task correction, fresh explicit check and zero automatic sends passed."
            )
        profile.write_text('"local_only"')
        probes = trace.read_bytes()
        with desktop(home, log) as p:
            preview(p, code)
            p.capture("rule-suspended")
            assert trace.read_bytes() == probes
            tabs(p, 3)
            p.press("Return")
            sleep(0.3)
            p.press("Tab")
            p.press("Return")

            def receipt():
                with sqlite3.connect(db) as connection:
                    return connection.execute(
                        "SELECT COUNT(*) FROM turns WHERE prompt=? AND state='complete'",
                        [code],
                    ).fetchone()[0]

            p.until(
                lambda: receipt() == 1, "single local dispatch under profile veto", 12
            )
            assert trace.read_bytes() == probes and counts(root) == [0] * 3
            print(
                "Local-only profile suppressed a saved Quality rule, including all native client checks."
            )
        with desktop(home, log) as p:
            p.shortcut("l")
            sleep(0.65)
            p.type_text(code)
            tabs(p, -2)
            p.press("Return")
            sleep(0.3)
            tabs(p, 9)
            p.press("Return")
            sleep(0.3)
            assert saved() == {"research": "local_only"}
            assert trace.read_bytes() == probes
            p.capture("rule-clear")
            print("Use profile cleared only the selected task.")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "priorities.log").open("w") as log,
    ):
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
