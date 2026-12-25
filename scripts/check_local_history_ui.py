"""Check the local-only advice panel with two synthetic local models on a private display."""

import os
import sqlite3
import tempfile
from pathlib import Path
from time import sleep
from unittest.mock import patch

import check_native
from check_history_ui import tabs
from check_local import SECOND, fixture
from check_local_history import seed, setup
from check_local_ui import OUT, desktop
from check_preferences_ui import preview


def exercise(home, log, server):
    env, path = setup(home, server)
    seed(env, path, [False, True] * 6)
    (path.parent / "route-mode-v1.json").write_text('"local_only"')
    draft = "Implement a Rust adapter for a document index."

    def saved():
        with sqlite3.connect(path) as db:
            return db.execute(
                "SELECT h.model,t.state FROM turns t JOIN threads h ON h.id=t.thread WHERE prompt=?",
                [draft],
            ).fetchall()

    def chats():
        return [b["model"] for url, b in server.seen if url == "/api/chat"]

    server.seen.clear()
    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        preview(p, draft)
        p.capture("local-advice")
        assert not saved() and not chats()
        tabs(p, 3)
        p.press("Return")
        sleep(0.4)
        # The extra send control is now present. Switch deliberately after confirming.
        tabs(p, 4)
        p.capture("local-choice")
        p.press("Return")
        sleep(1)
        p.capture("local-changed")
        assert not saved() and not chats()
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "570x940")
        sleep(0.6)
        p.capture("local-narrow")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.6)
        tabs(p, 3)
        p.press("Return")
        sleep(0.35)
        assert not saved() and not chats()
        p.capture("local-reconfirm")
        tabs(p, 1)
        p.press("Return")
        p.until(
            lambda: saved() == [(SECOND["name"], "complete")],
            "rechecked local-only send",
            12,
        )
        assert chats() == [SECOND["name"]] and not (home / "unexpected").exists()
        print(
            "Local quality and speed hints, changed selection, recheck, fresh confirmation and one synthetic local response passed. No native client probed."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "local-history.log").open("w") as log,
    ):
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.shutdown()
            server.server_close()
