"""Compare idle CPU before and after moving focus away from the prompt."""

import argparse
import csv
import subprocess as sp
from contextlib import ExitStack
from pathlib import Path
from time import monotonic, sleep

from accessible import measure
from bench import HOSTS, ROOT, TICKS, Probe, display, example, host_env, process, snapshot

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, default=ROOT / "target" / "bench" / "focus")
    directory = parser.parse_args().out
    directory.mkdir(exist_ok=True, parents=True)
    with (
        (directory / "process.log").open("w") as log,
        (directory / "focus.csv").open("w") as out,
        ExitStack() as stack,
    ):
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(
            [
                "host",
                "phase",
                "duration",
                "cpu_ticks",
                "ticks_per_second",
                "one_core_pct",
            ]
        )
        places = {"gpui": measure(example(), log)}
        probes = {}
        for name in HOSTS:
            env = stack.enter_context(display(log))
            env = host_env(env, name, Path(env["XDG_RUNTIME_DIR"]) / name)
            proc = stack.enter_context(process(example(name), env, log))
            probes[name] = Probe(env, name, proc, places.get(name))
            probes[name].ready()
        for phase, keys in [
            ("prompt", []),
            ("next_control", ["-k", "Tab"]),
            ("prompt_again", ["-M", "shift", "-k", "Tab", "-m", "shift"]),
        ]:
            if keys:
                for probe in probes.values():
                    sp.run(["wtype", *keys], env=probe.env, check=True)
            sleep(3)
            for name, probe in probes.items():
                sp.run(
                    [
                        "grim",
                        "-g",
                        "0,0 1440x960",
                        directory / f"{name}-{phase}.png",
                    ],
                    env=probe.env,
                    check=True,
                )
            sleep(1)
            before = {name: snapshot(probe.proc.pid) for name, probe in probes.items()}
            start = monotonic()
            sleep(30)
            for name, probe in probes.items():
                pids, ticks, _ = snapshot(probe.proc.pid)
                elapsed = monotonic() - start
                if pids != before[name][0]:
                    raise RuntimeError(f"{name} process tree changed during {phase}")
                delta = ticks - before[name][1]
                row = [
                    name,
                    phase,
                    round(elapsed, 3),
                    delta,
                    TICKS,
                    round(delta * 100 / TICKS / elapsed, 4),
                ]
                writer.writerow(row)
                print(row, flush=True)
            out.flush()
