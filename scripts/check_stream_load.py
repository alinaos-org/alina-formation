"""Two simultaneous, paced local clients in an isolated synthetic project."""

import json
import select
import socket
import sqlite3
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager, nullcontext
from http.server import ThreadingHTTPServer
from itertools import pairwise
from pathlib import Path
from threading import Event, Thread
from time import monotonic, sleep

from check_dashboard_load import summary
from check_local import SECOND, Fixture
from check_local_ui import OUT, desktop
from check_startup import seed


class Streams(Fixture):
    def do_POST(self):
        if self.path != "/api/chat":
            super().do_POST()
            return
        req = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        lane = int(req["model"] == SECOND["name"])
        self.send_response(200)
        self.end_headers()

        def write(text, done=False):
            data = {
                "model": req["model"],
                "message": {"role": "assistant", "content": text},
                "done": done,
            }
            if done:
                data.update(
                    done_reason="stop",
                    prompt_eval_count=7,
                    eval_count=401,
                    total_duration=8000000000,
                )
            self.wfile.write(json.dumps(data).encode() + b"\n")
            self.wfile.flush()

        write("Inspecting the test record")
        self.server.lanes[lane].set()
        if not self.server.begin.wait(16):
            return
        key = "B" if lane else "A"
        times = self.server.times[lane]
        for n in range(400):
            tick = self.server.start + n * 0.02
            if tick > monotonic():
                sleep(max(0, tick - monotonic()))
            pos = n % 25
            value = (
                f"\n█  {key}{n // 25 + 1:02d}   "
                if not pos
                else "Local response recorded."[pos - 1]
            )
            times.append(monotonic())
            write(value)
        self.server.finish.wait(10)
        write("", True)


def fixture():
    s = ThreadingHTTPServer(("127.0.0.1", 11434), Streams)
    s.kind = "normal"
    s.multi = True
    s.seen = []
    s.begin, s.finish = Event(), Event()
    s.lanes = Event(), Event()
    s.times = [[], []]
    Thread(target=s.serve_forever, daemon=True).start()
    return s


@contextmanager
def observer(p, mode):
    # Accept only the private compositor socket made by bench.display.
    path = Path(p.env["WAYLAND_DISPLAY"])
    runtime = Path(p.env["XDG_RUNTIME_DIR"])
    assert path.parent == runtime == Path(p.env["SWAYSOCK"]).parent
    assert runtime.name.startswith("formation-") and path.is_socket()
    with socket.socket(socket.AF_UNIX) as connection:
        connection.connect(str(path))
        fd = connection.fileno()
        with subprocess.Popen(
            ["formation-test-paint", mode, str(fd)],
            env=p.env,
            pass_fds=(fd,),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
        ) as reader:

            def sample():
                reader.stdin.write(b"?")
                reader.stdin.flush()
                if not select.select([reader.stdout], [], [], 3)[0]:
                    raise TimeoutError("No response from test-paint")
                result = reader.stdout.readline()
                if not result:
                    raise RuntimeError(
                        f"test-paint stopped at {reader.wait(timeout=1)}"
                    )
                return [int(n) for n in result.split()]

            try:
                yield sample
            finally:
                reader.stdin.close()
                try:
                    reader.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    reader.kill()
                    reader.wait()
            assert reader.returncode == 0


def storage(path, server, monitor=None):
    # Independent observation from the first read transaction that sees the
    # character in the committed answer. Never read any personal profile.
    start = len("Inspecting the test record")
    interval = len("\n█  A01   Local response recorded.")
    delays = [[], []]
    with sqlite3.connect(path.as_uri() + "?mode=ro", uri=True) as conn:
        while monotonic() < server.start + 11:
            if monitor is not None:
                monitor.before_read(server)
            for lane, n in conn.execute(
                "SELECT lane,length(answer) FROM turns WHERE id>10000"
            ):
                while (
                    len(delays[lane]) < 16
                    and n >= start + interval * len(delays[lane]) + 2
                ):
                    t = server.times[lane][len(delays[lane]) * 25]
                    delays[lane].append(1000 * (monotonic() - t))
            if all(len(d) == 16 for d in delays):
                return delays
            sleep(0.004)
    raise RuntimeError("Missing committed markers")


def readings(sample, server):
    # Timed from the synthetic client immediately before socket output until
    # both screenshot data and the checked pixels have reached the test.
    samples = [[], []]
    polls = []
    for i in range(16):
        deadline = server.start + i * 0.5
        sleep(max(0, deadline - monotonic() - 0.025))
        while True:
            before = monotonic()
            checks = [bool(value & (1 << i)) for value in sample()]
            assert len(checks) == 2
            end = monotonic()
            polls.append(1000 * (end - before))
            for j, detected in enumerate(checks):
                if detected and len(samples[j]) == i:
                    assert len(server.times[j]) > 25 * i, (i, j, "marker before output")
                    samples[j].append(1000 * (end - server.times[j][25 * i]))
            if all(checks):
                break
            if end > deadline + 3:
                raise RuntimeError(
                    f"Missing visible marker {i} after {checks}, last masks {sample()}"
                )
    return {"from_client_ms": samples, "capture_ms": polls}


def hover(p, active):
    subprocess.run(
        [
            "swaymsg",
            "seat",
            "seat0",
            "cursor",
            "set",
            "1865" if active else "1510",
            "1046",
        ],
        env=p.env,
        stdout=subprocess.DEVNULL,
        check=True,
        timeout=3,
    )


def pointer(p, server, sample):
    samples = []
    polls = []
    active = True
    while monotonic() < server.start + 7.6:
        start = monotonic()
        hover(p, active)
        while True:
            s = monotonic()
            (visible,) = sample()
            end = monotonic()
            polls.append(1000 * (end - s))
            if visible == active:
                samples.append(1000 * (end - start))
                break
            if end > start + 2:
                raise RuntimeError(f"Missing hover, expected {active}")
        active = not active
        sleep(max(0, 0.19 - (end - start)))
    assert samples
    return {"pointer_ms": samples, "capture_ms": polls}


def interactive(p, server, sample):
    """Observe both lanes, the highlighted passage and each splitter move.

    Measure until a matching frame is captured. This includes launching
    wtype, delivering the input, painting the output and the observation.
    Never assume a movement succeeded because the input command returned.
    """
    polls = []
    timings = [[], []]
    moves = []
    selected = False
    with ThreadPoolExecutor(max_workers=1) as pool:

        def run(*args):
            return pool.submit(subprocess.run, args, env=p.env, check=True, timeout=3)

        def read():
            nonlocal selected
            start = monotonic()
            left, right, offset, marked = sample()
            end = monotonic()
            polls.append((end - start) * 1000)
            if selected and not marked:
                raise RuntimeError(
                    "Lost the selected passage while resizing or streaming"
                )
            selected = selected or marked
            for lane, mask in enumerate([left, right]):
                i = len(timings[lane])
                while i < 16 and mask & (1 << i):
                    assert len(server.times[lane]) > 25 * i
                    timings[lane].append((end - server.times[lane][25 * i]) * 1000)
                    i += 1
            return offset, end

        def until(predicate, reason):
            start = monotonic()
            while True:
                offset, now = read()
                if predicate(offset, now):
                    return now
                if now - start > 3:
                    raise RuntimeError(
                        f"Missing {reason}, shift {offset}, marked {selected}, lines {list(map(len, timings))}"
                    )

        until(lambda _, now: now >= server.start + 0.18, "first output")
        drag = run("formation-test-pointer", "dual-select")
        until(lambda _, now: selected and drag.done(), "selected text")
        drag.result()
        resize = run("formation-test-pointer", "dual-resize")
        until(lambda x, _: abs(x - 51) <= 1 and resize.done(), "dragged divider")
        resize.result()
        target = 0
        key = "Home"
        while monotonic() < server.start + 7.5:
            start = monotonic()
            press = run("wtype", "-k", key)
            end = until(
                lambda x, _, target=target: abs(x - target) <= 1, "divider after " + key
            )
            press.result()
            moves.append(1000 * (end - start))
            target = 32 - target
            key = "Right" if target else "Left"
            until(lambda _, now, start=start: now >= start + 0.235, "next key window")
        until(
            lambda x, now: (
                all(len(lane) == 16 for lane in timings) and now >= server.start + 7.95
            ),
            "all visible lines",
        )
        assert selected and len(moves) >= 10
        print("Resize", summary(moves), "highlight remained visible", flush=True)
    return {
        "from_client_ms": timings,
        "keys_ms": moves,
        "capture_ms": polls,
        "kept_selection": True,
    }


def drive(home, server, log, mode, monitor=None):
    if monitor is not None and mode != "pointer":
        raise ValueError("Concurrent observations require the pointer trial.")
    path = seed(home / "profile")
    with desktop(home, log) as p:

        def capture(name):
            p.call(
                "grim",
                "-s",
                "1",
                "-o",
                "HEADLESS-1",
                str(OUT / ("dual-load-" + name + ".png")),
            )

        p.click(590, 235)
        sleep(0.5)
        p.click(485, 322)
        p.click(485, 378)
        p.type_text("Inspect the synthetic records in sequence.")
        capture("before")
        p.press("Return")
        assert all(lane.wait(8) for lane in server.lanes)
        p.call("swaymsg", "output HEADLESS-1 mode 3840x2160 scale 2 pos 0 0")
        p.call("swaymsg", "create_output")
        p.call("swaymsg", "output HEADLESS-2 mode 3840x2160 scale 2 pos 1920 0")
        p.call("swaymsg", "focus output HEADLESS-1")
        sleep(1)
        outputs = json.loads(
            subprocess.check_output(["swaymsg", "-t", "get_outputs", "-r"], env=p.env)
        )
        assert [
            (o["current_mode"]["width"], o["current_mode"]["height"], o["scale"])
            for o in outputs
        ] == [(3840, 2160, 2)] * 2
        with (
            observer(p, mode) as sample,
            ThreadPoolExecutor(max_workers=1) as pool,
            monitor.prepare(p) if monitor is not None else nullcontext(),
        ):
            if mode == "pointer":
                hover(p, False)
                sleep(0.2)
            initial = sample()
            if mode == "interactive":
                assert (
                    initial[:2] == [0, 0] and abs(initial[2]) <= 1 and not initial[3]
                ), initial
            else:
                assert not any(initial)
            journal = Path(str(path) + "-wal")
            initial_bytes = journal.stat().st_size
            server.start = monotonic() + 0.1
            disk = pool.submit(storage, path, server, monitor)
            server.begin.set()
            sleep(0.1)
            try:
                if mode == "stream":
                    report = readings(sample, server)
                elif mode == "interactive":
                    report = interactive(p, server, sample)
                elif monitor is not None:
                    report = monitor.measure(path, p, server, sample)
                else:
                    report = pointer(p, server, sample)
            except Exception:
                capture("failed-" + mode)
                with sqlite3.connect(path.as_uri() + "?mode=ro", uri=True) as db:
                    print(
                        "Stored at failure",
                        db.execute(
                            "SELECT lane,state,length(answer) FROM turns WHERE id>10000"
                        ).fetchall(),
                    )
                print("Updates sent", list(map(len, server.times)))
                raise
            report["committed_ms"] = disk.result(timeout=12)
            print(
                "Committed",
                summary([v for lane in report["committed_ms"] for v in lane]),
                flush=True,
            )
        sleep(max(0, server.start + 8.2 - monotonic()))

        def written():
            with sqlite3.connect(path.as_uri() + "?mode=ro", uri=True) as conn:
                return conn.execute(
                    "SELECT count(*) FROM turns WHERE id>10000 AND answer LIKE '%16   Local response recorded.'"
                ).fetchone() == (2,)

        p.until(written, "last full line in each stored answer", timeout=4)
        # File growth is a proxy. Checkpoints and preallocated space can hide
        # writes. Never equate this with physical disk wear or commit counts.
        report["wal_growth_bytes"] = journal.stat().st_size - initial_bytes
        capture("last-" + mode)
        server.finish.set()

        def done():
            with sqlite3.connect(path) as conn:
                return [
                    s[0] for s in conn.execute("SELECT state FROM turns WHERE id>10000")
                ] == ["complete", "complete"]

        p.until(done, "the final two answers", 12)
        assert list(map(len, server.times)) == [400, 400]
        with sqlite3.connect(path) as db:
            assert db.execute("select count(*) from turns").fetchone() == (10002,)
            for lane, answer in db.execute(
                "SELECT lane,answer FROM turns WHERE id>10000"
            ):
                key = "AB"[lane]
                expected = "Inspecting the test record" + "".join(
                    f"\n█  {key}{n:02d}   Local response recorded."
                    for n in range(1, 17)
                )
                assert answer == expected, (lane, len(answer), len(expected))
        report["effective_hz"] = [
            399 / (times[-1] - times[0]) for times in server.times
        ]
        report["client_jitter_ms"] = [
            1000 * abs((b - a) - 0.02) for t in server.times for a, b in pairwise(t)
        ]
        return report


def run(mode, log, monitor=None):
    with tempfile.TemporaryDirectory() as tmp:
        server = fixture()
        try:
            return drive(Path(tmp), server, log, mode, monitor)
        finally:
            server.finish.set()
            server.shutdown()
            server.server_close()


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    data = {
        "format": "formation-paced-streams/v1",
        "fixture": "Two private 3840x2160 2x virtual outputs, 10000 synthetic prior messages, two simultaneous local HTTP clients at 50 chunks/s.",
    }
    with (OUT / "dual-load.log").open("w") as log:
        for mode in ("stream", "pointer", "interactive"):
            sample = run(mode, log)
            data[mode] = sample
            timings = sample.get("pointer_ms") or [
                value for lane in sample["from_client_ms"] for value in lane
            ]
            print(
                mode,
                summary(timings),
                "capture",
                summary(sample["capture_ms"]),
                "rates",
                sample["effective_hz"],
                flush=True,
            )
            (OUT / "stream-load.json").write_text(json.dumps(data, indent=2) + "\n")
