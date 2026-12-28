"""Edit decision details with keyboard focus, then inspect the exact export."""

import json
import sqlite3
import tempfile
from pathlib import Path
from time import sleep

import check_native
from check_history_ui import tabs
from check_local import fixture
from check_local_ui import OUT, desktop
from check_reports import seed

FIELDS = {
    "rationale": "A client may still be processing a request.",
    "alternatives": "Retry immediately or check the client first.",
    "open_questions": "Did the second client receive the request?",
    "acceptance_evidence": "Restart preserved both receipts.",
}


def exercise(home, log, server):
    root = home / "profile/DATA"
    _, _, _, _, prompt = seed(root, server)
    before = len(server.seen)

    def saved():
        with sqlite3.connect(root / "formation/chats.sqlite3") as db:
            raw = db.execute("SELECT decision_details FROM decisions").fetchone()[0]
            return json.loads(raw) if raw else None

    def open_decision(p):
        p.shortcut("h")
        sleep(0.75)
        p.tap("On restart, chat 1")
        sleep(0.65)

    with desktop(home, log) as p:
        open_decision(p)
        p.tap("Edit")
        sleep(0.55)
        tabs(p, 2)
        p.capture("detail-toggle")
        p.press("Return")
        sleep(0.45)
        p.capture("detail-open")
        for i, value in enumerate(FIELDS.values()):
            if i:
                p.press("Tab")
            p.type_text(value)
            sleep(0.22)
        p.capture("detail-edited")
        assert saved() is None
        p.call("swaymsg", "output HEADLESS-1 mode 560x760")
        sleep(0.65)
        p.capture("detail-narrow")
        # The last field keeps focus inside the window, with a border to show it.
        assert p.marked("Acceptance evidence", "Open questions")
        p.call("swaymsg", "output HEADLESS-1 mode 1440x960")
        sleep(0.65)
        p.shortcut("s")
        p.until(lambda: saved() == FIELDS, "exactly four saved fields", 8)
        sleep(0.65)
        p.capture("detail-saved")
    with desktop(home, log) as p:
        open_decision(p)
        p.capture("detail-reopen")
        assert saved() == FIELDS
        # Low enough that the page has to scroll in any layout.
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x560")
        sleep(0.5)
        heading = p.find("Use in Develop")
        region = p.region("Use in Develop")
        top = p.pixels(region)
        p.press("End")
        sleep(0.5)
        assert p.find("Use in Develop").y < heading.y and p.pixels(region) != top
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.5)
        p.tap("Preview detailed export")
        sleep(0.6)
        p.capture("detail-preview")
        tabs(p, 4)
        p.press("Return")
        sleep(0.75)
        p.capture("detail-included")
        tabs(p, 6)
        p.shortcut("a")
        p.type_text("decision-details")
        tabs(p, 1)
        p.press("Return")
        dest = home / "Downloads/decision-details.json"
        p.until(dest.exists, "opted-in decision notes", 8)
        text = dest.read_text()
        assert json.loads(text)["decision_details"] == FIELDS and prompt not in text
        assert len(server.seen) == before
        print(
            "Keyboard entry, focused field after resize, save, reopen, separate details opt-in and omitted question passed."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as tmp, (OUT / "details.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.shutdown()
            server.server_close()
