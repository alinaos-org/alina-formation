"""Exercise the packaged subscription panel on an isolated Wayland display."""

import os
import tempfile
from pathlib import Path
from time import sleep
from unittest.mock import patch

import check_live
import check_native
from check_local import fixture
from check_local_ui import OUT, desktop, live_controls
from check_scheduler import policy


def walkthrough(home, log, server):
    env = check_live.setup(home, home / "profile/DATA")
    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.shortcut("l")
        sleep(0.4)
        p.type_text("Preserve this question")
        p.capture("schedule-ask")
        p.tap("Subscriptions")
        sleep(0.35)
        p.capture("schedule-controls")
        p.tap("Check all three")
        sleep(0.6)
        for field, cap in enumerate(["3", "0", "7"]):
            p.tap("No local cap", nth=field)
            p.type_text(cap)
        p.tap("1")
        p.tap("0", role="entry")
        p.shortcut("a")
        p.type_text("10")
        p.tap("Save controls")
        sleep(0.5)
        p.capture("schedule-saved")
        saved = policy(env)
        assert saved["settings"] == {
            "parallel": 1,
            "daily": [3, 0, 7],
            "reserve_pct": 10,
        }, saved
        assert saved["starts"] == [0, 0, 0]
        assert not [body for path, body in server.seen if path == "/api/chat"]
        p.tap("Back to question")
        p.capture("schedule-return")
        confirm, ready = live_controls(p)
        confirm()
        p.until(ready, "enabled Ask after returning from subscriptions")
        p.tap("Ask 4 models")
        p.until(
            lambda: bool([body for path, body in server.seen if path == "/api/chat"]),
            "preserved prompt",
        )
        sleep(1.8)
        p.capture("schedule-result")
        assert [
            body["messages"][-1]["content"]
            for path, body in server.seen
            if path == "/api/chat"
        ] == ["Preserve this question"]
        assert policy(env)["starts"] == [1, 0, 1]
    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.shortcut("l")
        sleep(0.4)
        p.tap("Subscriptions")
        sleep(0.35)
        p.capture("schedule-reopened")
        assert policy(env)["settings"] == saved["settings"]
    print(
        "Native plan controls, usage-only checks, persistent limits, draft retention and selective denial passed."
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as tmp, (OUT / "schedule.log").open("w") as log:
        server = fixture()
        try:
            walkthrough(Path(tmp), log, server)
        finally:
            server.shutdown()
