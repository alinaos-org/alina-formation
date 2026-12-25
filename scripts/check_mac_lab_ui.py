"""Offline Mac lab walkthrough on a private Wayland seat, using a synthetic CLI."""

import hashlib
import json
import os
import sqlite3
import subprocess
import tempfile
from contextlib import closing, contextmanager
from pathlib import Path
from time import sleep

import check_native
from bench import HOSTS, ROOT, display, process
from check_assistants_ui import clipboard
from check_isolation import isolated_root, store_path
from check_local_ui import OUT
from check_mac_lab import AGENT, receipt, setup, write
from check_native import Walkthrough

MINT = bytes.fromhex("80e0c7")


@contextmanager
def portal(folder, log):
    def wait_for(path, proc):
        for _ in range(200):
            if path.exists():
                return
            assert proc.poll() is None, "private portal exited"
            sleep(0.03)
        raise TimeoutError("private portal startup")

    env = {"HOME": str(folder), "LANG": "C.UTF-8", "PATH": os.environ["PATH"]}
    bus = folder / "bus"
    config = folder / "dbus.conf"
    config.write_text(
        f"<busconfig><type>session</type><listen>unix:path={bus}</listen>"
        '<auth>EXTERNAL</auth><policy context="default">'
        '<allow own="org.freedesktop.portal.Desktop"/>'
        '<allow send_destination="*"/><allow receive_sender="*"/>'
        "</policy></busconfig>"
    )
    with process(
        ["dbus-daemon", "--nofork", "--nosyslog", f"--config-file={config}"], env, log
    ) as daemon:
        wait_for(bus, daemon)
        assert bus.is_socket()
        with process(
            [
                ROOT / "result-a11y/bin/python3",
                "-Bu",
                ROOT / "scripts/mac_lab_portal.py",
                folder,
            ],
            env,
            log,
        ) as helper:
            wait_for(folder / "ready", helper)
            yield


def primary(p, right=False):
    # Restrict the hit to a large mint surface on the private compositor.
    p.cursor("set", "245", "172")
    x = 958 if right else 331

    def pixels():
        raw = p.pixels(f"{x},240 41x670")
        return [
            y
            for y in range(670)
            if raw[y * 123 : y * 123 + 123]
            .replace(bytes.fromhex("a7f2dc"), MINT)
            .count(MINT)
            >= 23
        ]

    p.until(lambda: len(pixels()) >= 13, "reviewed primary action", 7)
    ys = pixels()
    p.click(x + 12, 240 + ys[-1] - 14)


def exercise(root, env, log):
    package = store_path(HOSTS["gpui"][0])
    home, cmd = isolated_root(root, package)
    who, usage, _ = setup(root, home, cmd, package)
    write(home, "who", {"status": "unauthenticated", "isAuthenticated": False})
    socket = Path(env["XDG_RUNTIME_DIR"]) / env["WAYLAND_DISPLAY"]
    assert socket.is_socket() and "--unshare-all" in cmd
    cmd.extend(
        [
            "--ro-bind",
            socket,
            "/run/seat/wayland-0",
            "--setenv",
            "WAYLAND_DISPLAY",
            "wayland-0",
            "--ro-bind",
            root / "bus",
            "/run/seat/bus",
            "--setenv",
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/run/seat/bus",
            package / "bin/formation-desktop",
            "--mac-lab",
        ]
    )
    db = home / "DATA/formation/mac-lab.sqlite3"

    def read():
        if db.exists():
            with closing(sqlite3.connect(f"file:{db}?mode=ro", uri=True)) as conn:
                item = conn.execute(
                    "SELECT doc FROM trials ORDER BY rowid DESC LIMIT 1"
                ).fetchone()
                return json.loads(item[0]) if item else {}
        return {}

    def expect(phase, state=None):
        def match():
            r = read()
            return r.get("phase") == phase and (
                state is None or (r.get("check") or {}).get("state") == state
            )

        p.until(match, phase + " " + str(state), 8)
        sleep(0.32)

    def paste(text):
        subprocess.run(
            ["wl-copy"], env=env, input=text, text=True, check=True, timeout=4
        )
        p.shortcut("v")
        sleep(0.2)

    with process(cmd, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        p.until(db.exists, "ledger", 20)
        sleep(0.7)
        assert not (home / ".grok/commands").exists()
        p.until(
            lambda: MINT * 30 in p.pixels("321,285 105x80"), "first Mac lab paint", 15
        )
        p.capture("mac-lab-start")
        primary(p)
        expect("prepared")
        assert not (home / ".grok/commands").exists()
        primary(p)
        expect("prepared", "signed_out")
        p.capture("mac-lab-blocked")
        write(home, "who", who)
        write(home, "usage", dict(usage, prepaidBalanceCents=1))
        primary(p)
        expect("prepared", "credits")
        p.capture("mac-lab-credit-veto")
        write(
            home,
            "usage",
            dict(
                usage,
                usedPercent=12.34,
                payAsYouGo={"mode": "unlimited", "usedCents": 0},
            ),
        )
        primary(p)
        expect("prepared", "unlimited")
        assert read()["check"]["remaining_basis_points"] == 8766
        assert read()["check"]["extras"]["auto_top_up"] is None
        p.capture("mac-lab-unlimited")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "390x844")
        sleep(0.45)
        p.capture("mac-lab-block-compact")
        assert p.pixels("376,95 8x700") == bytes.fromhex("101317") * (8 * 700)
        assert read()["phase"] == "prepared" and read()["agent"] is None
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        p.press("Home")
        sleep(0.35)
        write(home, "usage", usage)
        primary(p)
        expect("prepared", "needs_owner")
        p.capture("mac-lab-allowance")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "390x844")
        sleep(0.45)
        p.capture("mac-lab-compact")
        assert p.pixels("376,95 8x700") == bytes.fromhex("101317") * (8 * 700)
        p.press("Page_Down")
        p.capture("mac-lab-compact-end")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        p.press("Home")
        sleep(0.35)
        for y in (469, 510, 551, 592, 633):
            p.click(333, y)
        p.capture("mac-lab-consent")
        primary(p)
        p.capture("mac-lab-setup-review")
        assert read()["phase"] == "prepared"
        p.press("Escape")
        assert read()["phase"] == "prepared"
        primary(p)
        primary(p, right=True)
        expect("issued")
        assert clipboard(env).startswith(
            "Formation · Pocket Check · trial " + read()["key"]["id"]
        )
        p.capture("mac-lab-issued")

    # Restart without any automatic second handoff or account check.
    before = (home / ".grok/commands").read_bytes()
    with process(cmd, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        p.until(lambda: MINT * 23 in p.pixels("320,405 180x85"), "resume issued", 18)
        assert (home / ".grok/commands").read_bytes() == before
        p.click(400, 393)
        paste(AGENT)
        primary(p)
        expect("linked")
        p.capture("mac-lab-linked")
        primary(p)
        expect("linked", "needs_owner")
        for y in (549, 590, 631, 672, 713):
            p.click(333, y)
        p.capture("mac-lab-test-consent")
        primary(p)
        p.capture("mac-lab-transfer-review")
        primary(p, right=True)
        expect("transferred")
        assert clipboard(env).startswith("python3 -I -B - <<'FORMATION_POCKET'")
        p.capture("mac-lab-transferred")
        # A CLI result is synthetic. The test neither executes the clipboard
        # nor launches an app or browser.
        p.click(470, 449)
        returned = receipt(read())
        folder = home / "artifacts"
        folder.mkdir()
        screen = (OUT / "mac-lab-start.png").read_bytes()
        (folder / "screen.png").write_bytes(screen)
        write(
            folder,
            "summary.json",
            {
                "result": "Passed",
                "totalTestCount": 1,
                "passedTests": 1,
                "failedTests": 0,
                "skippedTests": 0,
            },
        )
        returned["screenshot_sha256"] = hashlib.sha256(screen).hexdigest()
        returned["summary_sha256"] = hashlib.sha256(
            (folder / "summary.json").read_bytes()
        ).hexdigest()
        write(folder, "receipt.json", returned)
        paste(json.dumps(returned))
        p.capture("mac-lab-paste")
        primary(p)
        p.until(lambda: read()["receipt"] is not None, "saved receipt", 7)
        sleep(0.35)
        p.capture("mac-lab-reported")
        after_record = read()
        p.click(1137, 665)
        p.until((root / "selection-1").exists, "cancel evidence picker", 6)
        sleep(0.35)
        assert read() == after_record
        p.click(1137, 665)
        p.until(lambda: read()["files_match"] is True, "matching evidence", 6)
        sleep(0.35)
        p.capture("mac-lab-files")
        (folder / "screen.png").write_bytes(b"changed")
        p.click(1137, 665)
        p.until(lambda: read()["files_match"] is False, "altered evidence", 6)
        sleep(0.35)
        p.capture("mac-lab-mismatch")
        p.click(370, 535)
        p.capture("mac-lab-stop-note")
        primary(p, right=True)
        expect("stop_requested")
        p.capture("mac-lab-stop-pending")
        p.click(373, 504)
        primary(p, right=True)
        expect("stopped")
        p.capture("mac-lab-usage-review")
        primary(p)
        primary(p, right=True)
        expect("reconciled")
        p.capture("mac-lab-closed")
        p.call("wl-copy", "--clear")
        assert not (db.parent / "chats.sqlite3").exists()
        assert not (home / "grok-build.log").exists()
    print(
        "PASS attended Mac trial, billing blocks, restart, receipt, evidence folder cancellation, matching and tampered files, stop and final review on private Wayland. Synthetic provider only."
    )


if __name__ == "__main__":
    check_native.OUT = OUT
    OUT.mkdir(parents=True, exist_ok=True)
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "check-mac-lab.log").open("w") as log,
        portal(Path(tmp), log),
        display(log) as env,
        process(["formation-test-pointer"], env, log),
    ):
        exercise(Path(tmp), env, log)
