#!/usr/bin/env python3
"""Apply fixed project feedback to the Rattle search study and test the new choice."""

import argparse
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_rattle_evidence as evidence
import check_rattle_goal as lab
import check_rattle_round as rounds

PLAN = lab.PLAN.with_name("rattle-feedback-plan.json")
PLAN_SHA = "683d30ac64c8fe831388a615ce4b8c00ce0b8bbcc8bba0ad59c5b80b9e5eb48a"


def selection():
    plan = evidence.read_data(PLAN, PLAN_SHA)
    for rel, digest in {**lab.FILES, **rounds.SOURCE}.items():
        lab.check(lab.digest((lab.ROOT / rel).read_bytes()) == digest, f"Changed {rel}")
    evidence.examples()
    baseline = evidence.read_data(
        lab.PLAN.with_name("rattle-examples.json"), plan["source_evidence"]
    )
    prior = baseline["scan_timing"]
    known = {
        tuple(row["shape"][1:3])
        for row in [*prior["controls"], *prior["development"], prior["confirmation"]]
    }
    fresh = [tuple(shape[1:3]) for shape in plan["fresh_long"] + plan["fresh_controls"]]
    lab.check(len(set(fresh) - known) == len(fresh), "Reused an earlier input shape")
    long = prior["development"]
    controls = prior["controls"]
    candidates = [
        c
        for c in plan["candidates"]
        if all(row["summary"][c]["clears_5pct"] for row in long)
        and all(
            row["summary"][c]["upper_bp"] <= plan["max_control_ratio_bp"]
            for row in controls
        )
    ]
    selected = min(
        candidates,
        key=lambda c: sum(row["summary"][c]["median_ratio_bp"] for row in long),
    )
    lab.check(
        prior["retained"] == "wide" and selected == "hybrid",
        "Review the development result",
    )
    return plan, baseline["builds"], selected


def outcome(plan, candidate, tests):
    # All acceptance criteria are conjunctive. A large gain on a long scan
    # cannot average away a failed control. Correctness is checked before timing.
    n = len(plan["fresh_long"])
    ratios = [test["summary"][candidate]["upper_bp"] for test in tests]
    return {
        "worst_control_bp": max(ratios[n:]),
        "worst_long_bp": max(ratios[:n]),
        "pairs": min(len(test["paired_ns"]) for test in tests),
        "controls_ok": max(ratios[n:]) <= plan["max_control_ratio_bp"],
    }


def measure(project):
    plan, builds, candidate = selection()
    print(
        "Frozen selection after project feedback:",
        candidate,
        file=sys.stderr,
        flush=True,
    )
    for rel in lab.FILES:
        path = project / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        data = (lab.ROOT / rel).read_bytes()
        lab.check(lab.digest(data) == lab.FILES[rel], f"Changed {rel}")
        path.write_bytes(data)
    # Rebuild the exact study artifacts. The previous negative controls apply
    # only if all four binaries, sources and ordinary/optimized verdicts match.
    for package in ("", "scan"):
        lab.compile_program(project, package=package)
        for name in lab.SCAN_TARGETS if package else lab.TARGETS:
            binary = project / "bazel-bin" / package / name
            expected = builds[name]
            lab.check(
                lab.digest(binary.read_bytes()) == expected["sha256"],
                "Different artifact",
            )
            verify = lab.scan_differential if package else lab.differential
            lab.check(verify(binary) == expected["differential"], "Changed oracle")
    checks = rounds.run(project)
    arbiter = project / "bazel-bin/round/round.o3"
    gate = project / "bazel-bin/program.o3"
    scan = project / "bazel-bin/scan/scan.o3"
    lab.check(scan.stat().st_size <= plan["artifact_bytes_cap"], "Artifact too large")
    lab.check(lab.execute(arbiter, "slot", 2, 1, 0, 0, 0, 0) == 0, "Stale work")
    lab.check(lab.execute(arbiter, "slot", 2, 2, 0, 0, 0, 0) == 1, "First attempt")
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    print("Measuring the six reserved shapes once.", file=sys.stderr, flush=True)
    tests = [
        lab.scan_workload(
            scan, gate, plan, shape, plan["seed"] + i, [plan["reference"], candidate]
        )
        for i, shape in enumerate(plan["fresh_long"] + plan["fresh_controls"])
    ]
    result = outcome(plan, candidate, tests)
    misses = lab.execute(
        arbiter,
        "streak",
        0,
        int(result["controls_ok"]),
        result["pairs"],
        result["worst_long_bp"],
    )
    lab.check(misses in (0, 1), "Invalid assessment")
    lab.check(
        lab.execute(arbiter, "slot", 2, 2, 1, misses, 0, 1) == 0,
        "Out of confirmation attempts",
    )
    print(
        json.dumps(
            {
                "schema": "formation.rattle-feedback/1",
                "plan_sha256": PLAN_SHA,
                "builds": builds,
                "round": checks,
                "cpu": cpu,
                "previous": "wide",
                "frozen": candidate,
                "tests": tests,
                "result": result,
                "retained": candidate if misses == 0 else plan["reference"],
            },
            indent=2,
        )
    )


# This digest binds the convenience demo to one local study. Reruns produce
# separate evidence and are never substituted into saved decisions.
REPORT_SHA = "04a52f527ce8b5a1f3f66d2f73f33f56adc75276cead1d0bf579af6780d2e65f"
ROUND_SHA = "38b83d2daadc60b13986579f4b5074f131ff168ba69fe0988a33c5480fde704e"


def recorded():
    plan, builds, frozen = selection()
    record = evidence.read_data(PLAN.with_name("rattle-feedback.json"), REPORT_SHA)
    lab.check(
        record["schema"] == "formation.rattle-feedback/1"
        and record["plan_sha256"] == PLAN_SHA
        and record["builds"] == builds
        and record["previous"] == "wide"
        and record["frozen"] == frozen,
        "Unexpected project or artifacts",
    )
    data = (json.dumps(record["round"], indent=2) + "\n").encode()
    lab.check(lab.digest(data) == ROUND_SHA, "Round proof or replay changed")
    ratios = []
    size = builds["scan.o3"]["size"]
    for i, (shape, test) in enumerate(
        zip(plan["fresh_long"] + plan["fresh_controls"], record["tests"], strict=True)
    ):
        lab.check(test["shape"] == shape, "Different confirmation workload")
        _, summary = evidence.replay(
            test,
            plan["seed"] + i,
            ["scalar", frozen],
            "scalar",
            size,
            plan["artifact_bytes_cap"],
        )
        ratios.append(summary[frozen]["upper_bp"])
    # Verify independently of outcome() and the Rattle binary.
    long = max(ratios[:3])
    control = max(ratios[3:])
    lab.check(
        record["result"]
        == {
            "worst_long_bp": long,
            "worst_control_bp": control,
            "controls_ok": control <= 10500,
            "pairs": 21,
        },
        "Mismatched result",
    )
    take = long <= 9500 and control <= 10500 and size <= 204800
    lab.check(
        record["retained"] == (frozen if take else "scalar"), "Mismatched decision"
    )
    return plan, record


def example():
    plan, report = recorded()
    before = {
        "target": "linux_x64",
        "rattle": "required",
        "active": 0,
        "goals": [plan["revision_one"]],
    }
    current = plan["revision_one"] | {"feedback": plan["feedback"]}
    after = before | {"goals": [current]}
    team = json.loads(
        (
            lab.ROOT.parents[1] / "desktop/gpui/src/develop/teams/optimize.json"
        ).read_text()
    )
    result = report["result"]
    decision = (
        "Use hybrid on the tested inputs"
        if report["retained"] == "hybrid"
        else "Keep scalar on the tested inputs"
    )
    misses = sum(
        row["summary"][report["frozen"]]["upper_bp"] > plan["max_control_ratio_bp"]
        for row in report["tests"][3:]
    )
    summary = (
        f"Hybrid missed the limit on {misses} of 3 controls. Its worst upper time ratio was {result['worst_long_bp'] / 100:.2f}% on long scans "
        f"and {result['worst_control_bp'] / 100:.2f}% on controls. "
        "The wide search had won on long scans, but slowed down early matches."
    )
    task = {
        "schema": "formation.task/1",
        "member": team["members"][-1],
        "brief": {
            "objective": decision + " · Review the revised Rattle experiment",
            "constraints": "Recorded synthetic inputs on one Linux CPU. Three Rattle strategies considered. Only hybrid and scalar went into this follow-up. No deployment.",
            "acceptance": "After feedback, every long scan must take at most 95% of scalar time and every short or early match at most 105%. Check the upper estimate across 21 pairs per case.",
            "decisions": summary,
            "questions": "Which real input distributions would change the decision? All six confirmation cases are spent. Reserve new cases before another attempt.",
        },
    }
    return (before, after), team, task


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--measure",
        action="store_true",
        help="Rebuild the pinned examples and run new timings.",
    )
    if parser.parse_args().measure:
        if project := lab.offline_project(__file__):
            measure(project)
    else:
        _, trial = recorded()
        print(
            "After feedback:",
            trial["previous"],
            "to",
            trial["frozen"],
            "and retained",
            trial["retained"],
        )
        print(
            "Replayed the six paired comparisons, checked source, builds and round outcomes."
        )
