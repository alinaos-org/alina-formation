"""Two real local models on both frozen routing splits, isolated and read back through the package.

Run via scripts/local_session.sh --benchmark --compare. Discard all generated text
with the temporary project. Keep only row numbers, status, times and counts.
"""

import collections
import hashlib
import json
import os
import random
import socket
import sqlite3
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

import check_local as local

ROOT = local.ROOT
SEED = 31927
EXPECTED = {
    "development": "dc2e7e92dfd71dc9898fc5b68923d036a3863927519f4e6f287c656fffc4b67b",
    "holdout": "20578daedc5193c5f454365738a0ab16b557047e96a388623a7f151a7d679705",
}
NAMES = ["formation-qwen3:latest", "formation-qwen25:latest"]
TASKS = [
    "code",
    "engineering",
    "research",
    "writing",
    "math",
    "planning",
    "mixed",
    "general",
]


def dataset(split):
    data = (ROOT / f"local/src/routing_{split}.tsv").read_bytes()
    if hashlib.sha256(data).hexdigest() != EXPECTED[split]:
        raise ValueError("Expected the original, unmodified routing workload")
    cases = [
        (i, *row.split("\t")) for i, row in enumerate(data.decode().splitlines(), 1)
    ]
    assert collections.Counter(label for _, label, _ in cases) == dict.fromkeys(
        TASKS, 16
    )
    rng = random.Random(SEED + list(EXPECTED).index(split))
    rng.shuffle(cases)
    # Both placements occur eight times per reference class in each split.
    counts = collections.Counter()
    for index, label, prompt in cases:
        counts[label] += 1
        yield index, label, prompt, counts[label] % 2


def generate(env, models, out, split):
    rows = []
    dbpath = Path(env["XDG_DATA_HOME"]) / "formation/chats.sqlite3"
    for i, (index, label, prompt, first) in enumerate(dataset(split), 1):
        before = time.monotonic()
        ordered = models[::-1] if first else models
        try:
            events = local.call(
                env, op="compare", project=1, id=None, models=ordered, prompt=prompt
            )
        except (subprocess.TimeoutExpired, AssertionError):
            # Do not log raw worker events, prompts or generated text. A lost
            # result must never be retried automatically.
            raise RuntimeError(
                f"Uncertain pair on {split} row {index}. Stopped without resubmission."
            ) from None
        elapsed = round(1000 * (time.monotonic() - before))
        chat = events[-1]["id"]
        del events
        with sqlite3.connect(dbpath) as db:
            samples = db.execute(
                """SELECT t.lane, t.state, m.task, m.elapsed_ms, t.output_tokens
               FROM turns t JOIN turn_metrics m ON m.turn=t.id WHERE thread=? ORDER BY lane""",
                [chat],
            ).fetchall()
        assert len(samples) == 2 and samples[0][2] == samples[1][2]
        assert all(
            s[1] in ("complete", "length", "interrupted") and s[3] is not None
            for s in samples
        )
        row = {
            "row": index,
            "reference": label,
            "detected": samples[0][2],
            "first": first,
            "pair_ms": elapsed,
            "outcomes": [
                [state, ms, n]
                for _, state, _, ms, n in (samples[::-1] if first else samples)
            ],
        }
        out.write(json.dumps({"split": split, **row}) + "\n")
        out.flush()
        rows.append(row)
        print(f"{split} {i}/128 row {index} in {elapsed} ms", flush=True)
    return rows


def audit(env, models, rows):
    # Cross-check all active timings, completion and retry totals against
    # the actual packaged scorecard. This also catches stray generations.
    score = local.call(env, op="scores", project=1)[-1]["report"]
    assert score["subscriptions"]["starts"] == [0, 0, 0]
    assert len(score["rows"]) == 2 and score["not_sent"] == score["unknown"] == 0
    for i, model in enumerate(models):
        rec = next(r for r in score["rows"] if r["model"] == model)
        samples = [r["outcomes"][i] for r in rows]
        complete = [ms for state, ms, _ in samples if state == "complete"]
        assert rec["completion"]["total"] == len(rows) and rec["completion"][
            "hits"
        ] == len(complete)
        assert (
            rec["timings"] == len(complete)
            and rec["useful"]["total"] == rec["retries"] == 0
        )
        assert rec["median_ms"] == (
            int(statistics.median(complete)) if complete else None
        )
        assert rec["truncated"] == sum(s[0] == "length" for s in samples)
    return [
        {
            key: r[key]
            for key in (
                "model",
                "completion",
                "truncated",
                "interrupted",
                "median_ms",
                "p90_ms",
                "arithmetic",
            )
        }
        for r in score["rows"]
    ]


def advise(env, models):
    result = {}
    for task in TASKS:
        p = local.call(
            env,
            op="recommend_route",
            project=1,
            enabled=[False] * 3,
            task=task,
            mode="local_only",
            model=models[0],
        )[-1]["preview"]
        assert (
            p["selected"] == "ollama" and "history" not in p and not any(p["remaining"])
        )
        options = p["local_history"]["comparisons"]
        if not options:
            result[task] = None
        else:
            assert len(options) == 1 and options[0]["alternative"] == models[1]
            result[task] = {k: options[0][k] for k in ("paired", "quality", "speed")}
    return result


def run(home, destination, models):
    env = {"XDG_DATA_HOME": str(home), "HOME": str(home), "PATH": str(home)}
    digest = hashlib.sha256(local.WORKER.read_bytes()).hexdigest()
    trial = {
        "format": "formation-local-timing/v1",
        "seed": SEED,
        "sources": EXPECTED,
        "worker_sha256": digest,
        "models": models,
        "outcomes": "Model order, each [state, active milliseconds, output token count]. All times measured in simultaneous local comparisons.",
    }
    start = time.monotonic()
    with (destination / "progress.jsonl").open("x") as progress:
        dev = trial["development"] = generate(env, models, progress, "development")
        trial["before"] = audit(env, models, dev)
        trial["advice"] = advise(env, models)
        # Save the snapshot separating history used to make recommendations from the test rows.
        (destination / "frozen.json").write_text(json.dumps(trial, indent=2) + "\n")
        print(
            "Development advice frozen. Starting held-out timing observations.",
            flush=True,
        )
        test = trial["holdout"] = generate(env, models, progress, "holdout")
        trial["after"] = audit(env, models, dev + test)
        trial["wall_ms"] = round(1000 * (time.monotonic() - start))
        (destination / "timings.json").write_text(
            json.dumps(trial, sort_keys=True, separators=(",", ":")) + "\n"
        )
        print("Finished all local comparisons. Zero subscription starts.", flush=True)


if __name__ == "__main__":
    if [name for _, name in socket.if_nameindex()] != ["lo"] or os.getenv(
        "OLLAMA_NO_CLOUD"
    ) != "1":
        raise SystemExit("Run via scripts/local_session.sh --benchmark --compare.")
    local.WORKER = local.WORKER.resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        env = {"XDG_DATA_HOME": tmp, "HOME": tmp, "PATH": tmp}
        options = local.call(env, op="models")[-1]["models"]
        if sorted(m["name"] for m in options) != sorted(NAMES):
            raise SystemExit("Need both default disposable local_session models.")
        models = [next(m for m in options if m["name"] == n) for n in NAMES]
        (ROOT / "target").mkdir(exist_ok=True)
        folder = Path(tempfile.mkdtemp(prefix="qwen-timing-", dir=ROOT / "target"))
        print("Local numeric results in", folder.name, flush=True)
        run(home, folder, models)
