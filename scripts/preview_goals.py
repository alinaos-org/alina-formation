"""Explore project goals in an offline, disposable Linux desktop profile."""

import argparse
import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

PLAN = {
    "target": "linux_x64",
    "rattle": "auto",
    "active": 0,
    "goals": [
        {
            "outcome": "Make the log parser faster",
            "verify": "Cut p95 latency by 20% on new logs. Preserve every parse error.",
            "feedback": "Keep peak memory under 128 MiB, including deeply nested records.",
            "workload": "auto",
        },
        {
            "outcome": "Reduce cold start time",
            "verify": "Open 500 records in under one second without dropping any.",
            "feedback": "",
            "workload": "application",
        },
    ],
}


def microphone_runtime():
    """Use only the signed-in user's private default PipeWire socket."""
    runtime = Path(os.environ.get("XDG_RUNTIME_DIR", ""))
    try:
        directory = runtime.lstat()
        endpoint = (runtime / "pipewire-0").lstat()
        if (
            runtime.is_absolute()
            and stat.S_ISDIR(directory.st_mode)
            and not directory.st_mode & 0o077
            and stat.S_ISSOCK(endpoint.st_mode)
            and directory.st_uid == endpoint.st_uid == os.geteuid()
        ):
            return str(runtime)
    except OSError:
        pass
    raise SystemExit(
        "No private PipeWire session. Omit --allow-microphone to use the text demo."
    )


def demo(package, folder, measured, feedback=False, controls=False, microphone=False):
    if microphone and not controls:
        raise SystemExit("--allow-microphone requires --controls.")
    runtime = microphone_runtime() if microphone else None
    display = Path(os.environ.get("WAYLAND_DISPLAY", "wayland-0"))
    if not display.is_absolute():
        display = Path(os.environ.get("XDG_RUNTIME_DIR", "/nonexistent")) / display
    if not display.is_socket():
        raise SystemExit("Open the demo from a Linux Wayland session.")
    unshare = shutil.which("unshare")
    if not unshare:
        raise SystemExit("The offline demo requires util-linux unshare.")
    programs = package.resolve() / "bin"
    if not all(
        (programs / name).is_file() and os.access(programs / name, os.X_OK)
        for name in ("formation-local", "formation-desktop")
    ):
        raise SystemExit("Choose a built native Formation package with project goals.")
    # The app and the seed worker see only this temporary profile. A network
    # namespace with no connection also keeps loopback services out of reach.
    env = {
        "HOME": str(folder),
        "PATH": str(folder / "empty"),
        "LANG": "C.UTF-8",
        "XDG_RUNTIME_DIR": str(folder),
        "WAYLAND_DISPLAY": str(display.absolute()),
        **{
            f"XDG_{k}_HOME": str(folder / k)
            for k in ("CACHE", "CONFIG", "DATA", "STATE")
        },
    }

    # A diskless guest uses an explicit Nix software driver. Do not inherit
    # provider, account or loader configuration from the interactive shell.
    driver = Path(os.environ.get("VK_DRIVER_FILES", ""))
    if driver.is_relative_to("/nix/store") and driver.is_file():
        env["VK_DRIVER_FILES"] = str(driver)
    if os.environ.get("FONTCONFIG_FILE") == "/etc/fonts/fonts.conf":
        env["FONTCONFIG_FILE"] = "/etc/fonts/fonts.conf"
    # A window check reads the demo over its own private session bus.
    if os.environ.get("FORMATION_TEST_ATSPI") == "1":
        for name in ("DBUS_SESSION_BUS_ADDRESS", "FORMATION_TEST_ATSPI"):
            env[name] = os.environ[name]

    def offline(executable, *args, **kw):
        return subprocess.run(
            [
                unshare,
                "--user",
                "--map-current-user",
                "--net",
                programs / executable,
                *args,
            ],
            cwd=folder,
            env=env,
            check=True,
            **kw,
        )

    def call(**command):
        result = offline(
            "formation-local",
            input=json.dumps({"v": 1, "command": command}) + "\n",
            text=True,
            capture_output=True,
            timeout=15,
        )
        return json.loads(result.stdout.splitlines()[-1])

    if measured or feedback:
        sys.path.insert(0, str(Path(__file__).resolve().parent))
    if feedback:
        from check_rattle_feedback import example

        books, team, task = example()
        name = "Search feedback"
    elif measured:
        from check_rattle_evidence import measured_plan

        books = [measured_plan()]
        name = "Search trials"
    else:
        books = [PLAN]
        name = "Logbook"
    project = call(op="create_project", name=name)["project"]

    def develop(action, **fields):
        return call(
            op="develop", request={"action": action, "project": project, **fields}
        )["view"]

    for i, plan in enumerate(books):
        saved = develop("save_goals", previous=i, plan=plan)
        if saved["book"] != {"revision": i + 1, "plan": plan}:
            raise SystemExit("The demo needs a package with project goals.")
    if not (folder / "DATA/formation/chats.sqlite3").is_file():
        raise SystemExit("The temporary library was unavailable.")
    if feedback:
        develop("save_team", team=team)
        key = develop("save_task", data=task, request_id="1" * 32, previous=None)["key"]
        if develop("read_task", key=key)["data"] != task:
            raise SystemExit("The saved experiment differed from its evidence.")
        if not controls:
            print("For the result press Escape, Ctrl+B, then Ctrl+1.", flush=True)
    print("Offline example. Edits disappear when you close the window.", flush=True)
    if runtime:
        # Only the desktop needs the real runtime directory. The seed worker,
        # every library, the home and all XDG storage stay disposable.
        env["XDG_RUNTIME_DIR"] = runtime
        print(
            "Voice demo. Check the default PipeWire input. Choose Voice and start "
            "a session. Recording requires a separate action.",
            flush=True,
        )
    elif controls:
        print(
            "This example has no microphone. Try F5, Ctrl+2, Ctrl+Enter and F8.",
            flush=True,
        )
    offline(
        "formation-desktop",
        "--controls" if controls else "--goals",
        stdin=subprocess.DEVNULL,
    )


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    cli.add_argument("package", type=Path, default=Path("result"), nargs="?")
    cli.add_argument(
        "--controls",
        action="store_true",
        help="Use the private project controls in a temporary profile. Audio is off by default.",
    )
    cli.add_argument(
        "--allow-microphone",
        action="store_true",
        help="Allow one-shot recording through your PipeWire session with --controls and a voice build.",
    )
    scenario = cli.add_mutually_exclusive_group()
    scenario.add_argument(
        "--measured",
        action="store_true",
        help="Open goals based on the recorded Rattle and Rust comparison.",
    )
    scenario.add_argument(
        "--feedback",
        action="store_true",
        help="Open the revised Rattle goal and its measured review task.",
    )
    options = cli.parse_args()
    try:
        with tempfile.TemporaryDirectory(prefix="formation-example-") as home:
            demo(
                options.package,
                Path(home).resolve(),
                options.measured,
                options.feedback,
                options.controls,
                options.allow_microphone,
            )
    except subprocess.CalledProcessError:
        raise SystemExit(
            "The offline preview could not start or closed unexpectedly. "
            "Check the package supports project goals and Linux user and network namespaces are available."
        ) from None
    except subprocess.TimeoutExpired:
        raise SystemExit("The offline worker did not respond in time.") from None
    except (OSError, ValueError, KeyError, RuntimeError):
        raise SystemExit(
            "Cannot verify the offline example. Use the matching package, scripts and recorded evidence."
        ) from None
