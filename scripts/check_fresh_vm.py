"""Run packaged subscription and development rehearsals in a diskless, networkless Linux VM.

On x86-64 NixOS, build result, result-tools and result-isolation first.
No host filesystem, profile, service, display or CLI is mounted in the guest.
"""

import os
import selectors
import shutil
import signal
import subprocess as sp
import sys
import tempfile
from pathlib import Path
from time import monotonic

ROOT = Path(__file__).resolve().parents[1]
TESTS = [
    "bench",
    "check_blind",
    "check_consensus",
    "check_decisions",
    "check_developer_case",
    "check_develop_ui",
    "check_monitorless",
    "check_controls",
    "check_controls_ui",
    "check_goals",
    "check_goals_ui",
    "preview_goals",
    "check_rattle_goal",
    "check_rattle_round",
    "check_rattle_compare",
    "check_rattle_evidence",
    "check_rattle_feedback",
    "check_develop_compare_ui",
    "check_patch",
    "check_patch_ui",
    "check_manual_ui",
    "check_scores",
    "check_archive",
    "check_manual",
    "check_develop",
    "check_role_review",
    "check_role_review_ui",
    "check_tasks_ui",
    "check_tasks",
    "check_decision_handoff",
    "check_decision_handoff_ui",
    "check_suggestions_ui",
    "check_reply_passages",
    "check_reply_passages_ui",
    "check_team_templates_ui",
    "check_source_browser",
    "check_source_browser_ui",
    "check_isolation",
    "check_live",
    "check_local",
    "check_local_history",
    "check_local_ui",
    "check_native",
    "check_recovery",
    "check_scheduler",
    "check_score_load",
    "check_subscription_pair_ui",
    "check_subscriptions",
    "check_synthesis",
    "review_pilot",
    "score_demo",
]
PASS = b"FORMATION_VM_RESULT=passed"
FAIL = b"FORMATION_VM_RESULT=failed"


def package(path):
    resolved = path.resolve(strict=True)
    return Path("/nix/store") / resolved.relative_to("/nix/store").parts[0]


def stage(root):
    """Copy selected test code, application assets and public pilot references."""
    import check_rattle_compare as compare
    import check_rattle_goal as example
    import check_rattle_round as bounds
    import review_pilot

    desktop, tools, graphics = [
        package(ROOT / name) for name in ("result", "result-tools", "result-isolation")
    ]
    for name in (
        "dev",
        "proc",
        "sys",
        "run",
        "tmp",
        "etc/fonts",
        "bin",
        "usr/bin",
        "nix/store",
        "home/tester",
        "formation/scripts",
        "formation/desktop/tauri/icons",
        "formation/desktop/gpui/src/develop/teams",
        "formation/docs/adr",
        "formation/target",
    ):
        (root / name).mkdir(parents=True)
    commands = {
        name: Path(shutil.which(name)).resolve(strict=True)
        # wl-paste uses cat for the guest's independent clipboard assertion.
        for name in ("bash", "env", "uname", "cat", "unshare")
    }
    # Use the same Git already in the application closure for the test repo.
    roots = sp.check_output(
        ["nix-store", "-qR", desktop], text=True, timeout=30
    ).splitlines()
    [git] = [
        Path(p) / "bin/git"
        for p in roots
        if "-git-minimal-" in p and (Path(p) / "bin/git").is_file()
    ]
    commands["git"] = git
    for name, path in commands.items():
        (root / "usr/bin" / name).symlink_to(path)
    (root / "bin/sh").symlink_to(commands["bash"])
    # The demo replays only reviewed public records. Do not copy the SDK,
    # Bazel outputs, unlisted sources or a user's working directory.
    inputs = {**example.FILES, **compare.MIX, **bounds.SOURCE}
    records = Path("docs/benchmarks/2026-12-23")
    for item in (
        Path("desktop/tauri/icons/icon.png"),
        Path("desktop/gpui/src/develop/teams/feature.json"),
        Path("desktop/gpui/src/develop/teams/optimize.json"),
        *(Path("scripts/rattle-goal") / name for name in inputs),
        *(
            records / f"rattle-{name}.json"
            for name in (
                "examples",
                "scan-plan",
                "rust-plan",
                "rust",
                "feedback-plan",
                "feedback",
            )
        ),
    ):
        if (
            item.is_absolute()
            or ".." in item.parts
            or (ROOT / item).resolve(strict=True) != ROOT / item
        ):
            raise ValueError("Unexpected desktop asset link.")
        (root / "formation" / item).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / item, root / "formation" / item)
    (root / "etc/passwd").write_text(
        "root:x:0:0::/:/bin/sh\ntester:x:1000:1000::/home/tester:/bin/sh\n"
    )
    (root / "etc/group").write_text("root:x:0:\nusers:x:1000:\n")
    (root / "etc/fonts/fonts.conf").write_text(
        f"<fontconfig><dir>{graphics}/fonts</dir>"
        "<cachedir>/home/tester/.cache/fontconfig</cachedir></fontconfig>"
    )
    for name, path in (
        ("result", desktop),
        ("result-tools", tools),
        ("result-isolation", graphics),
    ):
        (root / "formation" / name).symlink_to(path)
    # Test the same reference hosts a device adapter gets from the package.
    (root / "formation/scripts/formation_controls").symlink_to(
        desktop / "share/formation/hosts/formation_controls", target_is_directory=True
    )
    for name in TESTS:
        source = ROOT / "scripts" / f"{name}.py"
        if source.is_symlink():
            raise ValueError("Unexpected script link.")
        shutil.copyfile(source, root / "formation/scripts" / source.name)
    for case in review_pilot.cases():
        for source in case["sources"]:
            path = Path(source["path"])
            if (ROOT / path).is_symlink():
                raise ValueError("Unexpected document link.")
            shutil.copyfile(ROOT / path, root / "formation" / path)
    (root / "init").write_text(
        f"#!{tools}/bin/python3 -B\n" + (ROOT / "scripts/vm_guest.py").read_text()
    )
    (root / "init").chmod(0o755)
    paths = sp.check_output(
        [
            "nix-store",
            "-qR",
            desktop,
            tools,
            graphics,
            *map(package, commands.values()),
        ],
        text=True,
        timeout=30,
    ).splitlines()
    if not paths or not all(Path(p).parent == Path("/nix/store") for p in paths):
        raise ValueError("Unexpected package closure.")
    print(f"Guest package {desktop.name}, {len(paths)} store paths.", flush=True)
    return [p.lstrip("/") for p in paths]


def pack(base, paths, output):
    # Include the parent directories before the selected immutable store paths.
    with sp.Popen(
        ["find", *paths, "-mindepth", "1" if base != Path("/") else "0", "-print0"],
        cwd=base,
        stdout=sp.PIPE,
    ) as listing:
        sp.run(
            [
                "cpio",
                "-o",
                "-C",
                "65536",
                "--null",
                "--quiet",
                "--format=newc",
                "--owner=0:0",
            ],
            cwd=base,
            stdin=listing.stdout,
            stdout=output,
            check=True,
        )
        if listing.wait():
            raise RuntimeError("Incomplete guest archive.")


def boot(kernel, initrd):
    # No emulated disk, host directory, network device, input or display.
    command = [
        "qemu-system-x86_64",
        "-nodefaults",
        "-no-user-config",
        "-no-reboot",
        "-accel",
        "kvm",
        "-cpu",
        "host",
        "-m",
        # tmpfs holds the application, Git and the software rendering stack.
        "6144",
        "-smp",
        "4",
        "-display",
        "none",
        "-nic",
        "none",
        "-monitor",
        "none",
        "-serial",
        "stdio",
        "-kernel",
        kernel,
        "-initrd",
        initrd,
        "-append",
        "quiet console=ttyS0 panic=1 formation_rehearsal=1",
    ]
    with (
        sp.Popen(
            command,
            stdin=sp.DEVNULL,
            stdout=sp.PIPE,
            stderr=sp.STDOUT,
        ) as vm,
        selectors.DefaultSelector() as selector,
    ):
        selector.register(vm.stdout, selectors.EVENT_READ)
        end = monotonic() + 480
        pending = b""
        try:
            while monotonic() < end:
                if not selector.select(timeout=1):
                    continue
                chunk = os.read(vm.stdout.fileno(), 8192)
                if not chunk:
                    break
                print(chunk.decode(errors="replace"), end="", flush=True)
                pending = (pending + chunk)[-16384:]
                if b"Initramfs unpacking failed" in pending:
                    raise RuntimeError(
                        "Guest root image did not unpack. Check temporary memory limits."
                    )
                if FAIL in pending:
                    break
                if PASS in pending:
                    return
        finally:
            vm.terminate()
            try:
                vm.wait(10)
            except sp.TimeoutExpired:
                vm.kill()
        raise RuntimeError("Guest exited, failed or timed out before verification.")


def main():
    kernel = Path("/run/current-system/kernel").resolve(strict=True)
    package(kernel)
    if not __debug__ or not os.access("/dev/kvm", os.R_OK | os.W_OK):
        sys.exit("Run without -O on a host with KVM access.")
    with tempfile.TemporaryDirectory(prefix="formation-boot-") as folder:
        root = Path(folder) / "root"
        paths = stage(root)
        initrd = root.parent / "guest.cpio.zst"
        with sp.Popen(
            ["zstd", "-q", "-1", "-T2", "-o", initrd], stdin=sp.PIPE
        ) as encoder:
            pack(root, ["."], encoder.stdin)
            pack(Path("/"), paths, encoder.stdin)
            encoder.stdin.close()
            if encoder.wait():
                raise RuntimeError("Guest image compression failed.")
        print(
            f"Booting {kernel.parent.name} with a {initrd.stat().st_size // 1048576} MiB RAM image.",
            flush=True,
        )
        boot(kernel, initrd)


def interrupted(signum, _frame):
    # Leave through the controller's finally block and TemporaryDirectory.
    # Otherwise a cancelled run can leave a live guest and its RAM image.
    raise SystemExit(128 + signum)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, interrupted)
    main()
