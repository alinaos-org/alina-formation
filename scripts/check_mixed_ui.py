"""Live pointer traversal on mixed-DPI, isolated Sway outputs with synthetic data."""

import json
import os
import subprocess
import tempfile
from pathlib import Path
from time import sleep
from unittest.mock import patch

from check_local import fixture
from check_local_ui import OUT, desktop
from check_scheduler import counts
from score_demo import seed


def exercise(home, log, server):
    env, path = seed(home)
    mode = path.parent / "route-mode-v1.json"
    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        primary = "HEADLESS-1"
        secondary = "HEADLESS-2"

        def move(name):
            p.call("swaymsg", "move container to output " + name)
            p.call("swaymsg", "focus output " + name)
            sleep(0.75)

        def save(name, output=secondary):
            p.call(
                "grim",
                "-s",
                "1",
                "-o",
                output,
                "-c",
                str(OUT / ("mixed-" + name + ".png")),
            )

        def expect(value):
            p.until(
                lambda: mode.exists() and mode.read_text() == f'"{value}"',
                value + " setting",
                5,
            )
            assert counts(path.parent) == [0] * 3
            assert not [v for url, v in server.seen if url == "/api/chat"]

        # Pin BOTH locations. Sway can move an automatically positioned
        # primary to the right of an explicitly placed secondary.
        p.call("swaymsg", "output HEADLESS-1 pos 0 0")
        p.call("swaymsg", "create_output")
        p.call("swaymsg", "output HEADLESS-2 mode 1920x1200 scale 1.5 pos 1440 0")
        move(secondary)
        layout = {
            o["name"]: o["rect"]
            for o in json.loads(
                subprocess.check_output(
                    ["swaymsg", "-t", "get_outputs", "-r"], env=p.env
                )
            )
        }
        assert layout == {
            primary: {"x": 0, "y": 0, "width": 1440, "height": 960},
            secondary: {"x": 1440, "y": 0, "width": 1280, "height": 800},
        }, layout
        offset = layout[secondary]["x"]
        p.shortcut("p")
        sleep(0.65)
        p.click(offset + 475, 242)
        save("code")
        # Move off the button so the chosen state replaces hover.
        p.cursor("set", str(offset + 725), "200")
        p.until(
            lambda: (
                p.pixels(f"{offset + 450},230 50x22").count(bytes.fromhex("203631"))
                > 350
            ),
            "selected Code filter",
        )
        p.shortcut("l")
        sleep(0.6)
        p.type_text("Implement a Rust iterator that groups consecutive duplicates.")
        p.click(offset + 718, 90)
        sleep(1.15)
        save("scaled")
        p.click(offset + 355, 414)
        save("quality")
        expect("quality")
        move(primary)
        p.click(layout[primary]["x"] + 455, 414)
        save("fast", primary)
        expect("speed")
        p.click(430, 594)

        # The Speed recommendation is local. Both subscription allowance
        # bars remain visible after a successful read-only recheck.
        def bars_visible():
            region = p.pixels("1280,505 130x115")
            return all(
                region.count(bytes.fromhex(c)) > 210 for c in ("94bcff", "c6acff")
            )

        p.until(bars_visible, "both subscription indicators after the move", 8)
        save("recheck", primary)
        expect("speed")
        move(secondary)
        p.click(offset + 705, 414)
        save("allowance")
        expect("allowance")
        print(
            "Mixed-scale clicks on both outputs selected Quality, Speed and Most allowance with zero dispatches."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp, (OUT / "mixed.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.shutdown()
            server.server_close()
