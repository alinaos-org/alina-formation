"""Recover a specific interrupted benchmark in its original disposable profile.

Only for manual recovery inside the same isolated local model environment.
Refuse different models, worker, split, profile contents or request order.
Keep every staged pair, including incomplete turns. No submit on ambiguity.
"""

import argparse
import hashlib
import json
import os
import socket
import sqlite3
import subprocess
import time
from pathlib import Path

import benchmark_local as trial
import check_local as local
from analyze_local import require


def read_pair(db, seq, case, models, wall):
    index, label, prompt, first = case
    stored = db.execute(
        "SELECT model,digest,second_model,second_digest FROM threads WHERE id=? AND project=1 AND parent IS NULL",
        [seq],
    ).fetchone()
    left, right = models[first], models[1 - first]
    require(
        stored == (left["name"], left["digest"], right["name"], right["digest"]),
        "changed model, project or thread",
    )
    replies = db.execute(
        """SELECT t.lane, t.state, m.task, m.elapsed_ms, t.output_tokens,t.prompt,o.request_id
               FROM turns t JOIN turn_metrics m ON m.turn=t.id JOIN local_outbox o ON o.turn=t.id
               WHERE t.thread=? ORDER BY t.lane""",
        [seq],
    ).fetchall()
    require(
        [s[0] for s in replies] == [0, 1]
        and all(s[5] == prompt for s in replies)
        and replies[0][6] == replies[1][6]
        and replies[0][2] == replies[1][2],
        "unmatched local pair",
    )
    require(
        all(
            s[1] in ("complete", "length", "interrupted")
            and (s[1] == "interrupted" or s[3] is not None)
            for s in replies
        ),
        "missing settled local state",
    )
    return {
        "row": index,
        "reference": label,
        "detected": replies[0][2],
        "first": first,
        "pair_ms": wall,
        "outcomes": [[s[1], s[3], s[4]] for s in (replies[::-1] if first else replies)],
    }


def append(path, row):
    with path.open("a") as fh:
        fh.write(json.dumps(row) + "\n")
        fh.flush()
        os.fsync(fh.fileno())


def resume(folder, home, worker, expected, started):
    require(
        __debug__
        and [n for _, n in socket.if_nameindex()] == ["lo"]
        and os.getenv("OLLAMA_NO_CLOUD") == "1",
        "require loopback-only private Ollama and assertions",
    )
    local.WORKER = worker.resolve(strict=True)
    digest = hashlib.sha256(local.WORKER.read_bytes()).hexdigest()
    require(digest == expected, "worker changed")
    env = {"XDG_DATA_HOME": str(home), "HOME": str(home), "PATH": str(home)}
    path = home / "formation/chats.sqlite3"
    require(
        path.is_file()
        and not path.is_symlink()
        and not (folder / "timings.json").exists(),
        "missing active trial or result already published",
    )
    progress = folder / "progress.jsonl"
    previous = [json.loads(line) for line in progress.read_text().splitlines()]
    cases = [(split, case) for split in trial.EXPECTED for case in trial.dataset(split)]
    options = local.call(env, op="models")[-1]["models"]
    require(
        sorted(m["name"] for m in options) == sorted(trial.NAMES), "unexpected models"
    )
    models = [next(m for m in options if m["name"] == n) for n in trial.NAMES]
    with sqlite3.connect(path.as_uri() + "?mode=ro", uri=True) as db:
        checked = db.execute("SELECT thread,prompt FROM turns ORDER BY id").fetchall()
        count = db.execute("SELECT count(*) FROM threads").fetchone()[0]
        require(
            1 <= len(previous) <= count <= min(len(previous) + 1, len(cases))
            and len(checked) == count * 2,
            "unexpected prior trial size",
        )
        require(
            all(
                thread == i // 2 + 1 and prompt == cases[i // 2][1][2]
                for i, (thread, prompt) in enumerate(checked)
            ),
            "prior prompts differ",
        )
        require(
            db.execute("SELECT count(*) FROM receipts").fetchone() == (count,)
            and db.execute("SELECT count(*) FROM projects").fetchone() == (1,)
            and db.execute("SELECT min(created) FROM turns").fetchone()[0]
            in range(started, started + 20),
            "unexpected history",
        )
        require(
            db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
            and not db.execute("PRAGMA foreign_key_check").fetchall(),
            "damaged history",
        )
        for i, existing in enumerate(previous):
            split, case = cases[i]
            require(
                {
                    "split": split,
                    **read_pair(db, i + 1, case, models, existing["pair_ms"]),
                }
                == existing,
                "model or record changed",
            )
    # Opening the original worker under its writer lease closes interrupted
    # requests. Recovery never retries a row already committed to the outbox.
    local.call(env, op="scores", project=1)
    db = sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)
    if count > len(previous):
        split, case = cases[count - 1]
        row = {"split": split, **read_pair(db, count, case, models, None)}
        print("Retained pending row, unknown pair wall time.", row)
        append(progress, row)
        previous.append(row)
    trial.audit(env, models, previous)
    print(
        f"Verified original profile, complete prefix of {count} committed pairs and frozen worker. No resubmission."
    )
    frozen = folder / "frozen.json"
    require(count <= 128 or frozen.exists(), "missing development recommendations")
    data = {
        "format": "formation-local-timing/v1",
        "seed": trial.SEED,
        "sources": trial.EXPECTED,
        "worker_sha256": digest,
        "models": models,
        "outcomes": "Model order, each [state, active milliseconds, output token count]. Simultaneous local comparisons. Recovery retained incomplete pairs with null missing timings. Wall time includes the interruption.",
    }
    for split in trial.EXPECTED:
        rows = []
        for i, (kind, case) in enumerate(cases):
            if split != kind:
                continue
            if i < len(previous):
                row = {k: v for k, v in previous[i].items() if k != "split"}
            else:
                require(
                    db.execute("SELECT count(*) FROM threads").fetchone() == (i,),
                    "unexpected new work",
                )
                first = case[3]
                before = time.monotonic()
                try:
                    local.call(
                        env,
                        op="compare",
                        project=1,
                        id=None,
                        models=models[::-1] if first else models,
                        prompt=case[2],
                    )
                except (subprocess.TimeoutExpired, AssertionError):
                    raise RuntimeError(
                        f"Uncertain {kind} pair on row {case[0]}. Stopped without resubmission."
                    ) from None
                elapsed = round(1000 * (time.monotonic() - before))
                row = read_pair(db, i + 1, case, models, elapsed)
                append(progress, {"split": split, **row})
                print(f"{split} {len(rows) + 1}/128 row {case[0]} in {elapsed} ms")
            rows.append(row)
        data[split] = rows
        if split == "development":
            if frozen.exists():
                original = json.loads(frozen.read_text())
                require(
                    all(original[k] == v for k, v in data.items()),
                    "changed development rows",
                )
                data = original
            else:
                data["before"] = trial.audit(env, models, rows)
                data["advice"] = trial.advise(env, models)
                with frozen.open("x") as out:
                    out.write(json.dumps(data, indent=2) + "\n")
                    out.flush()
                    os.fsync(out.fileno())
            print("Development advice frozen before held-out scoring.")
    data["after"] = trial.audit(env, models, data["development"] + data["holdout"])
    data["wall_ms"] = round((time.time() - started) * 1000)
    with (folder / "timings.json").open("x") as out:
        out.write(json.dumps(data, sort_keys=True, separators=(",", ":")) + "\n")
    db.close()
    print("All 256 local pairs retained. No subscription starts.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ["folder", "home", "worker"]:
        parser.add_argument(arg, type=Path)
    parser.add_argument("expected")
    parser.add_argument("started", type=int)
    resume(**vars(parser.parse_args()))
