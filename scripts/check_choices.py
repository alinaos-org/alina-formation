"""Exercise grading, placement and pair collection on temporary synthetic clients."""

import json
import socket
import tempfile
from pathlib import Path

import benchmark_positions as positions
import check_local as local
from analyze_choices import comparison, predictions, summarize
from benchmark_choices import KEYS, grade, one, question, workload
from benchmark_local import TASKS, advise, audit
from check_local_history import MODELS, setup


def position_checks():
    tests = positions.stimuli()
    trial = {
        "stimuli_sha256": positions.digest(tests),
        "models": json.loads((positions.CASES / "frozen.json").read_text())["models"],
        "starts": [96, 96],
        "subscriptions": [0, 0, 0],
        "observations": [
            [["complete", key], ["complete", "A"]] for _, key, *_ in tests
        ],
    }
    correct, constant = positions.summarize(trial)
    for answer, biased in zip(correct, constant, strict=True):
        assert answer["positions"] == [8, 8, 8, 8]
        assert answer["correct"] == 32 and answer["correct_all_four_rotations"] == 8
        assert biased["positions"] == [32, 0, 0, 0]
        assert biased["correct"] == 8 and biased["correct_all_four_rotations"] == 0
    print(
        "Perfect and constant answers separated across all three option-order controls."
    )


def shadow_checks():
    def sample(task="code", first="A", second="B"):
        return {
            "detected": task,
            "outcomes": [["complete", 140, 2], ["complete", 70, 2]],
            "letters": [[first, first], [second, second]],
        }, "A"

    advice = dict.fromkeys(TASKS)
    advice["code"] = {"speed": {"leader": "alternative"}, "quality": {"leader": None}}
    rows = [sample()] * 8
    table = predictions(rows, advice)["code"]
    assert table["external_keys"] == 0 and table["external_veto"] is None
    assert table["quality"] is None and table["speed"] == 1
    assert predictions(rows[:7], advice)["code"]["external_keys"] is None
    for label in ["mixed", "general"]:
        assert predictions([sample(label)] * 8, advice)[label]["external_keys"] is None
    conflict = [sample(second=None)] * 11 + [sample(first="B", second="A")]
    assert predictions(conflict, advice)["code"]["external_keys"] is None
    tied = [sample()] * 4 + [sample(first="B", second="A")] * 4
    assert predictions(tied, advice)["code"]["external_veto"] == 1
    assert predictions(tied, advice)["code"]["external_keys"] is None
    assert summarize(conflict, [1] * 12)["strict"]["valid"] == 1
    faster = comparison(tied, [1] * 8, 0, bootstrap=False)
    assert faster["gain"] == faster["loss"] == 4
    assert faster["active"]["mean_change_ms"] == -70
    print(
        "Frozen policy abstentions, conflict, missing letters and matched deltas passed."
    )


if __name__ == "__main__":
    if not __debug__ or [n for _, n in socket.if_nameindex()] != ["lo"]:
        raise SystemExit("This check requires a loopback-only network.")
    position_checks()
    shadow_checks()
    for k in KEYS:
        assert grade("complete", "  " + k + "\n") == [k, k]
        for v in [k + ".", k + ")", "(" + k + ")", "**" + k + "**", "Answer: " + k]:
            assert grade("complete", v) == [None, k]
        for v in [
            "I choose " + k,
            k + " and A",
            k.lower(),
            k + ":" + k,
            k + "...",
            "",
            k * 1000,
        ]:
            assert grade("complete", v) == [None, None]
        for state in ("interrupted", "length"):
            assert grade(state, k) == [None, None]

    data = workload()
    assert len({question(row) for rows in data.values() for row in rows}) == 256
    print(
        "Balanced options and positions, 256 unique questions, strict labels and decorated-answer sensitivity checks passed."
    )
    server = local.fixture()
    try:
        with tempfile.TemporaryDirectory() as tmp:
            env, path = setup(Path(tmp), server)
            samples = []
            for case in data["development"][:8]:
                samples.append(one(env, MODELS, case, len(samples) + 1))
            assert all(s["letters"] == [[None, None]] * 2 for s in samples)
            assert all(
                s["arithmetic"]["total"] == 0 for s in audit(env, MODELS, samples)
            )
            assert set(advise(env, MODELS)) == set(TASKS)
            assert "Hello" not in json.dumps(
                samples
            ) and "Other world" not in json.dumps(samples)
            sent = [
                body["messages"][0]["content"]
                for name, body in server.seen
                if name == "/api/chat"
            ]
            assert sent == [
                question(case) for case in data["development"][:8] for _ in (0, 1)
            ]
            print(
                "16 scripted starts, no keys or references in prompt metadata, measurements only and packaged scorecard cross-check passed."
            )
    finally:
        server.release.set()
        server.shutdown()
        server.server_close()
