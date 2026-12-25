"""Time local interaction operations and a scripted stream stop on Linux.

This is a software rehearsal. No microphone, wearable, account, real model,
remote shutdown or billing result. Use a trusted packaged worker only.
"""

import argparse
import hashlib
import json
import math
import os
import select
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from time import perf_counter_ns

SURFACES = ("desktop", "voice", "ai_glasses", "ar_glasses")


def elapsed(start):
    return round((perf_counter_ns() - start) / 1_000_000, 3)


def exercise(worker):
    import check_controls as app

    app.local.WORKER = worker
    home = Path.home()
    assert not any(os.environ.get(k) for k in ("DISPLAY", "WAYLAND_DISPLAY"))
    assert not any(shutil.which(k) for k in ("claude", "codex", "agy", "ollama"))
    data = app.environment(home / "cycles")
    app.save(data, app.BOOK)
    timings = {}
    extra = {}
    initial = len(list(Path("/proc/self/fd").iterdir()))

    def save(key, start):
        timings.setdefault(key, []).append(elapsed(start))

    for i in range(100):
        start = perf_counter_ns()
        with app.host(data) as h:
            app.start(h, SURFACES[i % 4], "goals")
            save("session_open", start)
            assert h.state["revision"] == i + 1
            start = perf_counter_ns()
            assert h.review("status").fields == (("Revision", str(i + 1)),)
            save("status", start)
            start = perf_counter_ns()
            old = h.review("feedback")
            save("detail", start)
            text = f"Bounded iteration {i}"
            start = perf_counter_ns()
            preview = h.review("set feedback " + text)
            save("edit_review", start)
            assert dict(preview.fields)["Before"] == dict(old.fields)["Feedback"]
            assert dict(preview.fields)["After"] == text
            start = perf_counter_ns()
            result = h.confirm(preview)
            save("commit", start)
            assert result["kind"] == "saved" and result["state"]["revision"] == i + 2
            start = perf_counter_ns()
        save("close_and_reap", start)
        assert h.child.poll() is not None and h.session is None
    extra["fd_delta_after_cycles"] = (
        len(list(Path("/proc/self/fd").iterdir())) - initial
    )
    assert extra["fd_delta_after_cycles"] == 0
    assert app.get(data)["revision"] == 101
    # Separate synthetic profiles avoid quota carry-over. The fake client is
    # held after emitting its first delta while the stream owns the writer.
    for i in range(32):
        case = home / f"fixture-{i}"
        env = app.check_live.setup(case, case / "data")
        with app.stream(case, env) as stream, app.host(env) as h:
            app.start(h, SURFACES[i % 4], "goals")
            assert stream.poll() is None
            app.reason(h.review("goal"), "busy")
            # Timestamp readiness on a kernel process descriptor. A timed
            # subprocess wait can add its polling interval to the measurement.
            fd = os.pidfd_open(stream.pid)
            try:
                event = select.poll()
                event.register(fd, select.POLLIN)
                start = perf_counter_ns()
                result = h.stop()
                save("stop_request_ack", start)
                assert result == {"kind": "stop_requested"}
                assert event.poll(8000), "Local stop did not finish"
                save("stop_through_local_stream_exit", start)
                stream.wait(timeout=1)
            finally:
                os.close(fd)
        root = case / "data/formation"
        assert app.counts(root) == [0, 1, 0] and not list(
            root.glob(".formation-stream-*")
        )

    def stats(samples):
        data = sorted(samples)
        return {
            "n": len(data),
            "p50": data[math.ceil(len(data) * 0.5) - 1],
            "p95": data[math.ceil(len(data) * 0.95) - 1],
            "max": data[-1],
        }

    print(
        json.dumps(
            {
                "schema": "formation.local-controls-latency/1",
                "worker_sha256": hashlib.sha256(worker.read_bytes()).hexdigest(),
                "sample": "Fresh worker per session, populated synthetic library, no cache flush. Stop times start at the trusted local control. Local exit observed with pidfd. Scripted held client with writer busy. No speech, device transport or remote termination measured.",
                "surfaces": SURFACES,
                "committed_revisions": 100,
                "uncertain_interrupted_fixture_streams": 32,
                **extra,
                "milliseconds_nearest_rank": {k: stats(v) for k, v in timings.items()},
                "milliseconds_in_order": timings,
            },
            indent=2,
        )
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    args = parser.parse_args()
    worker = (args.package / "bin/formation-local").resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="formation-controls-bench-") as folder:
        root = Path(folder)
        (root / "bin").mkdir()
        (root / "bin/python3").symlink_to(Path(sys.executable).resolve(strict=True))
        env = {
            "HOME": folder,
            "PATH": str(root / "bin"),
            "LANG": "C.UTF-8",
            "XDG_RUNTIME_DIR": folder,
        }
        subprocess.run(
            [
                shutil.which("unshare") or "/usr/bin/unshare",
                "--user",
                "--map-current-user",
                "--net",
                sys.executable,
                "-IB",
                "-c",
                "import sys; from pathlib import Path; sys.path.insert(0,sys.argv[1]); from bench_controls import exercise; exercise(Path(sys.argv[2]))",
                str(Path(__file__).resolve().parent),
                str(worker),
            ],
            stdin=subprocess.DEVNULL,
            cwd=root,
            env=env,
            start_new_session=True,
            timeout=240,
            check=True,
        )


if __name__ == "__main__":
    main()
