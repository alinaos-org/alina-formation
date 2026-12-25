"""Observe the package from a keyboard action to painted scorecards on private Sway.

All times are upper bounds including keyboard simulation and pixel polling.
A full run opens and closes 100 scorecards then leaves one open for 300 s.
"""

import argparse
import json
import sqlite3
import subprocess
import tempfile
from math import ceil
from pathlib import Path
from time import monotonic, sleep

import check_native
from bench import TICKS, snapshot
from check_local import fixture
from check_local_ui import OUT, desktop
from check_score_load import seed


def summary(samples):
    ordered = sorted(samples)
    return {
        "count": len(ordered),
        "median_ms": round(ordered[ceil(0.50 * len(ordered)) - 1], 1),
        "p95_ms": round(ordered[ceil(0.95 * len(ordered)) - 1], 1),
        "max_ms": round(ordered[-1], 1),
    }


def resources(pid):
    """Sample the test app between requests. Never read paths or descriptor data."""
    proc = Path("/proc") / str(pid)
    anonymous = next(
        int(line.split()[1])
        for line in (proc / "smaps_rollup").read_text().splitlines()
        if line.startswith("Pss_Anon:")
    )
    return {
        "anonymous_pss_kib": anonymous,
        "threads": sum(1 for _ in (proc / "task").iterdir()),
        "descriptors": sum(1 for _ in (proc / "fd").iterdir()),
    }


def run(home, log, cycles, idle):
    data = home / "profile/DATA"
    seed(data)
    file = data / "formation/chats.sqlite3"
    with desktop(home, log) as p:

        def key(*args):
            # The normal walkthrough pauses after each input for screenshots.
            # In this measurement, start polling as soon as wtype exits.
            subprocess.run(["wtype", *args], env=p.env, check=True, timeout=3)

        def library():
            return p.pixels("1030,210 185x48").count(bytes.fromhex("80e0c7")) > 600

        def scores():
            return p.pixels("270,374 518x126").count(bytes.fromhex("80e0c7")) > 600

        p.until(library, "library in large project")
        assert not scores()
        entered, exited, usage = [], [], []
        for n in range(cycles + 1):
            if n % 10 == 0 or n == cycles:
                sleep(0.15)
                pids, _, pss = snapshot(p.proc.pid)
                size = sum(i.stat().st_size for i in file.parent.glob("chats.sqlite3*"))
                usage.append(
                    {
                        "cycle": n,
                        "processes": len(pids),
                        "pss_mib": round(pss, 2),
                        "sqlite_bytes": size,
                        **resources(p.proc.pid),
                    }
                )
                print(usage[-1], flush=True)
            start = monotonic()
            key("-M", "ctrl", "-k", "p", "-m", "ctrl")
            p.until(scores, "painted completion bar", timeout=15)
            elapsed = (monotonic() - start) * 1000
            if n == cycles:
                break
            entered.append(elapsed)
            start = monotonic()
            key("-k", "Escape")
            p.until(library, "back in the same project", timeout=15)
            exited.append((monotonic() - start) * 1000)
        p.capture("loaded-dashboard")
        print("Open", summary(entered), "return", summary(exited), flush=True)
        sleep(1.0)
        pids, start_ticks, memory = snapshot(p.proc.pid)
        start = monotonic()
        peaks = [memory]
        while (wait := idle - (monotonic() - start)) > 0:
            sleep(min(wait, 10))
            current, ticks, memory = snapshot(p.proc.pid)
            assert pids == current and len(current) == 1
            peaks.append(memory)
        elapsed = monotonic() - start
        assert scores()
        with sqlite3.connect(file.as_uri() + "?mode=ro", uri=True) as db:
            assert db.execute("select count(*) from turns").fetchone() == (10000,)
            assert db.execute("pragma integrity_check").fetchone() == ("ok",)
            assert not db.execute("pragma foreign_key_check").fetchall()
        return {
            "format": "formation-dashboard-trial/v1",
            "conditions": "Synthetic 2500 chats, 10000 attempts. Private Sway. Includes wtype and grim.",
            "open": summary(entered),
            "back": summary(exited),
            "open_ms": entered,
            "back_ms": exited,
            "samples": usage,
            "idle": {
                "seconds": round(elapsed, 2),
                "one_core_pct": round((ticks - start_ticks) * 100 / TICKS / elapsed, 4),
                "pss_first_mib": round(peaks[0], 2),
                "pss_last_mib": round(peaks[-1], 2),
                "pss_max_mib": round(max(peaks), 2),
                "samples": len(peaks),
            },
        }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cycles", type=int, default=100)
    parser.add_argument("--idle", type=int, default=300)
    args = parser.parse_args()
    if args.cycles <= 0 or args.idle <= 0:
        parser.error("Use positive cycles and idle time in seconds.")
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as temp,
        (OUT / "dashboard-load.log").open("w") as log,
    ):
        server = fixture()
        try:
            report = run(Path(temp), log, args.cycles, args.idle)
            assert not any(path == "/api/chat" for path, _ in server.seen)
            dest = OUT / "dashboard-load.json"
            dest.write_text(json.dumps(report, indent=2) + "\n")
            print("Idle", report["idle"], "saved numeric summary in", dest)
        finally:
            server.shutdown()
            server.server_close()
