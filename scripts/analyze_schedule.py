"""Analyze numeric, isolated Qwen scheduling trials. No client access."""

import argparse
import hashlib
import json
from pathlib import Path

from analyze_local import (
    BOOTSTRAP_SEED,
    RESAMPLES,
    median,
    paired,
    require,
    rounded_mean,
)
from benchmark_schedule import MODES, NAMES, SOURCE, SPLITS, summarize, workload


def outcome(row, mode):
    both = all(s["state"] == "complete" for s in row[mode]["outcomes"])
    return ("complete" if both else "incomplete", row[mode]["wall_ms"])


def compare(rows, bootstrap=False):
    timings = [[outcome(row, m) for row in rows] for m in MODES]
    matched = [
        (x, y) for x, y in zip(*timings, strict=True) if x[0] == y[0] == "complete"
    ]
    details = {}
    for i, mode in enumerate(MODES):
        details[mode] = {
            "both_completed": sum(v[0] == "complete" for v in timings[i]),
            "median_matched_ms": median([p[i][1] for p in matched]),
            "median_all_ms": median([x for _, x in timings[i]]),
            "mean_all_ms": rounded_mean([x for _, x in timings[i]]),
            "models": [
                summarize([row[mode]["outcomes"][index] for row in rows])
                for index in range(2)
            ],
        }
    return {
        "questions": len(rows),
        "serial_minus_parallel": paired(*timings, bootstrap=bootstrap),
        **details,
    }


def apply(rows, mode, leader, baseline):
    selected = baseline if leader is None else int(leader == "alternative")

    def samples(i):
        return [r[mode]["outcomes"][i] for r in rows]

    x = samples(baseline)
    y = samples(selected)

    def active(items):
        return [(s["state"], s["ms"]) for s in items]

    return {
        "baseline": baseline,
        "selected": selected,
        "changes": len(rows) * int(selected != baseline),
        "completion_and_active_time": paired(active(x), active(y)),
        "correct_delta": sum(s["checked"] is True for s in y)
        - sum(s["checked"] is True for s in x),
        "checkable_delta": sum(s["checked"] is not None for s in y)
        - sum(s["checked"] is not None for s in x),
    }


def audit(data, freeze):
    require(
        data["format"] == "formation.local-schedule.v1" and data["source"] == SOURCE,
        "unexpected trial",
    )
    require(
        {k: v for k, v in data.items() if k != "holdout"} == freeze,
        "development data or recommendation changed",
    )
    require(
        [m["name"] for m in data["models"]] == NAMES
        and len({m["digest"] for m in data["models"]}) == 2,
        "wrong models",
    )
    require(data["advice"]["serial"]["speed"] is None, "unexpected serial timing vote")
    for mode in MODES:
        require(
            all(
                data["advice"][mode][m] in ("selected", "alternative", None)
                for m in ("quality", "speed")
            ),
            "unknown suggestion",
        )
    for split, cases in workload().items():
        for case, row in zip(cases, data[split], strict=True):
            require(
                (int(case["id"]), case["first_schedule"], int(case["first_model"]))
                == (row["id"], row["first"], row["first_model"]),
                "changed order",
            )
            for mode in MODES:
                pair = row[mode]
                require(len(pair["outcomes"]) == 2, "missing model")
                for i, s in enumerate(pair["outcomes"]):
                    require(
                        s["state"] in ("complete", "interrupted", "length")
                        and type(s["ms"]) is int
                        and 0 <= s["ms"] <= pair["wall_ms"] + 1,
                        "invalid timing",
                    )
                    require(
                        s["checked"] is None
                        or (s["state"] == "complete" and type(s["checked"]) is bool),
                        "invalid check",
                    )
                    wait = s["wait_ms"]
                    queued = mode == "serial" and i != row["first_model"]
                    require(
                        (queued and type(wait) is int and 0 <= wait <= pair["wall_ms"])
                        or (not queued and wait is None),
                        "queue mismatch",
                    )


def analyze(folder):
    raw = (folder / "schedule.json").read_bytes()
    lock = (folder / "schedule-freeze.json").read_bytes()
    data = json.loads(raw)
    audit(data, json.loads(lock))
    report = {
        "format": "formation.schedule-effects.v1",
        "sha256": hashlib.sha256(raw).hexdigest(),
        "freeze_sha256": hashlib.sha256(lock).hexdigest(),
        "models": data["models"],
        "advice": data["advice"],
        "note": "Measured on two local models. A scheduling gain means only the serial request completed both answers. Active time excludes waiting. Choices are hypothetical. Negative differences are faster.",
        "bootstrap": {
            "resamples": RESAMPLES,
            "seed": BOOTSTRAP_SEED,
            "unit": "question completed on both schedules",
        },
    }
    for split in SPLITS:
        rows = data[split]
        report[split] = compare(rows, bootstrap=True)
        for field, values in [("first", MODES), ("first_model", [0, 1])]:
            report[split]["by_" + field] = {
                str(k): compare([r for r in rows if r[field] == k]) for k in values
            }
    report["holdout"]["vs_starting_choices"] = {
        mode: {
            priority: [apply(data["holdout"], mode, leader, b) for b in range(2)]
            for priority, leader in data["advice"][mode].items()
        }
        for mode in MODES
    }
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    print(json.dumps(analyze(parser.parse_args().folder), sort_keys=True, indent=2))
