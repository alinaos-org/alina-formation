"""Preview, cancel and save detailed reports on a private virtual display."""

import json
import tempfile
from pathlib import Path
from time import sleep

import check_native
from check_history_ui import tabs
from check_local import fixture
from check_local_ui import OUT, desktop
from check_reports import seed
from verify_review import verify


def exercise(home, log, server):
    _, _, _, files, prompt = seed(home / "profile/DATA", server)
    before = len(server.seen)
    downloads = home / "Downloads"
    dest = downloads / "recovery-plan.json"

    def preview(p):
        p.tap("Preview detailed export")
        sleep(0.65)
        p.capture("report-default")
        assert not list(downloads.glob("*.json"))

    with desktop(home, log) as p:
        p.shortcut("h")
        sleep(0.7)
        p.tap("On restart, chat 1")
        sleep(0.6)
        p.capture("report-open")
        preview(p)
        tabs(p, 2)
        p.press("Return")
        sleep(0.6)
        p.capture("report-markdown")
        p.press("Escape")
        sleep(0.4)
        preview(p)
        tabs(p, 3)
        p.press("Return")
        sleep(0.65)
        tabs(p, 5)
        p.shortcut("a")
        p.type_text("recovery-plan")
        p.capture("report-questions")
        p.press("Return")
        sleep(0.25)
        assert not dest.exists()
        tabs(p, 1)
        p.press("Return")
        p.until(dest.exists, "explicit report save", 8)
        sleep(0.45)
        p.capture("report-saved")
        data = json.loads(dest.read_bytes())
        assert len(data["attempts"]) == 2 and all(
            t["question"] == prompt for t in data["attempts"]
        )
        assert verify(dest, files, {})["matched_file_versions"] == 2
        assert len(list(downloads.glob("*"))) == 1 and len(server.seen) == before
        print(
            "Detailed report preview, Markdown, Escape, question opt-in, explicit save, new filename, two verified source hashes and no new model calls passed."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as tmp, (OUT / "reports.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.shutdown()
            server.server_close()
