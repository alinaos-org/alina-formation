"""Sample retained resources after 100 chat open/close cycles in the same process."""

import subprocess
import tempfile
from pathlib import Path
from time import sleep

from accessible import display
from bench import HOSTS, ROOT, host_env, process, snapshot
from check_native import Walkthrough
from check_startup import TITLE, landmark, seed


def cycle(home, env, log):
    path = seed(home)
    app = host_env(env, "gpui", home)
    app["HOME"] = str(home)
    with (
        process(["formation-test-pointer"], env, log),
        process([*HOSTS["gpui"], "--local"], app, log) as proc,
    ):
        p = Walkthrough(app, "gpui", proc)
        library = landmark(p, "Rename")
        x, y = p.point(p.find(TITLE))
        chat = None
        for n in range(101):
            if n % 10 == 0:
                sleep(0.15)
                pids, _, pss = snapshot(proc.pid)
                size = sum(f.stat().st_size for f in path.parent.glob("chats.sqlite3*"))
                print(n, len(pids), round(pss, 2), size, flush=True)
            if n == 100:
                break
            subprocess.run(
                [
                    "swaymsg",
                    f"seat seat0 cursor set {x} {y}; seat seat0 cursor press button1; seat seat0 cursor release button1",
                ],
                env=env,
                check=True,
                stdout=log,
                timeout=2,
            )
            chat = chat or landmark(p, "Send")
            p.until(chat, "open chat")
            subprocess.run(
                ["wtype", "-M", "ctrl", "-k", "n", "-m", "ctrl"],
                env=env,
                check=True,
                timeout=2,
            )
            p.until(library, "back to library")


if __name__ == "__main__":
    out = ROOT / "target/p1-bench"
    out.mkdir(parents=True, exist_ok=True)
    with (
        tempfile.TemporaryDirectory() as folder,
        (out / "cycles.log").open("w") as log,
        display(log) as env,
    ):
        cycle(Path(folder), env, log)
