#!/usr/bin/env python3
"""Prove the two round decisions and replay a fixed offline recovery example."""

import argparse
import json
import random
import sqlite3
import sys
import tempfile
from contextlib import closing
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_rattle_goal as lab

SOURCE = {
    "round/BUILD.bazel": "60117c803bc0dde6071a9f278e54a9b0f2a852293ae1fc6a05a92f8d8dd89569",
    "round/src/main.rt": "a07f9b4070545c4b098d34425cedc052c3499928d6d4571b2ec24ed44198310c",
    "round/specs/Lib.antt": "d1a6afe5c54a7c6c2fbff7581ca0ef441d7772620c4eb4f586666129b98f4b99",
    "round/proofs/Lib.antt": "2424b0c1ff7beb7598c10cd1ad5c12ba502e3e56764f34bdae0fcb9377bf81a4",
}
MUTANTS = (
    ("slot", "observed != rev", "observed > rev"),
    ("streak", "upper <= 9500", "upper <= 9501"),
)


def prove(project):
    for rel, expected in SOURCE.items():
        data = (lab.ROOT / rel).read_bytes()
        lab.check(lab.digest(data) == expected, f"Unexpected change to {rel}")
        dest = project / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    source = project / "round/src/main.rt"
    good = source.read_text()
    lab.compile_program(project, package="round")
    try:
        for func, old, new in MUTANTS:
            lab.check(good.count(old) == 1, f"Expected one occurrence of {old}")
            source.write_text(good.replace(old, new))
            lab.compile_program(project, func, package="round")
            print(f"Rejected defective {func}.", file=sys.stderr, flush=True)
    finally:
        source.write_text(good)
    lab.compile_program(project, package="round")


def differential(binary):
    hi = (1 << 64) - 1
    rng = random.Random(19284)
    slots = [
        (3, 3, n, m, s, 0)
        for n in [0, 2, 3, 7, 8, hi]
        for m in [0, 1, 2, 3, hi]
        for s in [0, 1799, 1800, hi]
    ]
    slots.extend((3, 3, 0, 0, 1, flag) for flag in (1, 2, 4, 8, 16, hi))
    slots.extend((rev, seen, 0, 0, 0, 0) for rev in (0, 1, hi) for seen in (0, 1, hi))
    streaks = [
        (m, c, p, ratio)
        for m in [0, 2, 3, hi]
        for c in [0, 1, 2]
        for p in [20, 21, hi]
        for ratio in [0, 1, 9500, 9501, hi]
    ]
    for _ in range(128):
        rev = rng.getrandbits(64)
        slots.append(
            (rev, rev, rng.randrange(10), rng.randrange(5), rng.randrange(2000), 0)
        )
        streaks.append(
            (rng.randrange(6), 1, rng.randrange(16, 30), rng.randrange(9000, 9900))
        )
    for r, seen, n, m, s, flags in slots:
        eligible = (
            r == seen > 0 and n < 8 and m <= min(n, 2) and s < 1800 and flags == 0
        )
        actual = lab.execute(binary, "slot", r, seen, n, m, s, flags)
        lab.check(actual == (n + 1 if eligible else 0), "Slot mismatch")
    for m, c, p, ratio in streaks:
        win = c == 1 and p >= 21 and 0 < ratio <= 9500 and m < 3
        actual = lab.execute(binary, "streak", m, c, p, ratio)
        lab.check(actual == (0 if win else min(3, m + 1)), "Streak mismatch")
    bad = [
        (),
        ("slot", 1, 1, 0, 0, 0),
        ("streak", 1, 1, 21, hi + 1),
        ("other", 1, 1, 21, 8000),
        ("slot", -1, 1, 0, 0, 0, 0),
        ("streak", 1, 1, 21, 1, 1),
    ]
    for args in bad:
        lab.check(lab.execute(binary, *args) == 64, "Accepted malformed arguments")
    return {"slot": len(slots), "streak": len(streaks), "malformed": len(bad)}


def replay(binary, path):
    # One project. All events are synthetic. There are no workers, deployments,
    # clocks or accounts here. Close and reopen the database between every step.
    with closing(sqlite3.connect(path)) as db:
        db.executescript("""
            CREATE TABLE current(rev INTEGER, seconds INTEGER, paused INTEGER);
            INSERT INTO current VALUES(1,0,0);
            CREATE TABLE attempts(
                ticket TEXT PRIMARY KEY, rev INTEGER, slot INTEGER, misses INTEGER,
                outcome TEXT DEFAULT 'pending', UNIQUE(rev,slot)
            );
        """)

    def event(kind, *args):
        with closing(sqlite3.connect(path)) as db, db:
            db.execute("BEGIN IMMEDIATE")
            rev, elapsed, paused = db.execute("SELECT * FROM current").fetchone()
            if kind == "edit":
                if args[0] <= rev:
                    return False
                db.execute("UPDATE current SET rev=?,seconds=0", args)
                return True
            if kind == "pause":
                db.execute("UPDATE current SET paused=?", args)
                return True
            key, *values = args
            prior = db.execute(
                "SELECT rev,misses,outcome FROM attempts WHERE ticket=?", (key,)
            ).fetchone()
            if kind == "reserve":
                if prior:
                    return 0
                observed, seconds, blocked = values
                if observed == rev:
                    db.execute("UPDATE current SET seconds=max(?,seconds)", (seconds,))
                pending = db.execute(
                    "SELECT 1 FROM attempts WHERE outcome='pending'"
                ).fetchone()
                last = db.execute(
                    "SELECT slot,misses FROM attempts WHERE rev=? ORDER BY slot DESC LIMIT 1",
                    (rev,),
                ).fetchone()
                n, m = last or (0, 0)
                stop = bool(paused or pending or blocked or seconds < elapsed)
                slot = lab.execute(
                    binary, "slot", rev, observed, n, m, seconds, int(stop)
                )
                if slot:
                    db.execute(
                        "INSERT INTO attempts(ticket,rev,slot,misses) VALUES(?,?,?,?)",
                        (key, rev, slot, m),
                    )
                return slot
            lab.check(kind == "finish", "Invalid fixture")
            if not prior or prior[2] != "pending":
                return "ignored"
            old, m, _ = prior
            if rev != old or paused:
                outcome = "retired"
            else:
                m = lab.execute(binary, "streak", m, *values)
                outcome = "qualified" if m == 0 else "missed"
            db.execute(
                "UPDATE attempts SET outcome=?,misses=? WHERE ticket=?",
                (outcome, m, key),
            )
            return outcome

    def expect(expected, *args):
        actual = event(*args)
        lab.check(actual == expected, f"{args} gave {actual}, expected {expected}")

    win = (1, 21, 9500)
    expect(1, "reserve", "lost", 1, 0, 0)
    expect(0, "reserve", "lost", 1, 0, 0)
    expect(0, "reserve", "duplicate", 1, 1, 0)
    expect(True, "edit", 2)
    expect(False, "edit", 2)
    expect(0, "reserve", "unresolved", 2, 0, 0)
    expect("retired", "finish", "lost", *win)
    expect("ignored", "finish", "lost", *win)
    expect(0, "reserve", "stale", 1, 1800, 0)
    expect(0, "reserve", "no-route", 2, 1, 1)
    for i, result in enumerate([(1, 21, 9501), (0, 21, 100), (1, 20, 9000)], 1):
        expect(i, "reserve", f"miss-{i}", 2, 10 * i, 0)
        expect("missed", "finish", f"miss-{i}", *result)
        expect("ignored", "finish", f"miss-{i}", *win)
    expect(0, "reserve", "plateau", 2, 31, 0)
    expect(True, "edit", 3)
    expect(True, "pause", 1)
    expect(0, "reserve", "paused", 3, 1, 0)
    expect(True, "pause", 0)
    for i in range(1, 9):
        expect(i, "reserve", f"gain-{i}", 3, i, 0)
        expect("qualified", "finish", f"gain-{i}", *win)
    expect(0, "reserve", "ninth", 3, 9, 0)
    expect(True, "edit", 4)
    expect(0, "reserve", "expired", 4, 1800, 0)
    expect(0, "reserve", "clock-regressed", 4, 1799, 0)
    with closing(sqlite3.connect(path)) as db:
        totals = dict(
            db.execute(
                "SELECT outcome,count(*) FROM attempts GROUP BY outcome ORDER BY outcome"
            )
        )
        lab.check(totals == {"retired": 1, "missed": 3, "qualified": 8}, "Bad journal")
        return totals


def run(project):
    prove(project)
    report = {
        "schema": "formation.round-example/1",
        "source": SOURCE,
        "rejected": [f for f, _, _ in MUTANTS],
        "builds": {},
    }
    for name in ("round", "round.o3"):
        binary = project / "bazel-bin/round" / name
        with tempfile.TemporaryDirectory() as tmp:
            report["builds"][name] = {
                "sha256": lab.digest(binary.read_bytes()),
                "differential": differential(binary),
                "synthetic_attempts": replay(binary, Path(tmp) / "round.sqlite"),
            }
    return report


if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__).parse_args()
    if project := lab.offline_project(__file__):
        print(json.dumps(run(project), indent=2))
