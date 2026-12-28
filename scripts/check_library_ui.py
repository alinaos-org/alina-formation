"""Check every list boundary through AT-SPI on a private synthetic desktop."""

import sqlite3
from pathlib import Path
from time import sleep

import check_local
import check_native
from accessible import display
from bench import example, host_env, process
from check_accessibility import TOOLS, accessibility_bus, inspect, isolated
from check_local_ui import OUT


def populate():
    data = Path.home() / "profile/DATA"
    check_local.call(
        {"HOME": str(Path.home()), "XDG_DATA_HOME": str(data)}, op="history", id=None
    )
    with sqlite3.connect(data / "formation/chats.sqlite3") as db:
        db.execute("PRAGMA foreign_keys=ON")
        db.execute("UPDATE projects SET name='Field notes' WHERE id=1")
        for i in range(1, 100):
            topic = [
                "Review the power budget",
                "Check sensor calibration",
                "Summarize the bench test",
                "Draft the handover",
            ][i % 4]
            title = f"Review {i:03} · {topic}"
            db.execute(
                "INSERT INTO threads(title,model,digest) VALUES(?,?,?)",
                (title, "example:latest", "a" * 64),
            )
            db.execute(
                "INSERT INTO turns(thread,prompt,answer,state) VALUES(?,?,?,'complete')",
                (i, f"Check item {i}", "Amber sample" if i <= 36 else "Sample"),
            )
            if i <= 65:
                db.execute(
                    "INSERT INTO decisions(thread,revision,title,conclusion,dissent) VALUES(?,?,?,?,?)",
                    (i, i, f"Decision {i:03} · {topic}", "Check again.", ""),
                )
                db.execute(
                    "INSERT INTO evidence(thread,position,turn,start_byte,end_byte) VALUES(?,0,?,0,6)",
                    (i, i),
                )
        db.execute("UPDATE decision_clock SET revision=65")
        assert not db.execute("PRAGMA foreign_key_check").fetchall()


def run():
    addr, bus = accessibility_bus()
    populate()
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        (OUT / "library.log").open("w") as log,
        display(log) as env,
        process(
            [TOOLS / "libexec/at-spi2-registryd"],
            dict(env, AT_SPI_BUS_ADDRESS=addr),
            log,
        ),
        process(["formation-test-pointer"], env, log),
    ):
        env = host_env(env, "gpui", Path.home() / "profile")
        with process(example(), env, log) as proc:
            p = check_native.Walkthrough(env, "gpui", proc)
            p.ready()

            def expect(prefix, first, length, focus=False):
                sleep(0.4)
                entries = [
                    (name, active)
                    for name, active in inspect(bus)
                    if name.startswith(prefix + " ") and ", chat " in name
                ]
                titles = {name.split(", chat ")[-1]: active for name, active in entries}
                expected = {str(k) for k in range(first, first - length, -1)}
                assert titles.keys() == expected, (prefix, first, titles)
                if focus:
                    assert titles[str(first)], (prefix, first, titles)

            p.shortcut("4")
            expect("Review", 99, 32)
            p.capture("library-first")
            p.tap("Next page")
            expect("Review", 67, 32)
            p.tap("Previous page")
            expect("Review", 99, 32)
            p.shortcut("Page_Down")
            expect("Review", 67, 32, True)
            p.capture("library-page")
            p.shortcut("End")
            expect("Review", 3, 3, True)
            p.capture("library-end")
            p.press("Return")
            sleep(0.65)
            assert any(name.startswith("‹   Saved chats") for name, _ in inspect(bus))
            p.shortcut("n")
            expect("Review", 3, 3)
            p.shortcut("Page_Up")
            expect("Review", 35, 32, True)
            p.shortcut("Home")
            expect("Review", 99, 32, True)
            p.shortcut("k")
            p.type_text("amber")
            p.press("Return")
            expect("Review", 36, 32)
            p.shortcut("End")
            expect("Review", 4, 4, True)
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "560x920")
            sleep(0.5)
            p.capture("library-search")
            p.shortcut("n")
            expect("Review", 99, 32)
            p.shortcut("h")
            expect("Decision", 65, 32)
            p.shortcut("End")
            expect("Decision", 1, 1, True)
            p.capture("library-decisions")
            p.press("Return")
            sleep(0.6)
            p.capture("library-record")
            assert any("Export" in name for name, _ in inspect(bus))
            print(
                "99 conversations, 36 search hits, 65 decisions, focused paging, narrow layout and keyboard reopen passed."
            )


if __name__ == "__main__":
    isolated(run, __file__)
