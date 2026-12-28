"""Test the packaged comparison with Orca on a disposable AT-SPI bus and Wayland seat."""

import os
import subprocess as sp
import tempfile
from pathlib import Path
from time import sleep

import check_consensus
import dbus
from accessible import display
from accessible import display
from bench import ROOT, example, host_env, process
from check_local import fixture
from check_native import Walkthrough
from check_scheduler import counts

TOOLS = ROOT / "result-a11y"
OUT = ROOT / "target/accessibility"


def inspect(bus, *, columns=None):
    entries = []
    paths = set()

    def visit(name, route):
        node = bus.get_object(name, route, introspect=False)
        ac = dbus.Interface(node, "org.a11y.atspi.Accessible")
        label = str(
            node.Get(
                "org.a11y.atspi.Accessible",
                "Name",
                dbus_interface="org.freedesktop.DBus.Properties",
            )
        )
        entries.append((label, bool(int(ac.GetState()[0]) & (1 << 12))))
        if columns is not None and label.startswith("Column "):
            paths.add((name, route))
        for app, child in ac.GetChildren():
            visit(str(app), str(child))

    # A completed usage read can remove a child after GetChildren. Retry
    # the whole snapshot briefly. Never return a partial set of columns.
    for attempt in range(4):
        try:
            visit("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
            break
        except dbus.DBusException as error:
            if (
                attempt == 3
                or error.get_dbus_name() != "org.freedesktop.DBus.Error.UnknownObject"
            ):
                raise
            entries.clear()
            paths.clear()
            sleep(0.1)
    if columns is not None:
        columns.update(paths)
    return entries


def accessibility_bus():
    session = dbus.SessionBus()
    a = session.get_object("org.a11y.Bus", "/org/a11y/bus")
    a.Set(
        "org.a11y.Status",
        "IsEnabled",
        dbus.Boolean(True),
        dbus_interface="org.freedesktop.DBus.Properties",
    )
    addr = str(a.GetAddress(dbus_interface="org.a11y.Bus"))
    return addr, dbus.bus.BusConnection(addr)


def run():
    addr, bus = accessibility_bus()
    debug = OUT / "orca.log"
    debug.unlink(missing_ok=True)
    server = fixture()
    try:
        with (
            (OUT / "seat.log").open("w") as log,
            display(log) as env,
            process(
                [TOOLS / "libexec/at-spi2-registryd"],
                dict(env, AT_SPI_BUS_ADDRESS=addr),
                log,
            ),
            process(["formation-test-pointer"], env, log),
        ):
            test, path, _ = check_consensus.setup(Path.home())
            env = host_env(env, "gpui", Path.home() / "profile")
            env["PATH"] = test["PATH"] + ":" + env["PATH"]
            with process(
                [TOOLS / "bin/orca", "--debug-file", str(debug)], env, log
            ) as reader:
                sleep(2)
                assert reader.poll() is None
                with process(example(), env, log) as proc:
                    p = Walkthrough(env, "gpui", proc)
                    p.ready()
                    p.shortcut("4")
                    sleep(0.6)
                    p.tap("Live · Should we release the offline editor on Friday?")
                    sleep(0.7)
                    p.press("F6")
                    sleep(0.6)
                    saved_columns = set()
                    tree = inspect(bus, columns=saved_columns)
                    assert len(saved_columns) == 4
                    assert any(
                        focus and name.startswith("Resize columns 1")
                        for name, focus in tree
                    )
                    for origin in ["Ollama", "Claude Code", "Codex", "Gemini"]:
                        for label in [
                            "Retry " + origin + " only",
                            "Copy " + origin + " answer",
                            "Follow up with " + origin + " only",
                        ]:
                            assert sum(name == label for name, _ in tree) == 1, label
                        for rating in ["Useful", "Missed"]:
                            assert (
                                sum(
                                    name.startswith(
                                        f"Mark {rating} rating for {origin} answer"
                                    )
                                    for name, _ in tree
                                )
                                == 1
                            ), (origin, rating)
                    p.press("Right")
                    p.press("Home")
                    for answer in [
                        "Ship Friday",
                        "Wait until Monday",
                        "Run a small pilot",
                        "Support is limited",
                    ]:
                        p.press("F7")
                        sleep(0.55)
                        assert any(
                            answer in name and focus for name, focus in inspect(bus)
                        ), answer
                    p.shortcut("F7", "shift")
                    sleep(0.4)
                    p.press("Tab")
                    sleep(0.45)
                    assert any(
                        focus and name == "Retry Claude Code only"
                        for name, focus in inspect(bus)
                    )
                    p.press("Return")
                    sleep(0.45)
                    assert any(
                        focus and name == "Cancel retry for Claude Code"
                        for name, focus in inspect(bus)
                    )
                    p.press("Escape")
                    sleep(0.3)
                    assert any(
                        focus and name.startswith("Column C.")
                        for name, focus in inspect(bus)
                    )
                    for _ in range(3):
                        p.press("Tab")
                    sleep(0.4)
                    assert any(
                        focus and name == "Prepare handoff from Claude Code answer"
                        for name, focus in inspect(bus)
                    ), [n for n, f in inspect(bus) if f]
                    for _ in range(3):
                        p.press("Tab")
                    sleep(0.5)
                    assert any(
                        focus and name.startswith("Mark Useful rating for Claude Code")
                        for name, focus in inspect(bus)
                    ), [n for n, f in inspect(bus) if f]
                    p.press("Return")
                    sleep(0.65)
                    assert any(
                        name.startswith("Clear Useful rating for Claude Code")
                        for name, _ in inspect(bus)
                    )
                    p.call("swaymsg", "output HEADLESS-1 pos 0 0")
                    p.call("swaymsg", "create_output")
                    p.call(
                        "swaymsg",
                        "output HEADLESS-2 mode 1920x1200 scale 1.5 pos 1440 0",
                    )
                    p.call("swaymsg", "move container to output HEADLESS-2")
                    p.call("swaymsg", "focus output HEADLESS-2")
                    sleep(0.65)
                    p.shortcut("3", "alt")
                    sleep(0.45)
                    assert any(
                        focus and name == "Follow up with Claude Code only"
                        for name, focus in inspect(bus)
                    )
                    p.type_text("Private test")
                    p.press("Tab")
                    sleep(0.4)
                    p.press("Escape")
                    p.call("swaymsg", "move container to output HEADLESS-1")
                    p.call("swaymsg", "focus output HEADLESS-1")
                    sleep(0.55)
                    p.press("F6")
                    sleep(0.5)
                    assert any(
                        focus and name.startswith("Resize columns")
                        for name, focus in inspect(bus)
                    )
                    assert counts(path.parent) == [1, 1, 1]
                    p.shortcut("l")
                    sleep(0.65)
                    p.type_text("Research options for offline collaboration.")
                    p.shortcut("Tab", "shift")
                    sleep(0.4)
                    assert any(
                        focus and name.startswith("Auto route.")
                        for name, focus in inspect(bus)
                    )
                    p.press("Return")
                    sleep(1)
                    assert any(
                        focus and "Research task." in name
                        for name, focus in inspect(bus)
                    )
                    gate = path.parent / "antigravity/reader-hold"
                    gate.touch()
                    for _ in range(6):
                        p.press("Tab")
                    sleep(0.35)
                    assert any(
                        focus and name.startswith("Confirm included")
                        for name, focus in inspect(bus)
                    )
                    for priority in ("Quality", "Speed"):
                        p.press("Tab")
                        sleep(0.45)
                        assert any(
                            focus
                            and name.startswith("Shadow recommendations.")
                            and "Preview. " + priority in name
                            for name, focus in inspect(bus)
                        ), [n for n, f in inspect(bus) if f]
                    p.shortcut("Tab", "shift")
                    p.shortcut("Tab", "shift")
                    sleep(0.35)
                    p.press("Return")
                    sleep(0.3)
                    p.press("Tab")
                    sleep(0.35)
                    assert any(
                        focus and name == "Ask Ollama + Gemini"
                        for name, focus in inspect(bus)
                    )
                    p.press("Return")

                    def reading(second=False, focus=False):
                        sleep(0.1)
                        return any(
                            (not focus or active)
                            and name.startswith(
                                "Column B. Gemini." if second else "Column A. Ollama."
                            )
                            and ("Answering." if second else "Hello world") in name
                            for name, active in inspect(bus)
                        )

                    p.until(
                        lambda: reading() and reading(True), "two available answers"
                    )
                    live_columns = set()
                    inspect(bus, columns=live_columns)
                    assert len(live_columns) == 2
                    assert live_columns.isdisjoint(saved_columns), (
                        "New answers reused retired AT-SPI object paths."
                    )
                    p.press("F7")
                    p.until(lambda: reading(focus=True), "focused local column")
                    sleep(0.7)
                    p.press("F7")
                    p.until(lambda: reading(True, True), "focused subscription column")

                    def announced():
                        sleep(0.1)
                        return any(
                            "SPEECH OUTPUT: " in line
                            and "Column B. Gemini." in line
                            and "Answering" in line
                            for line in debug.read_text(errors="replace").splitlines()[
                                -3500:
                            ]
                        )

                    p.until(announced, "Orca announcing the focused stream", 5)
                    gate.unlink()

                    # Keep the dashboard shortcut after actual settlement.
                    # Fixed sleeps can send it during the last busy frame.
                    def finished():
                        sleep(0.15)
                        return any(
                            focus
                            and "Column B. Gemini." in name
                            and "complete." in name
                            for name, focus in inspect(bus)
                        )

                    p.until(finished, "accessible Gemini completion", 10)
                    complete_columns = set()
                    inspect(bus, columns=complete_columns)
                    assert live_columns == complete_columns, (
                        "Completion replaced the accessible answer objects."
                    )
                    sleep(0.25)
                    p.shortcut("p")
                    sleep(0.7)
                    assert any(
                        focus and name.startswith("Model performance.")
                        for name, focus in inspect(bus)
                    )
                    p.press("Tab")
                    sleep(0.5)
                    assert any(
                        focus and name.startswith("Confirmed routes. Inspect")
                        for name, focus in inspect(bus)
                    ), [n for n, f in inspect(bus) if f]
                    p.press("Return")
                    sleep(0.6)
                    assert any(
                        focus and name.startswith("Confirmed routes. 1 selection.")
                        for name, focus in inspect(bus)
                    )
                    for _ in range(13):
                        p.press("Tab")
                    sleep(0.55)
                    assert any(
                        focus
                        and name.startswith("Balanced. 1 selection.")
                        and "95 percent interval" in name
                        and "Rated useful" in name
                        and "Integer matches" in name
                        for name, focus in inspect(bus)
                    ), [n for n, f in inspect(bus) if f]
                    p.press("Tab")
                    sleep(0.5)
                    assert any(
                        focus
                        and name.startswith("Open chat ")
                        and "Gemini" in name
                        and "Research" in name
                        and "complete" in name
                        for name, focus in inspect(bus)
                    ), [n for n, f in inspect(bus) if f]
                    p.press("Escape")
                    sleep(0.5)
                    for _ in range(14):
                        p.press("Tab")
                    sleep(0.5)
                    assert any(
                        focus
                        and "Open details" in name
                        and "Useful" in name
                        and "example:latest · aaaaaaaa" in name
                        for name, focus in inspect(bus)
                    )
                    p.press("Return")
                    sleep(0.8)
                    assert any(
                        focus and name.startswith("Ollama")
                        for name, focus in inspect(bus)
                    )
                    for _ in range(13):
                        p.press("Tab")
                    sleep(0.5)
                    assert any(
                        focus
                        and "95 percent interval" in name
                        and name.startswith("Completed")
                        for name, focus in inspect(bus)
                    )
                    p.press("Tab")
                    sleep(0.6)
                    assert any(
                        focus
                        and "No interval" in name
                        and name.startswith("Rated useful")
                        for name, focus in inspect(bus)
                    )
                    p.press("Escape")
                    sleep(0.5)
                    assert any(
                        focus and name.startswith("Model performance.")
                        for name, focus in inspect(bus)
                    )
                    for _ in range(4):
                        p.shortcut("Tab", "shift")
                    sleep(0.5)
                    assert any(
                        focus and name.startswith("Replay history. Check suggestions")
                        for name, focus in inspect(bus)
                    )
                    p.press("Return")
                    sleep(0.7)
                    assert any(
                        focus and name.startswith("Replay history. Quality.")
                        for name, focus in inspect(bus)
                    )
                    p.press("Tab")
                    p.press("Tab")
                    p.press("Return")
                    sleep(0.6)
                    assert any(
                        focus and name.startswith("Replay history. Speed.")
                        for name, focus in inspect(bus)
                    )

                    def change_page(key, title):
                        # A new AT-SPI query can see a focused object while
                        # Orca's cached object at the same path is defunct.
                        # Require fresh speech for the transition itself.
                        offset = debug.stat().st_size
                        p.press(key)

                        def spoken():
                            sleep(0.10)
                            with debug.open("rb") as log:
                                log.seek(offset)
                                return any(
                                    b"SPEECH OUTPUT: " in line
                                    and title.encode() in line
                                    for line in log
                                )

                        p.until(spoken, "Orca announcing " + title, 5)
                        assert any(
                            focus and name.startswith(title)
                            for name, focus in inspect(bus)
                        )

                    change_page("Escape", "Model performance.")
                    for _ in range(3):
                        p.shortcut("Tab", "shift")
                    sleep(0.4)
                    assert any(
                        focus and name == "By task" for name, focus in inspect(bus)
                    )
                    change_page("Return", "Performance by task.")
                    for _ in range(10):
                        p.press("Tab")
                    sleep(0.5)
                    assert any(
                        focus
                        and name.startswith("Rated useful by task.")
                        and "Open model cards" in name
                        for name, focus in inspect(bus)
                    )
                    change_page("Escape", "Model performance.")
                    # Repeat after the controls have unmounted once.
                    for _ in range(3):
                        p.shortcut("Tab", "shift")
                    sleep(0.4)
                    change_page("Return", "Performance by task.")
                    change_page("Escape", "Model performance.")
                    for _ in range(2):
                        p.shortcut("Tab", "shift")
                    p.press("Return")
                    sleep(0.7)
                    assert any(
                        focus
                        and name.startswith("History cleanup preview")
                        and "No change yet" in name
                        for name, focus in inspect(bus)
                    )
                    assert any(
                        name.startswith("Enter CLEAR 1") for name, _ in inspect(bus)
                    )
                    p.press("Escape")
                    assert counts(path.parent) == [1, 1, 2]
                    assert reader.poll() is None
        lines = [
            line.split("SPEECH OUTPUT: ", 1)[1]
            for line in debug.read_text(errors="replace").splitlines()
            if "SPEECH OUTPUT: " in line
        ]
        (OUT / "speech.txt").write_text("\n".join(lines))
        for expected in [
            "Resize columns 1",
            "Ship Friday",
            "Research task",
            "Confirm included usage and paid extras off for Ollama and Gemini",
            "Ask Ollama + Gemini",
            "Answering",
            "Model performance.",
            "example:latest · aaaaaaaa",
            "Rated useful",
            "Mark Useful rating for Claude Code",
            "Shadow recommendations.",
            "Replay history. Quality.",
            "Replay history. Speed.",
            "Confirmed routes. 1 selection.",
            "Balanced. 1 selection.",
            "Performance by task.",
            "History cleanup preview",
            "Retry Claude Code only",
            "Follow up with Claude Code only",
        ]:
            assert any(expected in line for line in lines), expected
        if os.environ.get("FORMATION_TEXT_CHECK_ONLY") == "1":
            print(
                "AT-SPI and Orca announcement text passed. SKIP sample speech file (--text-only)."
            )
            return
        sample = next(line for line in lines if "Ship Friday" in line).split("{")[0]
        sp.run(
            [TOOLS / "bin/espeak-ng", "-w", OUT / "sample.wav", "--stdin"],
            input=sample,
            text=True,
            check=True,
        )
        assert (OUT / "sample.wav").stat().st_size > 4096
        print(
            "AT-SPI names, Orca announcements, keyboard retry cancellation, mixed scale, follow-up focus, keyboard routing, streaming status, dashboard navigation, historical replay, confirmed choices, uncertainty labels and offline speech rendering passed."
        )
    finally:
        server.release.set()
        server.shutdown()
        server.server_close()


def isolated(run, filename, args=()):
    OUT.mkdir(parents=True, exist_ok=True)
    if os.environ.get("FORMATION_TEST_ATSPI") == "1":
        marker = Path.home() / ".formation-disposable-test"
        if not marker.is_file():
            raise RuntimeError("Expected a disposable home")
        marker.unlink()
        run()
    else:
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, ".formation-disposable-test").touch()
            Path(tmp, "run").mkdir(mode=0o700)
            env = {
                "HOME": tmp,
                "XDG_RUNTIME_DIR": tmp + "/run",
                "XDG_DATA_DIRS": str(TOOLS / "share"),
                "PATH": os.environ["PATH"],
                "LANG": "C.UTF-8",
                "AT_SPI_BUS": "dbus-daemon",
                "GSETTINGS_BACKEND": "memory",
                "FORMATION_TEST_ATSPI": "1",
                "FORMATION_TEXT_CHECK_ONLY": "1"
                if os.environ.get("FORMATION_TEXT_CHECK_ONLY") == "1"
                else "0",
            }
            sp.run(
                ["dbus-run-session", "--", TOOLS / "bin/python3", "-Bu", filename, *args],
                env=env,
                check=True,
            )


if __name__ == "__main__":
    isolated(run, __file__)
