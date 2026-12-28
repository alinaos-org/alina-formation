"""Change how Formation looks, and find the way around it, on a private display.

A choice shows at once, is kept in a file an owner can edit, and is there after
a restart. Every main page is reached by key and by name. Nothing is started.
Pass a package root to check a build other than ./result.
"""

import json
import sys
import tempfile
from pathlib import Path
from time import sleep

import check_native
from accessible import display
from bench import ROOT, host_env, process
from check_native import Walkthrough

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
OUT = ROOT / "target/look-check"
CHANGE = "Improve a project. Describe a change"
MINE = {
    "name": "Harbour night", "dark": True,
    "bg": "#101418", "rail": "#0b0e11", "ink": "#e6ebf0", "accent": "#6cb6ff",
    "good": "#7bd88f", "warn": "#e5c07b", "bad": "#f07178", "info": "#82aaff",
    "violet": "#c792ea", "warm": "#f78c6c",
}


def run():
    OUT.mkdir(parents=True, exist_ok=True)
    with (
        tempfile.TemporaryDirectory(prefix="formation-look-") as home,
        (OUT / "session.log").open("w") as log,
        display(log) as seat,
        process(["formation-test-pointer"], seat, log),
    ):
        env = dict(host_env(seat, "gpui", Path(home) / "profile"), HOME=home)
        folder = Path(env["XDG_CONFIG_HOME"]) / "formation"
        kept = folder / "appearance.json"
        (folder / "themes").mkdir(parents=True)
        (folder / "themes/harbour.json").write_text(json.dumps(MINE))
        (folder / "themes/broken.json").write_text('{"name": "Broken"')

        def opened(*args):
            return process([PACKAGE / "bin/formation-desktop", *args], env, log)

        with opened() as proc:
            p = Walkthrough(env, "gpui", proc)

            def said(name):
                try:
                    p.until(lambda: p.shows(name), name)
                except RuntimeError as error:
                    p.capture("look-failed")
                    seen = [e.name[:60] for e in p.elements() if e.name]
                    raise RuntimeError(f"{error}. The window said: {seen[:60]}") from None

            def shot(name):
                sleep(0.5)
                assert proc.poll() is None
                p.capture("look-" + name)

            def paper():
                """The background of the page, in a corner nothing is drawn in."""
                return p.pixels("1400,900 1x1")

            def until(name, group, value):
                p.tap(name)
                p.until(lambda: p.shows(name + ", selected"), name)
                assert json.loads(kept.read_text())[group] == value, (name, kept.read_text())

            # Every main page is one key away. Escape leads back to Home.
            said(CHANGE)
            p.until(p.focused, "the window to take keys")
            assert not kept.exists(), "opening the window wrote a choice"
            p.shortcut("2")
            said("Formation development runs")
            p.press("Escape")
            said(CHANGE)

            # The list of places finds a page by part of its name.
            p.press("F1")
            said("Go to")
            shot("places")
            p.type_text("appear")
            p.press("Return")
            said("Mode: System, selected")
            shot("page")

            # Choices show at once and are kept.
            until("Mode: Dark", "mode", "dark")
            until("Dark theme: Mint", "dark", "mint")
            mint = paper()
            until("Dark theme: Harbour night", "dark", "my-harbour")
            assert paper() == bytes.fromhex(MINE["bg"][1:]) != mint, paper()
            assert not p.shows("Dark theme: Broken"), "a damaged theme was offered"
            until("Light theme: Paper", "light", "paper")
            until("Mode: Light", "mode", "light")
            assert min(paper()) > 200, paper()
            until("Text size: 150%", "text", 150)
            shot("large")

            # The words typed on Home reach the runs page. Nothing starts.
            p.shortcut("1")
            said(CHANGE)
            p.type_text("Keep the last twenty results")
            p.press("Return")
            said("Formation development runs")
            p.press("Escape")

            # The sidebar folds to icons that keep their names.
            p.tap("Toggle sidebar")
            said("Local chats")
            p.tap("Local chats")
            said("Check installed models")
            shot("rail")

        # A restart keeps them. A file changed by hand counts too, by name.
        with opened("--appearance") as proc:
            p = Walkthrough(env, "gpui", proc)
            p.until(lambda: p.shows("Text size: 150%, selected"), "the kept size")
        kept.write_text('{"mode": "dark", "dark": "Catppuccin Mocha", "accent": "No such accent"}')
        with opened("--appearance") as proc:
            p = Walkthrough(env, "gpui", proc)
            p.until(lambda: p.shows("Dark theme: Catppuccin Mocha, selected"), "the theme named by hand")
            assert p.shows("Text size: 100%, selected")
            sleep(0.5)
            p.capture("look-by-hand")
    print("Appearance choices showed at once, were kept in a file, survived a restart and could be made by hand. Every page was reached by key and by name.")


if __name__ == "__main__":
    check_native.OUT = OUT
    run()
