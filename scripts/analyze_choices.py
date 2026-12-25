"""Offline reanalysis of the frozen local letter trial. Reads no generated prose."""

import argparse
import collections
import hashlib
import json
import math
import random
from pathlib import Path

from analyze_local import (
    BOOTSTRAP_SEED,
    RESAMPLES,
    paired,
    recommendation,
    require,
    stats,
)
from benchmark_choices import CASES, KEYS, SOURCES, workload
from benchmark_local import TASKS


def outcome(record, key, model, form=0):
    return int(record["letters"][model][form] == key)


def lower(wins, n):
    if not n:
        return 0
    z = 1.96
    p = wins / n
    return math.floor(
        100
        * (p + z * z / (2 * n) - z * math.sqrt((p * (1 - p) + z * z / (4 * n)) / n))
        / (1 + z * z / n)
    )


def predictions(dev, advice):
    # This function deliberately has no access to the evaluation rows.
    result = {}
    for task in TASKS:
        group = [(r, k) for r, k in dev if r["detected"] == task]
        matched = [
            (r, k) for r, k in group if all(s[0] == "complete" for s in r["outcomes"])
        ]
        valid = [(r, k) for r, k in matched if all(v[0] for v in r["letters"])]
        total = [sum(outcome(r, k, m) for r, k in group) for m in (0, 1)]
        completed = [
            sum(r["outcomes"][m][0] == "complete" for r, _ in group) for m in (0, 1)
        ]
        wins = [
            sum(outcome(r, k, m) > outcome(r, k, 1 - m) for r, k in matched)
            for m in (0, 1)
        ]
        correct = [sum(outcome(r, k, m) for r, k in valid) for m in (0, 1)]
        speed = recommendation(advice, task, "speed")
        vetted = (
            speed if speed is not None and total[speed] >= total[1 - speed] else None
        )
        keyed = None
        calibrated = len(group) >= 8 and task not in ("mixed", "general")
        for m in (0, 1):
            if (
                calibrated
                and sum(wins) >= 6
                and lower(wins[m], sum(wins)) > 50
                and completed[m] * 5 >= len(group) * 4
                and max(completed) - completed[m] <= 1
                and correct[m] >= correct[1 - m]
            ):
                keyed = m
        result[task] = {
            "n": len(group),
            "completed": completed,
            "strict": total,
            "different": wins,
            "joint_valid": len(valid),
            "joint_correct": correct,
            "quality": recommendation(advice, task, "quality"),
            "speed": speed,
            "external_keys": keyed,
            "external_veto": vetted,
        }
    return result


def comparison(data, choices, baseline, bootstrap=True):
    require(len(data) == len(choices), "choice count")
    a = [r["outcomes"][baseline] for r, _ in data]
    b = [r["outcomes"][m] for (r, _), m in zip(data, choices, strict=True)]
    delta = [
        outcome(r, k, m) - outcome(r, k, baseline)
        for (r, k), m in zip(data, choices, strict=True)
    ]
    interval = None
    n = len(delta)
    if bootstrap and n >= 2:
        rng = random.Random(BOOTSTRAP_SEED)
        draws = sorted(100 * sum(rng.choices(delta, k=n)) / n for _ in range(RESAMPLES))
        interval = [
            round(draws[math.ceil(RESAMPLES * p) - 1], 2) for p in (0.025, 0.975)
        ]
    return {
        "changes": sum(m != baseline for m in choices),
        "gain": delta.count(1),
        "loss": delta.count(-1),
        "strict_difference_pp": round(100 * sum(delta) / n, 2) if n else None,
        "strict_difference_95pct_pp": interval,
        "active": paired(a, b, bootstrap),
    }


def summarize(data, choices):
    counts = stats([r["outcomes"][m] for (r, _), m in zip(data, choices, strict=True)])
    for idx, method in enumerate(("strict", "decorated")):
        selected = [
            r["letters"][m][idx] for (r, _), m in zip(data, choices, strict=True)
        ]
        valid = sum(x is not None for x in selected)
        correct = sum(k == x for (_, k), x in zip(data, selected, strict=True))
        counts[method] = {
            "valid": valid,
            "correct": correct,
            "correct_given_valid": round(correct / valid, 4) if valid else None,
            "positions": [selected.count(k) for k in KEYS],
        }
    return counts


def audit(trial, frozen, cases):
    require(
        trial["format"] == "formation-local-choices/v1" and trial["sources"] == SOURCES,
        "unrecognized trial",
    )
    require(
        {k: v for k, v in trial.items() if k not in {"after", "evaluation"}} == frozen,
        "development changed after freeze",
    )
    require(
        trial["models"] == json.loads((CASES / "frozen.json").read_text())["models"],
        "changed model",
    )
    for key in ("worker_sha256", "reader_sha256"):
        require(
            len(trial[key]) == 64 and all(c in "abcdef0123456789" for c in trial[key]),
            "missing digest",
        )
    used = []
    data = {}
    for split in SOURCES:
        data[split] = []
        for i, (r, case) in enumerate(zip(trial[split], cases[split], strict=True), 1):
            require(
                r["row"] == i
                and r["first"] == int(case["first"])
                and r["reference"] == case["task"]
                and r["detected"] in TASKS,
                "unexpected ordering or class",
            )
            require(
                len(r["letters"]) == len(r["outcomes"]) == 2
                and type(r["pair_ms"]) is int,
                "invalid pair",
            )
            for (state, ms, n), (strict, loose) in zip(
                r["outcomes"], r["letters"], strict=True
            ):
                require(
                    state in ("complete", "length", "interrupted")
                    and type(ms) is int
                    and 0 <= ms <= r["pair_ms"] + 1
                    and (n is None or (type(n) is int and n >= 0)),
                    "state or timing",
                )
                require(
                    (loose is None or loose in tuple(KEYS))
                    and (strict is None or strict == loose)
                    and (state == "complete" or loose is None),
                    "invalid grade",
                )
            data[split].append((r, case["key"]))
            used.append(r)
        stage = "before" if split == "development" else "after"
        require(len(trial[stage]) == 2, "missing card")
        for m, model in enumerate(trial["models"]):
            s = stats([r["outcomes"][m] for r in used])
            card = next(c for c in trial[stage] if c["model"] == model)
            require(
                s["starts"] == card["completion"]["total"]
                and s["complete"] == card["completion"]["hits"]
                and s["length"] == card["truncated"]
                and card["arithmetic"]["total"] == 0
                and all(
                    s[k] == card[k] for k in ("median_ms", "p90_ms", "interrupted")
                ),
                "score mismatch",
            )
    counts = collections.Counter(r["detected"] for r, _ in data["development"])
    require(set(trial["advice"]) == set(TASKS), "incomplete recommendations")
    for task, result in trial["advice"].items():
        if task in ("general", "mixed") or not counts[task]:
            require(result is None, "unexpected recommendation")
        else:
            require(
                result
                and result["paired"] == counts[task]
                and result["quality"]["leader"] is None,
                "incorrect pairing or unsupported assessment",
            )
    return data


def analyze(folder):
    source = (folder / "choices.json").read_bytes()
    frozen = (folder / "choices-freeze.json").read_bytes()
    trial = json.loads(source)
    data = audit(trial, json.loads(frozen), workload())
    table = predictions(data["development"], trial["advice"])
    test = data["evaluation"]
    result = {
        "format": "formation-choice-effects/v1",
        "frozen_sha256": hashlib.sha256(frozen).hexdigest(),
        "trial_sha256": hashlib.sha256(source).hexdigest(),
        "bootstrap_resamples": RESAMPLES,
        "seed": BOOTSTRAP_SEED,
        "model_order": trial["models"],
        "dev_table": table,
        "fixed": {},
        "by_reference": {},
        "policies": {},
    }
    for name, rows in data.items():
        result["fixed"][name] = [summarize(rows, [m] * len(rows)) for m in (0, 1)]
    result["fixed_difference"] = comparison(test, [1] * len(test), 0)
    for task in TASKS:
        subset = [(r, k) for r, k in test if r["reference"] == task]
        result["by_reference"][task] = [
            summarize(subset, [m] * len(subset)) for m in (0, 1)
        ]
    for policy in ("speed", "quality", "external_keys", "external_veto"):
        selected = [table[r["detected"]][policy] for r, _ in test]
        results = []
        for m in (0, 1):
            choices = [m if x is None else x for x in selected]
            results.append(
                {
                    "coverage": len(test) - selected.count(None),
                    "observed": summarize(test, choices),
                    **comparison(test, choices, m),
                }
            )
        result["policies"][policy] = results
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    print(json.dumps(analyze(parser.parse_args().folder), indent=2, sort_keys=True))
