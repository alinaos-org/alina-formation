"""Exercise Stop while each scripted subscription process refuses to read stdin."""

import argparse
import hashlib
import json
import socket
import sqlite3
import subprocess
import tempfile
from contextlib import closing
from pathlib import Path
from time import monotonic, sleep

import check_live
import check_local as local
from check_scheduler import PROFILES, run

PROMPT = "Read this synthetic note. " + ("λ⚙" * 1190)


def exercise(home, profile, index, stall):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    mock = root / profile
    (mock / "limit-pipe").touch()
    if stall:
        (mock / "stall").touch()
    command = check_live.REQUEST | {
        "codex": index == 0,
        "claude": index == 1,
        "gemini": check_live.GEMINI if index == 2 else None,
        "prompt": PROMPT,
    }
    key = f"formation-short-pipe-{profile}"
    packet = {"v": 2, "request_id": key, "command": command}
    marker = mock / "partial"
    with subprocess.Popen(
        [local.WORKER],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=env,
    ) as p:
        try:
            p.stdin.write((json.dumps(packet) + "\n").encode())
            p.stdin.flush()
            end = monotonic() + 8
            while monotonic() < end and not marker.exists() and p.poll() is None:
                sleep(0.01)
            assert marker.exists(), (profile, p.poll())
            assert (mock / "pipe-ready").is_file()
            if profile == "claude":
                assert (mock / "second-check").is_file()
            started = monotonic()
            out, err = p.communicate(
                input=b'{"stop":1}\n' if stall else None, timeout=9
            )
            elapsed = monotonic() - started
        finally:
            if p.poll() is None:
                p.kill()
                p.wait(4)
    assert p.returncode == 0 and not err and b"PRIVATE_SENTINEL" not in out, (
        p.returncode,
        err,
    )
    assert not Path("/proc", marker.read_text()).exists()
    events = [json.loads(line) for line in out.splitlines()]
    assert events[-1]["event"] == "history"
    turns = events[-1]["turns"]
    assert turns[0]["state"] == "complete"
    assert turns[1]["state"] == ("interrupted" if stall else "complete")
    with closing(sqlite3.connect(root / "chats.sqlite3")) as db:
        assert db.execute("select sum(starts) from native_usage").fetchone() == (1,)
        assert db.execute(
            "select stopped from turn_metrics where turn=?", [turns[1]["id"]]
        ).fetchone() == (int(stall),)
    receipt = run(env, command, key)
    assert len(receipt) == 1
    assert not list(mock.rglob("formation-text-*.md"))
    if stall:
        assert receipt[0]["phases"] == ["complete", "uncertain"]
        return {
            "ms": round(elapsed * 1000, 1),
            "received": (mock / "requests").exists(),
        }
    assert (mock / "requests").read_text().splitlines() == [json.dumps(PROMPT)]
    print(profile, "exact Unicode request after temporary input stall")


def trial(profile, index, stall):
    with tempfile.TemporaryDirectory() as tmp:
        return exercise(Path(tmp), profile, index, stall)


def compare(prior, cycles):
    def digest(worker):
        return hashlib.sha256(Path(worker).read_bytes()).hexdigest()

    worker = local.WORKER
    report = {
        "format": "formation-stalled-input/v1",
        "synthetic": True,
        "input_bytes": len(PROMPT.encode()),
        "after_binary": digest(worker),
        "after": {},
    }
    if prior:
        report["before_binary"] = digest(prior)
        report["before"] = {}
        try:
            local.WORKER = prior
            for idx, profile in enumerate(PROFILES):
                before = trial(profile, idx, True)
                report["before"][profile] = before
                print("before", profile, before)
        finally:
            local.WORKER = worker
    for idx, profile in enumerate(PROFILES):
        trial(profile, idx, False)
        results = []
        for _ in range(cycles):
            value = trial(profile, idx, True)
            assert not value["received"] and value["ms"] < 2000, (profile, value)
            results.append(value)
        report["after"][profile] = results
        ms = sorted(v["ms"] for v in results)
        print(
            profile,
            "stop to exit, milliseconds",
            len(ms),
            "tests. p95",
            ms[(95 * len(ms) - 1) // 100],
            "max",
            max(ms),
        )
    return report


if __name__ == "__main__":
    if not __debug__ or [n for _, n in socket.if_nameindex()] != ["lo"]:
        raise SystemExit("This test requires a loopback-only network and assertions.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--before", type=Path, help="Optional trusted earlier formation-local binary"
    )
    parser.add_argument("--cycles", type=int, default=1, choices=range(1, 51))
    args = parser.parse_args()
    fixture = local.fixture()
    try:
        result = compare(args.before, args.cycles)
        if args.before or args.cycles > 1:
            dest = local.ROOT / "target/local-check/stalled-input.json"
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(json.dumps(result, indent=2) + "\n")
    finally:
        fixture.release.set()
        fixture.shutdown_request_event.set()
        fixture.shutdown()
        fixture.server_close()
