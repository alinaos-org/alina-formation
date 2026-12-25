"""Two disposable local models, blinded answer keys and frozen recommendations.

Read via scripts/local_session.sh --choices --compare. The local database
and generated text are disposable. Only bounded classifications, measurements,
worker advice and test provenance survive. No user rating is ever manufactured.
"""

import collections
import csv
import hashlib
import json
import os
import re
import socket
import sqlite3
import subprocess
import tempfile
import time
from contextlib import closing
from pathlib import Path

import check_local as local
from analyze_local import require
from benchmark_local import NAMES, ROOT, TASKS, advise, audit

SOURCES = {
    "development": "a766a3c2152cab70f72eda60ce5adb1a9ccbdc7efbe74e46a805af466df7c143",
    "evaluation": "084811de2d07ad6ec69f0b12c33a398918edb8e5dd818c7b1abe278a7589f877",
}
CASES = ROOT / "docs/benchmarks/2026-12-22"
KEYS = "ABCD"


def workload():
    data = {}
    seen = set()
    for split, digest in SOURCES.items():
        path = CASES / f"choices-{split}.tsv"
        require(
            hashlib.sha256(path.read_bytes()).hexdigest() == digest,
            "choice cases changed",
        )
        with path.open() as f:
            data[split] = list(csv.DictReader(f, delimiter="\t"))
        bins = collections.Counter()
        for row in data[split]:
            require(
                list(row) == ["task", "key", "first", "question", *KEYS],
                "unexpected fields",
            )
            require(
                all(v and v == v.strip() for v in row.values()),
                "missing or untrimmed option",
            )
            require(len({row[k] for k in KEYS}) == 4, "duplicate option")
            require(row["question"] not in seen, "duplicate question")
            seen.add(row["question"])
            bins[(row["task"], row["key"], row["first"])] += 1
        require(
            len(data[split]) == 128
            and all(bins[(t, k, f)] == 2 for t in TASKS for k in KEYS for f in "01"),
            "label or placement imbalance",
        )
    return data


def question(row):
    # No key, category, split or prior reply is sent. Keep both inputs identical.
    return "\n".join(
        [
            row["question"],
            *(f"{k}. {row[k]}" for k in KEYS),
            "Reply with only the single uppercase letter A, B, C or D.",
        ]
    )


def grade(state, answer):
    if state != "complete":
        return [None, None]
    raw = answer.strip()
    if re.fullmatch("[A-D]", raw):
        return [raw, raw]
    # Secondary analysis only. Never pull an arbitrary letter out of prose.
    decorated = re.fullmatch(
        r"(?:([A-D])[.)]|\(([A-D])\)|\*\*([A-D])\*\*|Answer: ([A-D]))", raw
    )
    return [
        None,
        next((g for g in decorated.groups() if g), None) if decorated else None,
    ]


def one(env, models, row, index):
    first = int(row["first"])
    prompt = question(row)
    start = time.monotonic()
    try:
        event = local.call(
            env,
            op="compare",
            project=1,
            id=None,
            models=models[::-1] if first else models,
            prompt=prompt,
        )[-1]
    except (subprocess.TimeoutExpired, AssertionError):
        raise RuntimeError("Uncertain result. Do not automatically resubmit.") from None
    elapsed = round(1000 * (time.monotonic() - start))
    path = Path(env["XDG_DATA_HOME"]) / "formation/chats.sqlite3"
    with closing(sqlite3.connect(path)) as db:
        samples = db.execute(
            """select t.lane,t.answer,t.state,m.elapsed_ms,t.output_tokens,m.task
            from turns t join turn_metrics m on m.turn=t.id
            join local_outbox x on x.turn=t.id where t.thread=? and t.prompt=?
            and m.serial=0 and m.preference is null and x.phase in ('complete','length','uncertain')
            order by t.lane""",
            [event["id"], prompt],
        ).fetchall()
    require(
        [s[0] for s in samples] == [0, 1] and samples[0][5] == samples[1][5],
        "pair mismatch",
    )
    require(
        all(
            r[2] in ("complete", "interrupted", "length") and r[3] is not None
            for r in samples
        ),
        "invalid response state",
    )
    require(len(event["turns"]) == 2, "missing paired result")
    for i, t in enumerate(event["turns"]):
        require(
            t["answer"] == samples[i][1] and t["lane"] == i,
            "event differs from stored response",
        )
    if first:
        samples.reverse()
    return {
        "row": index,
        "reference": row["task"],
        "first": first,
        "detected": samples[0][5],
        "pair_ms": elapsed,
        "outcomes": [list(s[2:5]) for s in samples],
        "letters": [grade(s[2], s[1]) for s in samples],
    }


def run():
    if (
        not __debug__
        or [n for _, n in socket.if_nameindex()] != ["lo"]
        or os.getenv("OLLAMA_NO_CLOUD") != "1"
    ):
        raise SystemExit("Use the offline launcher with --choices --compare.")
    data = workload()
    local.WORKER = local.WORKER.resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        env = {"HOME": tmp, "PATH": tmp, "XDG_DATA_HOME": tmp}
        options = local.call(env, op="models")[-1]["models"]
        require(
            sorted(m["name"] for m in options) == sorted(NAMES),
            "expected two pinned local models",
        )
        models = [next(m for m in options if m["name"] == n) for n in NAMES]
        expected = json.loads((CASES / "frozen.json").read_text())["models"]
        require(
            expected == models, "cached weights differ from original local assessment"
        )
        trial = {
            "format": "formation-local-choices/v1",
            "sources": SOURCES,
            "worker_sha256": hashlib.sha256(local.WORKER.read_bytes()).hexdigest(),
            "reader_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
            "models": models,
        }
        (ROOT / "target").mkdir(exist_ok=True)
        dest = Path(tempfile.mkdtemp(prefix="local-choices-", dir=ROOT / "target"))
        print("Local measurements in", dest.name, flush=True)
        with (dest / "progress.jsonl").open("x") as out:
            for split, cases in data.items():
                records = trial[split] = []
                for i, case in enumerate(cases, 1):
                    observation = one(env, models, case, i)
                    records.append(observation)
                    print(
                        json.dumps({"split": split, **observation}),
                        file=out,
                        flush=True,
                    )
                    if i % 8 == 0:
                        print(split, i, "pairs", flush=True)
                audited = audit(
                    env, models, trial["development"] + trial.get("evaluation", [])
                )
                require(
                    all(s["arithmetic"]["total"] == 0 for s in audited),
                    "unrelated reference",
                )
                if split == "development":
                    trial["before"] = audited
                    trial["advice"] = advise(env, models)
                    (dest / "choices-freeze.json").write_text(
                        json.dumps(trial, indent=2) + "\n"
                    )
                    print("Development and packaged suggestions frozen.", flush=True)
                else:
                    trial["after"] = audited
                    (dest / "choices.json").write_text(
                        json.dumps(trial, separators=(",", ":")) + "\n"
                    )
        print(
            "All 256 pairs retained as measurements only. No subscription starts.",
            flush=True,
        )


if __name__ == "__main__":
    run()
