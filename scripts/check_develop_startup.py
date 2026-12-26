"""Interleave two trusted desktop packages against the same synthetic v22 history."""

import argparse
import hashlib
import itertools
import json
import shutil
import socket
import sqlite3
import sys
import tempfile
from contextlib import closing, nullcontext
from pathlib import Path
from statistics import median
from unittest.mock import patch

import check_local
from bench import HOSTS, display
from check_startup import seed, trial


def contents(path, version):
    digest = hashlib.sha256()
    with closing(sqlite3.connect(path)) as db:
        assert db.execute("PRAGMA user_version").fetchone() == (version,)
        assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
        for name, width in [("threads", 500), ("turns", 10000)]:
            result = db.execute(f"SELECT * FROM {name} ORDER BY id").fetchall()
            assert len(result) == width
            digest.update(json.dumps(result).encode())
    return digest.digest()


def copy_to(source, home):
    target = home / "DATA/formation/chats.sqlite3"
    target.parent.mkdir(parents=True, mode=0o700)
    shutil.copy(source, target)
    return target


def measure(previous, current, reuse=False):
    if [name for _, name in socket.if_nameindex()] != ["lo"]:
        raise SystemExit("Run this test in a loopback-only namespace.")
    if previous == current:
        raise SystemExit("Select two distinct packages.")
    for package in previous, current:
        for exe in ("formation-desktop", "formation-local"):
            assert (package / "bin" / exe).is_file()
    with tempfile.TemporaryDirectory() as folder, tempfile.TemporaryFile() as log:
        root = Path(folder)
        with patch.object(check_local, "WORKER", previous / "bin/formation-local"):
            original = seed(root / "previous")
        expected = contents(original, 22)
        after = root / "migrated"
        migrated = copy_to(original, after)
        with patch.object(check_local, "WORKER", current / "bin/formation-local"):
            check_local.call(
                {"HOME": str(after), "XDG_DATA_HOME": str(after / "DATA")},
                op="history",
                id=None,
            )
        assert contents(migrated, 32) == expected
        cases = {
            "previous": (previous, original, 22),
            "upgrade": (current, original, 32),
            "current": (current, migrated, 32),
        }
        # One warmup followed by five complete cycles of the six orders.
        orders = [tuple(cases), *list(itertools.permutations(cases)) * 5]
        rows = []
        for number, order in enumerate(orders):
            record = {}
            for condition in order:
                package, source, version = cases[condition]
                profile = (
                    nullcontext(root / "warm" / condition)
                    if reuse
                    else tempfile.TemporaryDirectory(dir=root)
                )
                with profile as temp:
                    home = Path(temp)
                    db = copy_to(source, home)
                    with (
                        patch.dict(HOSTS, gpui=[package / "bin/formation-desktop"]),
                        display(log) as seat,
                    ):
                        sample = trial(home, seat, log)
                    assert contents(db, version) == expected
                    with closing(sqlite3.connect(db)) as conn:
                        assert conn.execute(
                            "SELECT count(*) FROM projects WHERE name='x'"
                        ).fetchone() == (1,)
                    record[condition] = sample
                    if reuse:
                        # Reset only the synthetic database. Reuse this condition's
                        # own desktop caches across otherwise independent launches.
                        shutil.rmtree(home / "DATA")
            print(number, record, file=sys.stderr, flush=True)
            if number:
                rows.append(record)
        assert contents(original, 22) == contents(migrated, 32) == expected
    summary = {}
    for name in cases:
        values = list(zip(*(r[name] for r in rows), strict=True))
        summary[name] = {
            "median_ms": [round(median(column), 2) for column in values],
            "p95_ms": [sorted(column)[28] for column in values],
        }
        if name != "previous":
            summary[name]["median_paired_delta_ms"] = [
                round(median(r[name][i] - r["previous"][i] for r in rows), 2)
                for i in range(2)
            ]
    return {
        "schema": "formation.develop-startup/1",
        "previous": previous.name,
        "current": current.name,
        "scenario": "Synthetic library. 500 chats and 10000 turns. Reused caches on private Wayland. Other work may run concurrently."
        if reuse
        else "Synthetic library. 500 chats and 10000 turns. Fresh profile on private Wayland. Other work may run concurrently.",
        "units": ["title_visible_ms", "project_saved_ms"],
        "samples_per_condition": len(rows),
        "summary": summary,
        "trials": rows,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--previous",
        type=Path,
        required=True,
        help="Trusted pre-Develop v22 package root",
    )
    parser.add_argument(
        "--current", type=Path, default=Path("result"), help="Trusted v31 package root"
    )
    parser.add_argument(
        "--reuse",
        action="store_true",
        help="Keep a separate graphics cache per condition",
    )
    args = parser.parse_args()
    report = measure(
        args.previous.resolve(strict=True),
        args.current.resolve(strict=True),
        args.reuse,
    )
    print(json.dumps(report, indent=2, ensure_ascii=False))
