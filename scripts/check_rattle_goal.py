#!/usr/bin/env python3
"""Offline proofs, negative controls and optional timing of two fixed Rattle examples."""

import argparse
import hashlib
import json
import os
import random
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent / "rattle-goal"
# Deliberate allowlist. Never build a user project, an arbitrary Bazel rule or model output here.
FILES = {
    "BUILD.bazel": "853b9fe4ed55dffadbf167cdca27b13a44679dcc2590b9b157be058c189753df",
    "src/main.rt": "9c5dc3de16740de5161121a4a349af7a466a51ce00416bae76d7421c65ce2375",
    "specs/Lib.antt": "8cb0e681476fec47f55f7c69719a7b4f8bf28d07931dc7176f93947305fd632e",
    "proofs/Lib.antt": "2424b0c1ff7beb7598c10cd1ad5c12ba502e3e56764f34bdae0fcb9377bf81a4",
    "proofs/Invariants.antt": "09ba326ce08ba2268e5aaa690d72ece79b717cf4d9e781c2a72fc38a434f072f",
    "scan/BUILD.bazel": "07b5a48cc2daff4149176989dc4253a19323ae58989d0ca8657d363020a31d2d",
    "scan/proofs/Invariants.antt": "d158e68b3290d23db5575198569c74e1fea6e2e2221d8c74753ad034d05512a2",
    "scan/proofs/Lib.antt": "2424b0c1ff7beb7598c10cd1ad5c12ba502e3e56764f34bdae0fcb9377bf81a4",
    "scan/specs/Lib.antt": "dc526035b382d17c741cbf50c50df7a665cb410a0629c6da7b7b064caeae882e",
    "scan/src/main.rt": "a467c39b26bb960f683f0236ce31a0267c7618212230f6bd298e290d624695f4",
}
PLAN = ROOT.parents[1] / "docs/benchmarks/2026-12-23/rattle-scan-plan.json"
PLAN_SHA256 = "b5c615ba7bff473254af3c7a2560c1d890bd933a13e0a51a264acd645b3ab49f"
MUTANTS = [
    ("early", "peak > cap", "peak > cap && cap != 31"),
    ("accept", "room >= min_gain", "room > min_gain"),
    ("accept", "(room > 0) & ", ""),
]
TARGETS = ("program", "program.o3")
SCAN_TARGETS = ("scan", "scan.o3")
# For b"x|" the mutant returns 0 and the first delimiter is at 1.
SCAN_MUTANTS = [("scalar", "return Some(i);", "return Some(0);")]
VARIANTS = ("plain", "early", "flat")


def check(condition, reason):
    if not condition:
        raise RuntimeError(reason)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def compile_program(project, expect=None, *, package=""):
    names = (package, package + ".o3") if package else TARGETS
    # A failed build may leave a previous program and verdict on disk.
    proc = subprocess.run(
        [
            "bazel",
            "--batch",
            "--host_jvm_args=-Xmx1300m",
            "build",
            "--jobs=3",
            "--local_resources=memory=3072",
            "--color=no",
            "--noshow_progress",
            "--repository_disable_download",
            *[f"//{package}:{name}" for name in names],
        ],
        check=False,
        cwd=project,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        timeout=1800,
    )
    log = proc.stdout
    if expect:
        check(
            proc.returncode == 1
            and f"error: `{expect}` has goals" in log
            and "goal returns" in log
            and (
                "goal returns-then-buf-delim" in log and "specs.IsFirstPlace" in log
                if package in ("scan", "mix")
                else "the goal does not follow" in log
            ),
            f"Expected contract failure in {expect}.\n{log[-2400:]}",
        )
        return
    check(proc.returncode == 0, log[-2400:])
    check(
        "axiom" not in log.lower(), "Check unexpected axioms before using any result."
    )
    for name in names:
        binary = project / "bazel-bin" / package / name
        verdict = binary.with_name(name + ".verdict")
        check(
            binary.read_bytes() == verdict.read_bytes(), f"Verdict mismatch for {name}"
        )
        check(
            not binary.with_name(name + ".verdict.axioms").exists(), "Unexpected axioms"
        )


def execute(binary, *args):
    proc = subprocess.run(
        [binary, *map(str, args)],
        stdin=subprocess.DEVNULL,
        capture_output=True,
        check=False,
        timeout=8,
    )
    check(
        not proc.stdout and not proc.stderr and proc.returncode >= 0, "Runtime failure"
    )
    return proc.returncode


def differential(binary):
    hi = (1 << 64) - 1
    inputs = [
        (2, 1, 0, 32, 31),
        (2, 1, 0, 31, 31),
        (10, 9, 1, 0, 0),
        (9, 9, 0, 0, 0),
        (0, 0, 0, 0, 0),
        (hi, hi - 1, hi, hi, hi),
        (hi, 0, hi, hi, hi),
        (hi, hi, hi, 0, hi),
        (0, hi, 1, 0, 0),
        (hi, hi - 1, 1, hi, hi),
    ]
    rng = random.Random(47136)
    for _ in range(240):
        count = rng.choice((2, 4, 8, 16, 32, 64))
        inputs.append(tuple(rng.getrandbits(count) for _ in range(5)))
    check(execute(binary, "test") == 0, "Smoke checks failed")
    for args in [
        (),
        ("admit", 1, 1),
        ("bad", 1, 2),
        ("admit", hi + 1, 0, 0, 0, 0),
        ("admit", "-1", 0, 0, 0, 0),
        ("admit", 1, 0, 0, 0, 0, 1),
    ]:
        check(execute(binary, *args) == 2, f"Accepted malformed input {args}")
    for old, new, gain, peak, cap in inputs:
        expected = old - new >= max(1, gain) and peak <= cap
        status = execute(binary, "admit", old, new, gain, peak, cap)
        check(
            status == int(not expected),
            f"Oracle mismatch {(old, new, gain, peak, cap)}",
        )
    return len(inputs)


def scan_differential(binary):
    # argv admits valid UTF-8 without NUL. Exercise byte offsets, including offsets
    # inside a codepoint, repeated matches, empty input, vector edges and tails.
    cases = [
        ("", 0),
        ("x|", 124),
        ("||x|", 124),
        ("Å💡|é", 124),
        ("Å💡|é", 0x9F),
        ("Λ|Λ", 0xCE),
        ("x", 255),
        ("|\n|", 10),
    ]
    for length in [
        1,
        2,
        7,
        8,
        15,
        16,
        17,
        30,
        31,
        32,
        33,
        63,
        64,
        65,
        96,
        97,
        256,
        4095,
        4096,
        65536,
    ]:
        for first in sorted({0, length // 2, length - 1, length}):
            cases.append(("x" * first + "|" * (length - first), 124))
    rng = random.Random(15473)
    for _ in range(180):
        symbols = rng.choice(["xy|", "|éßバ▪𝟘", "xy 1234567890xy|\n", "x"])
        row = "".join(rng.choices(symbols, k=rng.randrange(0, 300)))
        needle = rng.choice([0, 124, ord("y"), 240, rng.randrange(256)])
        cases.append((row, needle))
    check(execute(binary, "check", 124, "x|", 0) == 1, "Bad oracle answer was accepted")
    for args in [
        (),
        ("check", 256, "x", 0),
        ("check", 32, "x", 2),
        ("invalid", 42, 0, 1),
        ("wide", 23, 24, 2),
        ("wide", 65537, 0, 1),
        ("scalar", 8, 0, 0),
        ("hybrid", 1, 0, 10000001),
        ("check", 0, "", 0, 0),
    ]:
        check(execute(binary, *args) == 2, f"Accepted malformed input {args}")
    for row, needle in cases:
        buf = row.encode()
        pos = buf.find(bytes([needle]))
        expected = len(buf) if pos < 0 else pos
        check(
            execute(binary, "check", needle, row, expected) == 0,
            f"Search mismatch at length {len(buf)}, byte {needle}, expected {expected}",
        )
    return len(cases)


def summarize(
    rows, gate, artifact, reference, rng, *, gain=500, limit=204800, draws=4000
):
    # One-sided upper endpoint of the central 95% percentile interval. The
    # procedure is descriptive. Rounding up can't turn a near miss into a win.
    results = {}
    for kind in sorted(rows[0]):
        times = [row[kind] for row in rows]
        ratios = [
            (10000 * row[kind] + row[reference] - 1) // row[reference] for row in rows
        ]
        samples = sorted(
            statistics.median(rng.choices(ratios, k=len(rows))) for _ in range(draws)
        )
        upper = samples[(975 * draws + 999) // 1000 - 1]
        accepted = execute(
            gate, "admit", 10000, upper, gain, artifact.stat().st_size, limit
        )
        check(accepted in (0, 1), "Bad gate status")
        check(
            (accepted == 0)
            == (
                upper < 10000
                and upper + gain <= 10000
                and artifact.stat().st_size <= limit
            ),
            "Gate disagrees with independent arithmetic",
        )
        results[kind] = {
            "median_ms": round(statistics.median(times) / 1e6, 3),
            "median_ratio_bp": statistics.median(ratios),
            "upper_bp": upper,
            "clears_5pct": accepted == 0,
        }
    return results


def scan_workload(binary, gate, plan, shape, seed, variants):
    label, size, first, iterations = shape
    check(
        plan["upper_percentile"] == 97.5 and plan["minimum_gain_basis_points"] == 500,
        "Change the reporting labels with the plan",
    )
    rng = random.Random(seed)
    rows = []
    for i in range(plan["pairs"] + plan["warmups"]):
        order = list(variants)
        rng.shuffle(order)
        elapsed = {}
        for variant in order:
            start = time.perf_counter_ns()
            status = execute(binary, variant, size, first, iterations)
            elapsed[variant] = time.perf_counter_ns() - start
            check(status == 0, f"Search mismatch for {variant} in {label}")
        if i >= plan["warmups"]:
            rows.append(elapsed)
    results = summarize(
        rows,
        gate,
        binary,
        "scalar",
        rng,
        gain=plan["minimum_gain_basis_points"],
        limit=plan["artifact_bytes_cap"],
        draws=plan["bootstrap_replicates"],
    )
    return {"shape": shape, "seed": seed, "summary": results, "paired_ns": rows}


def measure_scan(binary, gate, plan):
    variants = plan["comparison"]

    def group(phase, start):
        return [
            scan_workload(binary, gate, plan, shape, plan["seed"] + index, variants)
            for index, shape in enumerate(plan[phase], start)
        ]

    controls = group("controls", 0)
    runs = group("development", len(controls))
    candidates = [
        name
        for name in variants[1:]
        if all(row["summary"][name]["clears_5pct"] for row in runs)
    ]
    selected = min(
        candidates,
        key=lambda name: sum(row["summary"][name]["median_ratio_bp"] for row in runs),
        default="scalar",
    )
    print(
        f"Frozen long search choice before confirmation: {selected}.",
        file=sys.stderr,
        flush=True,
    )
    final = scan_workload(
        binary,
        gate,
        plan,
        plan["confirmation"],
        plan["seed"] + len(controls) + len(runs),
        ["scalar", *([selected] if candidates else [])],
    )
    retained = selected if final["summary"][selected]["clears_5pct"] else "scalar"
    return {
        "cpu": min(os.sched_getaffinity(0)),
        "controls": controls,
        "development": runs,
        "selected": selected,
        "confirmation": final,
        "retained": retained,
    }


def time_workload(binary, cap, seed, repeats):
    # Each entry is a process run over 20 million generated inputs. Keep all raw pairs.
    rng = random.Random(seed)
    rows = []
    for i in range(repeats + 2):
        word = rng.getrandbits(64)
        order = list(VARIANTS)
        rng.shuffle(order)
        values, elapsed = set(), {}
        for variant in order:
            start = time.perf_counter_ns()
            values.add(execute(binary, variant, word, cap))
            elapsed[variant] = time.perf_counter_ns() - start
        check(len(values) == 1, "Workload checksums disagree")
        if i >= 2:
            rows.append(elapsed)
    results = summarize(rows, binary, binary, "plain", rng)
    return {"cap": cap, "seed": seed, "summary": results, "paired_ns": rows}


def measure(binary):
    # Freeze the winner from development distributions before reading the final case.
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    runs = [time_workload(binary, cap, 9049 + cap, 21) for cap in (15, 127, 255)]
    candidates = [
        name
        for name in VARIANTS[1:]
        if all(row["summary"][name]["clears_5pct"] for row in runs)
    ]
    selected = min(
        candidates,
        key=lambda name: sum(x["summary"][name]["median_ms"] for x in runs),
        default="plain",
    )
    final = time_workload(binary, 191, 129486271, 21)
    retained = selected if final["summary"][selected]["clears_5pct"] else "plain"
    return {
        "cpu": cpu,
        "development": runs,
        "selected": selected,
        "confirmation": final,
        "retained": retained,
    }


def prove(project, *, scan):
    folder = "scan" if scan else ""
    source = project / folder / "src/main.rt"
    good = source.read_text()
    mutations = SCAN_MUTANTS if scan else MUTANTS
    print(
        f"Building both proof targets for {folder or 'admission'}.",
        file=sys.stderr,
        flush=True,
    )
    compile_program(project, package=folder)
    try:
        for name, old, new in mutations:
            check(good.count(old) == 1, "Missing mutation site")
            source.write_text(good.replace(old, new))
            compile_program(project, name, package=folder)
            print(f"Correctly rejected change to {old}.", file=sys.stderr, flush=True)
    finally:
        source.write_text(good)
    compile_program(project, package=folder)
    builds = {}
    for name in SCAN_TARGETS if scan else TARGETS:
        binary = project / "bazel-bin" / folder / name
        builds[name] = {
            "sha256": digest(binary.read_bytes()),
            "size": binary.stat().st_size,
            "differential": (scan_differential if scan else differential)(binary),
        }
    return builds


def run(project, timed):
    for rel, expected in FILES.items():
        data = (ROOT / rel).read_bytes()
        check(digest(data) == expected, f"Unexpected {rel}. Review the fixed example.")
        dest = project / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    plan = PLAN.read_bytes()
    check(digest(plan) == PLAN_SHA256, "Review the scan plan before timing")
    report = {
        "schema": "formation.rattle-example/2",
        "source": FILES,
        "plan_sha256": PLAN_SHA256,
        "rejected": len(MUTANTS) + len(SCAN_MUTANTS),
        "builds": {**prove(project, scan=False), **prove(project, scan=True)},
    }
    if timed:
        gate = project / "bazel-bin" / "program.o3"
        scan = project / "bazel-bin" / "scan" / "scan.o3"
        print("Timing the proved O3 builds.", file=sys.stderr, flush=True)
        report["timing"] = measure(gate)
        report["scan_timing"] = measure_scan(scan, gate, json.loads(plan))
    print(json.dumps(report, indent=2))


def offline_project(script):
    if os.environ.get("FORMATION_RATTLE_FIXTURE") != "1":
        with tempfile.TemporaryDirectory(prefix="formation-rattle-") as temp:
            subprocess.run(
                [
                    "unshare",
                    "-Un",
                    "--map-current-user",
                    "--keep-caps",
                    "bash",
                    "--norc",
                    "-ec",
                    (
                        "ip link set lo up\nexec setpriv --bounding-set=-all "
                        '--inh-caps=-all --ambient-caps=-all "$@"'
                    ),
                    "offline",
                    sys.executable,
                    "-IB",
                    str(Path(script).resolve()),
                    *sys.argv[1:],
                ],
                cwd=temp,
                env={
                    "HOME": temp,
                    "PATH": os.environ["PATH"],
                    "LANG": "C.UTF-8",
                    "FORMATION_RATTLE_FIXTURE": "1",
                },
                check=True,
            )
        return
    check([name for _, name in socket.if_nameindex()] == ["lo"], "Run offline")
    check(Path.home().samefile(Path.cwd()), "Expected an isolated directory")
    for tool in ("bazel", "rattle-sdk-init"):
        check(shutil.which(tool), f"Install the packaged Rattle SDK with {tool}")
    project = Path.cwd() / "probe"
    subprocess.run(
        ["rattle-sdk-init", str(project)], check=True, stdout=subprocess.DEVNULL
    )
    return project


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--measure", action="store_true", help="Run the CPU timing experiment."
    )
    opt = parser.parse_args()
    if project := offline_project(__file__):
        run(project, opt.measure)


if __name__ == "__main__":
    main()
