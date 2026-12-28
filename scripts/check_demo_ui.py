"""Exercise the exact demo launcher on a private seat with no network access."""

import os
import tempfile
from pathlib import Path
from time import sleep

import check_native
from accessible import display
from bench import ROOT, process
from check_local_ui import OUT
from check_native import Walkthrough
from check_preferences_ui import preview
from check_scores_ui import score_bar

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "demo-launch.log").open("w") as log,
        display(log) as env,
        process(["formation-test-pointer"], env, log),
    ):
        launch = [str(ROOT / "scripts/score_demo.sh")]
        with process(launch, dict(env, HOME=tmp, TMPDIR=tmp), log) as proc:
            p = Walkthrough(env, "gpui", proc)
            p.until(
                lambda: p.shows("Live compare") and p.shows("Demo ·"),
                "active demo project",
                20,
            )
            sleep(0.3)
            p.shortcut("p")
            sleep(0.7)
            p.capture("demo-performance")
            assert score_bar(p, "Codex codex-example")
            p.press("Escape")
            sleep(0.45)
            preview(p, "Implement an iterator in Rust.")
            p.capture("demo-route")
            assert any(e.role == "panel" and e.name.startswith("Code task. ") for e in p.elements())
            p.call("swaymsg", "kill")
            assert proc.wait(timeout=7) == 0
        assert not list(Path(tmp).rglob("chats.sqlite3")), os.listdir(tmp)
        print(
            "Demo launcher displayed performance and a simulated route. Closing removed the temporary project."
        )
