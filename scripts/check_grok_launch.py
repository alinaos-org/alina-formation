"""Optional NixOS integration check for the two installed desktop launchers.

A separate bubblewrap namespace for each client contains an empty home, its
Nix dependencies and a private headless Wayland socket. There is no host bus,
real profile or network. Do not fall back to launching on the operator's seat.
"""

import json
import os
import subprocess
import tempfile
from pathlib import Path
from time import monotonic, sleep

from bench import HOSTS, display, process
from check_assistants_ui import primary
from check_isolation import closure, isolated_root, store_path
from check_native import Walkthrough

BIN = Path("/run/current-system/sw/bin")


def window_ids(env):
    tree = json.loads(
        subprocess.check_output(["swaymsg", "-t", "get_tree", "-r"], env=env, timeout=4)
    )

    def walk(node):
        if node.get("app_id"):
            yield node["app_id"]
        for child in node.get("nodes", []) + node.get("floating_nodes", []):
            yield from walk(child)

    return set(walk(tree))


def add_client(root, cmd, name):
    # Resolve only known system executables, never the user's PATH or home.
    executables = {
        BIN / tool: (BIN / tool).resolve(strict=True)
        for tool in (
            name,
            "bash",
            "sh",
            "env",
            "id",
            "uname",
            "readlink",
            "dirname",
            "grep",
            "sed",
            "whoami",
            "getent",
        )
    }
    clients = {store_path(path) for path in executables.values()}
    for path in closure(*clients):
        if path not in cmd:
            cmd.extend(["--ro-bind", path, path])
    for entry, target in executables.items():
        cmd.extend(["--symlink", target, entry])
    for dest in ("/bin/bash", "/bin/sh", "/usr/bin/env"):
        cmd.extend(["--symlink", BIN / Path(dest).name, dest])
    for filename, value in {
        "passwd": f"formation:x:{os.getuid()}:{os.getgid()}:Test:/profile:/bin/bash\n",
        "group": f"formation:x:{os.getgid()}:\n",
        "machine-id": "0" * 30 + "45\n",
    }.items():
        path = root / filename
        path.write_text(value)
        cmd.extend(["--ro-bind", path, "/etc/" + filename])


def trial(root, env, log, name, expected):
    package = store_path(HOSTS["gpui"][0])
    home, cmd = isolated_root(root, package)
    socket = Path(env["WAYLAND_DISPLAY"])
    if (
        not socket.is_socket()
        or socket.parent != Path(env["XDG_RUNTIME_DIR"])
        or "--unshare-all" not in cmd
        or "--clearenv" not in cmd
    ):
        raise RuntimeError("A private seat and network isolation are required")
    add_client(root, cmd, name)
    cmd.extend(["--ro-bind", socket, "/run/seat/wayland-0", "--dir", "/dev/shm"])
    # A minimal session may omit XDG_SESSION_TYPE. The other case supplies it.
    for key, value in {
        "WAYLAND_DISPLAY": "wayland-0",
        "PATH": str(BIN),
        "XDG_CURRENT_DESKTOP": "sway",
        "LOGNAME": "formation",
        "USER": "formation",
        "XDG_CONFIG_HOME": "/profile/.config",
        "XDG_CACHE_HOME": "/profile/.cache",
        "XDG_STATE_HOME": "/profile/.state",
    }.items():
        cmd.extend(["--setenv", key, value])
    if name == "grok-bot":
        cmd.extend(["--setenv", "XDG_SESSION_TYPE", "wayland"])
    cmd.extend([package / "bin/formation-desktop", "--grok-build"])
    with process(cmd, env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        p.until(
            lambda: bytes.fromhex("203631") in p.pixels("304,534 203x42"),
            "Grok Build page",
            25,
        )
        if name == "grok-bot":
            p.click(370, 372)
            p.click(1294, 527)
        else:
            p.click(1271, 821)
        assert window_ids(env) == {"dev.alina.formation.gpui"}
        primary(p)
        deadline = monotonic() + 35
        while proc.poll() is None and monotonic() < deadline:
            matched = window_ids(env) & expected
            if matched:
                sleep(2)
                assert matched & window_ids(env), f"{name} exited at startup"
                assert not list(home.rglob("chats.sqlite3"))
                print(f"{name} opened from Formation on a private offline seat.")
                return
            sleep(0.35)
        raise RuntimeError(f"{name} did not open on the isolated display")


if __name__ == "__main__":
    for client, ids in (
        ("grok-build", {"grok-build", "cursor"}),
        ("grok-bot", {"grok-bot"}),
    ):
        with (
            tempfile.TemporaryDirectory() as tmp,
            (Path(tmp) / "test.log").open("w") as output,
            display(output) as seat,
            process(["formation-test-pointer"], seat, output),
        ):
            trial(Path(tmp), seat, output, client, ids)
