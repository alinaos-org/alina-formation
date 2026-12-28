"""Only the disposable synthetic lab is modified. Drive consent with the keyboard."""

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
from check_scheduler import counts
from score_demo import seed


def exercise(home, log, server):
    env, path = seed(home)

    def saved():
        with sqlite3.connect(path) as db:
            return db.execute(
                "SELECT count(preference),(SELECT count(*) FROM threads) FROM turn_metrics"
            ).fetchone()

    def open_preview(p):
        p.shortcut("p")
        sleep(0.65)
        tabs(p, -2)
        p.press("Return")
        sleep(0.65)
        p.capture("cleanup-preview")

    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        open_preview(p)
        tabs(p, 6)
        p.type_text("CLEAR 150")
        p.capture("cleanup-armed")
        assert p.shows("Clear ratings", role="button")
        p.press("Return")
        sleep(0.35)
        assert saved() == (150, 48)
        p.press("Escape")
        sleep(0.4)
        assert saved() == (150, 48)
        open_preview(p)
        tabs(p, 6)
        p.type_text("CLEAR 150")
        with sqlite3.connect(path) as db:
            db.execute("UPDATE turn_metrics SET revision=revision+1 WHERE turn=190")
        tabs(p, 1)
        p.press("Return")
        sleep(0.7)
        p.capture("cleanup-stale")
        assert saved() == (150, 48)
        assert not p.shows("Clear ratings", role="button")
        p.press("Escape")
        sleep(0.4)
        open_preview(p)
        tabs(p, 6)
        p.type_text("CLEAR 150")
        tabs(p, 1)
        p.press("Return")
        p.until(lambda: saved() == (0, 48), "explicit feedback clearing", 8)
        sleep(0.6)
        p.capture("cleanup-cleared")
        p.shortcut("p")
        sleep(0.65)
        p.capture("cleanup-scores")
        assert counts(path.parent) == [0, 0, 0] and not server.seen
        print(
            "Keyboard preview, no implicit submission, cancel, stale rejection and deliberate clearing preserved all 48 chats."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as tmp, (OUT / "cleanup.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.shutdown()
            server.server_close()
