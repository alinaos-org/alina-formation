"""Packaged routing through a private Wayland seat and synthetic clients only."""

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


def exercise(home, log, server):
    env = check_live.setup(home, home / "profile/DATA")
    root = home / "profile/DATA/formation"
    draft = "Research options for offline collaboration."
    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.shortcut("l")
        sleep(0.5)
        p.type_text(draft)
        p.tap("Auto route. Check selected candidates")
        sleep(0.8)
        p.capture("route-preview")
        p.tap("Confirm included usage and paid extras off for Ollama and Gemini")
        sleep(0.25)
        p.capture("route-confirm")
        send = p.point(p.find("Ask Ollama + Gemini", role="button"))
        # A second click in place must revoke confirmation, never send.
        p.tap("Unconfirm included usage and paid extras off for Ollama and Gemini")
        sleep(0.25)
        assert counts(root) == [0] * 3
        assert not p.shows("Ask Ollama", role="button")
        p.tap("Confirm included usage and paid extras off for Ollama and Gemini")
        sleep(0.25)
        # Changing modes while confirmed must revoke the route and drop Send.
        p.tap("Auto route. Most allowance")
        sleep(0.35)
        assert (root / "route-mode-v1.json").read_text() == '"allowance"'
        assert not p.shows("Ask Ollama", role="button")
        p.click(*send)
        sleep(0.3)
        assert counts(root) == [0] * 3
        assert not [v for url, v in server.seen if url == "/api/chat"]
        p.tap("Auto route. Balanced")
        assert (root / "route-mode-v1.json").read_text() == '"balanced"'
        p.tap("Detect task again")
        sleep(0.85)
        p.tap("Confirm included usage and paid extras off for Ollama and Gemini")
        sleep(0.25)
        assert p.shows("Ask Ollama + Gemini", role="button")
        p.tap("Ask the selected models one question", role="entry")
        p.type_text("x")
        p.shortcut("z")
        sleep(0.3)
        p.capture("route-stale")
        assert not p.shows("Ask Ollama", role="button")
        p.tap("Code task")
        sleep(0.75)
        p.capture("route-code")
        p.tap("Confirm included usage and paid extras off for Ollama and Codex")
        sleep(0.2)
        assert counts(root) == [0] * 3
        assert not [v for url, v in server.seen if url == "/api/chat"]
        p.tap("Ask Ollama + Codex")
        p.until(
            lambda: states(root / "chats.sqlite3") == ["complete"] * 2,
            "one local and one Codex reply",
        )
        sleep(0.45)
        p.capture("route-result")
        assert counts(root) == [1, 0, 0]
        requests = [v for url, v in server.seen if url == "/api/chat"]
        assert len(requests) == 1 and requests[0]["messages"][-1]["content"] == draft
        print(
            "Automatic preview, invalidation on mode change, edit and undo, task override and confirmed two-model comparison passed."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as tmp, (OUT / "route.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
