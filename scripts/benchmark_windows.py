"""Compare capped evidence windows on generated paths. Launch no inference clients."""

import hashlib
import json
import os
import random
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SEED = 43291
DRAWS = 5000
PATHS = 144
SOURCES = ("window_trials.rs", "learning.rs", "scores.rs", "routing.rs")
# The newest record. When a source changes, run this script again, keep what it
# prints under a new date, name it here and leave the earlier records alone.
LATEST = ROOT / "docs/benchmarks/2027-01-02/history-windows.json"


def sources():
    return {
        name: hashlib.sha256((ROOT / "local/src" / name).read_bytes()).hexdigest()
        for name in SOURCES
    }


def check_sources():
    """Notice a changed source in a moment, without running the experiment."""
    recorded = json.loads(LATEST.read_bytes())["sources"]
    now = sources()
    changed = sorted(n for n in now.keys() | recorded if now.get(n) != recorded.get(n))
    if changed:
        raise SystemExit(
            f"{', '.join(changed)} changed since {LATEST.relative_to(ROOT)}. "
            "Run scripts/benchmark_windows.py and record what it prints."
        )


def interval(differences, frequency, denom, scale=1):
    if len(set(differences)) == 1:
        return 2 * [round(scale * sum(differences) / denom, 3)]
    values = sorted(
        scale * sum(differences[i] for i in draw) / denom for draw in frequency
    )
    return [round(values[k - 1], 3) for k in (DRAWS // 40, 39 * DRAWS // 40)]


def summary(record, frequency):
    cols = record["columns"]
    paths = record["paths"]
    assert len(paths) == PATHS and all(len(row) == len(cols) == 9 for row in paths)
    data = dict(zip(cols, zip(*paths, strict=True), strict=True))
    table = {}
    for name, scores in data.items():
        ref = next(s for s in ("quality", "speed", "balanced") if name.startswith(s))
        baseline = data[ref]
        totals = {k: sum(s[k] for s in scores) for k in scores[0]}
        n = totals["picks"]
        assert n == PATHS * (56 if record["case"] == "exclusions" else 64)
        assert all(
            s["picks"] == t["picks"] == n // PATHS
            for s, t in zip(scores, baseline, strict=True)
        )

        def deltas(key, scores=scores, baseline=baseline):
            return [a[key] - b[key] for a, b in zip(scores, baseline, strict=True)]

        useful = deltas("useful")
        failures = deltas("failures")
        wait = deltas("wait")
        assert sum(useful) == totals["gains"] - totals["losses"]
        assert totals["gains"] + totals["losses"] <= totals["changed"]
        assert all(max(s["early"], s["late"]) <= 16 for s in scores)
        assert (
            sum(scores[i]["useful"] + scores[i]["failures"] for i in range(PATHS)) <= n
        )
        base_wait = sum(s["wait"] for s in baseline)
        table[name] = totals | {
            "versus": ref,
            "useful_difference_pp": round(100 * sum(useful) / n, 3),
            "useful_difference_95pct_pp": interval(useful, frequency, n, 100),
            "interruption_difference_pp": round(100 * sum(failures) / n, 3),
            "wait_mean_ms": round(totals["wait"] / n, 2),
            "wait_difference_ms": round(sum(wait) / n, 3),
            "wait_difference_95pct_ms": interval(wait, frequency, n),
            "wait_difference_percent": round(100 * sum(wait) / base_wait, 3),
        }
    return table


def gate(tables, suffix):
    quality = "quality" + suffix
    speed = "speed" + suffix
    check = tables["reversal"]
    issues = []
    if check[quality]["useful_difference_pp"] < 2:
        issues.append("reversal: Quality gain below 2 pp")
    if check[speed]["wait_difference_percent"] > -8:
        issues.append("reversal: Speed improvement below 8 percent")
    for case, table in tables.items():
        if table[quality]["useful_difference_pp"] < -1:
            issues.append(case + ": Quality loss above 1 pp")
        if table[speed]["wait_difference_percent"] > 3:
            issues.append(case + ": Speed penalty above 3 percent")
        for policy in [quality, speed]:
            if table[policy]["interruption_difference_pp"] > 0.5:
                issues.append(f"{case}: {policy} interruption increase above 0.5 pp")
    return issues


def run():
    if not __debug__:
        raise SystemExit("Run the checks with Python assertions.")
    command = [
        "cargo",
        "test",
        "--manifest-path",
        "local/Cargo.toml",
        "--locked",
        "--offline",
        "--bin",
        "formation-local",
        "learning::windows::prospective_windows",
        "--",
        "--nocapture",
        "--test-threads=1",
    ]
    output = subprocess.run(
        command,
        cwd=ROOT,
        env=dict(os.environ, FORMATION_WINDOW_TRIAL="full"),
        timeout=360,
        capture_output=True,
        text=True,
        check=False,
    )
    if output.returncode:
        raise SystemExit(output.stderr + "\n" + output.stdout[-800:])
    rng = random.Random(SEED)
    frequency = [rng.choices(range(PATHS), k=PATHS) for _ in range(DRAWS)]
    tables = {}
    digest = hashlib.sha256()
    for line in output.stdout.splitlines():
        line = line.split(" ... ", 1)[-1]
        if line.startswith("WINDOW "):
            digest.update((line + "\n").encode())
            record = json.loads(line[7:])
            tables[record["case"]] = summary(record, frequency)
    assert len(tables) == 9
    return {
        "format": "formation-window-trial/v1",
        "simulated": True,
        "paths_per_case": PATHS,
        "draws": DRAWS,
        "seed": SEED,
        "paths_sha256": digest.hexdigest(),
        "sources": sources(),
        "rejections": {
            label: gate(tables, suffix)
            for label, suffix in (("16", "16"), ("32", "32"), ("veto", "_veto"))
        },
        "cases": tables,
    }


if __name__ == "__main__":
    if sys.argv[1:] == ["--check-sources"]:
        check_sources()
    else:
        print(json.dumps(run(), indent=2, sort_keys=True))
