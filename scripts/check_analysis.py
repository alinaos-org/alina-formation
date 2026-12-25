"""Qualification of the local timing analysis using entirely artificial observations."""

import json
import tempfile
from pathlib import Path

from analyze_local import paired, policy, read_trial, stats
from benchmark_local import EXPECTED, NAMES, SEED, TASKS, dataset


def sample(ms):
    return ["complete", ms, 10]


def synthetic():
    models = [{"name": name, "digest": str(i) * 64} for i, name in enumerate(NAMES)]
    data = {
        "format": "formation-local-timing/v1",
        "sources": EXPECTED,
        "seed": SEED,
        "models": models,
    }
    for split in EXPECTED:
        data[split] = [
            {
                "row": index,
                "reference": label,
                "detected": label,
                "first": first,
                "pair_ms": 25,
                "outcomes": [sample(20), sample(10)],
            }
            for index, label, _, first in dataset(split)
        ]
    data["advice"] = {
        t: None
        if t in ["mixed", "general"]
        else {
            "quality": {"leader": None},
            "speed": {"leader": "alternative"},
            "paired": 16,
        }
        for t in TASKS
    }
    for phase, n in [("before", 128), ("after", 256)]:
        data[phase] = [
            {
                "model": model,
                "completion": {"hits": n, "total": n},
                "truncated": 0,
                "interrupted": 0,
                "median_ms": ms,
                "p90_ms": ms,
            }
            for model, ms in zip(models, [20, 10], strict=True)
        ]
    return data | {"wall_ms": 6400}


def example(tmp):
    trial = synthetic()
    (tmp / "timings.json").write_text(json.dumps(trial))
    raw = {k: v for k, v in trial.items() if k not in {"holdout", "after", "wall_ms"}}
    frozen = tmp / "frozen.json"
    frozen.write_text(json.dumps(raw))
    result = read_trial(tmp)
    direct = result["holdout"]["second_vs_first_model"]
    assert direct["material_wins"] == [0, 128] and direct["timed_pairs"] == 128
    assert direct["mean_change_95pct_ms"] == [-10, -10]
    assert result["holdout"]["by_first"]["1"]["second_vs_first_model"][
        "material_wins"
    ] == [0, 64]
    speed = result["holdout"]["speed"]
    assert speed[0]["changes"] == 96 and speed[0]["vs_fixed"]["mean_change_ms"] == -7.5
    assert speed[0]["changed_only"]["mean_change_95pct_ms"] == [-10, -10]
    assert speed[1]["changes"] == 0 and speed[1]["vs_fixed"][
        "mean_change_95pct_ms"
    ] == [0, 0]
    assert all(row["coverage"] == 0 for row in result["holdout"]["quality"])
    assert all(row["pairs"] == 64 for row in result["holdout"]["by_first"].values())
    assert all(
        row["pairs"] == 16 for row in result["development"]["by_reference"].values()
    )
    raw["advice"]["math"]["speed"]["leader"] = None
    frozen.write_text(json.dumps(raw))
    try:
        read_trial(tmp)
    except ValueError as error:
        assert "freeze" in str(error)
    else:
        raise AssertionError("accepted changed development recommendations")
    # Advice uses detected categories, never the evaluation labels.
    question = trial["holdout"][0] | {"detected": "general", "reference": "code"}
    assert policy([question], trial["advice"], "speed", 0)["coverage"] == 0


if __name__ == "__main__":
    cut = ["length", 123, 512]
    lost = ["interrupted", 72, None]
    base = [sample(4), cut, sample(50), lost, sample(9)]
    chosen = [sample(3), sample(50), cut, lost, sample(2)]
    effects = paired(base, chosen)
    assert effects["gained"] == effects["lost"] == effects["neither"] == 1
    assert effects["complete_both"] == 2 and effects["mean_change_ms"] == -4
    assert stats(base)["median_ms"] == 9 and stats(base)["p90_ms"] == 50
    assert (
        stats(base)["median_cutoff_ms"] == 123
        and stats([cut, lost])["median_ms"] is None
    )
    with tempfile.TemporaryDirectory() as temp:
        example(Path(temp))
    print(
        "Synthetic timing analysis, frozen advice, changed choices, order, detected labels, both completion directions, cutoffs and resampling passed."
    )
