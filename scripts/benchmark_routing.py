"""Reproduce the offline routing comparison with no model clients or network."""

import json
import subprocess
from hashlib import sha256
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "local/src"


def run():
    invocation = subprocess.run(
        [
            "cargo",
            "test",
            "--manifest-path",
            "local/Cargo.toml",
            "--locked",
            "--offline",
            "--",
            "routing::trials::",
            "learning::trials::",
            "routing::benchmark::workload",
            "--nocapture",
            "--test-threads=1",
        ],
        cwd=ROOT,
        text=True,
        capture_output=True,
        timeout=600,
        check=False,
    )
    if invocation.returncode:
        raise SystemExit(invocation.stderr + "\n" + invocation.stdout)
    datasets = [
        "router_tasks.tsv",
        "router_challenge.tsv",
        "routing_development.tsv",
        "routing_holdout.tsv",
    ]
    output = {
        "method": "Offline routing policy tests. All provider status, history and future outcomes are synthetic.",
        "sources": {
            name: sha256((SRC / name).read_bytes()).hexdigest()
            for name in datasets
            + [
                "../task.rs",
                "previous_detector.rs",
                "history_trials.rs",
                "routing_trials.rs",
            ]
        },
        "legacy": [],
        "classification": [],
        "shadow": [],
    }
    for line in invocation.stdout.splitlines():
        line = line.split(" ... ", 1)[-1]
        if line.startswith("ROUTING "):
            output["classification"].append(json.loads(line[8:]))
        elif line.startswith("SHADOW "):
            output["shadow"].append(json.loads(line[7:]))
        elif "general/code/writing/research" in line:
            output["legacy"].append(line)
    assert len(output["legacy"]) == 12
    assert len(output["classification"]) == 4
    assert len(output["shadow"]) == 2
    return output


if __name__ == "__main__":
    print(json.dumps(run(), indent=2, sort_keys=True))
