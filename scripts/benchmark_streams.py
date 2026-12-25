"""Compare two trusted installed builds with the private stream fixture.

Use the loopback-only namespace from README. Capture counts and durations
only. Pass each installation directory containing bin/formation-desktop.
"""

import argparse
import json
from hashlib import sha256
from pathlib import Path
from statistics import mean

import bench
import check_local as local
from check_dashboard_load import summary
from check_stream_load import OUT, run

ORDER = ("before", "after", "after", "before", "after", "before", "before", "after")


def observations(data):
    samples = [v for lane in data["committed_ms"] for v in lane]
    result = {
        "wal_growth_bytes": data["wal_growth_bytes"],
        "committed_ms": [round(v, 2) for v in samples],
        "capture": summary(data["capture_ms"]),
        "sender_jitter": summary(data["client_jitter_ms"]),
        "effective_hz": [round(f, 3) for f in data["effective_hz"]],
    }
    assert len(samples) == 32 and all(0 <= x < 5000 for x in samples)
    if "from_client_ms" in data:
        visible = [v for lane in data["from_client_ms"] for v in lane]
        assert len(visible) == 32 and all(0 <= x < 5000 for x in visible)
        result["visible_ms"] = [round(v, 2) for v in visible]
        if "keys_ms" in data:
            assert data["kept_selection"] and len(data["keys_ms"]) >= 10
            result["keys_ms"] = [round(v, 2) for v in data["keys_ms"]]
            result["kept_selection"] = True
    else:
        assert data["pointer_ms"]
        result["visible_ms"] = [round(v, 2) for v in data["pointer_ms"]]
    return result


def analyze(rows):
    if tuple(r["version"] for r in rows) != ORDER:
        raise ValueError("Expected four complete, ordered run pairs.")
    result = {}
    for version in ("before", "after"):
        group = [r for r in rows if r["version"] == version]
        values = {}
        tests = [("stream", "text"), ("pointer", "pointer")]
        if any("interactive" in r for r in rows):
            tests.extend(
                [("interactive", "text_while_resizing"), ("interactive", "resize")]
            )
        for test, metric in tests:
            field = "keys_ms" if metric == "resize" else "visible_ms"
            if test == "interactive":
                assert all(r[test]["kept_selection"] for r in group)
            visible = [v for r in group for v in r[test][field]]
            commits = [v for r in group for v in r[test]["committed_ms"]]
            values[metric] = summary(visible)
            values[metric]["mean_ms"] = round(mean(visible), 1)
            values[metric]["committed"] = summary(commits)
            values[metric]["mean_wal_growth_bytes"] = round(
                mean(r[test]["wal_growth_bytes"] for r in group)
            )
            values[metric]["run_p95_ms"] = [
                summary(r[test][field])["p95_ms"] for r in group
            ]
        result[version] = values
    return result


def paired(before, after, interactive=False):
    dest = OUT / ("paired-input.json" if interactive else "paired-streams.json")
    installs = {
        "before": before.resolve(strict=True),
        "after": after.resolve(strict=True),
    }
    output = {
        "format": "formation-stream-comparison/v2"
        if interactive
        else "formation-stream-comparison/v1",
        "runs": [],
        "workers": {},
        "desktops": {},
    }
    for name, root in installs.items():
        assert (root / "bin/formation-desktop").is_file()
        output["desktops"][name] = sha256(
            (root / "bin/formation-gpui").read_bytes()
        ).hexdigest()
        output["workers"][name] = sha256(
            (root / "bin/formation-local").read_bytes()
        ).hexdigest()
    with (OUT / "paired-streams.log").open("w") as log:
        for version in ORDER:
            root = installs[version]
            bench.HOSTS["gpui"] = [root / "bin/formation-desktop"]
            local.WORKER = root / "bin/formation-local"
            row = {"version": version}
            for mode in (
                ("stream", "pointer", "interactive")
                if interactive
                else ("stream", "pointer")
            ):
                obs = observations(run(mode, log))
                row[mode] = obs
                print(
                    len(output["runs"]) + 1,
                    version,
                    mode,
                    summary(obs["visible_ms"]),
                    flush=True,
                )
            output["runs"].append(row)
            dest.write_text(json.dumps(output, indent=2) + "\n")
    output["summary"] = analyze(output["runs"])
    dest.write_text(json.dumps(output, indent=2) + "\n")
    print(json.dumps(output["summary"], indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument(
        "--interactive",
        action="store_true",
        help="Also drag, select and resize on both builds.",
    )
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    paired(args.before, args.after, args.interactive)
