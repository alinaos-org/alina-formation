"""Check project controls, corrections and privacy on an isolated accessibility bus."""

import subprocess
from pathlib import Path
from time import sleep

import check_local
from accessible import display
from bench import HOSTS, host_env, process
from check_accessibility import TOOLS, accessibility_bus, inspect, isolated
from check_goals import BOOK, save
from check_native import Walkthrough


def run():
    home = Path.home()
    addr, bus = accessibility_bus()
    with (
        (home / "seat.log").open("w") as log,
        display(log) as seat,
        process(
            [TOOLS / "libexec/at-spi2-registryd"],
            dict(seat, AT_SPI_BUS_ADDRESS=addr),
            log,
        ),
    ):
        env = host_env(seat, "gpui", home / "profile")
        key = check_local.call(env, op="create_project", name="Logbook private")[-1][
            "project"
        ]
        save(env, BOOK, project=key)
        with process([*HOSTS["gpui"], "--controls"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)

            def present(prefix, focused=False):
                def seen():
                    sleep(0.14)
                    return any(
                        n.startswith(prefix) and (f or not focused)
                        for n, f in inspect(bus)
                    )

                try:
                    p.until(seen, prefix, 9)
                except Exception:
                    print(
                        "Synthetic AT-SPI entries",
                        [(n[:60], f) for n, f in inspect(bus) if n][:28],
                    )
                    raise

            def private_cleared():
                present("Read only, selected")
                names = " ".join(n for n, _ in inspect(bus))
                for text in (
                    "Logbook private",
                    "128 MiB",
                    "96 MiB",
                    "Make the log parser",
                    "Confirm   Ctrl",
                    "Stop work",
                ):
                    assert text not in names

            private_cleared()
            present("Formation project controls", True)
            # Wait for Wayland activation and the completed first paint as
            # well as the accessibility tree before sending the first key.
            p.until(
                lambda: p.filled(p.find("Start private session", role="button")),
                "first controls frame",
            )
            sleep(0.4)
            p.press("Tab")
            present("Desktop, selected", True)
            p.press("Tab")
            present("Voice", True)
            p.press("Return")
            present("Voice, selected")
            p.press("F4")
            p.shortcut("2")
            present("Edit goals, selected")
            p.shortcut("Return")
            present("Project command", True)
            for item in ("Feedback", "Stop work", "Lock", "Review"):
                present(item)
            p.press("F9")
            present("Goals · Page 1", True)
            p.press("Tab")
            present("Select Goal 2", True)
            p.press("Return")
            present("Select this goal?", True)
            p.press("Escape")
            present("Project command", True)
            p.press("F8")
            present("Goal 1. Feedback. Use at most 128 MiB", True)
            assert all("inactive" not in n for n, _ in inspect(bus))
            p.press("Escape")
            present("Project command", True)
            p.type_text("Set feedback Use at most 96 MiB.")
            p.shortcut("Return")
            present("Replace the feedback?", True)
            focused = next(n for n, f in inspect(bus) if f and n.startswith("Replace"))
            for part in (
                "Project. Logbook private",
                "Before. Use at most 128 MiB",
                "After. Use at most 96 MiB",
            ):
                assert part in focused
            for button in ("Confirm", "Correct", "Cancel"):
                present(button)
            p.shortcut("e")
            present("Project command", True)
            assert all("Confirm   Ctrl" not in n for n, _ in inspect(bus))
            p.shortcut("Return")
            present("Replace the feedback?", True)
            p.shortcut("l")
            private_cleared()
            p.shortcut("Return")
            present("Project command", True)
            p.shortcut("z")
            p.shortcut("Return")
            sleep(0.4)
            assert not any("96 MiB" in n or n == "Stop work" for n, _ in inspect(bus))
            p.press("F7")
            present("Goal 1. Outcome.", True)
            p.call("swaymsg", "workspace", "number", "2")
            sleep(0.5)
            p.call("swaymsg", "workspace", "number", "1")
            private_cleared()
            present("Formation project controls", True)
            p.press("F5")
            present("AR glasses, selected")
            p.shortcut("Return")
            present("Project command", True)
            p.press("F8")
            present("Goal 1. Feedback. Use at most 128 MiB", True)
            p.shortcut("l")
            private_cleared()

        # A change from a child Controls window invalidates the old handoff.
        # Preserve unsent work across that transition, without provider checks.
        with process([*HOSTS["gpui"], "--develop"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)
            present("Objective", True)
            draft = "Keep this objective across an edit"
            p.type_text(draft)
            p.shortcut("Return")
            present("Check usage")
            p.call(
                "wtype",
                "-M",
                "ctrl",
                "-M",
                "shift",
                "-k",
                "g",
                "-m",
                "shift",
                "-m",
                "ctrl",
            )
            present("Start private session")
            p.shortcut("2")
            p.shortcut("Return")
            present("Project command", True)
            p.type_text("Set feedback New limit from controls")
            p.shortcut("Return")
            present("Replace the feedback?", True)
            p.shortcut("y")
            present("Saved locally")
            p.call("swaymsg", "kill")
            present("Project controls changed the goals")
            assert not any(n.startswith("Check usage") for n, _ in inspect(bus))

            def copy_value():
                p.shortcut("a")
                p.shortcut("c")
                return subprocess.check_output(
                    ["wl-paste", "--no-newline"], env=env, timeout=3, text=True
                )

            p.shortcut("l")
            present("Objective", True)
            assert copy_value() == draft
            p.press("F7")
            present("Project goal", True)
            p.shortcut("3")
            present("Current feedback", True)
            assert copy_value() == "New limit from controls"
    print(
        "Private AT-SPI controls, tab activation, result focus, before and after, correction, lock, undo clearing, blur, cross-window review invalidation, draft preservation and reload passed."
    )


if __name__ == "__main__":
    isolated(run, __file__)
