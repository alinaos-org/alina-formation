"""Offline price simulation with disposable paths and a Decimal reference."""

import copy
import json
import random
import subprocess
import tempfile
from decimal import ROUND_CEILING, Decimal
from pathlib import Path

import check_local as local


def reference(price, counts):
    cache = counts.get("cached", 0)
    cost = (
        (counts["input"] - cache) * Decimal(price["input"])
        + cache * Decimal(price["cached"])
        + counts["output"] * Decimal(price["output"])
    )
    return cost.to_integral_value(rounding=ROUND_CEILING) / 1_000_000


def exercise(home):
    fixture = json.loads(
        (local.ROOT / "docs/fixtures/synthetic-price-v1.json").read_text()
    )

    def run(data, *extra, denied=None):
        proc = subprocess.run(
            [local.WORKER, "--simulate-quote", *extra],
            check=False,
            env={
                "HOME": str(home),
                "XDG_DATA_HOME": str(home / "data"),
                "PATH": str(home),
            },
            cwd=home,
            input=data if isinstance(data, str) else json.dumps(data),
            text=True,
            capture_output=True,
            timeout=12,
        )
        assert not proc.stderr and not list(home.iterdir()), proc.stderr
        assert "PRIVATE" not in proc.stdout
        result = json.loads(proc.stdout)
        if denied:
            assert (
                proc.returncode == 1
                and result["event"] == "error"
                and denied in result["message"]
            ), result
            return
        assert (
            not proc.returncode
            and result["format"] == "formation.synthetic-price-result.v1"
        ), result
        assert (
            result["synthetic"]
            and not result["real_dispatch"]
            and not result["persisted"]
        )
        return result

    example = run(fixture)
    assert example["maximum_usd"] == "0.027136", example
    assert example["lanes"][0]["settled"] == "0.00456", example
    assert example["project"] == {
        "spent": "0.00456",
        "held": "0.011776",
        "remaining": "0.033664",
    }, example
    assert example == run(fixture)
    run(fixture, "--start", denied="Use --simulate-quote")
    run(" " * 32769, denied="too large")
    run(json.dumps(fixture) + "{}", denied="Invalid")
    run(
        json.dumps(fixture).replace('"start_at":', '"start_at": 129, "start_at":'),
        denied="Invalid",
    )
    run(fixture | {"api_key": "PRIVATE"}, denied="Invalid")
    run(
        fixture
        | {"bounds": [{"input": 1, "output": 1, "tools": 1}, fixture["bounds"][1]]},
        denied="Invalid",
    )
    run(
        fixture
        | {"receipts": [fixture["receipts"][0], {"state": "missing", "input": 1}]},
        denied="Invalid",
    )
    for change in [
        {"format": "PRIVATE"},
        {"start_at": 180},
        {"start_at": 99},
        {"reviewed_at": 59},
        {"current": fixture["current"] | {"revision": 4}},
    ]:
        run(fixture | change, denied="tariff changed")
    wrong = copy.deepcopy(fixture)
    wrong["current"]["usd_per_million"][1]["output"] = "9"
    run(wrong, denied="tariff changed")
    for key in ("profile", "project", "comparison"):
        run(fixture | {"caps": fixture["caps"] | {key: "0.027135"}}, denied=key)
        assert (
            run(fixture | {"caps": fixture["caps"] | {key: "0.027136"}})["lanes"]
            == example["lanes"]
        )
    for change in (
        {"lane": 1},
        {"cached": 961},
        {"output": 1025},
        {"reasoning": 361},
        {"input": 2050},
        {"revision": 4},
    ):
        result = run(
            fixture
            | {"receipts": [fixture["receipts"][0] | change, {"state": "missing"}]}
        )
        assert result["profile"]["held"] == example["maximum_usd"]
        assert result["project"]["spent"] == "0.00" and all(
            item["state"] == "uncertain" for item in result["lanes"]
        )
    print(
        "Stale time, revision and rate, exact caps, missing and invalid receipts, extra charges, size, duplicate and unexpected fields checked."
    )
    for change, deny in [
        ({"input": "-1"}, "digits"),
        ({"cached": "3.00"}, "tariff"),
        ({"lane": 1}, "lane"),
        ({"output": "0"}, "tariff"),
        ({"input": "0.0000001"}, "digits"),
        ({"input": "9223372036854.775807"}, "overflow"),
    ]:
        sample = copy.deepcopy(fixture)
        sample["bounds"][0]["input"] = 4294967295
        for field in ("reviewed", "current"):
            sample[field]["usd_per_million"][0].update(change)
        run(sample, denied=deny)
    large = copy.deepcopy(fixture)
    for field in ("reviewed", "current"):
        for lane in large[field]["usd_per_million"]:
            lane["input"] = "6000000000000"
    large["bounds"] = [{"input": 1000000, "output": 1}] * 2
    run(large, denied="Combined cost overflow")
    rng = random.Random(1873)
    for i in range(64):
        trial = copy.deepcopy(fixture)
        trial["caps"] = dict.fromkeys(fixture["caps"], "50000")
        expected_max = expected_settled = Decimal(0)
        for index in range(2):
            price = trial["reviewed"]["usd_per_million"][index]
            for k in ["input", "output"]:
                price[k] = f"{Decimal(rng.randrange(1, 120_000_000)) / 1000000:.6f}"
            price["cached"] = (
                str(Decimal(price["input"]) / 2)
                if Decimal(price["input"]) * 1000000 % 2 == 0
                else "0"
            )
            if i == 0:
                price.update(input="0.000001", cached="0", output="0.000001")
            trial["current"] = trial["reviewed"]
            bound = trial["bounds"][index]
            for k in ("input", "output"):
                bound[k] = rng.randint(1, 2_000_000) if i else 1
            used = {key: rng.randint(0, bound[key]) for key in ("input", "output")}
            used.update(
                cached=rng.randint(0, used["input"]),
                reasoning=rng.randint(0, used["output"]),
            )
            trial["receipts"][index] = used | {
                "state": "metered",
                "lane": index,
                "revision": 3,
            }
            expected_max += reference(price, bound)
            expected_settled += reference(price, used)
        result = run(trial)
        assert Decimal(result["maximum_usd"]) == expected_max
        assert Decimal(result["project"]["spent"]) == expected_settled
        assert Decimal(result["profile"]["remaining"]) == 50000 - expected_settled
        assert Decimal(result["profile"]["held"]) == 0
    print(
        "64 two-lane Decimal comparisons, invalid rates and integer overflow passed. Zero files created in the disposable profile."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        exercise(Path(tmp))
