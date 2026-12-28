"""Hold a real score response at the worker boundary on a private display."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from time import monotonic, sleep
from unittest.mock import patch

import check_native
from bench import HOSTS, ROOT
from check_local import WORKER
from check_local_ui import OUT, desktop
from check_score_load import seed
from check_scores_ui import score_bar


def worker():
    """Only forward synthetic history and score reads to the packaged worker."""
    request = sys.stdin.buffer.readline()
    op = json.loads(request)["command"]["op"]
    if op not in {"history", "scores"}:
        raise SystemExit(1)
    subprocess.run([WORKER], input=request, check=True, timeout=8)
    if op == "history":
        return
    gate = Path(os.environ["HOME"])
    mode = (gate / "mode").read_text()
    if mode == "closed":
        os.close(1)
    (gate / "ready").touch()
    end = monotonic() + 8
    while not (gate / "release").exists():
        if monotonic() >= end:
            raise SystemExit(3)
        sleep(0.01)
    if mode == "failed":
        raise SystemExit(2)
    (gate / "exiting").touch()


def exercise(home, log):
    seed(home / "profile/DATA")
    # Copy the installed executable so its sibling worker can be instrumented
    # without modifying Formation or exposing a runtime worker override.
    launcher = Path(HOSTS["gpui"][0]).resolve()
    gui = launcher.with_name("formation-gpui")
    copy = home / gui.name
    shutil.copyfile(gui, copy)
    copy.chmod(0o700)
    startup = home / "launch"
    original = launcher.read_text()
    assert original.count(str(gui)) == 1
    startup.write_text(original.replace(str(gui), str(copy)))
    startup.chmod(0o700)
    stub = home / "formation-local"
    stub.write_text(
        f"#!{sys.executable}\nimport sys\nsys.path.insert(0, {str(ROOT / 'scripts')!r})\n"
        "from check_worker_exit_ui import worker\nworker()\n"
    )
    stub.chmod(0o700)
    with patch.dict(HOSTS, gpui=[startup]), desktop(home, log) as p:

        def library():
            return p.shows("Compare two") and p.shows("Live compare")

        def scores():
            return p.shows("Model performance", role="panel") and score_bar(p, "Codex")

        p.until(library, "library before delayed reply")
        for mode in ("open", "closed", "failed", "hung", "recovered"):
            for flag in ("ready", "release", "exiting"):
                (home / flag).unlink(missing_ok=True)
            (home / "mode").write_text(mode)
            p.shortcut("p")
            p.until((home / "ready").exists, "response flushed before exit")
            sleep(0.45)
            assert not scores(), f"Result painted before {mode} worker exited"
            if mode == "hung":
                sleep(3.3)
                assert not scores() and library()
                continue
            (home / "release").touch()
            if mode == "failed":
                sleep(0.45)
                assert not scores() and library()
                continue
            p.until(scores, "successful scorecard")
            assert (home / "exiting").exists()
            p.key("Escape")
            p.until(library, "first Escape returns to library")
        print("Late exit, early EOF, failed exit, hung reply and recovery passed.")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as temp,
        (OUT / "worker-exit.log").open("w") as log,
    ):
        exercise(Path(temp), log)
