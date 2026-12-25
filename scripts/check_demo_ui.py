"""Exercise the exact demo launcher on a private seat with no network access."""

import os
import tempfile
from pathlib import Path
from time import sleep

import check_native
from bench import ROOT, display, process
from check_local_ui import OUT
from check_native import Walkthrough
from check_preferences_ui import preview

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
                lambda: bytes.fromhex("80e0c7") in p.pixels("374,18 243x25"),
                "active demo project",
                20,
            )
            sleep(0.3)
            p.shortcut("p")
            sleep(0.7)
            p.capture("demo-performance")
            assert bytes.fromhex("94bcff") in p.pixels("546,290 285x210")
            p.press("Escape")
            sleep(0.45)
            preview(p, "Implement an iterator in Rust.")
            p.capture("demo-route")
            assert bytes.fromhex("80e0c7") in p.pixels("250,460 540x170")
            p.call("swaymsg", "kill")
            assert proc.wait(timeout=7) == 0
        assert not list(Path(tmp).rglob("chats.sqlite3")), os.listdir(tmp)
        print(
            "Demo launcher displayed performance and a simulated route. Closing removed the temporary project."
        )
