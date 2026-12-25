"""Sample a locked controls window after 100 private sessions on a test seat."""

import argparse
import hashlib
import json
import socket
import tempfile
from pathlib import Path
from time import sleep

from bench import display, host_env, process, snapshot
from check_controls_ui import LENS, MINT, Walkthrough, locked


def measure(app, home, seat, log):
    env = host_env(seat, "gpui", home / "profile")
    env.update(HOME=str(home))
    folder = home / "profile/DATA/formation"
    with process([app / "bin/formation-desktop", "--controls"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        locked(p)
        p.press("F5")
        points = []
        bar, area = "0,740 1440x220", "0,0 1440x960"
        for n in range(101):
            p.shortcut("Return")
            p.until(lambda: p.pixels(bar).count(MINT) > 1900, "open session")
            p.call("wtype", "Status")
            p.shortcut("Return")
            p.until(lambda: p.pixels(area).count(LENS) > 10000, "AR result")
            p.shortcut("l")
            p.until(lambda: p.pixels(area).count(LENS) == 0, "cleared")
            p.until(lambda: p.pixels(bar).count(MINT) < 500, "locked")
            if n % 10:
                continue
            sleep(0.4)
            pids, _, pss = snapshot(proc.pid)
            assert pids == {proc.pid}
            files = list(folder.glob("chats.sqlite3*"))
            assert files
            points.append(
                {
                    "cycles": n,
                    "pss_mib": round(pss, 2),
                    "processes": len(pids),
                    "open_fds": len(list(Path(f"/proc/{proc.pid}/fd").iterdir())),
                    "library_bytes": sum(f.stat().st_size for f in files),
                }
            )
        return {
            "schema": "formation.local-controls-cycles/1",
            "desktop_sha256": hashlib.sha256(
                (app / "bin/formation-gpui").read_bytes()
            ).hexdigest(),
            "method": "Same process on a private 1440x960 seat. One warmup then 100 inspect, show status and lock cycles in a disposable empty library. Sample the locked process and SQLite files every ten cycles.",
            "samples": points,
        }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    package = parser.parse_args().package.resolve(strict=True)
    if not __debug__ or {n for _, n in socket.if_nameindex()} != {"lo"}:
        raise SystemExit("Use an isolated network namespace and enable assertions.")
    with (
        tempfile.TemporaryDirectory(prefix="formation-cycles-") as home,
        tempfile.TemporaryFile() as log,
        display(log) as seat,
    ):
        print(json.dumps(measure(package, Path(home), seat, log), indent=2))
