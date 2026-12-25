"""Measure parallel and serial local answers. See docs/34-scheduling-experiment.md."""

import collections
import csv
import hashlib
import json
import operator
import os
import re
import socket
import sqlite3
import subprocess
import tempfile
import time
from pathlib import Path

import check_local as local
from analyze_local import median, require
from benchmark_local import NAMES

FIXTURE = local.ROOT / "docs/benchmarks/2026-12-22/schedule.tsv"
SOURCE = "6b6151fb43dc62bbabb5adbb922f19446fa0ee17f5586e2bcdbda115c78a84a4"
SPLITS = ("development", "holdout")
MODES = ("parallel", "serial")
OPERATIONS = {
    "+": operator.add,
    "-": operator.sub,
    "*": operator.mul,
    "/": operator.floordiv,
}


def workload():
    require(
        hashlib.sha256(FIXTURE.read_bytes()).hexdigest() == SOURCE,
        "study source changed",
    )
    result = {s: [] for s in SPLITS}
    seen = set()
    balance = collections.Counter()
    with FIXTURE.open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            group = row["split"]
            expression = row["expression"]
            require(expression not in seen, "duplicate question")
            seen.add(expression)
            x, op, y = expression.split()
            x, y = int(x), int(y)
            require(op != "/" or x % y == 0, "fraction")
            require(OPERATIONS[op](x, y) == int(row["reference"]), "wrong reference")
            require(int(row["id"]) == len(result[group]) + 1, "bad order")
            balance[group, op, int(row["first_model"]), row["first_schedule"]] += 1
            result[group].append(row)
    require(
        all(
            balance[s, op, i, m] == 2
            for s in SPLITS
            for op in OPERATIONS
            for i in range(2)
            for m in MODES
        ),
        "order imbalance",
    )
    return result


def check_integer(answer, expected):
    stripped = answer.strip()
    if len(answer.encode()) <= 96 and re.fullmatch(r"[+-]?[0-9]+", stripped):
        n = int(stripped)
        if -(2**63) <= n < 2**63:
            return n == expected
    return None


def ask(env, models, case, mode):
    order = int(case["first_model"])
    serial = mode == "serial"
    prompt = f"Calculate {case['expression']}? Reply with only the integer."
    start = time.monotonic()
    try:
        event = local.call(
            env,
            op="compare",
            project=1,
            id=None,
            models=models[::-1] if order else models,
            prompt=prompt,
            serial=serial,
        )[-1]
    except (subprocess.TimeoutExpired, AssertionError):
        raise RuntimeError("Lost a result. No resubmission.") from None
    wall = round(1000 * (time.monotonic() - start))
    path = Path(env["XDG_DATA_HOME"]) / "formation/chats.sqlite3"
    with sqlite3.connect(path) as db:
        pairs = db.execute(
            """SELECT t.lane,t.answer,t.state,m.elapsed_ms,m.wait_ms,m.task,m.serial,t.output_tokens
          FROM turns t JOIN turn_metrics m ON m.turn=t.id JOIN local_outbox l ON l.turn=t.id
          WHERE t.thread=? AND l.phase IN ('complete','length','uncertain') AND t.prompt=? ORDER BY t.lane""",
            (event["id"], prompt),
        ).fetchall()
    require(
        len(pairs) == 2 and [p[0] for p in pairs] == [0, 1], "missing saved response"
    )
    results = []
    for lane, answer, state, elapsed, wait, task, queued, tokens in pairs:
        require(
            task == "math"
            and queued == serial
            and (wait is not None) == (serial and lane == 1),
            "mode, task or queue",
        )
        require(
            state in {"complete", "length", "interrupted"} and elapsed is not None,
            "missing active time",
        )
        checked = (
            check_integer(answer, int(case["reference"]))
            if state == "complete"
            else None
        )
        results.append(
            {
                "state": state,
                "ms": elapsed,
                "wait_ms": wait,
                "tokens": tokens,
                "checked": checked,
            }
        )
    return {"wall_ms": wall, "outcomes": results[::-1] if order else results}


def summarize(samples):
    done = [s for s in samples if s["state"] == "complete"]
    return {
        "starts": len(samples),
        "complete": len(done),
        "cutoff": sum(s["state"] == "length" for s in samples),
        "interrupted": sum(s["state"] == "interrupted" for s in samples),
        "checkable": sum(s["checked"] is not None for s in done),
        "correct": sum(s["checked"] is True for s in done),
        "unscored": sum(s["checked"] is None for s in samples),
        "active_median_ms": median([s["ms"] for s in done]),
        "wait_median_ms": median(
            [s["wait_ms"] for s in done if s["wait_ms"] is not None]
        ),
    }


def verify(env, models, rows, mode):
    score = local.call(env, op="scores", project=1)[-1]["report"]
    require(
        len(score["rows"]) == 2
        and score["subscriptions"]["starts"] == [0, 0, 0]
        and score["not_sent"] == score["unknown"] == 0,
        "dispatch counters",
    )
    for i, m in enumerate(models):
        a = next(row for row in score["rows"] if row["model"] == m)
        b = summarize([r[mode]["outcomes"][i] for r in rows])
        require(
            (a["completion"]["hits"], a["completion"]["total"])
            == (b["complete"], b["starts"]),
            "completion counts",
        )
        require(
            (a["arithmetic"]["hits"], a["arithmetic"]["total"])
            == (b["correct"], b["checkable"]),
            "integer counts",
        )
        require(
            a["serial_attempts"] == (len(rows) if mode == "serial" else 0),
            "wrong history",
        )
        require(
            a["median_ms"] == b["active_median_ms"]
            and a["queue_median_ms"] == b["wait_median_ms"],
            "timing history",
        )
        require(
            a["useful"]["total"] == a["retries"] == 0, "unexpected ratings or retries"
        )


def advice(env, models, n):
    p = local.call(
        env,
        op="recommend_route",
        project=1,
        enabled=[False] * 3,
        task="math",
        mode="local_only",
        model=models[0],
    )[-1]["preview"]
    require(
        p["selected"] == "ollama" and not any(p["remaining"]) and "history" not in p,
        "not local",
    )
    (only,) = p["local_history"]["comparisons"]
    require(
        only["alternative"] == models[1] and only["paired"] == n, "matching evidence"
    )
    return {m: only[m]["leader"] for m in ("quality", "speed")}


def save(path, data):
    with path.open("x") as f:
        json.dump(data, f, sort_keys=True, separators=(",", ":"))
        f.write("\n")
        f.flush()
        os.fsync(f.fileno())


def collect(folder, profiles, models, data):
    result = {
        "format": "formation.local-schedule.v1",
        "models": models,
        "source": SOURCE,
        "worker_sha256": hashlib.sha256(local.WORKER.read_bytes()).hexdigest(),
    }
    for split in SPLITS:
        rows = result[split] = []
        for case in data[split]:
            first = case["first_schedule"]
            row = {
                "id": int(case["id"]),
                "first": first,
                "first_model": int(case["first_model"]),
            }
            for mode in MODES if first == MODES[0] else MODES[::-1]:
                r = ask(profiles[mode], models, case, mode)
                row[mode] = r
                save(folder / f"{split}-{row['id']:02}-{mode}.json", r)
            rows.append(row)
            print(
                f"{split} {len(rows)}/{len(data[split])} measured both schedules",
                flush=True,
            )
        all_rows = result["development"] + result.get("holdout", [])
        for mode in MODES:
            verify(profiles[mode], models, all_rows, mode)
        if split == "development":
            result["advice"] = {
                m: advice(profiles[m], models, len(rows)) for m in MODES
            }
            require(result["advice"]["serial"]["speed"] is None, "serial speed vote")
            save(folder / "schedule-freeze.json", result)
            print("Development suggestions frozen.", flush=True)
    save(folder / "schedule.json", result)
    print("Measured all local pairs. No subscription starts.", flush=True)


def run():
    require(
        [name for _, name in socket.if_nameindex()] == ["lo"]
        and os.getenv("OLLAMA_NO_CLOUD") == "1",
        "Run via scripts/local_session.sh --schedule --compare.",
    )
    data = workload()
    local.WORKER = local.WORKER.resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        profiles = {}
        for mode in MODES:
            d = Path(tmp) / mode
            d.mkdir(mode=0o700)
            profiles[mode] = {"XDG_DATA_HOME": str(d), "HOME": str(d), "PATH": str(d)}
        installed = local.call(profiles["parallel"], op="models")[-1]["models"]
        require(
            sorted(m["name"] for m in installed) == sorted(NAMES), "unexpected models"
        )
        models = [next(m for m in installed if m["name"] == n) for n in NAMES]
        target = local.ROOT / "target"
        target.mkdir(exist_ok=True)
        folder = Path(tempfile.mkdtemp(prefix="local-scheduling-", dir=target))
        print("Numeric observations in", folder.name, flush=True)
        collect(folder, profiles, models, data)


if __name__ == "__main__":
    run()
