"""Drive the local one-at-a-time setting on the packaged private Wayland seat."""

import sqlite3
import tempfile
from pathlib import Path
from time import sleep

import check_native
from check_local import fixture
from check_local_ui import OUT, desktop, states
from check_serial import requests


def exercise(home, log, server):
    path = home / "profile/DATA/formation/chats.sqlite3"
    server.multi = True
    server.kind = "hold_first"

    def phases():
        with sqlite3.connect(path) as db:
            return [
                r[0] for r in db.execute("SELECT phase FROM local_outbox ORDER BY turn")
            ]

    with desktop(home, log) as p:
        p.tap("Compare two")
        sleep(0.55)
        p.tap("example:latest")
        p.tap("other:latest")
        p.shortcut("e")
        p.type_text("Draft a release checklist for a small desktop application.")
        p.capture("serial-selected")
        p.shortcut("u")
        p.press("Return")
        sleep(0.55)
        p.capture("serial-preview")
        assert not requests(server)
        p.shortcut("Return")
        p.until(
            lambda: phases() == ["started", "queued"] and len(requests(server)) == 1,
            "B held for local slot",
            8,
        )
        sleep(0.55)
        p.capture("serial-running")
        server.release.set()
        p.until(lambda: states(path) == ["complete", "complete"], "A then B", 10)
        sleep(0.45)
        p.capture("serial-completed")
        assert len(requests(server)) == 2
        server.release.clear()
        p.type_text("Explain the ordering of those checks.")
        p.press("Return")
        p.until(
            lambda: (
                phases()[-2:] == ["started", "queued"] and len(requests(server)) == 3
            ),
            "B held in second round",
            8,
        )
        sleep(0.4)
        p.tap("Cancel queued B")
        p.until(
            lambda: phases()[-2:] == ["started", "unsent"],
            "cancel only the queued lane",
            5,
        )
        server.release.set()
        p.until(
            lambda: states(path) == ["complete"] * 3 + ["interrupted"],
            "independent completion",
            8,
        )
        sleep(0.6)
        p.capture("serial-cancelled")
        assert len(requests(server)) == 3
        p.shortcut("e")
        server.kind = "normal"
        p.type_text("Check both at the same time.")
        p.press("Return")
        p.until(lambda: phases()[-2:] == ["complete"] * 2, "parallel mode", 10)
        with sqlite3.connect(path) as db:
            metrics = db.execute(
                "SELECT serial,wait_ms FROM turn_metrics ORDER BY turn"
            ).fetchall()
            assert [m[0] for m in metrics] == [1, 1, 1, 1, 0, 0]
            assert metrics[1][1] >= 400 and metrics[3][1] is None
        assert len(requests(server)) == 5
        print(
            "Ctrl+E, preview binding, active and queued labels, cancel only B, completion of A and switch back to parallel passed."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as tmp, (OUT / "serial.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
