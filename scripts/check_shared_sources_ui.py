"""Verify paired local review and scoped removal using a private Wayland seat."""

import sqlite3
import tempfile
from pathlib import Path
from time import sleep

import check_native
from check_history_ui import tabs
from check_local import fixture
from check_local_ui import OUT, desktop, states


def exercise(home, log, server):
    path = home / "profile/DATA/formation/chats.sqlite3"
    a = home / "release.txt"
    b = home / "minutes.txt"
    a.write_text("omit\nTest offline recovery.\nSkip sign-in.")
    b.write_text("omit\nUse a temporary profile.\nomit")
    server.multi = True

    def preview(p):
        p.shortcut("u")
        p.type_text(str(a) + "#L2-3")
        p.shortcut("Return", "shift")
        p.type_text(str(b) + "#L2")
        p.press("Return")
        sleep(0.6)

    with desktop(home, log) as p:
        p.click(590, 235)
        sleep(0.55)
        p.click(485, 322)
        p.click(485, 378)
        p.type_text("Draft the test plan.")
        before = len(server.seen)
        preview(p)
        p.capture("paired-preview")
        assert len(server.seen) == before
        p.press("Escape")
        sleep(0.3)
        assert not states(path)
        preview(p)
        b.write_text(b.read_text() + " revised")
        p.shortcut("Return")
        sleep(0.6)
        p.capture("paired-stale")
        assert not states(path) and len(server.seen) == before
        preview(p)
        p.shortcut("Return")
        p.until(
            lambda: states(path) == ["complete", "complete"],
            "shared text in both columns",
            10,
        )
        sleep(0.6)
        p.capture("sources-linked")
        sent = [body for name, body in server.seen if name == "/api/chat"]
        assert len(sent) == 2 and all(
            r["messages"]
            == [
                {
                    "role": "user",
                    "content": "Draft the test plan.\n\nSelected text 1\nTest offline recovery.\nSkip sign-in.\n\nSelected text 2\nUse a temporary profile.\n",
                }
            ]
            for r in sent
        )
        with sqlite3.connect(path) as db:
            assert db.execute("SELECT count(*) FROM source_spans").fetchone() == (4,)
        before = len(server.seen)
        # The page may already be following the bottom of a completed pair.
        # Locate the first Review removal label in this fixture's action
        # column instead of assuming a particular amount of prior scrolling.
        strip = p.pixels("1260,610 115x196")[::3]
        rows = [
            i
            for i in range(196)
            if sum(v > 120 for v in strip[115 * i : 115 * (i + 1)]) >= 4
        ]
        assert len(rows) >= 7, "No linked-file action on screen"
        first = [i for i in rows if i < rows[0] + 16]
        assert len(first) >= 7
        p.click(1312, 610 + first[len(first) // 2])
        sleep(0.6)
        p.capture("source-revoke")
        tabs(p, 2)
        p.type_text("DELETE 1")
        p.capture("source-armed")
        assert len(states(path)) == 2
        tabs(p, 1)
        p.press("Return")
        p.until(lambda: not states(path), "confirmed file history removal", 6)
        assert a.exists() and b.exists() and len(server.seen) == before
        print(
            "Paired preview, cancel, edited file denial, exact approved request JSON, scoped confirmation and preserved originals passed."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "shared-sources.log").open("w") as log,
    ):
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.shutdown()
            server.server_close()
