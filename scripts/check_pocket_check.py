"""Static Xcode checks and simulated orchestration. No Apple tools are invoked."""

import contextlib
import importlib.util
import io
import json
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path
from unittest.mock import patch

SAMPLE = Path(__file__).resolve().parents[1] / "local/iphone"
spec = importlib.util.spec_from_file_location("trial", SAMPLE / "verify_mac.py")
trial = importlib.util.module_from_spec(spec)
spec.loader.exec_module(trial)
RUNTIME = "com.apple.CoreSimulator.SimRuntime.iOS-27-2"
PHONE = "com.apple.CoreSimulator.SimDeviceType.iPhone-17-Pro"
UDID = "6F9ED803-CF87-4582-A971-D9FA37EB1EA7"
REQUEST = "0123456789abcdef" * 2
INVENTORY = {
    "runtimes": [
        {
            "isAvailable": True,
            "identifier": RUNTIME,
            "version": "27.2",
            "supportedDeviceTypes": [{"identifier": PHONE}],
        },
        {"isAvailable": False, "identifier": RUNTIME, "version": "28.0"},
    ],
}


def project():
    proj = SAMPLE / "PocketCheck.xcodeproj"
    pbx = (proj / "project.pbxproj").read_text()
    scheme = ET.parse(proj / "xcshareddata/xcschemes/PocketCheck.xcscheme")
    targets = {
        node.get("BlueprintName"): node.get("BlueprintIdentifier")
        for node in scheme.findall(
            ".//BuildActionEntry[@buildForTesting='YES']/BuildableReference"
        )
    }
    assert set(targets) == {"PocketCheck", "PocketCheckUITests"}
    for name, key in targets.items():
        assert f"{key} /* {name} */ = " in pbx
    assert (
        scheme.find(".//TestableReference[@skipped='NO']/BuildableReference").get(
            "BlueprintIdentifier"
        )
        == targets["PocketCheckUITests"]
    )
    assert (
        "PBXShellScriptBuildPhase" not in pbx
        and "XCRemoteSwiftPackageReference" not in pbx
    )
    assert "DEVELOPMENT_TEAM" not in pbx and "iPhoneOS18.0" not in pbx
    assert pbx.count("CODE_SIGNING_ALLOWED = NO;") == 4
    assert pbx.count("SUPPORTED_PLATFORMS = iphonesimulator;") == 4
    for f in trial.FILES:
        p = SAMPLE / f
        assert p.is_file() and not p.is_symlink()
        if p.suffix == ".swift":
            assert pbx.count(p.name + " in Sources") == 2
    if shutil.which("xcodeproj"):
        output = subprocess.check_output(
            ["xcodeproj", "show", proj.name], cwd=SAMPLE, text=True
        )
        for s in [
            "PocketCheck.app",
            "PocketCheckUITests.xctest",
            "ChecklistUITests.swift",
        ]:
            assert s in output
        print("PASS independent Xcodeproj parser")
    else:
        print("SKIP independent Xcodeproj parser, not on PATH")
    print(
        "PASS sources, shared scheme, targets and signing restrictions",
        trial.fingerprint(),
    )


def simulate(fault):
    """Drive the Python coordinator with an in-memory fake Xcode installation."""
    calls = []

    def command(*args, **kw):
        calls.append(args)
        if args == ("xcodebuild", "-version"):
            return "Xcode 27.2\nBuild version SYNTHETIC"
        if args[:3] == ("xcrun", "simctl", "list"):
            return json.dumps(INVENTORY)
        if args[:3] == ("xcrun", "simctl", "create"):
            assert args[-2:] == (PHONE, RUNTIME)
            if fault == "bad_identifier":
                return "not-a-device"
            return UDID
        if args[:2] == ("xcrun", "simctl"):
            assert args[3] == UDID
            if args[2] == "bootstatus" and fault == "boot":
                raise subprocess.TimeoutExpired(args, 180)
            if args[2] == "delete" and fault == "cleanup":
                raise subprocess.CalledProcessError(1, args)
            return ""
        if args[:3] == ("xcrun", "xcresulttool", "get"):
            return json.dumps(
                {
                    "passedTests": 0 if fault == "empty" else 1,
                    "skippedTests": int(fault == "skipped"),
                    "totalTestCount": 1,
                    "result": "Passed",
                    "failedTests": 0,
                }
            )
        if args[:3] == ("xcrun", "xcresulttool", "export"):
            directory = Path(args[-1])
            directory.mkdir()
            if fault != "absent":
                (directory / "fixture.png").write_bytes(b"\x89PNG\r\n\x1a\nsynthetic")
                (directory / "manifest.json").write_text(
                    json.dumps(
                        [
                            {
                                "attachments": [
                                    {
                                        "suggestedHumanReadableName": "Saved checklist.png",
                                        "exportedFileName": "fixture.png",
                                    }
                                ]
                            }
                        ]
                    )
                )
            return ""
        raise AssertionError(args)

    def build(args, **kw):
        assert args[:2] == ["xcodebuild", "test"]
        assert "platform=iOS Simulator,id=" + UDID in args
        assert "CODE_SIGNING_ALLOWED=NO" in args
        assert "CODE_SIGNING_REQUIRED=NO" in args
        assert "-allowProvisioningUpdates" not in args
        assert kw["timeout"] <= 600
        if fault == "build":
            raise subprocess.CalledProcessError(1, args)
        if fault == "timeout":
            raise subprocess.TimeoutExpired(args, 600)
        if fault == "changed":
            (trial.ROOT / trial.FILES[0]).write_bytes(b"changed")

    with (
        tempfile.TemporaryDirectory() as tmp,
        patch.object(trial, "ROOT", Path(tmp)),
        patch.object(trial, "execute", command),
        patch.object(subprocess, "run", build),
        contextlib.redirect_stdout(io.StringIO()),
    ):
        for f in trial.FILES:
            p = Path(tmp) / f
            p.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(SAMPLE / f, p)
        source = trial.fingerprint()
        if fault == "modified":
            (Path(tmp) / trial.FILES[0]).write_bytes(b"edited")
        try:
            trial.run(REQUEST, source)
        except (RuntimeError, ValueError, subprocess.SubprocessError):
            assert fault
        else:
            assert not fault
        if fault == "modified":
            assert not calls
            return
        out = Path(tmp) / ("evidence-" + REQUEST)
        receipt = json.loads((out / "receipt.json").read_text())
        assert receipt["source"] == source and receipt["request"] == REQUEST
        if fault == "bad_identifier":
            assert calls[-1][:3] == ("xcrun", "simctl", "create")
            assert not receipt["cleaned"] and receipt["result"] == "failed"
            return
        assert calls[-1] == ("xcrun", "simctl", "delete", UDID)
        assert receipt["cleaned"] == (fault != "cleanup")
        assert (receipt["result"] == "passed") == (fault in {None, "cleanup"})
        if not fault:
            assert receipt["screenshot_sha256"] == trial.digest(
                (out / "screen.png").read_bytes()
            )
            assert receipt["summary_sha256"] == trial.digest(
                (out / "summary.json").read_bytes()
            )


def selection():
    runtime = INVENTORY["runtimes"][0]
    names = ["SE", "Air", "8", "17-Pro", "15-Pro-Max"]
    kinds = [
        {"identifier": "com.apple.CoreSimulator.SimDeviceType.iPhone-" + name}
        for name in names
    ]
    devices = {"runtimes": [dict(runtime, supportedDeviceTypes=kinds)]}
    assert trial.select_phone(devices)[1] == "iPhone 17 Pro"
    # Fallback inventory contains an existing simulator with a custom name.
    # Only its hardware type is copied to a new device.
    devices = {
        "runtimes": [dict(runtime, supportedDeviceTypes=[])],
        "devices": {
            RUNTIME: [
                {
                    "name": "private simulator name",
                    "deviceTypeIdentifier": kinds[1]["identifier"],
                    "isAvailable": True,
                }
            ]
        },
    }
    assert trial.select_phone(devices)[1] == "iPhone Air"
    devices["devices"][RUNTIME][0]["isAvailable"] = False
    try:
        trial.select_phone(devices)
    except RuntimeError:
        return
    raise AssertionError("Selected unavailable device")


if __name__ == "__main__":
    project()
    selection()
    cases = (
        None,
        "modified",
        "empty",
        "skipped",
        "absent",
        "build",
        "cleanup",
        "bad_identifier",
        "boot",
        "timeout",
        "changed",
    )
    for fault in cases:
        simulate(fault)
    print(
        f"PASS simulator selection and {len(cases)} simulated runner paths. No Xcode or iPhone Simulator execution."
    )
