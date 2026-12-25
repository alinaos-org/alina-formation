"""Time database visibility, text pixels and pointer response on one synthetic seat.

Use only the loopback namespace described in README. A private child trace
observes sync syscalls of the test executable. No live desktop or provider
is observed. Trace files are discarded with the temporary directory.
"""

import argparse
import json
import re
import sqlite3
import tempfile
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing, contextmanager
from hashlib import sha256
from itertools import pairwise
from pathlib import Path
from time import monotonic, sleep, time
from unittest.mock import patch

import bench
from check_dashboard_load import summary
from check_stream_load import OUT, observer, pointer, readings, run

# Twelve unperturbed trials and two of each positive control. Keep their
# measurements separate even when a control happens to have a short delay.
ORDER = (
    "ordinary",
    "reader",
    "ordinary",
    "ordinary",
    "ordinary",
    "ordinary",
    "writer",
    "ordinary",
    "ordinary",
    "writer",
    "ordinary",
    "ordinary",
    "ordinary",
    "ordinary",
    "reader",
    "ordinary",
)
SYNC = re.compile(
    r"([0-9]+\.[0-9]+) (?:fdata|f)sync\(\d+<[^>]*chats\.sqlite3(-wal)?>\)\s*= 0 <([0-9.]+)>"
)
MARKER = 2  # Third of 16, sent about 1 second into the stream.


def until(deadline):
    sleep(max(0, deadline - monotonic()))


class Trial:
    def __init__(self, mode):
        self.mode = mode
        self.reads = []
        self.hold = None

    @contextmanager
    def prepare(self, p):
        with observer(p, "stream") as read_frame:
            assert read_frame() == [0, 0]
            self.frame = read_frame
            yield

    def before_read(self, server):
        now = monotonic()
        if self.mode == "reader" and not self.hold and now >= server.start + 0.86:
            # Pause before SELECT, without an open transaction.
            until(server.start + 1.35)
            self.hold = (now, monotonic())
        self.reads.append(monotonic())

    def block(self, path):
        # Only the disposable database supplied by the private seat.
        with closing(sqlite3.connect(path.as_uri() + "?mode=rw", uri=True)) as db:
            until(self.start + 0.86)
            db.execute("BEGIN IMMEDIATE")
            acquired = monotonic()
            until(self.start + 1.35)
            db.rollback()
            self.hold = (acquired, monotonic())

    def measure(self, path, p, server, sample):
        self.start = server.start
        self.wall = time() - monotonic()
        with ThreadPoolExecutor(max_workers=2) as pool:
            blocker = pool.submit(self.block, path) if self.mode == "writer" else None
            painted = pool.submit(readings, self.frame, server)
            hover = pointer(p, server, sample)
            text = painted.result(timeout=5)
            if blocker:
                blocker.result()
        if abs(time() - monotonic() - self.wall) > 0.003:
            raise RuntimeError("System clock moved during observation")
        self.markers = [[self.elapsed(t) for t in lane[::25]] for lane in server.times]
        return {
            **hover,
            "from_client_ms": text["from_client_ms"],
            "text_polls_ms": text["capture_ms"],
        }

    def elapsed(self, t):
        return round((t - self.start) * 1000, 3)

    def record(self, data, trace):
        # Store timing and whether the file is the write-ahead log only.
        syncs = []
        for line in trace.read_text().splitlines():
            if "chats.sqlite3" not in line:
                continue
            match = SYNC.search(line)
            if not match:
                raise ValueError("Unrecognized SQLite sync observation")
            start = self.elapsed(float(match[1]) - self.wall)
            if -100 <= start < 8100:
                syncs.append([start, round(float(match[3]) * 1000, 3), bool(match[2])])
        if len(syncs) < 100:
            raise ValueError("Too few sync observations")
        gaps = [
            [self.elapsed(a), round(1000 * (b - a), 3)] for a, b in pairwise(self.reads)
        ]
        return {
            "mode": self.mode,
            "hold_ms": [self.elapsed(t) for t in self.hold] if self.hold else None,
            "client_ms": self.markers,
            "committed_ms": [
                [round(v, 3) for v in lane] for lane in data["committed_ms"]
            ],
            "paint_ms": [
                [round(v, 3) for v in lane] for lane in data["from_client_ms"]
            ],
            "pointer_ms": [round(v, 3) for v in data["pointer_ms"]],
            "text_polls": summary(data["text_polls_ms"]),
            "hover_polls": summary(data["capture_ms"]),
            "sender_jitter": summary(data["client_jitter_ms"]),
            "sync": summary([row[1] for row in syncs]),
            "slow_syncs": [row for row in syncs if row[1] >= 20],
            "poll_gap": summary([row[1] for row in gaps]),
            "slow_gaps": [row for row in gaps if row[1] >= 20],
        }


def trial(mode, log):
    probe = Trial(mode)
    with tempfile.TemporaryDirectory() as tmp:
        trace = Path(tmp) / "sync.log"
        traced = [
            "strace",
            "-f",
            "--seccomp-bpf",
            "-qq",
            "-ttt",
            "-T",
            "-y",
            "-e",
            "trace=fsync,fdatasync",
            "-o",
            trace,
            *bench.HOSTS["gpui"],
        ]
        with patch.dict(bench.HOSTS, gpui=traced):
            data = run("pointer", log, probe)
        return probe.record(data, trace)


def analyze(rows):
    if tuple(r["mode"] for r in rows) != ORDER:
        raise ValueError("Expected all 16 trials in the recorded order")
    for r in rows:
        assert len(r["pointer_ms"]) >= 10
        for field in ("client_ms", "committed_ms", "paint_ms"):
            assert list(map(len, r[field])) == [16, 16]
            assert all(v >= 0 for lane in r[field] for v in lane)
        assert r["sync"]["count"] >= 100
        if r["mode"] == "ordinary":
            assert r["hold_ms"] is None
        else:
            a, b = r["hold_ms"]
            for lane in range(2):
                t = r["client_ms"][lane][MARKER]
                assert a < t < b

    def combined(trials, key):
        return [v for r in trials for lane in r[key] for v in lane]

    result = {}
    for name in ("ordinary", "reader", "writer"):
        trials = [r for r in rows if r["mode"] == name]

        visible = combined(trials, "paint_ms")
        moves = [v for r in trials for v in r["pointer_ms"]]
        commits = combined(trials, "committed_ms")
        values = {
            "trials": len(trials),
            "committed": summary(commits),
            "visible": summary(visible),
            "pointer": summary(moves),
            "reads_over_150": sum(t > 150 for t in commits),
            "paints_over_150": sum(t > 150 for t in visible),
            "moves_over_100": sum(t > 100 for t in moves),
            "max_poll_gap_ms": max(r["poll_gap"]["max_ms"] for r in trials),
            "max_sync_ms": max(r["sync"]["max_ms"] for r in trials),
        }
        if name != "ordinary":
            for metric in ("committed_ms", "paint_ms"):
                values["third_" + metric] = [
                    v[MARKER] for r in trials for v in r[metric]
                ]
            values["expected_pattern"] = all(
                v >= 250 for v in values["third_committed_ms"]
            ) and all(
                (v >= 250 if name == "writer" else v <= 150)
                for v in values["third_paint_ms"]
            )
        result[name] = values
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--smoke", action="store_true", help="Check both controls first"
    )
    args = parser.parse_args()
    if not __debug__:
        raise RuntimeError("Use Python without -O")
    OUT.mkdir(parents=True, exist_ok=True)
    base = "visibility-smoke" if args.smoke else "visibility"
    dest = OUT / (base + ".json")
    data = {
        "format": "formation-visibility/v1",
        "fixture": "Synthetic data on two private displays. Times in milliseconds from loopback output to reader or paint. Two concurrent observers and sync tracing.",
        "sha256": {
            binary: sha256(
                (bench.ROOT / "result/bin" / binary).read_bytes()
            ).hexdigest()
            for binary in ("formation-gpui", "formation-local")
        },
        "runs": [],
    }
    with (OUT / (base + ".log")).open("w") as log:
        for mode in ("reader", "writer") if args.smoke else ORDER:
            row = trial(mode, log)
            data["runs"].append(row)
            print(
                len(data["runs"]),
                mode,
                row["sync"],
                "third marker read / paint",
                [
                    [lane[MARKER] for lane in row[field]]
                    for field in ("committed_ms", "paint_ms")
                ],
                flush=True,
            )
            dest.write_text(json.dumps(data, indent=2) + "\n")
    if not args.smoke:
        data["summary"] = analyze(data["runs"])
        dest.write_text(json.dumps(data, indent=2) + "\n")
        print(json.dumps(data["summary"], indent=2))
        if not all(
            data["summary"][k]["expected_pattern"] for k in ("reader", "writer")
        ):
            raise RuntimeError("At least one control missed the prespecified pattern")


if __name__ == "__main__":
    main()
