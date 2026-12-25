#!/usr/bin/env python3
"""Compare verified Rattle with optimized Rust on fixed synthetic workloads.
Uses the installed Rattle SDK and the pinned memchr source in result-tools.
"""

import argparse
import json
import os
import random
import statistics
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_rattle_goal as lab

PLAN = lab.PLAN.with_name("rattle-rust-plan.json")
PLAN_SHA = "be85dfb1ae60526c45da37ba7da01af16eb228de506241ac9754bfa811837956"
MIX = {
    "mix/BUILD.bazel": "48882d397bbc7a15fe06a95217aedb878f12f8e953727ec671d74714f51cb355",
    "mix/baseline.rs": "eb4f68619513ce4c753a5235857afb53f5019bdd3f584efce166fe91c12ad5d2",
    "mix/proofs/Lib.antt": "2424b0c1ff7beb7598c10cd1ad5c12ba502e3e56764f34bdae0fcb9377bf81a4",
    "mix/specs/Lib.antt": "dc526035b382d17c741cbf50c50df7a665cb410a0629c6da7b7b064caeae882e",
    "mix/src/driver.rs": "af8f9545fe745648336cb3d4905f8bc1ec6cd516efba400df8b8978d1cb254f2",
    "mix/src/main.rt": "cfad26ef851f7f70d9a150b43a41996aa5571767d5c1bde70f83b5088c5770a8",
}
MEMCHR_SOURCE = "4aad72614b53067becd27de2e089264c2e0379c2969fce21ebd717033f27a141"
RUST_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ctarget-cpu=x86-64-v3",
    "-Ccodegen-units=1",
    "-Cpanic=abort",
]


def source_tree(folder):
    return lab.digest(
        json.dumps(
            [
                (str(p.relative_to(folder)), lab.digest(p.read_bytes()))
                for p in sorted(folder.rglob("*"))
                if p.is_file()
            ]
        ).encode()
    )


def build(project):
    # Only the pinned driver, search, trusted examples and SDK enter this build.
    for name, sha in {**lab.FILES, **MIX}.items():
        if name.startswith("scan/"):
            continue
        data = (lab.ROOT / name).read_bytes()
        lab.check(lab.digest(data) == sha, f"Review changes to {name}")
        path = project / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    library = (
        lab.ROOT.parents[1] / "result-tools/worker-crates/memchr-2.8.4/src"
    ).resolve(strict=True)
    lab.check(
        library.is_relative_to("/nix/store") and source_tree(library) == MEMCHR_SOURCE,
        "Build the pinned result-tools before comparing",
    )
    print(
        "Verifying the admission predicate and batch search.",
        file=sys.stderr,
        flush=True,
    )
    lab.compile_program(project)
    lab.compile_program(project, package="mix")
    path = project / "mix/src/main.rt"
    src = path.read_text()
    lab.check(src.count("return Some(0);") == 1, "Invalid mutation site")
    try:
        path.write_text(src.replace("return Some(0);", "return None;"))
        lab.compile_program(project, "search", package="mix")
    finally:
        path.write_text(src)
    lab.compile_program(project, package="mix")
    print(
        "Rejected missing first byte. Compiling pinned Rust with full LTO.",
        file=sys.stderr,
        flush=True,
    )
    subprocess.run(
        [
            "rustc",
            *RUST_FLAGS,
            "--crate-type=rlib",
            "--crate-name",
            "memchr",
            "-Cembed-bitcode=yes",
            "--cfg",
            'feature="std"',
            "--cfg",
            'feature="alloc"',
            library / "lib.rs",
            "-o",
            "libmemchr.rlib",
        ],
        cwd=project,
        check=True,
        timeout=120,
    )
    subprocess.run(
        [
            "rustc",
            *RUST_FLAGS,
            "-Clto=fat",
            "--extern",
            "memchr=libmemchr.rlib",
            "mix/baseline.rs",
            "-o",
            "baseline",
        ],
        cwd=project,
        check=True,
        timeout=120,
    )
    return {"rust": project / "baseline", "rattle": project / "bazel-bin/mix/mix.o3"}


def batch(name, count, seed):
    # Use one independent byte offset for each case, supplied on the command line.
    rng = random.Random(seed)
    result = []
    for _ in range(count):
        if name == "front":
            n = rng.randint(1, 512)
            first = 0 if rng.random() < 0.85 else rng.randrange(min(n, 8))
        elif name == "short":
            n = rng.randrange(64)
            first = n if not n or rng.random() < 0.30 else rng.randrange(n)
        elif name == "mixed":
            x = rng.random()
            n = (
                rng.randrange(64)
                if x < 0.55
                else rng.randint(64, 1023)
                if x < 0.90
                else rng.randint(1024, 8192)
            )
            y = rng.random()
            first = 0 if y < 0.10 else n if y < 0.35 else rng.randrange(max(1, n))
        elif name == "long":
            n = rng.randint(1024, 8192)
            first = n if rng.random() < 0.4 else rng.randrange((n * 3 + 3) // 4, n)
        else:
            raise ValueError(name)
        buf = bytearray(rng.choices(b" 0123456789abcdefghi:/ATZ_-", k=n))
        if first < n:
            buf[first] = 124
            if first + 1 < n:
                buf[rng.randrange(first + 1, n)] = 124
        pos = buf.find(b"|")
        result.extend([buf.decode("ascii"), str(n if pos < 0 else pos)])
    return result


def verify(binary):
    for strategy in ("wide", "lead"):
        for args, expected in [
            (["x|", 1, "|||", 0, "", 0, "Å|", 2], 0),
            (["|x", 2], 1),
            (["abc", 1], 1),
            (["x|", 0], 1),
            (["||", 1], 1),
            (["x|", 3], 2),
            (["abc"], 2),
            ([], 2),
        ]:
            lab.check(
                lab.execute(binary, strategy, 1, *args) == expected,
                "Wrong batch oracle result",
            )
    lab.check(
        lab.execute(binary, "unknown", 1, "xx", 2) == 2, "Unknown strategy accepted"
    )


def sample_pss(binary, variant, rounds, inputs):
    # Separate, longer runs avoid perturbing timings. Sample just this child.
    with subprocess.Popen(
        [binary, variant, str(rounds * 20), *inputs],
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    ) as proc:
        peak = 0
        samples = 0
        start = time.monotonic()
        try:
            while proc.poll() is None and time.monotonic() - start < 8:
                try:
                    lines = (
                        Path(f"/proc/{proc.pid}/smaps_rollup").read_text().splitlines()
                    )
                except OSError:
                    break
                for line in lines:
                    if line.startswith("Pss:"):
                        peak = max(peak, int(line.split()[1]))
                        samples += 1
                time.sleep(0.003)
            out, err = proc.communicate(timeout=2)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
    lab.check(
        not out and not err and proc.returncode == 0 and samples,
        "Missing process memory samples",
    )
    return {"max_observed_pss_kib": peak, "samples": samples}


def compare(programs, gate, plan):
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    output = {"cpu": cpu, "profiles": {}}
    entries = output["profiles"]
    for phase in (0, 1):
        for idx, (name, dev_count, other_count, rounds) in enumerate(plan["batches"]):
            seed = plan["seed"] + idx + phase * 100
            rng = random.Random(seed)
            batch_args = batch(name, (dev_count, other_count)[phase], seed)
            row = entries.setdefault(name, {})
            jobs = [
                (kind, strategy)
                for kind in programs
                for strategy in ([row["selected"][kind]] if phase else plan["variants"])
            ]
            raw = []
            for n in range(plan["warmups"] + plan["repetitions"]):
                rng.shuffle(jobs)
                times = {}
                for kind, variant in jobs:
                    begin = time.perf_counter_ns()
                    ok = lab.execute(programs[kind], variant, rounds, *batch_args)
                    times[kind + "-" + variant] = time.perf_counter_ns() - begin
                    lab.check(ok == 0, f"Mismatched search in {name}")
                if n >= plan["warmups"]:
                    raw.append(times)
            medians = {
                key: statistics.median(pair[key] for pair in raw)
                for key in sorted(raw[0])
            }
            evidence = {
                "seed": seed,
                "batch_sha256": lab.digest(json.dumps(batch_args).encode()),
                "median_ns": medians,
                "paired_ns": raw,
            }
            if phase == 0:
                row["development"] = evidence
                row["selected"] = {
                    kind: min(plan["variants"], key=lambda v: medians[kind + "-" + v])
                    for kind in programs
                }
                continue
            row["confirmation"] = evidence
            b = plan["incumbent"]
            c = plan["challenger"]
            incumbent = b + "-" + row["selected"][b]
            challenger = c + "-" + row["selected"][c]
            artifact = max(programs.values(), key=lambda p: p.stat().st_size)
            summary = lab.summarize(
                raw,
                gate,
                artifact,
                incumbent,
                rng,
                gain=plan["minimum_gain_bp"],
                limit=plan["max_binary_bytes"],
                draws=plan["bootstrap_replicates"],
            )
            row["relative_to_rust"] = summary[challenger]
            row["trial"] = c if summary[challenger]["clears_5pct"] else b
        if phase == 0:
            print(
                "Frozen before confirmation",
                {name: r["selected"] for name, r in entries.items()},
                file=sys.stderr,
                flush=True,
            )
    for idx, (name, _, count, rounds) in enumerate(plan["batches"]):
        row = entries[name]
        args = batch(name, count, row["confirmation"]["seed"])
        row["memory"] = {
            k: sample_pss(p, row["selected"][k], rounds, args)
            for k, p in programs.items()
        }
    return output


def run(project, timed):
    data = PLAN.read_bytes()
    lab.check(lab.digest(data) == PLAN_SHA, "Review the batch plan before using it")
    plan = json.loads(data)
    bins = build(project)
    gate = project / "bazel-bin" / "program.o3"
    artifacts = {
        "predicate": gate,
        "rattle_baseline_build": project / "bazel-bin/mix/mix",
        **bins,
    }
    for binary in list(bins.values()) + [artifacts["rattle_baseline_build"]]:
        verify(binary)
    report = {
        "schema": "formation.rattle-rust/1",
        "source": MIX,
        "memchr_src_sha256": MEMCHR_SOURCE,
        "plan_sha256": PLAN_SHA,
        "rejected": "first byte skipped",
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "flags": [*RUST_FLAGS, "-Clto=fat"],
        "builds": {
            k: {"sha256": lab.digest(p.read_bytes()), "size": p.stat().st_size}
            for k, p in artifacts.items()
        },
    }
    if timed:
        print(
            "Comparing four profiles on the proved O3 and Rust builds.",
            file=sys.stderr,
            flush=True,
        )
        report["results"] = compare(bins, gate, plan)
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--measure",
        action="store_true",
        help="Time the frozen plan and sample memory separately.",
    )
    opt = parser.parse_args()
    if project := lab.offline_project(__file__):
        run(project, opt.measure)
