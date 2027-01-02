"""Qualify the optional local voice in a disposable Linux VM-like namespace.

No physical speaker, system PipeWire, operator display or account enters the
test, and the namespace has no network. What the voice says goes to a virtual
output. It is recorded there and read back by the offline English decoder of
the same package.
"""

import argparse
import json
import os
import signal
import sqlite3
import subprocess as sp
import sys
from contextlib import ExitStack, closing
from pathlib import Path
from time import monotonic, sleep

ROOT = Path(__file__).resolve().parents[1]
SAID = "The old tests still pass, but nobody has tested an empty file."
LONG = "The parser now refuses an empty file and says which file it was. " * 12


def exercise():
    if ROOT != Path("/tmp/app") or Path("/dev/snd").exists() or list(Path("/run").iterdir()):
        raise RuntimeError("Private device-free namespace required")
    sys.path.insert(0, str(ROOT / "scripts"))
    from accessible import display
    from bench import HOSTS, host_env, process
    from check_native import Walkthrough

    program = HOSTS["gpui"][0]
    with (
        (Path.home() / "test.log").open("w") as log,
        display(log) as seat,
        ExitStack() as stack,
    ):
        env = host_env(seat, "gpui", Path.home() / "profile")

        def command(*args):
            return sp.check_output(args, env=env, timeout=5)

        def start(*args, **more):
            p = stack.enter_context(sp.Popen(args, env=env, stderr=log, **{"stdout": log, **more}))
            stack.callback(p.kill)
            return p

        def nodes():
            return [
                (item["id"], item["info"]["props"])
                for item in json.loads(command("pw-dump"))
                if item["type"].endswith("Node")
            ]

        def until(condition, what, seconds=5):
            end = monotonic() + seconds
            while not condition():
                assert monotonic() < end, f"timed out: {what}"
                sleep(0.03)

        def output(name):
            command(
                "pw-cli",
                "create-node",
                "adapter",
                f"{{ factory.name=support.null-audio-sink node.name={name} media.class=Audio/Sink object.linger=true audio.position=[ MONO ] }}",
            )
            until(lambda: any(n.get("node.name") == name for _, n in nodes()), name)

        def running(name):
            for proc in Path("/proc").glob("[0-9]*/comm"):
                try:
                    if proc.read_text().strip() == name:
                        return True
                except (FileNotFoundError, ProcessLookupError):
                    continue
            return False

        def sounding():
            return b"pw-play:output" in command("pw-link", "-o")

        def silent():
            return not sounding() and not running("pw-play") and not running("espeak-ng")

        daemon = start("pipewire")
        sleep(0.4)
        manager = start("wireplumber")
        sleep(0.8)
        assert daemon.poll() is None and manager.poll() is None

        # A wrong text is refused, and without an output nothing is said.
        def speak(text, **more):
            return sp.run([program, "--speak"], input=text.encode(), env=env, capture_output=True, timeout=40, **more)

        for text in ("", " \n", "x" * 13000):
            assert speak(text).returncode == 1, text[:20]
        elsewhere = sp.run([program, "--speak"], input=b"Hello.", env={**env, "XDG_RUNTIME_DIR": "/tmp"}, capture_output=True, timeout=20)
        assert elsewhere.returncode == 1

        began = monotonic()
        assert speak("Nobody can hear this.").returncode == 1
        print(f"With no output, the voice gave up after {monotonic() - began:.1f} seconds.")

        output("private-output")
        # A pipe that nobody reads would hold up the recorder after two seconds.
        clip = Path.home() / "heard.raw"
        recorder = start(
            "pw-record", "--raw", "--format", "s16", "--rate", "16000", "--channels", "1",
            "-P", "{ stream.capture.sink=true }", "--target", "private-output", "--sample-count", "128000", "-",
            stdout=clip.open("wb"),
        )
        until(lambda: b"pw-record:input" in command("pw-link", "-i"), "the recorder")
        began = monotonic()
        said = speak(SAID)
        took = monotonic() - began
        assert said.returncode == 0 and not said.stdout, (said.returncode, said.stderr)
        assert 2 < took < 15, took
        recorder.wait(timeout=12)
        pcm = clip.read_bytes()
        heard = sp.run([program, "--transcribe-pcm"], input=pcm, env={}, capture_output=True, timeout=30)
        assert heard.returncode == 0, heard.stderr
        text = json.loads(heard.stdout)["text"].lower()
        # The small decoder mishears a word now and then.
        words = set(SAID.lower().replace(",", "").replace(".", "").split())
        assert len(words & set(text.replace(",", "").replace(".", "").split())) >= len(words) * 2 // 3, text
        assert silent()
        print(f"The local voice was heard on a virtual output and understood by the offline decoder: {text!r}")

        def begins(text=LONG):
            voice = start(program, "--speak", stdin=sp.PIPE)
            voice.stdin.write(text.encode())
            voice.stdin.close()
            until(sounding, "the voice")
            assert b"private-output:playback_MONO" in command("pw-link", "-l")
            return voice

        # A command that ends takes its voice with it.
        voice = begins()
        voice.send_signal(signal.SIGKILL)
        voice.wait(timeout=3)
        until(silent, "silence after the command ended", 1.5)

        # Another output must not take over a private text.
        voice = begins()
        output("open-speaker")
        sleep(0.3)
        assert b"open-speaker:playback" not in command("pw-link", "-l")
        [gone] = [i for i, n in nodes() if n.get("node.name") == "private-output"]
        command("pw-cli", "destroy", str(gone))
        lost = monotonic()
        while not silent():
            assert b"open-speaker:playback" not in command("pw-link", "-l"), "moved to another output"
            assert monotonic() - lost < 2, "still reading after its output was lost"
            sleep(0.03)
        assert voice.wait(timeout=3) == 1
        print("A lost output ended the voice without a move to another one, and so did the end of its command.")

        # In a private session it is off at first and stops with a lock.
        command("pw-cli", "destroy", *[str(i) for i, n in nodes() if n.get("node.name") == "open-speaker"])
        output("private-output")
        with process([program, "--controls"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)
            p.until(lambda: p.shows("Start private session"), "locked controls", 16)
            p.press("F3")
            p.shortcut("3")
            p.shortcut("Return")
            db = Path(env["XDG_DATA_HOME"]) / "formation/chats.sqlite3"
            p.until(db.is_file, "private session", 8)
            p.until(lambda: p.shows("Read aloud: off"), "the button for it")
            p.type_text("New goal " + "Refuse an empty file and say which file it was " * 4 + "verify with an empty file")
            p.shortcut("Return")
            for _ in range(15):
                assert silent(), "it spoke before its owner turned it on"
                sleep(0.06)
            # Turning it on reads what is on screen. Escape ends that.
            p.shortcut("s")
            p.until(sounding, "the review read aloud", 5)
            p.press("Escape")
            p.until(silent, "silence after Escape", 1.5)
            sleep(0.4)
            # It stays on for the next result, until the lock.
            p.press("F10")
            p.until(sounding, "the next result read aloud", 5)
            p.shortcut("l")
            p.until(silent, "silence after the lock", 1.5)
            sleep(0.3)
            p.shortcut("Return")
            sleep(0.8)
            p.press("F10")
            for _ in range(15):
                assert silent(), "a new session began with the voice on"
                sleep(0.06)
            with closing(sqlite3.connect(db)) as sql:
                assert sql.execute("SELECT count(*) FROM control_changes").fetchone() == (0,)
        assert silent() and not list(Path.home().rglob("*.wav"))
    print("A private session read results aloud only after its owner turned that on. Escape and the lock ended it at once.")


if __name__ == "__main__":
    sys.path.insert(0, str(ROOT / "scripts"))
    from check_controls_voice import sandbox

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path, nargs="?", default=ROOT / "result-controls")
    parser.add_argument("fixtures", type=Path, nargs="?", default=ROOT / "result-voice-tools")
    args = parser.parse_args()
    # The ordinary package says that it has none.
    plain = ROOT / "result/bin/formation-desktop"
    if plain.exists():
        none = sp.run([plain, "--speak"], input=b"Hello.", env={"HOME": os.devnull}, capture_output=True, timeout=20)
        assert none.returncode == 2 and b"no local voice" in none.stderr, none
    sandbox(args.package, args.fixtures, "check_read_aloud")
