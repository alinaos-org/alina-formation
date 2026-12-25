"""Check preference changes, restart and a local-only send on a private Wayland seat."""

import json
import os
import tempfile
from pathlib import Path
from time import sleep
from unittest.mock import patch

import check_live
import check_native
from check_local import fixture
from check_local_ui import OUT, desktop, states
from check_scheduler import counts


def preview(p, draft):
    p.shortcut("l")
    sleep(0.65)
    p.type_text(draft)
    p.shortcut("Tab", "shift")
    p.press("Return")
    sleep(1)


def exercise(home, log, server):
    env = check_live.setup(home, home / "profile/DATA")
    root = home / "profile/DATA/formation"
    preference = root / "route-mode-v1.json"
    draft = "Research options for offline collaboration."
    with patch.dict(os.environ, PATH=env["PATH"]):
        with desktop(home, log) as p:
            preview(p, draft)
            p.capture("mode-start")
            # Focus starts on the recommendation, just after the six mode controls.
            for _ in range(3):
                p.shortcut("Tab", "shift")
            for mode in ["task_first", "allowance", "local_only"]:
                p.press("Return")
                sleep(0.4)
                p.capture("mode-" + mode)
                assert json.loads(preference.read_text()) == mode
                p.press("Tab")
            assert counts(root) == [0, 0, 0]
            assert not [v for url, v in server.seen if url == "/api/chat"]

        # Record even read-only probes. Any call to a subscription client is a failure.
        for name in ("codex", "claude", "agy"):
            (home / name).write_text(
                "#!/usr/bin/env python3\nfrom pathlib import Path\nPath(__file__).with_name('unexpected-client').touch()\nraise SystemExit(1)\n"
            )
        with desktop(home, log) as p:
            preview(p, draft)
            p.capture("mode-reopened")
            for _ in range(3):
                p.press("Tab")
            p.press("Return")
            sleep(0.35)
            p.capture("mode-confirmed")
            p.press("Tab")
            p.press("Return")
            p.until(
                lambda: states(root / "chats.sqlite3") == ["complete"],
                "local route",
                12,
            )
            sleep(0.6)
            p.capture("mode-chat")
            assert counts(root) == [0, 0, 0]
            assert not (home / "unexpected-client").exists()
            requests = [v for url, v in server.seen if url == "/api/chat"]
            assert (
                len(requests) == 1 and requests[0]["messages"][-1]["content"] == draft
            )
            print(
                "Keyboard preferences, restart and one local chat without subscription probes passed."
            )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "preferences.log").open("w") as log,
    ):
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
