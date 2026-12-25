"""Compare two trusted native builds with identical workers on private Wayland seats.

Run in a fresh loopback-only namespace with the same CPU set for both.
All conversations and ratings are synthetic. Record only numbers and binary digests.
"""

import argparse
import json
import tempfile
from hashlib import sha256
from pathlib import Path
from statistics import median
from unittest.mock import patch

import bench
import check_local
import check_native
from benchmark_streams import ORDER
from check_dashboard_load import OUT, run, summary


def analyze(rows):
    if tuple(r["version"] for r in rows) != ORDER:
        raise ValueError("Incomplete or reordered library runs")
    groups = {}
    for version in ("before", "after"):
        trials = [r["trial"] for r in rows if r["version"] == version]
        growth = []
        for trial in trials:
            for metric in ("open", "back"):
                values = trial[metric + "_ms"]
                assert len(values) == 100 and summary(values) == trial[metric]
            samples = trial["samples"]
            assert [s["cycle"] for s in samples] == list(range(0, 101, 10))
            assert all(s["processes"] == 1 for s in samples)
            assert len({s["sqlite_bytes"] for s in samples}) == 1
            growth.append(
                samples[-1]["anonymous_pss_kib"] - samples[3]["anonymous_pss_kib"]
            )
        results = {
            "anonymous_growth_kib": growth,
            "median_growth_kib": median(growth),
            "median_end_anonymous_kib": median(
                t["samples"][-1]["anonymous_pss_kib"] for t in trials
            ),
        }
        for metric in ("open", "back"):
            ranks = [t[metric]["p95_ms"] for t in trials]
            results[metric] = {
                "run_p95_ms": ranks,
                "median_p95_ms": round(median(ranks), 2),
                "pooled": summary([v for t in trials for v in t[metric + "_ms"]]),
            }
        groups[version] = results
    return groups


def compare(before, after):
    roots = {"before": before.resolve(strict=True), "after": after.resolve(strict=True)}
    data = {"format": "formation-library-comparison/v1", "runs": [], "sha256": {}}
    for version, root in roots.items():
        data["sha256"][version] = {
            name: sha256((root / "bin" / name).read_bytes()).hexdigest()
            for name in ("formation-local", "formation-gpui")
        }
    digests = data["sha256"]
    if digests["before"]["formation-local"] != digests["after"]["formation-local"]:
        raise ValueError("Use the same local worker for both desktop builds")
    if digests["before"]["formation-gpui"] == digests["after"]["formation-gpui"]:
        raise ValueError("Choose two distinct native builds")
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    dest = OUT / "library-pairs.json"
    with (OUT / "library-pairs.log").open("w") as log:
        for version in ORDER:
            directory = roots[version] / "bin"
            with (
                patch.dict(bench.HOSTS, gpui=[directory / "formation-desktop"]),
                patch.object(check_local, "WORKER", directory / "formation-local"),
                tempfile.TemporaryDirectory() as folder,
            ):
                trial = run(Path(folder), log, 100, 1)
            data["runs"].append({"version": version, "trial": trial})
            dest.write_text(json.dumps(data, indent=2) + "\n")
            print(version, len(data["runs"]), "of", len(ORDER), flush=True)
    data["summary"] = analyze(data["runs"])
    dest.write_text(json.dumps(data, indent=2) + "\n")
    print(json.dumps(data["summary"], indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    args = parser.parse_args()
    compare(args.before, args.after)
