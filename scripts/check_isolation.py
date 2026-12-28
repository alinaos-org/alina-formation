"""Exercise the Nix package in a temporary Linux root on a private Wayland seat.

The application sees its closure, a software driver, fonts, the private Wayland
socket and a disposable profile. The test controller remains outside that root.
No account, real seat, user profile, installed client or network is needed.
"""

import configparser
import json
import sqlite3
import subprocess
import tempfile
from contextlib import closing
from pathlib import Path
from time import sleep

from accessible import display, ground, sandbox
from bench import ROOT, process
from check_local_ui import project_ready
from check_native import Walkthrough
from check_score_load import seed
from check_scores_ui import score_bar

TOOLS = ROOT / "result-isolation"
OUT = ROOT / "target/isolated-package"


def store_path(path):
    absolute = path.resolve(strict=True)
    pkg = absolute.relative_to("/nix/store").parts[0]
    return Path("/nix/store") / pkg


def closure(*packages):
    data = subprocess.check_output(
        ["nix-store", "--query", "--requisites", *packages], text=True, timeout=20
    )
    paths = sorted(set(data.splitlines()))
    assert paths and all(Path(s).parent == Path("/nix/store") for s in paths)
    return paths


def check_cards(p):
    # Every card ends in its own details button. Only the last cell is vacant.
    cards = [e for e in p.elements() if e.role == "button" and e.name.endswith("Open details.")]
    top, bottom = ([e for e in cards if e.y == y] for y in sorted({e.y for e in cards}))
    edges = [[(e.x, e.x + e.w) for e in row] for row in (top, bottom)]
    assert len(top) == 3 and edges[0][:2] == edges[1], edges

    # The two local versions share a name and the first hex digit of their tag.
    # The upper part of a card holds its labels, above anything measured.
    period = p.find("Period 30 days")
    above = p.place(period)[1] + p.place(period)[3]

    def labels(card):
        x, y, w, _ = p.place(card)
        w, h = round(w), round((y - above) * 0.3)
        raw = p.pixels(f"{round(x)},{round(above)} {w}x{h}")
        base = ground(raw)
        inked = {
            divmod(i // 3, w)
            for i in range(0, len(raw), 3)
            if max(abs(a - b) for a, b in zip(raw[i : i + 3], base, strict=True)) > 60
        }
        assert len(inked) > 150, len(inked)
        left = min(x for _, x in inked)
        return {(y, x - left) for y, x in inked}

    assert top[0].name.split("·")[0] == top[1].name.split("·")[0]
    first, second = labels(top[0]), labels(top[1])
    # Cards of an uneven width can place the same text one pixel apart.
    differ = min(len(first ^ {(y, x + by) for y, x in second}) for by in (-1, 0, 1))
    assert differ > 40, differ
    print(
        "Both rows aligned. The two installed versions have different visible labels."
    )


def isolated_root(root, package):
    """Expose only the package, test graphics and a disposable home."""
    fonts = (TOOLS / "fonts").resolve(strict=True)
    driver = (TOOLS / "driver.json").resolve(strict=True)
    app = closure(package)
    all_paths = closure(package, store_path(fonts), store_path(driver))
    print(
        f"{len(app)} application paths and {len(all_paths) - len(app)} graphics and font paths."
    )
    home = root / "private"
    home.mkdir(mode=0o700)
    config = root / "fonts.conf"
    config.write_text(
        f"<fontconfig><dir>{fonts}</dir><cachedir>/profile/.cache/fontconfig</cachedir></fontconfig>"
    )
    cmd = [
        TOOLS / "bin/bwrap",
        "--unshare-all",
        "--die-with-parent",
        "--clearenv",
        "--dev",
        "/dev",
        "--proc",
        "/proc",
        "--tmpfs",
        "/tmp",
        "--bind",
        home,
        "/profile",
        "--chdir",
        "/profile",
        "--ro-bind",
        config,
        "/etc/fonts/fonts.conf",
        "--perms",
        "0700",
        "--dir",
        "/run/seat",
    ]
    for path in all_paths:
        cmd.extend(["--ro-bind", path, path])
    for key, value in {
        "HOME": "/profile",
        "XDG_DATA_HOME": "/profile/DATA",
        "XDG_RUNTIME_DIR": "/run/seat",
        "VK_DRIVER_FILES": driver,
        "FONTCONFIG_FILE": "/etc/fonts/fonts.conf",
        "LANG": "C.UTF-8",
        "PATH": "/empty",
    }.items():
        cmd.extend(["--setenv", key, value])

    return home, cmd


def menu_commands(package):
    app_id = "dev.alina.formation.gpui"
    launcher = package / "share/applications" / f"{app_id}.desktop"
    icon = package / "share/icons/hicolor/128x128/apps" / f"{app_id}.png"
    assert icon.read_bytes() == (ROOT / "desktop/tauri/icons/icon.png").read_bytes()
    entry = configparser.ConfigParser(interpolation=None)
    entry.read_string(launcher.read_text())
    main = entry["Desktop Entry"]
    assert main["Type"] == "Application" and main["Terminal"] == "false"
    assert main["Icon"] == main["StartupWMClass"] == app_id
    assert main["Actions"] == "Runs;Local;Develop;Controls;Subscriptions;Assistants;Demo;"
    commands = {}
    for key, flags in (
        ("Entry", []),
        ("Action Runs", ["--runs"]),
        ("Action Local", ["--local"]),
        ("Action Develop", ["--develop"]),
        ("Action Controls", ["--controls"]),
        ("Action Subscriptions", ["--subscriptions"]),
        ("Action Assistants", ["--assistants"]),
        ("Action Demo", ["--demo"]),
    ):
        command = entry[f"Desktop {key}"]["Exec"].split()
        assert command == [str(package / "bin/formation-desktop"), *flags]
        commands[key] = command
    print("Launcher, icon and all eight package-pinned commands match.")
    return commands


def trial(root, log):
    package = store_path(ROOT / "result")
    commands = menu_commands(package)
    worker = package / "bin/formation-local"
    home, cmd = isolated_root(root, package)

    def run(*args, restored=False):
        dest = ["--setenv", "XDG_DATA_HOME", "/profile/restored"] if restored else []
        return subprocess.check_output(
            [*cmd, *dest, worker, *args], stderr=log, timeout=15
        )

    assert not (home / "DATA").exists()
    baseline = json.loads(run("--support"))
    print("Initial support status", baseline["database"])
    assert baseline["database"] == "missing"
    assert not (home / "DATA/formation/chats.sqlite3").exists()
    seed(home / "DATA")
    path = home / "DATA/formation/chats.sqlite3"
    # A long, reused tag and two prefixed digests with the same first hex
    # digit used to hide the difference between the first two cards.
    tag = "formation-example-long-model-name-for-the-local-scorecard:latest"
    versions = ["sha256:" + "abcd1234" * 8, "sha256:" + "acbd5678" * 8]
    with closing(sqlite3.connect(path)) as db, db:
        for previous, version in zip(("a", "b"), versions, strict=True):
            for table in ("threads", "live_routes"):
                db.execute(
                    f"UPDATE {table} SET model=?,digest=? WHERE digest=?",
                    [tag, version, previous * 64],
                )
        assert db.execute(
            "SELECT count(DISTINCT digest) FROM project_scores WHERE model=?", [tag]
        ).fetchone() == (2,)
    with display(log) as env, process(["formation-test-pointer"], env, log):
        socket = Path(env["XDG_RUNTIME_DIR"]) / env["WAYLAND_DISPLAY"]
        assert socket.is_socket()
        launch = [
            *cmd,
            "--ro-bind",
            socket,
            "/run/seat/wayland-0",
            "--setenv",
            "WAYLAND_DISPLAY",
            "wayland-0",
            *sandbox(env),
            *commands["Action Local"],
        ]
        with process(launch, env, log) as proc, closing(sqlite3.connect(path)) as db:
            p = Walkthrough(env, "gpui", proc)
            p.until(lambda: project_ready(p, path), "isolated project", timeout=25)
            sleep(0.35)
            p.shortcut("p")
            p.until(
                lambda: p.shows("Model performance", role="panel") and score_bar(p, "Ollama"),
                "isolated performance card",
                timeout=12,
            )
            p.call("grim", str(OUT / "scorecard.png"))
            check_cards(p)
            p.press("Escape")
            sleep(0.45)
            p.tap("New project")
            p.type_text("Disposable")
            p.press("Return")
            p.until(
                lambda: db.execute(
                    "SELECT 1 FROM projects WHERE name='Disposable'"
                ).fetchone(),
                "new project saved by isolated worker",
            )
            p.call("swaymsg", "kill")
            assert proc.wait(timeout=10) == 0
    report = json.loads(run("--support"))
    assert report["database"] == "ready"
    assert report["totals"]["projects"] == 2 and report["totals"]["turns"] == 10000
    run("--backup", "/profile/backup.sqlite3")
    with closing(sqlite3.connect(home / "backup.sqlite3")) as c:
        assert c.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert c.execute("SELECT count(*) FROM projects").fetchone() == (2,)
    run("--restore", "/profile/backup.sqlite3", restored=True)
    assert json.loads(run("--support", restored=True)) == report
    with closing(sqlite3.connect(home / "restored/formation/chats.sqlite3")) as db:
        assert db.execute(
            "SELECT count(*) FROM projects WHERE name='Disposable'"
        ).fetchone() == (1,)
        assert db.execute("SELECT count(*) FROM turn_metrics").fetchone() == (10000,)
    print(
        "Packaged scorecard, typed project, restart diagnostics, backup and restore passed in a clean temporary root."
    )


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Use Python without -O to enable the checks.")
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as d, (OUT / "seat.log").open("w") as log:
        trial(Path(d), log)
