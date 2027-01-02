"""Qualify one-shot dictation in a disposable Linux VM-like namespace.

No physical microphone, speaker, system PipeWire, operator display or account
enters the test. The only audio is an existing, hash-pinned speech sample.
"""

import argparse
import hashlib
import json
import os
import sqlite3
import subprocess as sp
import tempfile
import wave
from contextlib import ExitStack, closing
from pathlib import Path
from time import sleep

ROOT = Path(__file__).resolve().parents[1]
SAMPLE = "59dfb9a4acb36fe2a2affc14bacbee2920ff435cb13cc314a08c13f66ba7860e"


def sandbox(package, fixtures, check="check_controls_voice"):
    desktop, kit, seat, isolation = (
        path.resolve(strict=True)
        for path in (
            package,
            fixtures,
            ROOT / "result-tools",
            ROOT / "result-isolation",
        )
    )
    for path in (desktop, kit, seat, isolation):
        if path.parent != Path("/nix/store"):
            raise ValueError("Expected immutable test inputs")
    with tempfile.TemporaryDirectory() as tmp:
        temp = Path(tmp)
        (temp / "passwd").write_text(
            f"tester:x:{os.getuid()}:{os.getgid()}:test:/tmp/home:/bin/sh\n"
        )
        (temp / "group").write_text(f"tester:x:{os.getgid()}:\n")
        (temp / "fonts").write_text(
            f"<fontconfig><dir>{isolation}/fonts</dir><cachedir>/tmp/cache</cachedir></fontconfig>"
        )
        cmd = [
            isolation / "bin/bwrap",
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--cap-drop",
            "ALL",
            "--ro-bind",
            "/nix/store",
            "/nix/store",
            "--dev",
            "/dev",
            "--proc",
            "/proc",
            "--tmpfs",
            "/tmp",
            "--tmpfs",
            "/run",
            "--dir",
            "/tmp/home",
            "--dir",
            "/tmp/app",
            "--dir",
            "/tmp/app/target",
            "--dir",
            "/tmp/app/scripts",
            "--ro-bind",
            temp / "passwd",
            "/etc/passwd",
            "--ro-bind",
            temp / "group",
            "/etc/group",
            "--ro-bind",
            temp / "fonts",
            "/etc/fonts/fonts.conf",
            "--symlink",
            desktop,
            "/tmp/app/result",
            "--symlink",
            seat,
            "/tmp/app/result-tools",
            "--symlink",
            kit,
            "/tmp/app/fixtures",
            "--symlink",
            kit / "bin/bash",
            "/bin/sh",
            "--symlink",
            kit / "bin/env",
            "/usr/bin/env",
            "--chdir",
            "/tmp/app",
        ]
        for file in (
            "bench.py",
            "check_native.py",
            "check_controls_voice.py",
            "check_read_aloud.py",
            "preview_goals.py",
        ):
            cmd.extend(
                ["--ro-bind", ROOT / "scripts" / file, "/tmp/app/scripts/" + file]
            )
        env = {
            "LANG": "C.UTF-8",
            "FONTCONFIG_FILE": "/etc/fonts/fonts.conf",
            "HOME": "/tmp/home",
            "VK_DRIVER_FILES": str(isolation / "driver.json"),
            "PATH": f"{kit}/bin:{seat}/bin",
        }
        cmd.extend(
            [
                "--",
                kit / "bin/dbus-run-session",
                "--config-file=/tmp/app/fixtures/session.conf",
                "--",
                seat / "bin/python3",
                "-Bu",
                "-c",
                f"from scripts.{check} import exercise; exercise()",
            ]
        )
        sp.run(cmd, env=env, timeout=135, check=True)


def speech(sample, program):
    assert hashlib.sha256(sample.read_bytes()).hexdigest() == SAMPLE
    with wave.open(str(sample), "rb") as recording:
        assert (
            recording.getnchannels(),
            recording.getsampwidth(),
            recording.getframerate(),
        ) == (1, 2, 16000)
        pcm = recording.readframes(128000)

    def recognize(data):
        return sp.run(
            [program, "--transcribe-pcm"],
            input=data,
            capture_output=True,
            check=False,
            env={},
            timeout=20,
        )

    for bad in (b"", pcm[:120], pcm[:-1], pcm + b"\0\0", bytes(len(pcm))):
        result = recognize(bad)
        assert result.returncode == 2 and not result.stdout
    result = recognize(pcm)
    assert result.returncode == 0 and not result.stderr
    event = json.loads(result.stdout)
    assert (
        set(event) == {"v", "text"}
        and event["v"] == 1
        and "your country" in event["text"].lower()
    )
    print(
        "A public speech excerpt reached the offline decoder. Empty, silent, short, odd and overlong inputs were refused."
    )
    return pcm, event["text"]


def headless(pcm, expected):
    import sys
    from time import monotonic

    # Load from the immutable package, with no development modules in the guest.
    package = (ROOT / "result").resolve(strict=True)
    sys.path.insert(0, str(package / "share/formation/hosts"))
    from formation_controls import Wearable

    assert not any(os.environ.get(key) for key in ("DISPLAY", "WAYLAND_DISPLAY"))

    def denied(action):
        try:
            action()
        except PermissionError:
            return
        raise AssertionError("Expected a refusal")

    def exercise_route(surface):
        route = [object()]
        output = []
        muted = []
        profile = Path.home() / surface

        def device():
            return Wearable(
                package / "bin/formation-local",
                profile,
                surface,
                lambda: route[0],
                output.append,
                output.clear,
            )

        def deliver(host, cue, label):
            parts = []
            while True:
                assert output == [cue] and cue.surface == surface
                if cue.label == label:
                    parts.append(cue.text)
                host.delivered(cue)
                if cue.position == cue.total:
                    return "".join(parts)
                cue = host.move()

        def listen(host):
            token = host.begin_voice(lambda: muted.append(True), "Set feedback ")
            host.finish_voice(token, pcm)
            assert not output
            return token

        def ready(host):
            until = monotonic() + 20
            while monotonic() < until:
                event = host.poll()
                if event:
                    assert event == {"kind": "dictation_ready"}, event
                    assert not output
                    return
                sleep(0.03)
            raise TimeoutError("Headless recognition")

        with device() as host:
            state = host.open("goals")
            assert state["goals"] == 0
            request = host.review("New goal Faster parser verify with Run 50 trials")
            deliver(host, request, "Review")
            assert host.confirm()["operation"] == "add"
            stale = host.begin_voice(lambda: muted.append(True))
            host.dismiss()
            assert len(muted) == 1
            denied(lambda: host.finish_voice(stale, pcm))
            token = listen(host)
            assert len(muted) == 2
            denied(lambda: host.finish_voice(token, pcm))
            ready(host)
            denied(host.confirm)
            cue = host.review_voice()
            assert cue.review
            denied(host.confirm)
            assert deliver(host, cue, "After") == expected.strip()
            assert host.confirm()["operation"] == "feedback"
            denied(host.review_voice)
            assert not output
            listen(host)
            route[0] = None
            denied(host.poll)
            assert not output
        route[0] = object()
        with device() as host:
            assert host.open()["revision"] == 2
            assert (
                deliver(host, host.review("feedback"), "Feedback") == expected.strip()
            )
        with closing(sqlite3.connect(profile / "formation/chats.sqlite3")) as db:
            assert db.execute(
                "SELECT operation, surface FROM control_changes ORDER BY id"
            ).fetchall() == [("add", surface), ("feedback", surface)]
            assert db.execute("SELECT count(*) FROM turns").fetchone() == (0,)

    for path in ("ai_glasses", "ar_glasses"):
        exercise_route(path)
    print(
        "Packaged screenless and AR hosts decoded a public clip offline. Late microphone input, duplicate submission, premature confirmation, route loss during decoding and reload passed without a display."
    )


def exercise():
    import sys

    if (
        ROOT != Path("/tmp/app")
        or Path("/dev/snd").exists()
        or list(Path("/run").iterdir())
    ):
        raise RuntimeError("Private device-free namespace required")
    sys.path.insert(0, str(ROOT / "scripts"))
    from bench import HOSTS, display, host_env, process
    from check_native import Walkthrough

    sample = ROOT / "fixtures/public-speech.wav"
    program = HOSTS["gpui"][0]
    headless(*speech(sample, program))
    with (
        (Path.home() / "test.log").open("w") as log,
        display(log) as seat,
        ExitStack() as stack,
    ):
        env = host_env(seat, "gpui", Path.home() / "profile")

        def command(*args):
            return sp.check_output(args, env=env, timeout=5)

        def start(*args):
            p = stack.enter_context(sp.Popen(args, env=env, stdout=log, stderr=log))
            stack.callback(p.kill)
            return p

        def recording():
            return b"pw-record:input_MONO" in command("pw-link", "-i")

        def recorder_process():
            for proc in Path("/proc").glob("[0-9]*/comm"):
                try:
                    if proc.read_text().strip() == "pw-record":
                        return True
                except FileNotFoundError:
                    continue
            return False

        daemon = start("pipewire")
        sleep(0.4)
        manager = start("wireplumber")
        sleep(0.8)
        assert daemon.poll() is None and manager.poll() is None
        command(
            "pw-cli",
            "create-node",
            "adapter",
            "{ factory.name=support.null-audio-sink node.name=fixture-input media.class=Audio/Source/Virtual object.linger=true audio.position=[ MONO ] }",
        )
        sleep(0.5)
        nodes = [
            item["info"]["props"]
            for item in json.loads(command("pw-dump"))
            if item["type"].endswith("Node")
        ]
        assert [
            n["node.name"]
            for n in nodes
            if n.get("media.class", "").startswith("Audio/")
        ] == ["fixture-input"]

        def play_clip(p, finish):
            player = start("pw-play", "--target", "0", sample)
            p.until(
                lambda: b"pw-play:output_MONO" in command("pw-link", "-o"),
                "fixture link",
                3,
            )
            command("pw-link", "pw-play:output_MONO", "fixture-input:input_MONO")
            sleep(6)
            finish()
            player.kill()
            player.wait(timeout=2)

        def transcript(p, prefix):
            p.shortcut("a")
            p.shortcut("c")
            reply = sp.run(
                ["wl-paste", "--no-newline"],
                capture_output=True,
                timeout=2,
                check=False,
                env=env,
            )
            if reply.returncode or b"fellow" not in reply.stdout.lower():
                return False
            value = reply.stdout.decode()
            return value.startswith(prefix) and value.removeprefix(prefix)

        def disposable(allow):
            # Exercise the documented command in a private test seat. All
            # PipeWire nodes here belong to this synthetic namespace.
            args = [
                sys.executable,
                "-IB",
                "scripts/preview_goals.py",
                "./result",
                "--controls",
            ]
            if allow:
                args.append("--allow-microphone")
            assert not list(Path("/tmp").glob("formation-example-*"))
            with process(args, env, log) as proc:
                p = Walkthrough(env, "gpui", proc)
                mint = bytes.fromhex("80e0c7")
                p.until(lambda: p.pixels("0,0 1440x960").count(mint) > 4000, "demo", 16)
                sleep(0.4)
                p.press("F3")
                p.shortcut("2")
                p.shortcut("Return")
                p.until(
                    lambda: p.pixels("0,740 1440x220").count(mint) > 1900, "demo input"
                )
                assert not recording() and not recorder_process()
                p.shortcut("m")
                if allow:
                    p.until(recording, "opt-in demo input", 4)
                    assert b"fixture-input:capture_MONO" in command("pw-link", "-l")
                    p.press("Escape")
                    p.until(lambda: not recorder_process(), "demo discard", 2)
                    sleep(0.35)
                    p.type_text("Set feedback ")
                    p.shortcut("m")
                    p.until(recording, "second deliberate capture", 3)
                    play_clip(p, lambda: p.shortcut("m"))
                    p.until(
                        lambda: transcript(p, "Set feedback "), "demo transcript", 16
                    )
                    feedback = transcript(p, "Set feedback ")
                    assert feedback
                    p.shortcut("Return")
                    sleep(0.65)
                else:
                    for _ in range(10):
                        assert not recording() and not recorder_process()
                        sleep(0.08)
                (path,) = Path("/tmp").glob(
                    "formation-example-*/DATA/formation/chats.sqlite3"
                )
                with closing(sqlite3.connect(f"file:{path}?mode=ro", uri=True)) as sql:
                    assert sql.execute(
                        "SELECT count(*) FROM projects WHERE name='Logbook'"
                    ).fetchone() == (1,)
                    assert sql.execute(
                        "SELECT count(*) FROM control_changes"
                    ).fetchone() == (0,)
                    if allow:
                        p.shortcut("y")

                        def updated():
                            book = sql.execute(
                                "SELECT document FROM project_goals"
                            ).fetchone()
                            return (
                                json.loads(book[0])["goals"][0]["feedback"] == feedback
                            )

                        p.until(updated, "temporary reviewed voice feedback", 6)
                        assert sql.execute(
                            "SELECT operation,surface FROM control_changes"
                        ).fetchall() == [("feedback", "voice")]
                p.call("swaymsg", "kill")
                assert proc.wait(timeout=7) == 0
            assert not list(Path("/tmp").glob("formation-example-*"))
            assert not (Path(env["XDG_DATA_HOME"]) / "formation/chats.sqlite3").exists()

        disposable(False)
        disposable(True)
        print(
            "Logbook denied default capture. Opt-in recording, discard, local recognition, change review, exact save and cleanup of both temporary profiles passed."
        )

        # Exercise a complete desktop save without wtype or the clipboard.
        pointer = host_env(seat, "gpui", Path.home() / "pointer")
        with (
            process(["formation-test-pointer"], pointer, log),
            process([program, "--controls"], pointer, log) as proc,
        ):
            p = Walkthrough(pointer, "gpui", proc)
            db = Path(pointer["XDG_DATA_HOME"]) / "formation/chats.sqlite3"
            mint = bytes.fromhex("80e0c7")

            def primary(top, height):
                # The only filled action here is Start or Confirm. The height
                # varies with text wrapping in the review.
                data = p.pixels(f"350,{top} 158x{height}")
                ys = [
                    i
                    for i in range(height)
                    if data[474 * i : 474 * (i + 1)].count(mint) > 75
                ]
                if len(ys) < 15:
                    return None
                return top + (ys[0] + ys[-1]) // 2

            p.until(lambda: primary(545, 130), "private session button", 16)
            sleep(0.4)
            p.click(477, 260)  # Voice
            p.click(625, 414)  # Manage projects
            p.click(395, primary(545, 130))
            p.until(db.is_file, "button-only voice session", 7)
            p.until(lambda: p.pixels("0,906 160x50").count(mint) > 2000, "editor")
            p.click(434, 365)  # Create
            p.click(220, 925)  # Dictate value
            p.until(recording, "capture by button", 4)
            play_clip(p, lambda: p.click(77, 927))  # Done speaking
            p.until(lambda: not recording(), "manual mute")
            p.cursor("set", "60", "710")
            p.until(
                lambda: p.pixels("0,906 160x50").count(mint) > 2000,
                "review by button",
                16,
            )
            p.click(62, 925)
            p.until(lambda: primary(445, 180), "confirmation by button")
            with closing(sqlite3.connect(db)) as sql:
                assert sql.execute(
                    "SELECT count(*) FROM control_changes"
                ).fetchone() == (0,)
            p.click(414, primary(445, 180))

            def saved():
                with closing(sqlite3.connect(db)) as sql:
                    return sql.execute(
                        "SELECT operation,surface FROM control_changes JOIN projects ON control_changes.project=projects.id WHERE lower(name) LIKE '%fellow%'"
                    ).fetchall() == [("create", "voice")]

            p.until(saved, "button-only project save", 7)
            p.click(1393, 30)  # Lock
            p.until(lambda: primary(545, 130), "lock by button")
            assert not recording() and not recorder_process()
        print(
            "Button-only voice workflow created a project after review and locked with no keystrokes or clipboard."
        )

        with process([program, "--controls"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)
            p.until(
                lambda: p.pixels("0,0 1440x960").count(bytes.fromhex("80e0c7")) > 4000,
                "locked controls",
                16,
            )
            p.press("F3")
            p.shortcut("3")
            p.shortcut("Return")
            db = Path(env["XDG_DATA_HOME"]) / "formation/chats.sqlite3"
            p.until(db.is_file, "private session", 8)
            sleep(0.4)

            def quiet():
                return not recording() and not recorder_process()

            def listen():
                assert quiet()
                p.shortcut("m")
                p.until(recording, "temporary input", 3)
                assert b"fixture-input:capture_MONO" in command("pw-link", "-l")

            listen()
            p.press("Escape")
            p.until(quiet, "discard", 2)
            sleep(0.35)
            # The public sample is data for the project-name field. It does
            # not have to be a command, nor can it approve one.
            p.type_text("New project ")
            listen()
            play_clip(p, lambda: p.shortcut("m"))
            p.until(quiet, "end recording", 2)

            p.until(
                lambda: transcript(p, "New project "),
                "editable local transcript on the disposable seat",
                14,
            )
            name = transcript(p, "New project ")
            assert name and len(name) <= 80
            p.shortcut("Return")
            sleep(0.65)
            with closing(sqlite3.connect(db)) as sql:
                assert (
                    sql.execute("SELECT count(*) FROM control_changes").fetchone()[0]
                    == 0
                )
                assert sql.execute("SELECT count(*) FROM projects").fetchone()[0] == 1
            p.shortcut("y")

            def confirmed():
                with closing(sqlite3.connect(db)) as sql:
                    return (
                        sql.execute(
                            "SELECT name FROM projects WHERE id=(SELECT project FROM selection)"
                        ).fetchone()[0]
                        == name
                    )

            p.until(confirmed, "explicit save of the exact reviewed dictation")
            sleep(0.5)
            listen()
            p.until(quiet, "automatic eight-second cut-off", 10)
            sleep(0.4)
            listen()
            p.shortcut("l")
            p.until(quiet, "lock stops recording", 2)
            p.shortcut("Return")
            sleep(0.6)
            listen()
            # A second source must not inherit a grant if the first vanishes.
            original = next(
                it["id"]
                for it in json.loads(command("pw-dump"))
                if it["type"].endswith("Node")
                and it["info"]["props"].get("node.name") == "fixture-input"
            )
            command(
                "pw-cli",
                "create-node",
                "adapter",
                "{ factory.name=support.null-audio-sink node.name=alternative media.class=Audio/Source/Virtual object.linger=true audio.position=[ MONO ] }",
            )
            sleep(0.45)
            assert b"fixture-input:capture_MONO" in command("pw-link", "-l")
            command("pw-cli", "destroy", str(original))
            p.until(quiet, "lost source without switching to another input", 2)
            assert b"alternative:capture_MONO" in command("pw-link", "-o")
            with closing(sqlite3.connect(db)) as sql:
                assert sql.execute(
                    "SELECT operation,surface FROM control_changes"
                ).fetchall() == [("create", "voice")]
                for table in ("project_goals", "turns"):
                    assert (
                        sql.execute(f"SELECT count(*) FROM {table}").fetchone()[0] == 0
                    )
            assert not list(Path.home().rglob("*.wav"))
    print(
        "Packaged controls used a virtual source. Escape, manual finish, editable transcript, explicit save, automatic cutoff, lock, source removal and zero automatic edits passed."
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "package", type=Path, nargs="?", default=ROOT / "result-controls"
    )
    parser.add_argument(
        "fixtures", type=Path, nargs="?", default=ROOT / "result-voice-tools"
    )
    args = parser.parse_args()
    sandbox(args.package, args.fixtures)
