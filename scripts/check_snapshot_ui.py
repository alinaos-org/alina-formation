"""Review a text span and retry locally on an isolated virtual Wayland seat."""

import sqlite3
import tempfile
from pathlib import Path
from time import sleep

import check_native
from check_local import fixture
from check_local_ui import OUT, desktop, states


def exercise(home, log, server):
    database = home / "profile/DATA/formation/chats.sqlite3"
    source = home / "notes.txt"
    source.write_text("omitted start\nselected note\nomitted end")
    with desktop(home, log) as p:
        p.shortcut("r")
        sleep(0.45)
        p.tap("example:latest")
        p.type_text("Summarize")
        before = len(server.seen)
        p.shortcut("u")
        p.type_text(str(source) + "#L2")
        p.press("Return")
        sleep(0.45)
        p.capture("text-preview")
        assert len(server.seen) == before
        p.shortcut("Return")
        p.until(lambda: states(database) == ["complete"], "confirmed text")
        sleep(0.4)
        p.capture("text-result")
        source.unlink()
        p.tap("Retry in branch")
        sleep(0.5)
        p.capture("text-retry")
        assert states(database) == ["complete"] * 2
        chats = [body for path, body in server.seen if path == "/api/chat"]
        assert len(chats) == 2 and chats[0] == chats[1]
        assert chats[0]["messages"] == [
            {"role": "user", "content": "Summarize\n\nSelected text\nselected note\n"}
        ]
        with sqlite3.connect(database) as db:
            assert db.execute("SELECT parent FROM threads ORDER BY id").fetchall() == [
                (None,),
                (1,),
            ]
    print(
        "Native span preview, confirmed send, immutable local retry and retained parent passed."
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as tmp, (OUT / "snapshot.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.shutdown()
