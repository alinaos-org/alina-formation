"""Exercise a built Formation preview on Linux. Only disposable, offline fixtures."""

import argparse
import os
import subprocess
import tempfile
from pathlib import Path
from time import monotonic

ROOT = Path(__file__).resolve().parents[1]

# Explicit membership prevents a new interactive or live script from being run
# implicitly. CPU-heavy benchmarks and physical devices have separate protocols.
GROUPS = {
    "worker": """foundation recovery local projects decisions budget quotes
        subscription_pair subscriptions followups scheduler routing input session
        choices archive windows scores breakdown learning local_history replay
        route_notes score_load cleanup support shared_sources reports details
        pilot pilot_chat analysis schedule serial stalls bursts live consensus synthesis blind develop develop_migration develop_compare source_browser patch manual role_review goals monitorless controls tasks decision_handoff suggestions reply_passages developer_case patch_boundary workbench""",
    "desktop": """subscription_pair_ui look_ui scheduler_ui history_ui route_ui
        followup_ui preferences_ui snapshot_ui worker_exit_ui windows_ui
        priorities_ui passages_ui mixed_ui scores_ui breakdown_ui local_history_ui
        replay_ui cleanup_ui demo_ui shared_sources_ui reports_ui details_ui
        serial_ui native local_ui develop_ui develop_compare_ui source_browser_ui patch_ui manual_ui role_review_ui goals_ui controls_ui tasks_ui decision_handoff_ui suggestions_ui reply_passages_ui team_templates_ui""",
    "accessibility": "assistants_a11y accessibility pair_a11y library_ui develop_a11y controls_a11y",
    "package": "native_notices isolation assistants_ui mac_lab mac_lab_ui",
    # Needs the user's systemd service manager to enforce limits on checks.
    "runner": "runner cycle looks remote consult ask attach agents talk own api choose grok providers packages fetch tidy queue everyday resume week parts race revise pull issues refresh repositories shift rules cli cli_remote phone runs_ui looks_ui talk_ui parts_ui race_ui shift_ui start_ui rules_ui choose_ui machines_ui controls_runs",
    "replay": "evaluation",
}
# A part of another check that needs a different environment from the rest.
PARTS = {"controls_runs": ("controls", "--runs")}


def run(name, group, text_only=False):
    # Window checks press and read controls through the accessibility bus.
    window = name.endswith("_ui") or name in ("native", "isolation", "mac_lab", "patch_boundary", "evaluation") or group == "accessibility"
    python = ROOT / ("result-a11y" if window else "result-tools") / "bin/python3"
    script, *part = PARTS.get(name, (name,))
    test = ROOT / f"scripts/check_{script}.py"
    with tempfile.TemporaryDirectory(prefix="formation-test-") as empty:
        env = {
            "HOME": empty,
            "XDG_RUNTIME_DIR": empty,
            "LANG": "C.UTF-8",
            "PATH": os.pathsep.join(p for p in os.get_exec_path() if os.path.isabs(p)),
        }
        # An app that carries its own graphics drivers, such as the sandbox of
        # a desktop client, adds a second Mesa to those of NixOS. Both load
        # into one window and crash it. These windows draw in software anyway.
        driver = Path("/run/opengl-driver/share/vulkan/icd.d/lvp_icd.x86_64.json")
        if driver.exists():
            env["VK_DRIVER_FILES"] = str(driver.resolve())
        command = [str(python), "-Bu", str(test), *part]
        if text_only and name == "accessibility":
            env["FORMATION_TEXT_CHECK_ONLY"] = "1"
        if name in {"goals", "goals_ui", "controls"}:
            command.append("--measured")
        if group == "replay":
            # Use only the lockfile's Nix inputs. No private Cargo home,
            # credentials, pre-built workspace target or remote index.
            vendor = (ROOT / "result-tools/worker-crates").resolve(strict=True)
            home = Path(empty) / ".cargo"
            home.mkdir()
            (home / "config.toml").write_text(
                '[source.crates-io]\nreplace-with = "pinned"\n'
                f'[source.pinned]\ndirectory = "{vendor}"\n'
            )
            env.update(
                CARGO_HOME=str(home),
                CARGO_TARGET_DIR=str(Path(empty) / "build"),
                CARGO_BUILD_JOBS="4",
                CARGO_NET_OFFLINE="true",
            )
        if name in {
            "source_browser",
            "source_browser_ui",
            "patch",
            "patch_ui",
            "developer_case",
            "patch_boundary",
            "workbench",
        }:
            # Drop the outer test namespace's setup capabilities before
            # bubblewrap creates a second sandbox for read-only Git.
            command = [
                "setpriv",
                "--bounding-set=-all",
                "--inh-caps=-all",
                "--ambient-caps=-all",
                *command,
            ]
        # These four tests use their own bubblewrap root and require the
        # Nix store query service outside the nested namespace.
        # The runner and cycle tests place each check in a systemd user scope,
        # which the nested namespace cannot reach. Their checks have no network.
        # The same holds for the part of the session check that resumes a run.
        if name not in {"isolation", "assistants_ui", "mac_lab", "mac_lab_ui", "runner", "cycle", "looks", "looks_ui", "remote", "consult", "ask", "attach", "agents", "talk", "own", "api", "choose", "grok", "providers", "packages", "fetch", "tidy", "queue", "everyday", "resume", "week", "parts", "race", "revise", "pull", "issues", "refresh", "repositories", "shift", "rules", "cli", "cli_remote", "phone", "runs_ui", "talk_ui", "parts_ui", "race_ui", "shift_ui", "start_ui", "rules_ui", "choose_ui", "machines_ui", "controls_runs"}:
            command = [
                "unshare",
                "-Un",
                "--map-current-user",
                "--keep-caps",
                # Bash reads the system's start file when its input is a
                # socket, and -e then ends it silently before the check.
                "bash",
                "--norc",
                "-ec",
                'ip link set lo up; exec "$@"',
                "bash",
                *command,
            ]
        return subprocess.run(
            ["timeout", "-k", "10s", "600s", *command],
            cwd=ROOT,
            env=env,
            stdin=subprocess.DEVNULL,
            check=False,
        ).returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--group",
        action="append",
        choices=GROUPS,
        help="Repeat for a subset. The default is every group.",
    )
    parser.add_argument(
        "--text-only",
        action="store_true",
        help="Keep AT-SPI and Orca text checks. Skip the sample speech file.",
    )
    args = parser.parse_args()
    groups = args.group or GROUPS.keys()
    package = (ROOT / "result").resolve(strict=True)
    if not (package / "bin/formation-desktop").is_file():
        parser.error("Run nix build . first.")
    print(f"Offline fixtures using {package.name}", flush=True)
    passed, failures = [], []
    for group in dict.fromkeys(groups):
        for name in GROUPS[group].split():
            if (ROOT / "result").resolve() != package:
                raise SystemExit(
                    "Package changed mid-run. Run the affected groups again."
                )
            print(f"\n[{group}] {name}", flush=True)
            before = monotonic()
            code = run(name, group, args.text_only)
            outcome = "PASS" if code == 0 else f"FAIL (exit {code})"
            print(f"{outcome} {name} in {monotonic() - before:.1f}s", flush=True)
            (passed if code == 0 else failures).append(name)
    if (ROOT / "result").resolve() != package:
        raise SystemExit("Package changed during the last check.")
    print(
        f"\n{len(passed)} passed, {len(failures)} failed. Synthetic and replay checks only."
    )
    if failures:
        raise SystemExit("Review failed checks — " + ", ".join(failures))


if __name__ == "__main__":
    main()
