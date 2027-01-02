"""Recompute published comparisons without a display, model or provider account."""

import itertools
import json
from hashlib import sha256
from pathlib import Path
from statistics import mean, median

import analyze_choices
import analyze_local
import analyze_schedule
import benchmark_library
import benchmark_positions
import benchmark_routing
import benchmark_streams
import benchmark_visibility
import benchmark_windows
from check_dashboard_load import summary

DOCS = Path(__file__).resolve().parents[1] / "docs"
STUDY = DOCS / "benchmarks/2026-12-22"
PACKAGE = DOCS / "benchmarks/2026-12-23"


def saved(name):
    return json.loads((STUDY / (name + ".json")).read_bytes())


def compare(name, result, *, sort=True):
    expected = (STUDY / (name + ".json")).read_bytes()
    actual = (json.dumps(result, sort_keys=sort, indent=2) + "\n").encode()
    if actual != expected:
        raise ValueError(
            f"{name} differs from saved results. Keep the original and investigate."
        )
    print(f"{name} matched the saved JSON byte for byte.")


def develop_startup():
    # This checks the retained samples only. It never opens a desktop.
    labels = ("previous", "upgrade", "current")
    orders = list(itertools.permutations(labels)) * 5
    builds = None
    for mode, digest in [
        ("fresh", "2ebb81926767ef610bbf26f6292105f53989c64078cb3b29433f742392ac64a6"),
        ("reused", "ecb23d5deb03f18017c94072c73f8574fb1309eafca1594c6c5d02282652282b"),
    ]:
        raw = (PACKAGE / f"develop-startup-{mode}.json").read_bytes()
        assert sha256(raw).hexdigest() == digest
        record = json.loads(raw)
        assert record["schema"] == "formation.develop-startup/1"
        assert record["units"] == ["title_visible_ms", "project_saved_ms"]
        pair = (record["previous"], record["current"])
        assert pair[0] != pair[1] and (builds is None or builds == pair)
        builds = pair
        rows = record["trials"]
        assert len(rows) == record["samples_per_condition"] == 30
        assert [tuple(row) for row in rows] == orders
        for name in labels:
            assert all(0 < row[name][0] < row[name][1] for row in rows)
            result = record["summary"][name]
            for index in range(2):
                values = [row[name][index] for row in rows]
                assert round(median(values), 2) == result["median_ms"][index]
                assert sorted(values)[28] == result["p95_ms"][index]
                if name != "previous":
                    shifts = [row[name][index] - row["previous"][index] for row in rows]
                    assert (
                        round(median(shifts), 2)
                        == result["median_paired_delta_ms"][index]
                    )
    print(
        "180 retained launch samples across both packages and all six orders verified."
    )
    raw = (PACKAGE / "develop-templates.json").read_bytes()
    assert (
        sha256(raw).hexdigest()
        == "ce206d0bfcdee0cae7cbee1f57d60d183aeebb198cd91e791bcfe7954a57ad43"
    )
    record = json.loads(raw)
    assert record["schema"] == "formation.template-cycles/1"
    assert record["package"] == builds[1]
    assert record["columns"] == ["cycle", "processes", "pss_mib", "sqlite_bytes", "fds"]
    for rows, peak, last in zip(
        record["runs"], [168.67, 152.42], [147.01, 145.51], strict=True
    ):
        assert [row[0] for row in rows] == list(range(0, 201, 10))
        assert all((p, size, fds) == (1, 368640, 54) for _, p, _, size, fds in rows)
        assert max(row[2] for row in rows) == peak and rows[-1][2] == last
    print("Both 200-cycle template records checked against the same package.")


def role_windows():
    # Preserve the earlier source hashes and compare every generated
    # outcome. Current source identities must independently reproduce.
    historical = (STUDY / "history-windows.json").read_bytes()
    assert (
        sha256(historical).hexdigest()
        == "80fb20dde88d6e9ae10e72256cce80e99eb087b7b2c5cef632c6a860c497d52d"
    )
    develop = (PACKAGE / "history-windows-develop.json").read_bytes()
    assert (
        sha256(develop).hexdigest()
        == "cc401ef069a1a6e2e9eb8c3c5c8c23dc3e7eec5868bb04946d318d3b602a32eb"
    )
    benchmark_windows.check_sources()
    actual = benchmark_windows.run()
    assert (
        json.dumps(actual, indent=2, sort_keys=True) + "\n"
    ).encode() == benchmark_windows.LATEST.read_bytes()
    after = actual.pop("sources")
    for earlier, changed in (
        (json.loads(historical), {"learning.rs", "routing.rs"}),
        (json.loads(develop), {"routing.rs"}),
    ):
        before = earlier.pop("sources")
        assert before.keys() == after.keys()
        assert {name for name in before if before[name] != after[name]} == changed
        assert earlier == actual
    print(
        "Current history trial reproduced byte for byte. All nine results and simulated path hash match both earlier records."
    )


def protocols():
    brief = (DOCS / "43-role-advice.md").read_bytes().split(b"## Results", 1)[
        0
    ].rstrip() + b"\n"
    assert (
        sha256(brief).hexdigest()
        == "785719f37e43c90b639e350bc95a29409c55680ce88626dce4274d818bcc950c"
    )
    for source, delimiter in (
        ("36-answer-keys.md", "## What happened on Nova"),
        ("37-history-windows.md", "## Outcome ·"),
    ):
        design, sep, results = (DOCS / source).read_text().partition(delimiter)
        digest = sha256((design.rstrip() + "\n").encode()).hexdigest()
        assert sep and digest in results, source
    print("The recorded answer-key and history-window protocols match their hashes.")


def desktop():
    for name in (
        "paired-streams",
        "paired-streams-repeat",
        "paired-input",
        "paired-input-repeat",
    ):
        study = saved(name)
        assert benchmark_streams.analyze(study["runs"]) == study["summary"], name
        print(f"{name} matched the saved timing summary.")
    bursts = saved("paired-bursts")
    for phase, expected in (("before", 800), ("after", 82.7)):
        full = [r for r in bursts[phase]["runs"] if r["test"] == "full"]
        assert len(full) == 10 and bursts["chunks_per_lane"] == 400
        assert all(
            r["states"] == ["complete", "complete"]
            and r["deltas_observed"] == [400, 400]
            for r in full
        )
        assert mean(sum(r["updates"]) for r in full) == expected
    stops = saved("stalled-input")
    assert stops["synthetic"]
    for client, p95 in (("codex", 25.7), ("claude", 22.6), ("antigravity", 19.5)):
        rows = stops["after"][client]
        assert len(rows) == 30 and all(not r["received"] for r in rows)
        assert sorted(r["ms"] for r in rows)[28] == p95
    print("Twenty full burst trials and 90 synthetic client stops matched the report.")


def measured_times(startup, streams):
    """Keep the launch study's arithmetic median and stream study's nearest ranks."""
    results = {}
    for mode in ("reuse", "fresh"):
        trials = startup[mode]
        assert len(trials) == 31 and all(0 < a <= b for a, b in trials)
        results[mode] = {}
        for i, field in enumerate(("title", "key_committed")):
            times = [row[i] for row in trials[1:]]
            results[mode][field] = {
                **summary(times),
                "median_ms": round(median(times), 2),
            }
    for mode in ("stream", "pointer", "interactive"):
        sample = streams[mode]
        benchmark_streams.observations(sample)
        assert len(sample["client_jitter_ms"]) == 798
        results[mode] = {
            "capture": summary(sample["capture_ms"]),
            "sender_jitter": summary(sample["client_jitter_ms"]),
            "effective_hz": [round(f, 3) for f in sample["effective_hz"]],
        }
        for field in ("committed_ms", "from_client_ms"):
            if field in sample:
                assert list(map(len, sample[field])) == [16, 16]
                results[mode][field] = summary(
                    [v for lane in sample[field] for v in lane]
                )
        for field in ("pointer_ms", "keys_ms"):
            if field in sample:
                results[mode][field] = summary(sample[field])
    return results


def package():
    receipt = json.loads((PACKAGE / "verification.json").read_bytes())
    data = {}
    for name in (
        "startup",
        "streams",
        "dashboard",
        "all-rows",
        "paged",
        "list-control",
        "library-pairs",
        "visibility",
        "stalled-input",
    ):
        source = (PACKAGE / (name + ".json")).read_bytes()
        assert sha256(source).hexdigest() == receipt["sha256"][name], name
        data[name] = json.loads(source)
    assert measured_times(data["startup"], data["streams"]) == receipt["timings"]
    visibility = data["visibility"]
    for exe in ("formation-gpui", "formation-local"):
        assert visibility["sha256"][exe] == receipt["sha256"][exe]
    assert visibility["summary"] == benchmark_visibility.analyze(visibility["runs"])
    assert visibility["summary"]["ordinary"]["visible"]["count"] == 384
    for control in ("reader", "writer"):
        assert visibility["summary"][control]["expected_pattern"]
    print("Concurrent text and pointer records and four delay controls checked.")
    for name, cycles in (
        ("startup", 100),
        ("dashboard", 100),
        ("all-rows", 400),
        ("paged", 400),
    ):
        rows = data[name]["samples"]
        assert [r["cycle"] for r in rows] == list(range(0, cycles + 1, 10))
        assert all(r["processes"] == 1 for r in rows)
        assert len({r["sqlite_bytes"] for r in rows}) == 1
        if name != "startup":
            for key in ("open", "back"):
                raw = data[name][key + "_ms"]
                assert len(raw) == cycles and summary(raw) == data[name][key]
    dashboard = data["dashboard"]
    assert dashboard["open"]["count"] == dashboard["back"]["count"] == 100
    assert dashboard["idle"]["seconds"] >= 300
    matched = data["library-pairs"]
    assert matched["summary"] == benchmark_library.analyze(matched["runs"])
    for stage in ("before", "after"):
        for exe, digest in matched["sha256"][stage].items():
            key = (
                "all-rows-gpui"
                if stage == "before" and exe == "formation-gpui"
                else exe
            )
            assert digest == receipt["sha256"][key]
    pipes = data["stalled-input"]
    assert pipes["synthetic"] and pipes["input_bytes"] == 5976
    assert pipes["after_binary"] == receipt["sha256"]["formation-local"]
    for profile in ("codex", "claude", "antigravity"):
        rows = pipes["after"][profile]
        assert len(rows) == 30 and all(not row["received"] for row in rows)
        assert sorted(row["ms"] for row in rows)[28] == receipt["stop_p95_ms"][profile]
    print(
        "The matched library comparison and 90 further scripted client stops checked."
    )
    print(
        "Package records, launch and stream timings, two 100-cycle and two 400-cycle series checked."
    )


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Use Python without -O to run verification.")
    protocols()
    compare("local-effects", analyze_local.read_trial(STUDY))
    compare("schedule-effects", analyze_schedule.analyze(STUDY))
    compare("choices-effects", analyze_choices.analyze(STUDY))
    compare(
        "position-effects",
        benchmark_positions.summarize(saved("positions")),
        sort=False,
    )
    desktop()
    package()
    develop_startup()
    compare("routing", benchmark_routing.run())
    role_windows()
