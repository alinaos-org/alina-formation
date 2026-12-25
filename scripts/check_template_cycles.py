"""Close every template repeatedly on one synthetic seat and watch retained resources."""

import json
import socket
import sqlite3
import tempfile
from contextlib import closing
from pathlib import Path
from time import sleep

import check_live
import check_local
from bench import HOSTS, display, host_env, process, snapshot
from check_develop_ui import ready
from check_native import Walkthrough
from check_scheduler import counts


def cycle(home, seat, log, server, total=200):
    profile = home / "profile"
    root = profile / "DATA/formation"
    db = root / "chats.sqlite3"
    check_live.setup(home, root.parent)
    env = host_env(seat, "gpui", profile)
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    for tool in ("claude", "codex", "agy"):
        exe = home / tool
        exe.write_text(
            exe.read_text().replace(
                "root=Path.home()", "root=Path.home()\n(root/'opened').touch()"
            )
        )
    with process([*HOSTS["gpui"], "--develop"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        ready(p)
        # Compare the fixed heading, away from the blinking edit caret.
        title = "262,91 230x33"
        original = p.pixels(title)
        templates = {}
        for n in range(total + 1):
            if n:
                choice = (n - 1) % 5 + 1
                p.shortcut("i")
                p.until(lambda: p.pixels(title) != original, "opened template")
                p.shortcut(str(choice))
                # Match a separate heading per team after the first five choices.
                region = "258,226 300x36"
                if choice not in templates:
                    sample = p.pixels(region)
                    assert sample not in templates.values()
                    templates[choice] = sample
                p.until(
                    lambda region=region, chosen=templates[choice]: (
                        p.pixels(region) == chosen
                    ),
                    "selected template",
                )
                p.press("Escape")
                p.until(lambda: p.pixels(title) == original, "cancelled preview")
            if n % 10:
                continue
            sleep(0.18)
            pids, _, pss = snapshot(proc.pid)
            with closing(sqlite3.connect(f"file:{db}?mode=ro", uri=True)) as con:
                assert not con.execute("PRAGMA foreign_key_check").fetchall()
                for table in ["teams", "turns", "dev_tasks"]:
                    assert con.execute("SELECT count(*) FROM " + table).fetchone() == (
                        0,
                    )
            assert counts(root) == [0, 0, 0] and not server.seen
            assert not list(root.glob("*/opened"))
            data = [
                n,
                len(pids),
                round(pss, 2),
                sum(f.stat().st_size for f in root.glob("chats.sqlite3*")),
                len(list(Path(f"/proc/{proc.pid}/fd").iterdir())),
            ]
            print(
                json.dumps(
                    dict(
                        zip(
                            ("cycle", "processes", "pss_mib", "sqlite_bytes", "fds"),
                            data,
                            strict=True,
                        )
                    )
                ),
                flush=True,
            )
        assert len(templates) == 5


if __name__ == "__main__":
    if [name for _, name in socket.if_nameindex()] != ["lo"]:
        raise SystemExit("Run this test in a loopback-only namespace.")
    fixture = check_local.fixture()
    try:
        with (
            tempfile.TemporaryDirectory() as tmp,
            tempfile.TemporaryFile() as log,
            display(log) as seat,
        ):
            cycle(Path(tmp), seat, log, fixture)
    finally:
        fixture.release.set()
        fixture.shutdown()
        fixture.server_close()
