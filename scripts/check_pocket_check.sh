#!/usr/bin/env bash
# Offline tests for the portable model and static checks on the Apple sources.
set -euo pipefail
cd "$(dirname "$0")/../local"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
swiftc --version
swiftc -swift-version 5 -warnings-as-errors iphone/PocketCheck/Checklist.swift \
    iphone-check/main.swift -o "$tmp/check"
for test in create reload recovery; do
    "$tmp/check" "$tmp" "$test"
done
swiftc -frontend -parse iphone/PocketCheck/*.swift iphone/PocketCheckUITests/*.swift
echo 'PASS SwiftUI and XCTest syntax only. Simulator execution requires Xcode on macOS.'
python3 -B ../scripts/check_pocket_check.py
