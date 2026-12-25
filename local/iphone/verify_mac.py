#!/usr/bin/env python3
"""Run a single simulator-only test on a fresh Mac. No uploads or package installs."""
# SPDX-License-Identifier: AGPL-3.0-only

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parent
FILES = (
    "PocketCheck/Checklist.swift",
    "PocketCheck/PocketCheckApp.swift",
    "PocketCheckUITests/ChecklistUITests.swift",
    "PocketCheck.xcodeproj/project.pbxproj",
    "PocketCheck.xcodeproj/xcshareddata/xcschemes/PocketCheck.xcscheme",
    "verify_mac.py",
)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def fingerprint():
    return digest(
        "".join(
            f"{digest((ROOT / file).read_bytes())}  {file}\n" for file in FILES
        ).encode()
    )


def select_phone(devices):
    phones = []
    for runtime in devices["runtimes"]:
        if not runtime["isAvailable"] or not runtime["identifier"].startswith(
            "com.apple.CoreSimulator.SimRuntime.iOS-"
        ):
            continue
        version = tuple(int(p) for p in runtime["version"].split("."))
        if version < (17,):
            continue
        kinds = runtime.get("supportedDeviceTypes", [])
        if not kinds:
            kinds = [
                {
                    "name": item["name"],
                    "identifier": item.get("deviceTypeIdentifier", ""),
                }
                for item in devices.get("devices", {}).get(runtime["identifier"], [])
                if item["isAvailable"]
            ]
        for phone in kinds:
            if phone["identifier"].startswith(
                "com.apple.CoreSimulator.SimDeviceType.iPhone-"
            ):
                # Avoid personal device nicknames. Use only the hardware identifier.
                name = phone["identifier"].split(".")[-1].replace("-", " ")
                if len(name) <= 39 and re.fullmatch(
                    r"iPhone (?:[0-9][A-Za-z0-9 ]*|Air|SE(?: [A-Za-z0-9 ]+)?)", name
                ):
                    phones.append(
                        (version, name, phone["identifier"], runtime["identifier"])
                    )
    if not phones:
        raise RuntimeError("No suitable iPhone simulator runtime is already installed")

    def preference(device):
        version, name, _, _ = device
        # Prefer a recent numbered display over the lexicographically last SE.
        generation = re.match(r"iPhone ([0-9]+)", name)
        return version, int(generation[1]) if generation else 0, name

    return max(phones, key=preference)


def execute(*args, timeout=60):
    result = subprocess.run(
        args,
        check=True,
        stdout=subprocess.PIPE,
        text=True,
        stdin=subprocess.DEVNULL,
        cwd=ROOT,
        timeout=timeout,
    )
    return result.stdout.strip()


def run(request, source):
    if fingerprint() != source:
        raise ValueError("Source digest mismatch. Do not build.")
    xcode = execute("xcodebuild", "-version").splitlines()[0]
    if not re.fullmatch(r"Xcode (26\.6|27\.2)(\.\d+)?", xcode):
        raise ValueError("Check the approved Xcode version")
    ios, device, kind, runtime = select_phone(
        json.loads(execute("xcrun", "simctl", "list", "-j"))
    )
    # Exclusive output directory also prevents unintended replay of this trial.
    out = ROOT / ("evidence-" + request)
    out.mkdir(mode=0o700)
    bundle = out / "PocketCheck.xcresult"
    report = {
        "v": 1,
        "request": request,
        "source": source,
        "xcode": xcode.split()[1],
        "device": device,
        "ios": ".".join(map(str, ios)),
        "result": "failed",
        "tests": 0,
        "cleaned": False,
    }
    identifier = None
    try:
        created = execute(
            "xcrun", "simctl", "create", "PocketCheck-" + request, kind, runtime
        )
        # Never shut down, reset or delete an existing phone.
        if str(uuid.UUID(created)) != created.lower():
            raise ValueError("Invalid created device identifier")
        identifier = created
        execute("xcrun", "simctl", "boot", identifier)
        execute("xcrun", "simctl", "bootstatus", identifier, "-b", timeout=180)
        args = [
            "xcodebuild",
            "test",
            "-project",
            "PocketCheck.xcodeproj",
            "-scheme",
            "PocketCheck",
            "-configuration",
            "Debug",
            "-destination",
            "platform=iOS Simulator,id=" + identifier,
            "-derivedDataPath",
            str(out / "DerivedData"),
            "-resultBundlePath",
            str(bundle),
            "-parallel-testing-enabled",
            "NO",
            "-disableAutomaticPackageResolution",
            "CODE_SIGNING_ALLOWED=NO",
            "CODE_SIGNING_REQUIRED=NO",
        ]
        print(" ".join(args), flush=True)
        with (out / "test.log").open("x") as log:
            subprocess.run(
                args,
                cwd=ROOT,
                stdin=subprocess.DEVNULL,
                stdout=log,
                stderr=subprocess.STDOUT,
                timeout=600,
                check=True,
            )
        raw = execute(
            "xcrun",
            "xcresulttool",
            "get",
            "test-results",
            "summary",
            "--path",
            str(bundle),
        )
        summary = json.loads(raw)
        if (
            summary["result"] != "Passed"
            or summary["passedTests"] != 1
            or summary["failedTests"] != 0
            or summary["skippedTests"] != 0
            or summary["totalTestCount"] != 1
        ):
            raise RuntimeError("Expected exactly one passing UI test")
        attachments = out / "attachments"
        execute(
            "xcrun",
            "xcresulttool",
            "export",
            "attachments",
            "--path",
            str(bundle),
            "--output-path",
            str(attachments),
        )
        # The test attaches PNG bytes explicitly, even if system screenshots use HEIC.
        images = [
            file
            for file in attachments.rglob("*")
            if file.is_file() and file.suffix.lower() == ".png"
        ]
        captured = [image for image in images if "Saved checklist" in image.name]
        if not captured:
            for manifest in attachments.rglob("manifest.json"):
                for test in json.loads(manifest.read_bytes()):
                    for entry in test["attachments"]:
                        if "Saved checklist" in entry.get(
                            "suggestedHumanReadableName", ""
                        ):
                            captured += [
                                p for p in images if p.name == entry["exportedFileName"]
                            ]
        if len(captured) != 1:
            raise RuntimeError("Expected one saved checklist screenshot")
        screenshot = captured[0].read_bytes()
        if not screenshot.startswith(b"\x89PNG\r\n\x1a\n"):
            raise RuntimeError("Invalid screenshot")
        if fingerprint() != source:
            raise RuntimeError("Source changed during test")
        (out / "screen.png").write_bytes(screenshot)
        (out / "summary.json").write_text(raw, encoding="utf-8")
        report.update(
            result="passed",
            tests=1,
            screenshot_sha256=digest(screenshot),
            summary_sha256=digest(raw.encode()),
        )
    finally:
        if identifier:
            try:
                execute("xcrun", "simctl", "shutdown", identifier)
            except (subprocess.SubprocessError, OSError):
                pass
            try:
                execute("xcrun", "simctl", "delete", identifier)
                report["cleaned"] = True
            except (subprocess.SubprocessError, OSError):
                pass
        text = json.dumps(report, separators=(",", ":"))
        (out / "receipt.json").write_text(text + "\n", encoding="utf-8")
        print(text)
    if not report["cleaned"]:
        raise RuntimeError("Simulator cleanup needs review")
    return out


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--request", default=uuid.uuid4().hex)
    parser.add_argument("--source", default=fingerprint())
    args = parser.parse_args()
    if sys.platform != "darwin":
        sys.exit("Requires macOS with Xcode and an installed iPhone simulator.")
    if not re.fullmatch("[a-f0-9]{32}", args.request):
        sys.exit("Invalid trial identifier")
    os.umask(0o077)
    run(args.request, args.source)
