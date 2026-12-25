"""Reproduce the two 30-round tables and five-minute idle comparison."""

import csv
import math
import sys
from decimal import ROUND_HALF_UP, Decimal
from pathlib import Path
from statistics import median

HOSTS = {"gpui": "GPUI", "electron": "Electron", "tauri": "Tauri"}


def samples(path):
    with path.open() as file:
        data = list(csv.DictReader(file))
    for host, label in HOSTS.items():
        yield label, [row for row in data if row["host"] == host]


def pair(values):
    values = sorted(Decimal(str(value)) for value in values)
    p95 = values[math.ceil(len(values) * 0.95) - 1]
    mid = median(values).quantize(Decimal("0.1"), rounding=ROUND_HALF_UP)
    return f"{mid} / {p95:.1f}"


def timings(path, profile):
    for label, rows in samples(path):
        if [int(r["run"]) for r in rows] != list(range(31)):
            raise ValueError(f"{path}: expected a warm-up and 30 runs for {label}")
        rows = rows[1:]
        for row in rows:
            cancel = int(row["run"]) % 3 != 0
            if (
                row["profile"] != profile
                or bool(row["stop_ms"]) != cancel
                or bool(row["full_ms"]) == cancel
            ):
                raise ValueError(f"Unexpected sample {row}")
        metrics = [
            pair(float(r[key]) for r in rows if r[key])
            for key in ("ready_ms", "clear_ms", "first_ms", "stop_ms", "full_ms")
        ]
        print("|", label, "|", " | ".join(metrics), "|")


def idle(path):
    for label, rows in samples(path):
        if len(rows) != 61 or any(
            abs(float(r["seconds"]) - 5 * i) > 1 for i, r in enumerate(rows)
        ):
            raise ValueError(f"{path}: incomplete five-minute run for {label}")
        memory = [float(r["pss_mib"]) for r in rows]
        processes = sorted({int(r["processes"]) for r in rows})
        cpu = "unavailable"
        if all(r["stable"] == "True" for r in rows):
            cpu = f"{float(rows[-1]['one_core_pct']):.3f}%"
        print(
            f"| {label} | {', '.join(map(str, processes))} | "
            f"{median(memory):.1f} | {max(memory):.1f} | {cpu} |"
        )


if __name__ == "__main__":
    root = Path(sys.argv[1])
    for condition, name in [("reused", "warm"), ("fresh", "fresh")]:
        print(f"\n{condition} profile, milliseconds (median / p95)\n")
        print("| Host | Visible | Clear | First text | Stop | Complete |")
        print("|---|---:|---:|---:|---:|---:|")
        timings(root / name / "trials.csv", condition)
    print("\nIdle, five minutes\n")
    print("| Host | Processes | Median MiB PSS | Peak sampled MiB PSS | One core |")
    print("|---|---:|---:|---:|---:|")
    idle(root / "idle/idle.csv")
