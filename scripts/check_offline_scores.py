"""Real local integration only. Requires the private local_session.sh namespace."""

import json
import os
import socket
import tempfile
from pathlib import Path

from check_local import call

QUESTIONS = [
    ("8 * 9", 72),
    ("17 + 26", 43),
    ("72 / 6", 12),
    ("131 - 58", 73),
    ("42 * 16", 672),
    ("-7 + 19", 12),
    ("169 / 13", 13),
    ("83 - 95", -12),
]


def run(home, suffix):
    env = dict(os.environ, XDG_DATA_HOME=str(home), HOME=str(home))

    def worker(op, **kwargs):
        return call(env, op=op, **kwargs)[-1]

    models = worker("models")["models"]
    if len(models) != 2 or {m["name"].split(":")[0] for m in models} != {
        "formation-qwen3",
        "formation-qwen25",
    }:
        raise SystemExit("Need the two default disposable local_session models.")
    checks = {model["name"]: [] for model in models}
    for i, (expression, expected) in enumerate(QUESTIONS):
        pair = models if i % 2 == 0 else models[::-1]
        answer = worker(
            "compare",
            project=1,
            id=None,
            models=pair,
            prompt=f"What is {expression}?{suffix}",
        )
        saved = worker("history", id=answer["id"])
        assert saved["turns"] == answer["turns"]
        for t in saved["turns"]:
            out = t["answer"].strip()
            checked = None
            if (
                t["state"] == "complete"
                and out.isascii()
                and out.removeprefix("-").removeprefix("+").isdigit()
            ):
                try:
                    number = int(out)
                except ValueError:
                    pass
                else:
                    if -(2**63) <= number < 2**63:
                        checked = number == expected
            checks[pair[t["lane"]]["name"]].append(checked)
        print(f"Saved local pair {i + 1}/{len(QUESTIONS)}", flush=True)
    report = worker("scores", project=1, task="math")["report"]
    assert report == worker("scores", project=1, task="math")["report"]
    assert len(report["rows"]) == 2 and report["subscriptions"]["starts"] == [0, 0, 0]
    for row in report["rows"]:
        name = row["model"]["name"]
        flags = checks[name]
        assert row["origin"] == "ollama" and row["completion"]["total"] == len(
            QUESTIONS
        )
        assert row["timings"] == row["completion"]["hits"]
        assert row["useful"]["total"] == 0
        assert row["arithmetic"]["total"] == len(flags) - flags.count(None)
        assert row["arithmetic"]["hits"] == flags.count(True)
        print(
            "LOCAL",
            json.dumps(
                {
                    "name": name,
                    "format_requested": bool(suffix),
                    "truncated": row["truncated"],
                    "interrupted": row["interrupted"],
                    "completion": row["completion"],
                    "median_ms": row["median_ms"],
                    "p90_ms": row["p90_ms"],
                    "integer_checks": row["arithmetic"],
                    "unscored": flags.count(None),
                }
            ),
            flush=True,
        )
    assert not report["unknown"] and not report["not_sent"]
    assert worker("scores", project=1)["report"]["rows"] == report["rows"]
    local = worker(
        "recommend_route",
        project=1,
        enabled=[False] * 3,
        model=models[0],
        task="math",
        mode="local_only",
    )["preview"]
    assert local["selected"] == "ollama" and "history" not in local
    match = local["local_history"]["comparisons"][0]
    assert match["alternative"] == models[1] and match["paired"] == len(QUESTIONS)
    print(
        "LOCAL_ADVICE",
        json.dumps(
            {
                "selected": models[0]["name"],
                "alternate": models[1]["name"],
                "quality": match["quality"],
                "speed": match["speed"],
                "paired": match["paired"],
            }
        ),
    )
    print(
        "Two real local models, isolated profile, repeated reads and independent integer checks passed."
    )


if __name__ == "__main__":
    if [name for _, name in socket.if_nameindex()] != ["lo"] or os.getenv(
        "OLLAMA_NO_CLOUD"
    ) != "1":
        raise SystemExit("Use scripts/local_session.sh --score --compare.")
    for suffix in ("", " Reply with only the integer."):
        with tempfile.TemporaryDirectory() as home:
            run(Path(home), suffix)
