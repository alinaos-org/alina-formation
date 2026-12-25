"""Audit one completed off-network timing trial. No models are loaded or called."""

import argparse
import collections
import hashlib
import json
import math
import random
import statistics
from pathlib import Path

from benchmark_local import EXPECTED, NAMES, SEED, TASKS, dataset

BOOTSTRAP_SEED = 53107
RESAMPLES = 10000


def require(condition, label):
    if not condition:
        raise ValueError(label)


def median(values):
    return int(statistics.median(values)) if values else None


def stats(samples):
    complete = sorted(s[1] for s in samples if s[0] == "complete")
    lengths = [s[1] for s in samples if s[0] == "length"]
    return {
        "starts": len(samples),
        "complete": len(complete),
        "length": len(lengths),
        "interrupted": sum(s[0] == "interrupted" for s in samples),
        "median_ms": median(complete),
        "p90_ms": complete[math.ceil(0.9 * len(complete)) - 1] if complete else None,
        "median_cutoff_ms": median(lengths),
        "median_completed_tokens": median(
            [n for state, _, n in samples if state == "complete" and n is not None]
        ),
    }


def rounded_mean(values):
    return round(statistics.mean(values), 1) if values else None


def paired(base, chosen, bootstrap=False):
    """Compare active times only on pairs with two successful responses."""
    changes = collections.Counter()
    delays = []
    matched = []
    for a, b in zip(base, chosen, strict=True):
        first, second = a[0] == "complete", b[0] == "complete"
        if first and second:
            delays.append(b[1] - a[1])
            matched.append(a[1])
        else:
            changes["gained" if second else "lost" if first else "neither"] += 1
    result = {
        "complete_both": len(delays),
        "gained": changes["gained"],
        "lost": changes["lost"],
        "neither": changes["neither"],
        "faster": sum(x < 0 for x in delays),
        "slower": sum(x > 0 for x in delays),
        "equal": delays.count(0),
        "mean_base_ms": rounded_mean(matched),
        "mean_change_ms": rounded_mean(delays),
        "percent_change": round(100 * sum(delays) / sum(matched), 2)
        if sum(matched)
        else None,
    }
    if bootstrap:
        result["mean_change_95pct_ms"] = None
        if len(delays) >= 2:
            # Pointwise percentile interval. Resample whole prompt-level
            # differences with replacement, including unchanged choices.
            rng = random.Random(BOOTSTRAP_SEED)
            n = len(delays)
            draws = sorted(sum(rng.choices(delays, k=n)) / n for _ in range(RESAMPLES))
            result["mean_change_95pct_ms"] = [
                round(draws[math.ceil(RESAMPLES * q) - 1], 1) for q in (0.025, 0.975)
            ]
    return result


def audit(trial):
    require(
        trial["format"] == "formation-local-timing/v1"
        and trial["sources"] == EXPECTED
        and trial["seed"] == SEED,
        "workload changed",
    )
    require(
        [m["name"] for m in trial["models"]] == NAMES
        and len({m["digest"] for m in trial["models"]}) == 2,
        "model identities",
    )
    for split in EXPECTED:
        expected = [(index, kind, first) for index, kind, _, first in dataset(split)]
        require(
            [(r["row"], r["reference"], r["first"]) for r in trial[split]] == expected,
            f"{split} split or order changed",
        )
        for row in trial[split]:
            require(
                row["detected"] in TASKS and len(row["outcomes"]) == 2, "invalid pair"
            )
            require(
                set(row)
                == {"row", "reference", "detected", "first", "pair_ms", "outcomes"},
                "unexpected pair fields",
            )
            wall = row["pair_ms"]
            require(
                wall is None or type(wall) is int and wall >= 0, "invalid wall time"
            )
            for state, ms, tokens in row["outcomes"]:
                require(
                    state in ("complete", "length", "interrupted")
                    and (
                        (state == "interrupted" and ms is None and wall is None)
                        or (
                            type(ms) is int
                            and 0 <= ms
                            and (wall is None or ms <= wall + 1)
                        )
                    )
                    and (tokens is None or type(tokens) is int and tokens >= 0),
                    "invalid timing or outcome",
                )
    dev = trial["development"]
    detected = collections.Counter(r["detected"] for r in dev)
    require(set(trial["advice"]) == set(TASKS), "missing recommendation")
    for task, entry in trial["advice"].items():
        if entry is None:
            require(
                task in ("general", "mixed") or not detected[task],
                "unexpected missing pairs",
            )
        else:
            require(
                task not in ("general", "mixed") and entry["paired"] == detected[task],
                "unexpected pair count",
            )
            for mode in ("quality", "speed"):
                require(
                    entry[mode]["leader"] in (None, "selected", "alternative"),
                    "invalid leader",
                )
    for phase, rows in [("before", dev), ("after", dev + trial["holdout"])]:
        require(len(trial[phase]) == 2, "scorecard identities")
        for i, model in enumerate(trial["models"]):
            card = next(r for r in trial[phase] if r["model"] == model)
            count = stats([r["outcomes"][i] for r in rows])
            require(
                (card["completion"]["hits"], card["completion"]["total"])
                == (count["complete"], count["starts"]),
                "completion disagrees with scorecard",
            )
            require(
                card["truncated"] == count["length"]
                and all(
                    card[k] == count[k] for k in ("median_ms", "p90_ms", "interrupted")
                ),
                "timing or cutoff disagrees with scorecard",
            )


def recommendation(advice, task, mode):
    if not advice[task]:
        return None
    return {None: None, "selected": 0, "alternative": 1}[advice[task][mode]["leader"]]


def policy(rows, advice, mode, baseline, detailed=True):
    # The reference class and held-out outcomes cannot enter this lookup.
    leaders = [recommendation(advice, r["detected"], mode) for r in rows]
    choices = [baseline if leader is None else leader for leader in leaders]
    base = [r["outcomes"][baseline] for r in rows]
    selected = [r["outcomes"][i] for r, i in zip(rows, choices, strict=True)]
    changes = [i for i, c in enumerate(choices) if c != baseline]
    report = {
        "coverage": len(rows) - leaders.count(None),
        "changes": len(changes),
        "selected": stats(selected),
        "vs_fixed": paired(base, selected, bootstrap=detailed),
    }
    if detailed:
        report["changed_rows"] = sorted(rows[i]["row"] for i in changes)
        report["changed_only"] = paired(
            [base[i] for i in changes], [selected[i] for i in changes], bootstrap=True
        )
    return report


def summary(rows, advice=None, detailed=True):
    direct = paired(
        [r["outcomes"][0] for r in rows],
        [r["outcomes"][1] for r in rows],
        bootstrap=detailed,
    )
    # Descriptive contrast only. The fixed-vs-fixed comparison was added
    # after development. Never use it to change the frozen predictions.
    both = [
        (a[1], b[1])
        for r in rows
        for a, b in [r["outcomes"]]
        if a[0] == b[0] == "complete" and a[1] > 0 and b[1] > 0
    ]
    direct["timed_pairs"] = len(both)
    direct["material_wins"] = [
        sum(5 * a <= 4 * b for a, b in both),
        sum(5 * b <= 4 * a for a, b in both),
    ]
    result = {
        "pairs": len(rows),
        "recovered_rows": [r["row"] for r in rows if r["pair_ms"] is None],
        "detector_matches": sum(r["detected"] == r["reference"] for r in rows),
        "fixed": [stats([r["outcomes"][i] for r in rows]) for i in range(2)],
        "second_vs_first_model": direct,
    }
    if advice is not None:
        for mode in ("speed", "quality"):
            result[mode] = [policy(rows, advice, mode, i, detailed) for i in range(2)]
    return result


def evaluate(trial):
    audit(trial)
    advice = trial["advice"]
    result = {
        "format": "formation-local-effects/v1",
        "models": trial["models"],
        "note": "Real simultaneous local comparisons. Model order applies to fixed and both baseline arrays. Signed differences are policy minus fixed. Negative times favor the policy. No quality ratings were supplied.",
        "diagnostic": "Post-development descriptive contrast. second_vs_first_model uses model index 1 minus index 0 regardless of display order. material_wins counts pairs at least 20% faster in model list order.",
        "bootstrap": {
            "seed": BOOTSTRAP_SEED,
            "resamples": RESAMPLES,
            "unit": "completed pair",
            "percentiles": [2.5, 97.5],
        },
        "frozen_leaders": {
            task: {
                mode: recommendation(advice, task, mode)
                for mode in ("quality", "speed")
            }
            for task in TASKS
        },
        "wall_ms": trial["wall_ms"],
    }
    for split in EXPECTED:
        rows = trial[split]
        hints = advice if split == "holdout" else None
        result[split] = summary(rows, hints)
        for field, values in (("reference", TASKS), ("first", range(2))):
            result[split][f"by_{field}"] = {
                str(v): summary([r for r in rows if r[field] == v], hints, False)
                for v in values
            }
    return result


def read_trial(directory):
    raw = (directory / "timings.json").read_bytes()
    frozen = (directory / "frozen.json").read_bytes()
    trial = json.loads(raw)
    before = json.loads(frozen)
    require(
        set(before) == set(trial) - {"holdout", "after", "wall_ms"}
        and all(v == trial[k] for k, v in before.items()),
        "development freeze differs from final data",
    )
    progress = directory / "progress.jsonl"
    if progress.exists():
        require(
            [json.loads(line) for line in progress.read_text().splitlines()]
            == [{"split": split, **r} for split in EXPECTED for r in trial[split]],
            "raw progress differs from results",
        )
    result = evaluate(trial)
    result["timings_sha256"] = hashlib.sha256(raw).hexdigest()
    result["frozen_sha256"] = hashlib.sha256(frozen).hexdigest()
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    print(
        json.dumps(read_trial(parser.parse_args().directory), sort_keys=True, indent=2)
    )
