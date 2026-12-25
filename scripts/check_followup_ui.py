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
    # Each splitter has a 3-pixel grey grip. Measure it on the 1440x960 seat.
    def first_grip():
        line = p.pixels("485,360 150x1")
        return 485 + line.index(bytes.fromhex("596775")) // 3 + 1

    original = first_grip()
    assert abs(original - 541) <= 1
    p.press("F6")
    p.press("Right")
    p.capture("comparison-keyboard")
    assert abs(first_grip() - original - 32) <= 1
    p.press("Home")
    assert first_grip() == original
    p.call("formation-test-pointer", "resize")
    p.capture("comparison-drag")
    assert abs(first_grip() - original - 51) <= 1
    p.click(1360, 253)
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
        p.click(103, 515)
        sleep(0.6)
        p.capture("follow-compare")
        check_widths(p)
        (path.parent / "codex/credits").touch()
        p.click(1235, 161)
        sleep(0.75)
        p.capture("follow-credits")
        assert counts(path.parent) == [1, 1, 1]
        p.click(970, 729)
        sleep(0.4)
        p.type_text("Earlier draft")
        p.click(1362, 925)
        sleep(0.3)
        p.click(470, 837)
        p.shortcut("a")
        p.type_text("What should I document before the pilot?")
        p.click(1362, 925)
        sleep(0.35)
        # Switching to a local draft and back must revoke the remote approval.
        p.shortcut("1", "alt")
        p.type_text("Identify a reason to pause.")
        p.shortcut("3", "alt")
        sleep(0.25)
        p.capture("comparison-drafts")
        p.click(1362, 925)
        sleep(0.45)
        p.capture("follow-confirm")
        assert counts(path.parent) == [1, 1, 1]
        p.click(1362, 925)
        p.until(lambda: states(path) == ["complete"] * 5, "one private Claude reply")
        sleep(0.5)
        p.capture("follow-claude")
        assert counts(path.parent) == [1, 2, 1] and len(server.seen) == before
        p.press("Escape")
        sleep(0.45)
        p.click(390, 729)
        sleep(0.4)
        p.click(1362, 925)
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
        region = "270,713 210x32"
        hidden = p.pixels(region)
        p.click(1050, 254)
        sleep(0.3)
        p.capture("comparison-private")
        assert p.pixels(region) != hidden
        p.click(1050, 254)
        sleep(0.25)
        assert p.pixels(region) == hidden
        assert counts(path.parent) == [1, 2, 1]
    with desktop(home, log) as p:
        p.click(103, 515)
        sleep(0.55)
        p.capture("follow-reopened")
        p.click(970, 729)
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
