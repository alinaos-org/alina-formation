"""Ephemeral guest init for check_fresh_vm.py. Never execute on the host."""

import ctypes
import fcntl
import os
import signal
import socket
import struct
import subprocess
import sys
import traceback
from pathlib import Path


def mount(kind, target):
    libc = ctypes.CDLL(None, use_errno=True)
    if libc.mount(kind, target, kind, 0, None):
        raise OSError(ctypes.get_errno(), f"mount {kind!r}")


def enter_guest_root():
    """Leave the kernel initramfs root so a child sandbox can pivot_root."""
    if os.getpid() != 1 or __file__ != "/init":
        raise RuntimeError("The mount transition is for guest init only.")
    libc = ctypes.CDLL(None, use_errno=True)
    base = Path("/guest-root")
    base.mkdir()
    mount(b"tmpfs", bytes(base))
    # Rootfs has no parent mount. Give it a normal tmpfs mount with only
    # guest directories. No disk or writable path is shared with the host.
    for entry in (
        "dev",
        "proc",
        "sys",
        "usr",
        "bin",
        "nix",
        "etc",
        "home",
        "formation",
        "tmp",
        "run",
    ):
        target = base / entry
        target.mkdir()
        if libc.mount(
            os.fsencode("/" + entry), bytes(target), None, 4096, None
        ):  # MS_BIND
            raise OSError(ctypes.get_errno(), f"bind {entry}")
    os.chdir(base)
    if libc.mount(b".", b"/", None, 8192, None):  # MS_MOVE
        raise OSError(ctypes.get_errno(), "move guest root")
    os.chroot(".")
    os.chdir("/")


def check():
    if "formation_rehearsal=1" not in Path("/proc/cmdline").read_text().split():
        raise RuntimeError("Missing guest marker.")
    mount(b"sysfs", b"/sys")
    enter_guest_root()
    Path("/dev/shm").mkdir(exist_ok=True)
    mount(b"tmpfs", b"/dev/shm")
    Path("/dev/shm").chmod(0o1777)
    assert socket.if_nameindex() == [(1, "lo")]
    # The simulated clients bind only the private loopback adapter.
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
        fcntl.ioctl(sock, 0x8914, struct.pack("16sH22x", b"lo", 1))
    home = Path("/home/tester")
    os.chdir("/formation")
    for folder in (home, Path("target"), Path("/run"), Path("/tmp")):
        folder.chmod(0o700)
        os.chown(folder, 1000, 1000)
    os.setgroups([])
    os.setgid(1000)
    os.setuid(1000)
    assert os.getuid() == os.geteuid() == 1000
    assert not list(home.iterdir())
    print(f"Linux {os.uname().release}, fresh uid 1000, loopback only.", flush=True)
    env = {
        "HOME": str(home),
        "PATH": "/formation/result-tools/bin:/usr/bin:/bin",
        "LANG": "C.UTF-8",
        "NO_COLOR": "1",
        "XDG_RUNTIME_DIR": "/run",
        "FONTCONFIG_FILE": "/etc/fonts/fonts.conf",
        "VK_DRIVER_FILES": str(
            Path("result-isolation/driver.json").resolve(strict=True)
        ),
    }
    # Probe namespace setup separately so a missing guest feature produces
    # a diagnostic without exposing any project or application output.
    subprocess.run(
        [
            "result-isolation/bin/bwrap",
            "--unshare-all",
            "--unshare-user",
            "--disable-userns",
            "--die-with-parent",
            "--new-session",
            "--clearenv",
            "--dev",
            "/dev",
            "--tmpfs",
            "/tmp",
            "--ro-bind",
            "/nix/store",
            "/nix/store",
            "--",
            str(Path("/usr/bin/git").resolve(strict=True)),
            "--version",
        ],
        env=env,
        check=True,
        timeout=15,
    )
    for script in (
        "monitorless",
        "controls",
        "controls_ui",
        "goals",
        "goals_ui",
        "developer_case",
        "source_browser_ui",
        "subscription_pair_ui",
        "develop_ui",
        "develop_compare_ui",
        "patch_ui",
        "manual_ui",
        "role_review_ui",
        "tasks_ui",
        "decision_handoff_ui",
        "suggestions_ui",
        "reply_passages_ui",
        "team_templates_ui",
    ):
        print(f"Running {script} in the guest.", flush=True)
        command = ["python3", "-Bu", f"scripts/check_{script}.py"]
        if script in ("goals", "goals_ui", "controls"):
            command.append("--measured")
        subprocess.run(
            command,
            env=env,
            check=True,
            timeout=120,
        )


if __name__ == "__main__":
    if (
        os.getpid() != 1
        or __file__ != "/init"
        or os.environ.get("formation_rehearsal") != "1"
        or Path("/proc/cmdline").exists()
    ):
        sys.exit("This file runs only as init in the diskless test VM.")
    mount(b"devtmpfs", b"/dev")
    console = os.open("/dev/console", os.O_RDWR)
    for slot in (0, 1, 2):
        os.dup2(console, slot)
    sys.stdout = os.fdopen(1, "w", buffering=1, closefd=False)
    sys.stderr = sys.stdout
    try:
        mount(b"proc", b"/proc")
        check()
    except (AssertionError, OSError, RuntimeError, subprocess.SubprocessError):
        traceback.print_exc()
        for log in Path("/formation/target").glob("*/*.log"):
            if log.is_file():
                print(log.read_text(errors="replace")[-1500:])
        print("FORMATION_VM_RESULT=failed", flush=True)
    else:
        print("FORMATION_VM_RESULT=passed", flush=True)
    # The controller disposes of the QEMU process after reading the result.
    signal.pause()
