"""Recompute the two recorded experiments offline. No compiler, profile or clients."""

import hashlib
import json
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_rattle_compare as mixed
import check_rattle_goal as lab

DATA = lab.PLAN.parent
# Digests bind the demo to reviewed artifacts. They do not authenticate new runs.
FIXTURES = {
    "rattle-examples.json": "108041ef36fd136717796804806b1b0060d8eab69da0e61cd55866e3106f4ef2",
    "rattle-rust.json": "72e44a30ec6ca99932c827a1a978dd471e6b72b58fba9729bd2846fd4a8d6637",
}
TITLES = {
    "front": "early matches",
    "short": "short records",
    "mixed": "mixed lengths",
    "long": "long scans",
}


def check(ok, what):
    if not ok:
        raise ValueError("Mismatched Rattle trial evidence: " + what)


def read_data(path, expected):
    check(path.stat().st_size <= 150000, "file too large")
    data = path.read_bytes()
    check(hashlib.sha256(data).hexdigest() == expected, path.name)
    return json.loads(data)


def replay(
    record, seed, order, reference, size, cap, *, draw_input=False, keep_order=False
):
    # Reconstruct all 21 interleaved trials and the bootstrap from integer samples.
    raw = record["paired_ns"]
    check(record["seed"] == seed and len(raw) == 21, "missing pairs or wrong seed")
    rng = random.Random(seed)
    keys = list(order)
    for i in range(23):
        if draw_input:
            rng.getrandbits(64)
        if not keep_order:
            keys = list(order)
        rng.shuffle(keys)
        if i >= 2:
            pair = raw[i - 2]
            check(list(pair) == keys, "variant or order")
            check(all(type(n) is int and n > 0 for n in pair.values()), "time")
    cols = {k: [row[k] for row in raw] for k in sorted(keys)}
    medians = {k: sorted(ns)[10] for k, ns in cols.items()}
    if "median_ns" in record:
        check(record["median_ns"] == medians, "reported batch medians")
    summary = {}
    for key, ns in cols.items():
        ratios = [
            math.ceil(elapsed * 10000 / base)
            for elapsed, base in zip(ns, cols[reference], strict=True)
        ]
        # Python's unweighted sampling uses floor(U*n). Re-derive without the
        # measurement code or binary predicate.
        draws = [
            sorted(ratios[int(rng.random() * 21)] for _ in range(21))[10]
            for _ in range(4000)
        ]
        upper = sorted(draws)[3899]
        summary[key] = {
            "median_ms": round(medians[key] / 1e6, 3),
            "median_ratio_bp": sorted(ratios)[10],
            "upper_bp": upper,
            "clears_5pct": upper <= 9500 and size <= cap,
        }
    if "summary" in record:
        check(record["summary"] == summary, "reported ratios")
    return medians, summary


def examples():
    report = read_data(DATA / "rattle-examples.json", FIXTURES["rattle-examples.json"])
    plan = read_data(lab.PLAN, lab.PLAN_SHA256)
    check(
        report["source"] == lab.FILES and report["plan_sha256"] == lab.PLAN_SHA256,
        "scan inputs",
    )
    check(
        report["rejected"] == 4 and report["schema"] == "formation.rattle-example/2",
        "proof checks",
    )
    builds = report["builds"]
    for key, b in builds.items():
        check(
            b["differential"] == (250 if key.startswith("program") else 265),
            "oracle cases",
        )
    gate = report["timing"]
    for cap, observed in zip(
        [15, 127, 255, 191], [*gate["development"], gate["confirmation"]], strict=True
    ):
        check(observed["cap"] == cap, "gate scenario")
        replay(
            observed,
            129486271 if cap == 191 else 9049 + cap,
            lab.VARIANTS,
            "plain",
            builds["program.o3"]["size"],
            204800,
            draw_input=True,
        )
    check(
        all(
            any(not r["summary"][v]["clears_5pct"] for r in gate["development"])
            for v in ("early", "flat")
        )
        and gate["selected"] == gate["retained"] == "plain",
        "predicate decision",
    )
    scan = report["scan_timing"]
    variants = plan["comparison"]
    shapes = plan["controls"] + plan["development"] + [plan["confirmation"]]
    series = scan["controls"] + scan["development"] + [scan["confirmation"]]
    for i, (case, shape) in enumerate(zip(series, shapes, strict=True)):
        check(case["shape"] == shape, "scan shape")
        tested = variants if i + 1 < len(shapes) else ["scalar", scan["selected"]]
        replay(
            case,
            plan["seed"] + i,
            tested,
            "scalar",
            builds["scan.o3"]["size"],
            plan["artifact_bytes_cap"],
        )
    valid = [
        v
        for v in variants[1:]
        if all(r["summary"][v]["clears_5pct"] for r in scan["development"])
    ]
    best = min(
        valid,
        key=lambda k: sum(
            r["summary"][k]["median_ratio_bp"] for r in scan["development"]
        ),
    )
    check(
        scan["selected"] == best
        and scan["retained"] == best
        and scan["confirmation"]["summary"][best]["clears_5pct"],
        "scan decision",
    )
    return builds["program.o3"]["sha256"]


def measurements():
    for rel, expected in {**lab.FILES, **mixed.MIX}.items():
        check(
            hashlib.sha256((lab.ROOT / rel).read_bytes()).hexdigest() == expected, rel
        )
    predicate = examples()
    plan = read_data(mixed.PLAN, mixed.PLAN_SHA)
    report = read_data(DATA / "rattle-rust.json", FIXTURES["rattle-rust.json"])
    check(
        report["schema"] == "formation.rattle-rust/1"
        and report["plan_sha256"] == mixed.PLAN_SHA,
        "batch plan",
    )
    check(
        report["builds"]["predicate"]["sha256"] == predicate
        and report["source"] == mixed.MIX,
        "benchmark source",
    )
    langs = ["rust", "rattle"]
    size = max(report["builds"][lang]["size"] for lang in langs)
    profiles = report["results"]["profiles"]
    check(set(profiles) == set(TITLES), "profiles")
    for idx, (name, n, m, _) in enumerate(plan["batches"]):
        item = profiles[name]
        variants = plan["variants"]
        choice = {}
        for phase, field in enumerate(["development", "confirmation"]):
            seed = plan["seed"] + idx + 100 * phase
            record = item[field]
            args = mixed.batch(name, (n, m)[phase], seed)
            check(
                hashlib.sha256(json.dumps(args).encode()).hexdigest()
                == record["batch_sha256"],
                "batch",
            )
            tested = [
                lang + "-" + v
                for lang in langs
                for v in ([choice[lang]] if phase else variants)
            ]
            medians, summary = replay(
                record,
                seed,
                tested,
                tested[0],
                size,
                plan["max_binary_bytes"],
                keep_order=True,
            )
            if phase == 0:
                choice = {
                    lang: min(variants, key=lambda v: medians[lang + "-" + v])
                    for lang in langs
                }
                check(choice == item["selected"], "frozen choices")
            else:
                result = summary[tested[1]]
                check(result == item["relative_to_rust"], "confirmation")
                check(
                    item["trial"] == ("rattle" if result["clears_5pct"] else "rust"),
                    "recommendation",
                )
    return profiles


def attach_trial(goal, report, n, rust_ns, rattle_ns, upper_bp, gain_bp):
    # The scope protects against accidental reuse. This never grants trust,
    # changes a permission or provides a path to execute anything.
    scope = [
        "formation.synthetic-trial/1",
        "linux_x64",
        goal["workload"],
        goal["outcome"],
        goal["verify"],
        goal["feedback"],
        report,
        n,
        rust_ns,
        rattle_ns,
        upper_bp,
        gain_bp,
    ]
    raw = json.dumps(scope, separators=(",", ":"), ensure_ascii=False).encode()
    return goal | {
        "synthetic_trial": {
            "report_sha256": report,
            "scope_sha256": hashlib.sha256(raw).hexdigest(),
            "pairs": n,
            "rust_ns": rust_ns,
            "rattle_ns": rattle_ns,
            "upper_ratio_bp": upper_bp,
            "minimum_gain_bp": gain_bp,
        }
    }


def measured_plan():
    profiles = measurements()
    goals = []
    for name in ("mixed", "front", "short", "long"):
        item = profiles[name]
        confirm = item["confirmation"]
        timings = confirm["median_ns"]
        goals.append(
            attach_trial(
                {
                    "outcome": f"{TITLES[name].capitalize()}\nSpeed up the search for the first delimiter.",
                    "verify": "Return the first match or prove absence. Beat optimized Rust by at least 5% on fresh records.",
                    "feedback": "Preserve byte offsets for Unicode and repeated delimiters. Retest on new inputs before changing languages.",
                    "workload": "kernel",
                },
                FIXTURES["rattle-rust.json"],
                len(confirm["paired_ns"]),
                timings["rust-" + item["selected"]["rust"]],
                timings["rattle-" + item["selected"]["rattle"]],
                item["relative_to_rust"]["upper_bp"],
                500,
            )
        )
    return {"goals": goals, "active": 0, "target": "linux_x64", "rattle": "auto"}


if __name__ == "__main__":
    for goal in measured_plan()["goals"]:
        t = goal["synthetic_trial"]
        print(goal["outcome"])
        print(
            f"Median Rust {t['rust_ns'] / 1e6:.3f} ms, Rattle {t['rattle_ns'] / 1e6:.3f} ms. Upper ratio {t['upper_ratio_bp'] / 100:.2f}%."
        )
    print(
        "Verified inputs, randomized order, development choices, paired ratios and recommendations."
    )
