#!/usr/bin/env python3
"""Release preview comparison using private Wayland displays and visible pixels."""

import argparse
import csv
import os
import signal
import subprocess as sp
import tempfile
from contextlib import ExitStack, contextmanager
from pathlib import Path
from time import monotonic as now
from time import sleep

ROOT = Path(__file__).resolve().parents[1]
TOOLS = ROOT / "result-tools"
HOSTS = {
    "electron": [
        ROOT / "result-electron/bin/formation-desktop",
        "--ozone-platform=wayland",
    ],
    "tauri": [ROOT / "desktop/tauri/target/release/formation-tauri"],
    "gpui": [ROOT / "result/bin/formation-desktop"],
}


def example(name="gpui"):
    """The command that opens the scripted example, which the timing probes read."""
    return [*HOSTS[name], *(["--demo"] if name == "gpui" else [])]


TICKS = os.sysconf("SC_CLK_TCK")


@contextmanager
def process(command, env, log):
    child = sp.Popen(command, env=env, stdout=log, stderr=log, start_new_session=True)
    try:
        yield child
    finally:
        if (
            child.poll() is None
            and "SWAYSOCK" in env
            and command[0] not in ("wtype", "formation-test-pointer")
        ):
            # Ask Sway for a normal window close before cleaning up stragglers.
            sp.run(
                ["swaymsg", "kill"],
                check=False,
                env=env,
                stdout=log,
                stderr=log,
                timeout=2,
            )
            try:
                child.wait(timeout=2)
            except sp.TimeoutExpired:
                pass
        for sig in (signal.SIGTERM, signal.SIGKILL):
            try:
                os.killpg(child.pid, sig)
            except ProcessLookupError:
                break
            try:
                child.wait(timeout=2)
                break
            except sp.TimeoutExpired:
                pass
        child.wait(timeout=2)


@contextmanager
def display(log):
    # Never send test keys or capture pixels on the operator's display.
    with (
        tempfile.TemporaryDirectory(prefix="formation-") as folder,
        ExitStack() as stack,
    ):
        base = Path(folder)
        env = dict(
            os.environ,
            XDG_RUNTIME_DIR=folder,
            GDK_BACKEND="wayland",
            PATH=f"{TOOLS}/bin:{os.environ['PATH']}",
        )
        for key in ("WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DISPLAY", "SWAYSOCK"):
            env.pop(key, None)
        config = base / "sway.conf"
        config.write_text(
            "xwayland disable\noutput HEADLESS-1 mode 1440x960\n"
            "default_border none\ndefault_floating_border none\n"
        )
        sway = stack.enter_context(
            process(
                ["sway", "-c", config],
                dict(
                    env,
                    WLR_BACKENDS="headless",
                    WLR_RENDERER="pixman",
                    WLR_LIBINPUT_NO_DEVICES="1",
                ),
                log,
            )
        )
        for _ in range(100):
            sockets = [p for p in base.glob("wayland-*") if p.is_socket()]
            ipc = list(base.glob(f"sway-ipc.*.{sway.pid}.sock"))
            if len(sockets) == len(ipc) == 1:
                break
            sleep(0.05)
        else:
            raise RuntimeError("Private display did not start")
        env.update(WAYLAND_DISPLAY=str(sockets[0]), SWAYSOCK=str(ipc[0]))
        # Keep a seat with a valid keymap present before any application starts.
        keyboard = stack.enter_context(
            process(["wtype", "-k", "a", "-s", "3600000"], env, log)
        )
        sleep(0.25)
        if keyboard.poll() is not None:
            raise RuntimeError("No test keyboard")
        yield env


def host_env(env, name, profile):
    dirs = {
        f"XDG_{part}_HOME": str(profile / part)
        for part in ("CACHE", "CONFIG", "DATA", "STATE")
    }
    result = dict(env, **dirs)
    if name == "gpui":
        result.pop("LD_LIBRARY_PATH", None)
    return result


def snapshot(pid):
    """Sum all descendants, including children started from non-main threads."""
    pending, seen = [pid], set()
    ticks = pss = 0
    while pending:
        pid = pending.pop()
        if pid in seen:
            continue
        proc = Path("/proc") / str(pid)
        try:
            stat = (proc / "stat").read_text().rsplit(")", 1)[1].split()
            if stat[0] == "Z":
                continue
            lines = (proc / "smaps_rollup").read_text().splitlines()
            pss += int(
                next(line for line in lines if line.startswith("Pss:")).split()[1]
            )
            ticks += int(stat[11]) + int(stat[12])
            seen.add(pid)
            for path in (proc / "task").glob("*/children"):
                pending.extend(map(int, path.read_text().split()))
        except (FileNotFoundError, ProcessLookupError):
            continue
    if not seen:
        raise RuntimeError("No live processes")
    return seen, ticks, pss / 1024


class Probe:
    def __init__(self, env, name, proc, places=None):
        self.env, self.name, self.proc = env, name, proc
        # Where the native window draws what is timed. See accessible.measure.
        self.places = places

    def pixels(self, region):
        if self.proc.poll() is not None:
            raise RuntimeError(f"{self.name} exited with {self.proc.returncode}")
        data = sp.check_output(
            ["grim", "-s", "1", "-t", "ppm", "-g", region, "-"], env=self.env, timeout=3
        )
        return data.split(b"\n", 3)[3]

    def enabled(self):
        # The filled Replay button disappears or dims while responses are live.
        if self.places:
            data = self.pixels(self.places["replay"])
            return data.count(self.places["fill"]) > len(data) // 6
        return self.pixels("1240,841 165x85").count(bytes.fromhex("83e2cc")) > 900

    def answers(self):
        # First five letters of each answer. Distinguish real text from an
        # empty lane or a narrow streaming cursor at either origin.
        if self.places:
            from accessible import ink as drawn

            return [drawn(self.pixels(region)) for region in self.places["answers"]]
        x, y, offset = 310, 414, 563
        width = offset + 36
        pixels = self.pixels(f"{x},{y} {width}x18")

        def ink(start):
            return sum(
                value > 130
                for i in range(18)
                for value in pixels[
                    3 * (i * width + start + 5) : 3 * (i * width + start + 35) : 3
                ]
            )

        return [ink(0), ink(offset)]

    def until(self, predicate, description, timeout=6):
        end = now() + timeout
        while now() < end:
            if predicate():
                return now()
        sp.run(
            ["grim", f"target/bench-failed-{self.name}.png"], check=False, env=self.env
        )
        raise RuntimeError(
            f"{self.name} timed out waiting for {description}, "
            f"button={self.enabled()}, ink={self.answers()}"
        )

    def key(self, key):
        start = now()
        sp.run(["wtype", "-k", key], env=self.env, check=True, timeout=2)
        return start

    def ready(self):
        return self.until(
            lambda: self.enabled() and min(self.answers()) > 25, "visible comparison"
        )

    def replay(self, cancel):
        enter = self.key("Return")
        empty = self.until(
            lambda: max(self.answers()) < 20, "previous answers cleared", 1
        )
        first = self.until(lambda: min(self.answers()) > 25, "text in both lanes")
        self.until(lambda: not self.enabled(), "busy state")
        if cancel:
            sleep(0.25)
            escape = self.key("Escape")
        else:
            sleep(1.55)
        finish = self.until(self.enabled, "Replay re-enabled")
        if not cancel and finish - enter < 1.8:
            raise RuntimeError("Replay ended before the fixture could finish")
        return {
            "clear_ms": ms(empty - enter),
            "first_ms": ms(first - enter),
            "stop_ms": ms(finish - escape) if cancel else "",
            "full_ms": "" if cancel else ms(finish - enter),
        }


def ms(duration):
    return round(duration * 1000, 1)


def trials(args, log):
    # Reset the virtual seat between launches. Sway can advertise modifiers
    # without a keymap after the previous short-lived input device disconnects.
    from accessible import measure

    places = {"gpui": measure(example(), log)}
    with tempfile.TemporaryDirectory(prefix="formation-profiles-") as folder:
        names = list(HOSTS)
        for i in range(args.rounds + 1):
            for name in names:
                with display(log) as env:
                    profile = Path(folder) / name
                    if args.fresh:
                        profile = profile / str(i)
                    app_env = host_env(env, name, profile)
                    start = now()
                    with process(example(name), app_env, log) as proc:
                        probe = Probe(env, name, proc, places.get(name))
                        ready = probe.ready()
                        if i == 0:
                            sp.run(
                                ["grim", args.out / f"{name}.png"], check=True, env=env
                            )
                        timings = probe.replay(cancel=i % 3 != 0)
                        yield dict(
                            host=name,
                            run=i,
                            profile="fresh" if args.fresh or not i else "reused",
                            ready_ms=ms(ready - start),
                            **timings,
                        )
            names = names[1:] + names[:1]


def idle(args, log):
    # One private, unobscured output per host. All three windows stay mapped.
    from accessible import measure

    places = {"gpui": measure(example(), log)}
    with ExitStack() as stack:
        hosts = {}
        for name in HOSTS:
            env = stack.enter_context(display(log))
            app_env = host_env(env, name, Path(env["XDG_RUNTIME_DIR"]) / name)
            proc = stack.enter_context(process(example(name), app_env, log))
            Probe(env, name, proc, places.get(name)).ready()
            hosts[name] = proc.pid
        sleep(5)
        initial = {name: snapshot(pid) for name, pid in hosts.items()}
        start = now()
        for second in range(0, args.idle + 1, 5):
            sleep(max(0, start + second - now()))
            for name, pid in hosts.items():
                pids, ticks, mib = snapshot(pid)
                original, baseline, _ = initial[name]
                elapsed = now() - start
                yield {
                    "host": name,
                    "seconds": round(elapsed, 2),
                    "processes": len(pids),
                    "stable": pids == original,
                    "pss_mib": round(mib, 2),
                    "one_core_pct": round((ticks - baseline) * 100 / TICKS / elapsed, 4)
                    if second and original == pids
                    else "",
                }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--fresh", action="store_true", help="Use new XDG directories on every launch"
    )
    parser.add_argument("--rounds", type=int, default=30)
    parser.add_argument(
        "--idle", type=int, default=300, help="seconds, multiple of five"
    )
    parser.add_argument("--out", type=Path, default=ROOT / "target" / "measurements")
    args = parser.parse_args()
    if args.rounds < 0 or args.idle < 0 or args.idle % 5:
        parser.error("use nonnegative rounds and a multiple of five seconds")
    args.out.mkdir(exist_ok=True, parents=True)
    with (args.out / "process.log").open("w") as log:
        for count, experiment in [(args.rounds, trials), (args.idle, idle)]:
            if not count:
                continue
            with (args.out / f"{experiment.__name__}.csv").open("w") as file:
                for i, row in enumerate(experiment(args, log)):
                    if not i:
                        writer = csv.DictWriter(
                            file, fieldnames=row, lineterminator="\n"
                        )
                        writer.writeheader()
                    writer.writerow(row)
                    file.flush()
                    print(*row.values(), flush=True)


if __name__ == "__main__":
    main()
