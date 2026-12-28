"""Isolated GPUI test for conversations attached to individual comparison answers."""

import os
import tempfile
from pathlib import Path
from time import sleep
from unittest.mock import patch

import check_consensus
import check_native
from check_local import call, fixture
from check_local_ui import OUT, desktop, states
from check_scheduler import counts


def check_widths(p):
    first = "Resize columns 1 and 2"

    def first_grip():
        return p.point(p.find(first))[0]

    original = first_grip()
    widths = [p.find(f"Column {letter}.").w for letter in "ABCD"]
    assert max(widths) - min(widths) <= 2, widths
    assert p.ink(p.region(first), 40) > 60, "the grip must be visible"
    p.press("F6")
    p.press("Right")
    p.capture("comparison-keyboard")
    assert abs(first_grip() - original - 32) <= 1
    p.press("Home")
    assert first_grip() == original
    x, y = p.point(p.find(first))
    p.drag(x, y, x + 51, y)
    p.capture("comparison-drag")
    assert abs(first_grip() - original - 51) <= 1
    p.tap("Equal widths")
    assert first_grip() == original
    p.call("swaymsg", "output", "HEADLESS-1", "mode", "830x940")
    sleep(0.4)
    p.capture("comparison-pairs")
    p.call("swaymsg", "output", "HEADLESS-1", "mode", "490x940")
    sleep(0.4)
    p.capture("comparison-stack")
    p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
    sleep(0.4)


def exercise(home, log, server):
    env, path, h = check_consensus.setup(home)
    before = len(server.seen)
    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.tap("Live · Should we release the offline editor on Friday?")
        sleep(0.6)
        p.capture("follow-compare")
        check_widths(p)
        (path.parent / "codex/credits").touch()
        p.tap("Check usage")
        sleep(0.75)
        p.capture("follow-credits")
        assert counts(path.parent) == [1, 1, 1]
        p.tap("Follow up with Claude Code only")
        sleep(0.4)
        p.type_text("Earlier draft")
        p.tap("Review send to Claude Code only")
        sleep(0.3)
        p.tap("Follow up with Claude Code only", role="entry")
        p.shortcut("a")
        p.type_text("What should I document before the pilot?")
        p.tap("Review send to Claude Code only")
        sleep(0.35)
        # Switching to a local draft and back must revoke the remote approval.
        p.shortcut("1", "alt")
        p.type_text("Identify a reason to pause.")
        p.shortcut("3", "alt")
        sleep(0.25)
        p.capture("comparison-drafts")
        p.tap("Review send to Claude Code only")
        sleep(0.45)
        p.capture("follow-confirm")
        assert counts(path.parent) == [1, 1, 1]
        p.tap("Confirm & send to Claude Code only")
        p.until(lambda: states(path) == ["complete"] * 5, "one private Claude reply")
        sleep(0.5)
        p.capture("follow-claude")
        assert counts(path.parent) == [1, 2, 1] and len(server.seen) == before
        p.press("Escape")
        sleep(0.45)
        p.tap("Resume draft with Ollama only")
        sleep(0.4)
        p.tap("Send locally to Ollama only")
        p.until(lambda: states(path) == ["complete"] * 6, "one private local reply")
        sleep(0.4)
        p.capture("follow-local")
        assert counts(path.parent) == [1, 2, 1]
        messages = [
            v["messages"] for url, v in server.seen[before:] if url == "/api/chat"
        ]
        assert len(messages) == 1 and len(messages[0]) == 3
        assert messages[0][1]["content"] == h["turns"][0]["answer"]
        assert messages[0][2]["content"] == "Identify a reason to pause."
        p.press("Escape")
        sleep(0.4)
        p.capture("comparison-private-hidden")

        def private():
            """The part of the first column that private exchanges are shown in."""
            above, below = (
                p.find(name) for name in ("Copy Ollama answer", "Mark Useful rating for Ollama")
            )
            x, y, w, h = p.place(below)
            top = p.place(above)[1] + p.place(above)[3]
            strip = f"{round(x)},{round(top)} 210x{round(y - top)}"
            return round(y - top), p.ink(strip)

        hidden = private()
        p.tap("Show follow-ups")
        sleep(0.3)
        p.capture("comparison-private")
        tall, drawn = private()
        assert tall > hidden[0] + 60 and drawn > hidden[1] + 200, (tall, drawn, hidden)
        p.tap("Hide follow-ups")
        sleep(0.25)
        assert private()[0] == hidden[0]
        assert counts(path.parent) == [1, 2, 1]
    with desktop(home, log) as p:
        p.tap("Live · Should we release the offline editor on Friday?")
        sleep(0.55)
        p.capture("follow-reopened")
        p.tap("Follow-ups · 1 with Claude Code only")
        sleep(0.4)
        p.capture("follow-history")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "570x940")
        sleep(0.45)
        p.capture("follow-narrow")
    saved = call(env, op="history", id=h["id"])[-1]
    assert saved["turns"] == h["turns"] and [t["lane"] for t in saved["followups"]] == [
        2,
        0,
    ]
    assert saved["followups"][0]["prompt"] == "What should I document before the pilot?"
    print(
        "Private Claude and local follow-ups, explicit confirmation and restart passed."
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as tmp, (OUT / "follow.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
