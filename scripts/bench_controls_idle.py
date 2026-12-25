"""Measure a real GPUI review left idle for five minutes on an isolated Wayland seat.

Run from the checkout with result-tools linked to the test tools, under
a private network namespace. Takes the trusted desktop package as argument.
"""

import argparse
import hashlib
import json
import socket
import sqlite3
import tempfile
from contextlib import closing
from pathlib import Path
from time import monotonic, sleep

from bench import TICKS, display, host_env, process, snapshot
from check_controls_ui import LENS, MINT, Walkthrough, locked


def read_sample(pid, start):
    before = monotonic()
    pids, ticks, pss = snapshot(pid)
    # Include CPU of the worker after the desktop reaps it. No child
    # process exits at either endpoint of the timed interval.
    parent = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    total = ticks + int(parent[13]) + int(parent[14])
    return {
        "elapsed_seconds": round(before - start, 3),
        "processes": len(pids),
        "cpu_ticks": total,
        "pss_mib": round(pss, 2),
    }


def observe(root, seat, log, app):
    env = host_env(seat, "gpui", root / "profile")
    env.update(HOME=str(root))
    path = root / "profile/DATA/formation/chats.sqlite3"
    with process([app / "bin/formation-desktop", "--controls"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)

        def command_bar():
            return p.pixels("0,740 1440x220").count(MINT) > 1900

        def visible():
            return p.pixels("0,0 1440x960").count(LENS) > 10000

        def cleared():
            return p.pixels("0,0 1440x960").count(LENS) == 0

        locked(p)
        assert not path.exists()
        p.press("F5")
        p.shortcut("3")
        p.shortcut("Return")
        p.until(command_bar, "review input")
        p.type_text("New project Private test")
        p.shortcut("Return")
        p.until(visible, "unconfirmed AR preview")
        start = monotonic()
        samples = []
        for t in range(0, 301, 5):
            sleep(max(0, start + t - monotonic()))
            samples.append(read_sample(proc.pid, start))
            if t == 25:
                assert visible()
            elif t in (35, 115):
                assert cleared() and command_bar()
            elif t in (125, 300):
                assert cleared() and not command_bar()
                locked(p)
        assert samples[0]["processes"] == samples[23]["processes"] == 2
        assert samples[25]["processes"] == samples[-1]["processes"] == 1
        # After idle lock neither a stale confirmation nor re-entry may save.
        p.shortcut("y")
        p.shortcut("Return")
        p.until(command_bar, "re-enter after idle")
        p.shortcut("y")
        p.shortcut("l")
        locked(p)
        with closing(sqlite3.connect(f"file:{path}?mode=ro", uri=True)) as db:
            for table in ("control_changes", "turns"):
                assert db.execute(f"SELECT count(*) FROM {table}").fetchone() == (0,)
    cpu = samples[-1]["cpu_ticks"] - samples[0]["cpu_ticks"]
    seconds = samples[-1]["elapsed_seconds"] - samples[0]["elapsed_seconds"]
    return {
        "schema": "formation.local-controls-idle/1",
        "desktop_sha256": hashlib.sha256(
            (app / "bin/formation-gpui").read_bytes()
        ).hexdigest(),
        "method": "One unattended AR preview, 1440x960 private headless Wayland. GPUI and child only. CPU includes reaped worker. Each row samples process count, cumulative CPU ticks and proportional set size. No hardware or provider.",
        "observations": "Displayed at 25 s. Cleared by 35 s. Session open at 115 s, locked and worker gone at 125 s. Still locked at 300 s. Re-entry succeeded. No saved edit or turn.",
        "ticks_per_second": TICKS,
        "percent_of_one_core": round(100 * cpu / TICKS / seconds, 3),
        "peak_sampled_pss_mib": max(r["pss_mib"] for r in samples),
        "samples": samples,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    package = parser.parse_args().package.resolve(strict=True)
    if not __debug__ or {n for _, n in socket.if_nameindex()} != {"lo"}:
        raise SystemExit("Use an isolated network namespace and enable assertions.")
    with (
        tempfile.TemporaryDirectory(prefix="formation-idle-") as home,
        tempfile.TemporaryFile() as log,
        display(log) as seat,
    ):
        print(json.dumps(observe(Path(home), seat, log, package), indent=2))
