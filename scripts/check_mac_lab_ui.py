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
from accessible import display, sandbox
from bench import HOSTS, ROOT, process
from check_assistants_ui import clipboard
from check_isolation import isolated_root, store_path
from check_local_ui import OUT
from check_mac_lab import AGENT, receipt, setup, write
from check_native import Walkthrough

CONSENT = (
    "This personal subscription matches",
    "Additional usage credit is zero",
    "Auto Top-up and all paid fallback are off",
    "Grok 4.7 · 256k · medium",
    "One empty macOS beta machine is included",
)


@contextmanager
def portal(folder, seat, log):
    """Serve the file chooser on the private session bus of this display."""
    (folder / "bus").symlink_to(Path(seat["XDG_RUNTIME_DIR"]) / "session-bus")
    env = {"HOME": str(folder), "LANG": "C.UTF-8", "PATH": os.environ["PATH"]}
    script = ROOT / "scripts/mac_lab_portal.py"
    with process([ROOT / "result-a11y/bin/python3", "-Bu", script, folder], env, log) as helper:
        for _ in range(200):
            if (folder / "ready").exists():
                break
            assert helper.poll() is None, "private portal exited"
            sleep(0.03)
        else:
            raise TimeoutError("private portal startup")
        yield


def primary(p, name):
    """Press the one filled action, which must stand out from its card."""
    p.until(
        lambda: p.filled(p.find(name, role="button")),
        "reviewed primary action " + name,
        7,
    )
    p.tap(name, role="button")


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
            *sandbox(env),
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
            lambda: p.filled(p.find("Prepare trial")), "first Mac lab paint", 15
        )
        p.capture("mac-lab-start")
        primary(p, "Prepare trial")
        expect("prepared")
        assert not (home / ".grok/commands").exists()
        primary(p, "Check subscription")
        expect("prepared", "signed_out")
        p.capture("mac-lab-blocked")
        write(home, "who", who)
        write(home, "usage", dict(usage, prepaidBalanceCents=1))
        primary(p, "Recheck subscription")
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
        primary(p, "Recheck subscription")
        expect("prepared", "unlimited")
        assert read()["check"]["remaining_basis_points"] == 8766
        assert read()["check"]["extras"]["auto_top_up"] is None
        p.capture("mac-lab-unlimited")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "390x844")
        sleep(0.45)
        p.capture("mac-lab-block-compact")
        margin = p.pixels("376,95 8x700")
        assert margin == margin[:3] * (8 * 700), "nothing may run past the narrow page"
        assert read()["phase"] == "prepared" and read()["agent"] is None
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        p.press("Home")
        sleep(0.35)
        write(home, "usage", usage)
        primary(p, "Recheck subscription")
        expect("prepared", "needs_owner")
        p.capture("mac-lab-allowance")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "390x844")
        sleep(0.45)
        p.capture("mac-lab-compact")
        margin = p.pixels("376,95 8x700")
        assert margin == margin[:3] * (8 * 700), "nothing may run past the narrow page"
        p.press("Page_Down")
        p.capture("mac-lab-compact-end")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        p.press("Home")
        sleep(0.35)
        for name in CONSENT:
            p.tap(name)
        p.capture("mac-lab-consent")
        primary(p, "Review setup brief")
        p.capture("mac-lab-setup-review")
        assert read()["phase"] == "prepared"
        p.press("Escape")
        assert read()["phase"] == "prepared"
        primary(p, "Review setup brief")
        primary(p, "Recheck & copy brief")
        expect("issued")
        assert clipboard(env).startswith(
            "Formation · Pocket Check · trial " + read()["key"]["id"]
        )
        p.capture("mac-lab-issued")

    # Restart without any automatic second handoff or account check.
    before = (home / ".grok/commands").read_bytes()
    with process(cmd, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        p.until(lambda: p.filled(p.find("Read & link agent")), "resume issued", 18)
        assert (home / ".grok/commands").read_bytes() == before
        p.tap("Grok agent ID", role="entry")
        paste(AGENT)
        primary(p, "Read & link agent")
        expect("linked")
        p.capture("mac-lab-linked")
        primary(p, "Check subscription")
        expect("linked", "needs_owner")
        for name in CONSENT:
            p.tap(name)
        p.capture("mac-lab-test-consent")
        primary(p, "Review test transfer")
        p.capture("mac-lab-transfer-review")
        primary(p, "Recheck & copy test")
        expect("transferred")
        assert clipboard(env).startswith("python3 -I -B - <<'FORMATION_POCKET'")
        p.capture("mac-lab-transferred")
        # A CLI result is synthetic. The test neither executes the clipboard
        # nor launches an app or browser.
        p.tap("Paste the simulator receipt JSON", role="entry")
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
        primary(p, "Record receipt")
        p.until(lambda: read()["receipt"] is not None, "saved receipt", 7)
        sleep(0.35)
        p.capture("mac-lab-reported")
        after_record = read()
        p.tap("Check local evidence files")
        p.until((root / "selection-1").exists, "cancel evidence picker", 6)
        sleep(0.35)
        assert read() == after_record
        p.tap("Check local evidence files")
        p.until(lambda: read()["files_match"] is True, "matching evidence", 6)
        sleep(0.35)
        p.capture("mac-lab-files")
        (folder / "screen.png").write_bytes(b"changed")
        p.tap("Check local evidence files")
        p.until(lambda: read()["files_match"] is False, "altered evidence", 6)
        sleep(0.35)
        p.capture("mac-lab-mismatch")
        p.tap("Stop requested")
        p.capture("mac-lab-stop-note")
        primary(p, "I requested a stop")
        expect("stop_requested")
        p.capture("mac-lab-stop-pending")
        p.tap("Confirm shutdown")
        primary(p, "I verified shutdown")
        expect("stopped")
        p.capture("mac-lab-usage-review")
        primary(p, "Review final billing")
        primary(p, "I verified included use")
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
        display(log) as env,
        portal(Path(tmp), env, log),
        process(["formation-test-pointer"], env, log),
    ):
        exercise(Path(tmp), env, log)
