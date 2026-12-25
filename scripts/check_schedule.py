"""Run a short, wholly synthetic version of the two-schedule study."""

import json
import tempfile
from pathlib import Path

import check_local as local
from analyze_schedule import analyze
from benchmark_schedule import MODES, NAMES, SOURCE, check_integer, collect, workload
from check_local_history import MODELS, setup


def analysis(home):
    data = {
        "format": "formation.local-schedule.v1",
        "models": [{"name": m, "digest": str(i) * 64} for i, m in enumerate(NAMES)],
        "source": SOURCE,
        "advice": {
            "serial": {"speed": None, "quality": None},
            "parallel": {"speed": "alternative", "quality": "selected"},
        },
    }
    for split, cases in workload().items():
        data[split] = []
        for case in cases:
            first = int(case["first_model"])
            n = int(case["id"])
            row = {"first": case["first_schedule"], "first_model": first, "id": n}
            for mode in MODES:
                serial = mode == "serial"
                missing = (n == 1 and serial) or (n == 2 and not serial)
                outcomes = []
                for index in range(2):
                    complete = not (missing and index == 0)
                    outcomes.append(
                        {
                            "state": "complete" if complete else "length",
                            "ms": 10 if index else 20,
                            "wait_ms": 20 if serial and index != first else None,
                            "checked": (index == 0) if complete else None,
                        }
                    )
                row[mode] = {"wall_ms": 50 if serial else 30, "outcomes": outcomes}
            data[split].append(row)
    home.mkdir()
    file = home / "schedule.json"
    file.write_text(json.dumps(data))
    (home / "schedule-freeze.json").write_text(
        json.dumps({k: v for k, v in data.items() if k != "holdout"})
    )
    report = analyze(home)["holdout"]
    contrast = report["serial_minus_parallel"]
    assert [contrast[k] for k in ("gained", "lost", "complete_both")] == [1, 1, 30]
    assert contrast["mean_change_95pct_ms"] == [20, 20]
    assert (
        report["by_first_model"]["0"]["questions"]
        == report["by_first"]["serial"]["questions"]
        == 16
    )
    assert report["parallel"]["models"][0]["correct"] == 31
    assert report["serial"]["models"][0]["wait_median_ms"] == 20
    x = report["vs_starting_choices"]["parallel"]
    assert x["speed"][0]["correct_delta"] == -31 and x["speed"][1]["changes"] == 0
    assert x["quality"][1]["correct_delta"] == 31
    data["advice"]["parallel"]["speed"] = None
    file.write_text(json.dumps(data))
    try:
        analyze(home)
    except ValueError as exc:
        assert "recommendation changed" in str(exc)
    else:
        raise AssertionError("Overwritten suggestions were used")
    print(
        "Synthetic order effects, completion reversals, signed intervals, both fixed baselines and tampered suggestions passed."
    )


def exercise(home, server):
    analysis(home / "effects")
    corpus = workload()
    profiles = {}
    for mode in MODES:
        path = home / mode
        path.mkdir(mode=0o700)
        profiles[mode], _ = setup(path, server)
    rows = {"development": corpus["development"][:8], "holdout": corpus["holdout"][:2]}
    collect(home, profiles, MODELS, rows)
    path = home / "schedule.json"
    d = json.loads(path.read_text())
    frozen = json.loads((home / "schedule-freeze.json").read_text())
    assert {k: v for k, v in d.items() if k != "holdout"} == frozen
    assert len([u for u, _ in server.seen if u == "/api/chat"]) == 40
    assert not any(
        s in path.read_text() for s in ["Hello", "world", "PRIVATE", "Calculate"]
    )
    assert d["advice"]["serial"] == {"quality": None, "speed": None}
    assert all(not (home / m / "unexpected").exists() for m in MODES)
    assert check_integer(" -32\n", -32)
    assert check_integer("+11", 11)
    assert check_integer("1", 10) is False
    for v in ("1.0", "--1", "١", "1 is the answer", "2" * 97, "9" * 22):
        assert check_integer(v, 1) is None
    print(
        "Order balance, 40 synthetic responses, separate profiles, integer rejection, active and queue timing, frozen advice and zero subscription calls passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        server = local.fixture()
        try:
            exercise(Path(tmp), server)
        finally:
            server.shutdown()
            server.server_close()
