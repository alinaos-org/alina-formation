"""Exercise manual handoffs on a private Wayland seat with no real account."""

import json
import subprocess as sp
import tempfile
from pathlib import Path
from time import sleep

import check_native
from accessible import display, ground, sandbox
from bench import HOSTS, process
from check_isolation import isolated_root, store_path
from check_local_ui import OUT
from check_native import Walkthrough


TILES = [
    "Meta Muse · Meta",
    "Claude Duet · Anthropic",
    "ChatGPT Dots · OpenAI",
    "Grok Bot · Grok",
    "Gemini agent · Google",
]


def clipboard(env):
    return sp.check_output(["wl-paste", "--no-newline"], env=env, timeout=5).decode()


def primary(p, name="Copy brief", quiet="Edit brief"):
    # One filled primary action beside a quiet one on a reviewed brief or launch.
    filled, plain = (ground(p.pixels(p.region(n, role="button"))) for n in (name, quiet))
    assert max(abs(a - b) for a, b in zip(filled, plain, strict=True)) > 60, (filled, plain)
    p.tap(name)


def check_icons(p, package, has_bot):
    # Sample just the decorative tiles. All checks exclude the adjacent labels
    # and selection dots, and would fail for a blank tile or the fallback glyph.
    def tile(index):
        x, y, _, h = p.place(p.find(TILES[index]))
        raw = p.pixels(f"{round(x) + 12},{round(y + h / 2) - 14} 28x28")
        return list(zip(raw[0::3], raw[1::3], raw[2::3], strict=True))

    if (package / "share/formation/assistant-icons").is_dir():
        hatch = tile(0)
        assert (
            len(set(hatch)) > 150
            and sum(r > 170 and g > 130 and b > 100 for r, g, b in hatch) > 300
        ), "Hatch"
        assert sum(r > 165 and g < 155 and b < 130 for r, g, b in tile(1)) > 40, "Duet"
        assert sum(r > 180 and b > 130 and g < 100 for r, g, b in tile(2)) > 100, "Iggy"
        assert sum(b > 150 and r < 155 for r, _, b in tile(4)) > 60, "Gemini"
    else:
        assert (225, 216, 197) in tile(0), "Muse fallback"
        assert (224, 219, 242) in tile(1), "Duet fallback"
        assert (70, 32, 57) in tile(2), "Dots fallback"
        assert (36, 37, 73) in tile(4), "Gemini fallback"
    if has_bot:
        bot = tile(3)
        assert sum(min(rgb) > 215 for rgb in bot) > 200, "Grok Bot character"
        assert sum(max(rgb) < 18 for rgb in bot) > 55, "Grok Bot background"


def exercise(root, log, env):
    # Never click a real launcher. Only marker programs and an empty home are visible.
    package = store_path(HOSTS["gpui"][0])
    desktop = package / "bin/formation-desktop"
    home, cmd = isolated_root(root, package)
    shell = desktop.read_text().splitlines()[0].split()[1]
    assert shell.startswith("/nix/store/") and shell.endswith("/bin/bash")
    for name in ("grok-build", "grok-bot", "grok"):
        stub = root / name
        stub.write_text(
            f"#!{shell}\n"
            '[[ "$PWD" == / && "$HOME" == /profile && -z "$XAI_API_KEY" ]] || exit 1\n'
            '[[ "$XDG_SESSION_TYPE" == wayland ]] || exit 1\n'
            f'printf "%s\\n" "$0" "$@" >>/profile/{name}.log\n'
        )
        stub.chmod(0o700)
        cmd.extend(["--ro-bind", stub, f"/run/current-system/sw/bin/{name}"])
    # Only the installed public icon, never the real bot or profile.
    icon = Path("/run/current-system/sw/share/icons/hicolor/128x128/apps/grok-bot.png")
    if icon.is_file():
        cmd.extend(["--ro-bind", icon.resolve(strict=True), icon])
    socket = Path(env["XDG_RUNTIME_DIR"]) / env["WAYLAND_DISPLAY"]
    assert socket.is_socket()
    cmd.extend(
        [
            "--ro-bind",
            socket,
            "/run/seat/wayland-0",
            "--setenv",
            "WAYLAND_DISPLAY",
            "wayland-0",
            *sandbox(env),
            "--setenv",
            "XAI_API_KEY",
            "synthetic-sentinel",
            desktop,
        ]
    )
    with (
        process(["formation-test-pointer"], env, log),
        process([*cmd, "--assistants"], env, log) as proc,
    ):
        p = Walkthrough(env, "gpui", proc)
        p.until(
            lambda: p.shows("Meta Muse · Meta, selected"),
            "assistant directory",
            25,
        )
        sleep(0.25)
        assert proc.poll() is None
        p.capture("assistants-personal")
        check_icons(p, package, icon.is_file())
        p.tap("Task for this destination", role="entry")
        p.type_text("Organize a day trip.")
        p.shortcut("Return")
        p.capture("assistants-muse-check")
        primary(p)
        trip = clipboard(env)
        assert (
            "Meta Muse" in trip
            and "Organize a day trip." in trip
            and "No paid APIs" in trip
        )
        p.press("Escape")
        for name, button in [
            ("duet", TILES[1]),
            ("dots", TILES[2]),
            ("bot", TILES[3]),
            ("gemini", TILES[4]),
            ("other", "Other assistant · Manual"),
            ("coding", "Grok Build, iPhone development"),
        ]:
            p.tap(button)
            p.capture("assistants-" + name)
            assert p.shows(button + ", selected")
            assert not p.shows("Review brief", role="button")
            if name == "bot":
                p.tap("Open Grok Bot")
                p.capture("assistants-bot-confirm")
                assert not list(home.glob("grok*.log"))
                p.press("Escape")
                p.tap("Open Grok Bot")
                primary(p, "Open app", "Cancel")
                path = home / "grok-bot.log"
                p.until(path.exists, "no-argument Grok Bot test launcher")
                assert path.read_text().splitlines() == [
                    "/run/current-system/sw/bin/grok-bot"
                ]
                p.tap("Grok Bot · Grok")
        p.tap("Xcode 26.6")
        p.tap("Use example")
        p.capture("assistants-mobile")
        p.shortcut("Return")
        p.capture("assistants-review")
        assert clipboard(env) == trip
        primary(p)
        mobile = clipboard(env)
        assert all(
            part in mobile
            for part in (
                "SwiftUI",
                "iPhone Simulator",
                "Xcode 26.6",
                "without a repository",
                "No paid APIs",
            )
        )
        assert "day trip" not in mobile
        p.press("Escape")
        launch = p.find("Open Grok Build")
        before = p.pixels(p.region("Open Grok Build"))
        p.tap("Copy environment JSON")
        assert p.find("Open Grok Build")[3:7] == launch[3:7]
        assert before == p.pixels(p.region("Open Grok Build"))
        assert json.loads(clipboard(env)) == {
            "platform": "macos",
            "macos": {"xcode": "26.6"},
        }
        p.tap("Open Grok Build")
        p.capture("assistants-editor-confirm")
        path = home / "grok-build.log"
        assert not path.exists()
        primary(p, "Open new window", "Cancel")
        p.until(path.exists, "Grok Build test launcher")
        assert path.read_text().splitlines() == [
            "/run/current-system/sw/bin/grok-build",
            "--new-window",
            "--disable-extensions",
        ]
        assert not (home / "grok.log").exists()
        p.tap("Grok Build, iPhone development")
        p.tap("Code review")
        p.capture("assistants-code")
        assert not p.shows("Review brief", role="button")
        p.shortcut("Return")
        p.type_text("Inspect only this snippet.")
        p.shortcut("Return")
        primary(p)
        code = clipboard(env)
        assert (
            "Inspect only this snippet." in code
            and "iPhone" not in code
            and "SwiftUI" not in code
        )
        p.tap("Grok Build, iPhone development")
        p.shortcut("Return")
        primary(p)
        assert clipboard(env) == mobile
        p.press("Escape")
        for w, h in [(931, 1116), (390, 844)]:
            p.call("swaymsg", "output", "HEADLESS-1", "mode", f"{w}x{h}")
            sleep(0.45)
            p.capture(f"assistants-{w}")
        p.press("Page_Down")
        p.capture("assistants-compact-controls")
        margin = p.pixels("376,95 9x710")
        assert margin == margin[:3] * (9 * 710), "nothing may run past the narrow page"
        p.press("Escape")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.3)
        p.shortcut("5")
        p.press("Home")
        p.capture("assistants-return")
        assert not list(home.rglob("chats.sqlite3"))
    with process([*cmd, "--demo", "--grok-build"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        p.until(
            lambda: p.shows("Grok Build, iPhone development, selected"),
            "direct Grok Build page",
            25,
        )
        # Reopening after the virtual keyboard disappears used to abort
        # before the first frame. A fresh keyboard must still be usable.
        p.shortcut("2")
        p.until(p.enabled, "workspace after replacing the keyboard")
        p.shortcut("5")
        p.until(
            lambda: p.shows("Grok Build, iPhone development, selected"),
            "return to Grok Build by keyboard",
        )
        assert not p.shows("Review brief", role="button")
        assert not list(home.rglob("chats.sqlite3"))
    print(
        "Independent drafts, exact clipboard content, mobile config, managed launch confirmations against stand-ins, keyboard and narrow layout passed."
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "check-assistants.log").open("w") as log,
        display(log) as seat,
    ):
        exercise(Path(tmp), log, seat)
