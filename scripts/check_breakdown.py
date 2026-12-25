"""Cross-check every task bucket against a separate worker query and raw synthetic rows."""

import math
import sqlite3
import statistics
import tempfile
from pathlib import Path

from check_scheduler import counts
from check_scores import by_origin, scores
from score_demo import seed


def test(home):
    env, path = seed(home)
    fields = {
        "completion",
        "useful",
        "arithmetic",
        "timings",
        "median_ms",
        "median_interval_ms",
        "p90_ms",
        "cited",
        "retries",
    }
    with sqlite3.connect(path) as db:
        # Include a model with several legacy timings and no explicit ratings.
        db.execute(
            "UPDATE turn_metrics SET preference=NULL WHERE turn%4=1 AND task='research'"
        )
        db.execute(
            "UPDATE turn_metrics SET elapsed_ms=NULL WHERE turn%4=2 AND task='code'"
        )
        db.execute("UPDATE turn_metrics SET retry=1 WHERE turn IN (3,109,140,170)")
        db.execute(
            "UPDATE turn_metrics SET task='engineering' WHERE turn BETWEEN 145 AND 152"
        )
        db.execute(
            "UPDATE turn_metrics SET task='mixed' WHERE turn BETWEEN 153 AND 160"
        )
        db.execute(
            "UPDATE turn_metrics SET task='general' WHERE turn BETWEEN 161 AND 168"
        )
        db.execute(
            "UPDATE turn_metrics SET task='planning' WHERE turn BETWEEN 169 AND 176"
        )
    checks = 0
    for period in ["all", "quarter", "month"]:
        full = by_origin(scores(env, period=period))
        assert len(full) == 4
        for row in full.values():
            assert len(row["by_task"]) == 8
            for measure in ["arithmetic", "useful", "completion"]:
                for part in ["hits", "total"]:
                    assert (
                        sum(t[measure][part] for t in row["by_task"])
                        == row[measure][part]
                    )
            for f in ("timings", "cited", "retries"):
                assert sum(t[f] for t in row["by_task"]) == row[f]
            assert sum(t["timings"] for t in row["trend"]) == row["timings"]
        for task in {t["task"] for t in full["codex"]["by_task"]}:
            filtered = by_origin(scores(env, task=task, period=period))
            for origin, row in filtered.items():
                [cell] = [c for c in full[origin]["by_task"] if c["task"] == task]
                assert row["by_task"] == [cell]
                assert cell == {"task": task, **{f: row[f] for f in fields}}, cell
                with sqlite3.connect(path) as db:
                    times = [
                        r[0]
                        for r in db.execute(
                            """SELECT elapsed_ms FROM score_inputs WHERE task=? AND origin=? AND state='complete'
                            AND started=1 AND elapsed_ms IS NOT NULL AND created>unixepoch()-? ORDER BY elapsed_ms""",
                            (task, origin, (30 if period == "month" else 91) * 86400),
                        )
                    ]
                assert cell["timings"] == len(times)
                assert cell["median_ms"] == (
                    int(statistics.median(times)) if times else None
                )
                assert cell["p90_ms"] == (
                    times[math.ceil(0.9 * len(times)) - 1] if times else None
                )
                n = len(times)
                ranks = [
                    i
                    for i in range(n // 2)
                    if 40 * sum(math.comb(n, j) for j in range(i + 1)) <= 2**n
                ]
                assert cell["median_interval_ms"] == (
                    [times[max(ranks)], times[-1 - max(ranks)]] if ranks else None
                )
                checks += 1
        assert by_origin(scores(env, period=period)) == full
    assert checks == 96 and counts(path.parent) == [0, 0, 0]
    print(
        "All 96 model, task and period cells match filtered cards across fresh workers. Missing evidence, stops, reference checks, citations, retries, median and P90 passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp))
