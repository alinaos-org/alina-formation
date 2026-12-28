"""Read the handoff, keyboard controls and warnings on a private accessibility bus."""

import json
import sqlite3
from contextlib import closing
from pathlib import Path
from time import sleep, time

from accessible import display
from accessible import display
from bench import HOSTS, host_env, process
from check_accessibility import TOOLS, accessibility_bus, inspect, isolated
from check_native import Walkthrough


def example_reading(env):
    # Exercise the accessible account warning without running any account
    # client. Only the private profile created by isolated() is eligible.
    path = Path(env["XDG_DATA_HOME"]) / "formation/mac-lab.sqlite3"
    assert path.resolve().is_relative_to((Path.home() / "profile/DATA").resolve())
    with closing(sqlite3.connect(f"file:{path}?mode=rw", uri=True)) as db, db:
        (raw,) = db.execute("SELECT doc FROM trials").fetchone()
        trial = json.loads(raw)
        assert trial["phase"] == "prepared" and trial["check"] is None
        trial["check"] = {
            "state": "unlimited",
            "at": int(time()),
            "plan": "Premium",
            "remaining_percent": 75,
            "reset_at": int(time()) + 7200,
            "extras": {
                "paid_use": False,
                "mode": "unlimited",
                "credit_balance": None,
                "auto_top_up": None,
                "on_demand": None,
            },
        }
        db.execute("UPDATE trials SET doc=?", (json.dumps(trial),))


def run():
    addr, bus = accessibility_bus()
    output = Path.home() / "orca.log"
    with (
        (Path.home() / "seat.log").open("w") as log,
        display(log) as seat,
        process(
            [TOOLS / "libexec/at-spi2-registryd"],
            dict(seat, AT_SPI_BUS_ADDRESS=addr),
            log,
        ),
        process(["formation-test-pointer"], seat, log),
    ):
        env = host_env(seat, "gpui", Path.home() / "profile")
        with process([TOOLS / "bin/orca", "--debug-file", output], env, log) as reader:
            sleep(2)
            with process([*HOSTS["gpui"], "--assistants"], env, log) as proc:
                p = Walkthrough(env, "gpui", proc)

                def focused(prefix, *parts):
                    def valid():
                        sleep(0.08)
                        return any(
                            active
                            and name.startswith(prefix)
                            and all(x in name for x in parts)
                            for name, active in inspect(bus)
                        )

                    p.until(valid, "accessible focus on " + prefix, 8)

                def heard(since, part):
                    def valid():
                        sleep(0.1)
                        # Orca indents continuation lines of a single
                        # utterance. Ignore diagnostic and AT-SPI events.
                        speaking = False
                        for line in output.read_bytes()[since:].splitlines():
                            if not line.startswith(b" "):
                                speaking = b" - SPEECH OUTPUT: " in line
                            if speaking and part.encode() in line:
                                return True
                        return False

                    p.until(valid, "Orca speech for " + part, 7)

                p.until(
                    lambda: p.shows("Meta Muse · Meta, selected"),
                    "directory",
                    24,
                )
                focused("Assistants. Prepare a handoff.")
                p.press("F6")
                focused("Meta Muse.", "Manual handoff")
                p.press("F6")
                focused("Assistants. Prepare a handoff.")
                for title in (
                    "Meta Muse",
                    "Claude Duet",
                    "ChatGPT Dots",
                    "Grok Bot",
                    "Gemini agent",
                    "Other assistant",
                    "Grok Build, iPhone",
                ):
                    p.press("Tab")
                    focused(title)
                p.press("Return")
                focused("Grok Build.", "Plan unverified", "Cloud launch blocked")
                for title in (
                    "iPhone Simulator",
                    "Code review",
                    "Mac lab",
                    "Default Xcode, selected",
                    "Xcode 26.6",
                    "Use example",
                ):
                    p.press("Tab")
                    focused(title)
                p.press("Return")
                focused("Task for this destination")
                offset = output.stat().st_size
                p.shortcut("Return")
                focused(
                    "Review brief.",
                    "Other apps may read it",
                    "SwiftUI checklist",
                    "No paid APIs",
                    "without a repository",
                    "cannot enforce limits",
                )
                heard(offset, "SwiftUI checklist")
                heard(offset, "No paid APIs")
                heard(offset, "cannot enforce limits")
                p.press("Tab")
                focused("Edit brief")
                p.press("Tab")
                focused("Copy brief")
                p.press("Escape")
                focused("Grok Build.")
                # Never activate an external launcher. Confirm only that its
                # warning is reachable, then cancel at the review step.
                if any(name == "Open Grok Build…" for name, _ in inspect(bus)):
                    for _ in range(15):
                        p.press("Tab")
                        sleep(0.15)
                        if ("Open Grok Build…", True) in inspect(bus):
                            break
                    focused("Open Grok Build…")
                    offset = output.stat().st_size
                    p.press("Return")
                    focused("Open Grok Build?", "No project", "Check billing")
                    heard(offset, "Check billing")
                    p.press("Tab")
                    focused("Cancel")
                    p.press("Escape")
                    focused("Grok Build.")
                # Prepare a local trial, then cancel. Never press the status,
                # billing or external launch controls in this screen-reader test.
                for title in ("iPhone Simulator", "Code review", "Mac lab"):
                    p.press("Tab")
                    focused(title)
                p.press("Return")
                focused("Prepare a Mac trial.", "Pocket Check")
                offset = output.stat().st_size
                p.press("F6")
                focused("Mac lab.", "Grok Build")
                heard(offset, "Grok Build")
                p.press("F6")
                focused("Prepare a Mac trial.")
                p.press("Tab")
                focused("Prepare trial")
                p.press("Return")
                focused("Check subscription.", "No prompt")
                p.press("Escape")
                focused("Grok Build.")
                example_reading(env)
                for title in ("iPhone Simulator", "Code review", "Mac lab"):
                    p.press("Tab")
                    focused(title)
                p.press("Return")
                focused(
                    "Check subscription.",
                    "75% weekly remaining",
                    "pay-as-you-go as unlimited",
                    "Credit balance unknown",
                    "Auto Top-up unknown",
                )
                p.press("F6")
                focused("Mac lab.")
                offset = output.stat().st_size
                p.press("F6")
                focused("Check subscription.", "Credit balance unknown")
                heard(offset, "Credit balance unknown")
                p.press("Tab")
                focused("Recheck subscription")
                p.press("Tab")
                focused("Cancel trial")
                p.press("Return")
                focused("Cancel this local plan?")
                p.press("Tab")
                focused("Go back")
                p.press("Tab")
                focused("Cancel trial")
                p.press("Return")
                focused("Trial cancelled.")
                p.press("Escape")
                focused("Grok Build.")
                assert reader.poll() is None
                print(
                    "Keyboard navigation, destination labels, exact brief and spending warnings in AT-SPI and Orca passed."
                )


if __name__ == "__main__":
    isolated(run, __file__)
