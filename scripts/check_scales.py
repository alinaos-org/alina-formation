"""Check the Tauri layout on scaled private Wayland outputs, including a live resize."""

import json
import subprocess as sp
from pathlib import Path
from time import sleep

from bench import HOSTS, ROOT, Probe, display, host_env, process


def check(log, out):
    with display(log) as env:
        env = host_env(env, "tauri", Path(env["XDG_RUNTIME_DIR"]) / "tauri")

        def scale(value):
            # Keep logical viewport dimensions fixed across output densities.
            mode = f"{int(1440 * value)}x{int(960 * value)}"
            sp.run(
                ["swaymsg", f"output HEADLESS-1 mode {mode} scale {value}"],
                env=env,
                check=True,
                stdout=log,
            )
            sleep(0.3)
            (output,) = json.loads(
                sp.check_output(["swaymsg", "-r", "-t", "get_outputs"], env=env)
            )
            rect = output["rect"]
            if output["scale"] != value or (rect["width"], rect["height"]) != (
                1440,
                960,
            ):
                raise RuntimeError(f"Unexpected mode {output['scale']}, {rect}")

        for factor in [1, 1.25, 1.5, 2]:
            scale(factor)
            sp.run(
                [*HOSTS["tauri"], "--smoke"],
                env=env,
                check=True,
                timeout=15,
                stderr=log,
            )
            print(f"Geometry verified at {factor * 100:.0f}%")
        with process(HOSTS["tauri"], env, log) as proc:
            probe = Probe(env, "tauri", proc)
            for factor in [2, 1.5, 1.25, 1]:
                scale(factor)
                probe.ready()
                sp.run(["grim", str(out / f"scale-{factor}.png")], env=env, check=True)
                print(f"Visible comparison verified at {factor * 100:.0f}%")


if __name__ == "__main__":
    out = ROOT / "target" / "scale-check"
    out.mkdir(parents=True, exist_ok=True)
    with (out / "run.log").open("w") as log:
        check(log, out)
