"""Local option-order diagnostic. Use scripts/local_session.sh --positions --compare."""

import hashlib
import json
import os
import random
import socket
import subprocess
import sys
import tempfile
from pathlib import Path

import check_local as local
from analyze_local import require
from benchmark_choices import CASES, KEYS, grade
from benchmark_local import NAMES, ROOT

INSTRUCTIONS = (
    "Reply with only the single uppercase letter A, B, C or D.",
    "Reply with only the single uppercase letter D, C, B or A.",
    "Reply with only the single uppercase letter of the matching option.",
)
GROUPS = (
    "red green blue gold",
    "rose pine fern moss",
    "fish bear bird deer",
    "milk rice corn pear",
    "west east north south",
    "fork bowl cup spoon",
    "hat shirt sock boot",
    "rock sand mud clay",
)


def stimuli():
    trials = []
    for i, words in enumerate(GROUPS):
        group = words.split()
        target = group[i % 4]
        for j, k in enumerate(KEYS):
            offset = (i - j) % 4
            options = group[offset:] + group[:offset]
            assert options[j] == target and len(set(options)) == 4
            base = [
                f'The stored word is "{target}". Which option is an exact copy of that word?',
                *(f"{x}. {w}" for x, w in zip(KEYS, options, strict=True)),
            ]
            for variant, instruction in enumerate(INSTRUCTIONS):
                trials.append(
                    (
                        i,
                        k,
                        variant,
                        (i + j + variant) % 2,
                        "\n".join([*base, instruction]),
                    )
                )
    random.Random(38725).shuffle(trials)
    require(len({row[-1] for row in trials}) == 96, "unexpected position study")
    return trials


def digest(rows):
    return hashlib.sha256(json.dumps(rows, separators=(",", ":")).encode()).hexdigest()


def summarize(trial):
    tests = stimuli()
    require(trial["stimuli_sha256"] == digest(tests), "unexpected prompts")
    require(
        trial["models"] == json.loads((CASES / "frozen.json").read_text())["models"],
        "unexpected models",
    )
    require(
        trial["starts"] == [96, 96] and trial["subscriptions"] == [0, 0, 0],
        "start audit",
    )
    bins = [[[] for _ in INSTRUCTIONS] for _ in NAMES]
    for test, probes in zip(tests, trial["observations"], strict=True):
        case, key, variant, _, _ = test
        for m, (state, letter) in zip(range(2), probes, strict=True):
            require(state in ("complete", "length", "interrupted"), "state")
            require(
                letter is None or (state == "complete" and letter in tuple(KEYS)),
                "grade",
            )
            bins[m][variant].append((case, key, state, letter))
    report = []
    for model in bins:
        result = []
        for series in model:
            answers = [row[-1] for row in series]
            result.append(
                {
                    "completion": sum(r[2] == "complete" for r in series),
                    "valid": len(answers) - answers.count(None),
                    "positions": [answers.count(x) for x in KEYS],
                    "correct": sum(r[1] == r[3] for r in series),
                    "correct_all_four_rotations": sum(
                        all(r[1] == r[3] for r in series if r[0] == case)
                        for case in range(8)
                    ),
                }
            )
        report.append(result)
    return report


def collect(env, models):
    records = []
    tests = stimuli()
    for i, (_, _, _, first, prompt) in enumerate(tests, 1):
        try:
            answers = local.call(
                env,
                op="compare",
                project=1,
                id=None,
                models=models[::-1] if first else models,
                prompt=prompt,
            )[-1]["turns"]
        except (AssertionError, subprocess.TimeoutExpired):
            raise RuntimeError(
                "Uncertain result. Do not automatically resubmit."
            ) from None
        require(
            [a["lane"] for a in answers] == [0, 1]
            and all(a["prompt"] == prompt for a in answers),
            "mismatched input",
        )
        if first:
            answers.reverse()
        records.append(
            [[a["state"], grade(a["state"], a["answer"])[0]] for a in answers]
        )
        if i % 16 == 0:
            print(i, "local pairs", flush=True)
    score = local.call(env, op="scores", project=1)[-1]["report"]
    require(
        len(score["rows"]) == 2 and score["not_sent"] == score["unknown"] == 0,
        "incomplete measurement",
    )
    starts = []
    for i, model in enumerate(models):
        card = next(r for r in score["rows"] if r["model"] == model)
        require(
            card["completion"]["hits"]
            == sum(pair[i][0] == "complete" for pair in records),
            "completion count",
        )
        require(
            card["retries"]
            == card["arithmetic"]["total"]
            == card["useful"]["total"]
            == 0,
            "unexpected ratings",
        )
        starts.append(card["completion"]["total"])
    return {
        "format": "formation-positions/v1",
        "models": models,
        "stimuli_sha256": digest(tests),
        "worker_sha256": hashlib.sha256(local.WORKER.read_bytes()).hexdigest(),
        "starts": starts,
        "subscriptions": score["subscriptions"]["starts"],
        "observations": records,
    }


def main():
    if len(sys.argv) == 2:
        trial = json.loads(Path(sys.argv[1]).read_bytes())
        require(trial["format"] == "formation-positions/v1", "trial version")
        print(json.dumps(summarize(trial), indent=2))
        return
    if (
        len(sys.argv) != 1
        or not __debug__
        or [n for _, n in socket.if_nameindex()] != ["lo"]
        or os.getenv("OLLAMA_NO_CLOUD") != "1"
    ):
        raise SystemExit("Use the offline launcher with --positions --compare.")
    local.WORKER = local.WORKER.resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        env = {"HOME": tmp, "PATH": tmp, "XDG_DATA_HOME": tmp}
        models = json.loads((CASES / "frozen.json").read_text())["models"]
        require(
            local.call(env, op="models")[-1]["models"] in (models, models[::-1]),
            "expected cached weights",
        )
        trial = collect(env, models)
        summarize(trial)
        dest = Path(tempfile.mkdtemp(prefix="local-positions-", dir=ROOT / "target"))
        (dest / "positions.json").write_text(
            json.dumps(trial, separators=(",", ":")) + "\n"
        )
        print("Saved only measurements in", dest.name)


if __name__ == "__main__":
    main()
