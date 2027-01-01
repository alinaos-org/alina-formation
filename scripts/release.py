"""One version for the whole product, and the notes for a release.

  python3 scripts/release.py version     print it, after checking that every manifest agrees
  python3 scripts/release.py notes       print this version's section of CHANGELOG.md
  python3 scripts/release.py set 0.2.0   change it everywhere
"""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# The first match in each file is the product's own version.
PLACES = {
    "flake.nix": r'(?m)^(\s*version = ")([^"]+)(";)',
    "engine/Cargo.toml": r'(?m)^(version = ")([^"]+)(")',
    "local/Cargo.toml": r'(?m)^(version = ")([^"]+)(")',
    "cli/Cargo.toml": r'(?m)^(version = ")([^"]+)(")',
    "phone/Cargo.toml": r'(?m)^(version = ")([^"]+)(")',
    "desktop/gpui/Cargo.toml": r'(?m)^(version = ")([^"]+)(")',
    "desktop/tauri/Cargo.toml": r'(?m)^(version = ")([^"]+)(")',
    "desktop/tauri/tauri.conf.json": r'("version": ")([^"]+)(")',
    "ui/package.json": r'("version": ")([^"]+)(")',
    "ui/package-lock.json": r'("version": ")([^"]+)(")',
}
# Cargo repeats the version of each of our own packages in its lock file.
LOCKS = {
    "Cargo.lock": ["formation"],
    "local/Cargo.lock": ["formation-local"],
    "cli/Cargo.lock": ["formation-cli"],
    "phone/Cargo.lock": ["formation-phone"],
    "desktop/gpui/Cargo.lock": ["formation", "formation-gpui"],
    "desktop/tauri/Cargo.lock": ["formation", "formation-tauri"],
}


def places():
    for name, pattern in PLACES.items():
        yield name, pattern
    for name, packages in LOCKS.items():
        for package in packages:
            if (ROOT / name).exists():
                yield name, rf'(name = "{package}"\nversion = ")([^"]+)(")'


def read():
    found = {}
    for name, pattern in places():
        match = re.search(pattern, (ROOT / name).read_text())
        if not match:
            sys.exit(f"{name} states no version")
        found.setdefault(match[2], []).append(name)
    if len(found) != 1:
        sys.exit(f"The manifests disagree: {json.dumps(found, indent=2)}")
    return next(iter(found))


def write(version):
    if not re.fullmatch(r"\d+\.\d+\.\d+(-[0-9a-z.]+)?", version):
        sys.exit("Give a version such as 0.2.0 or 0.2.0-rc.1")
    for name, pattern in places():
        path = ROOT / name
        path.write_text(re.sub(pattern, rf"\g<1>{version}\g<3>", path.read_text(), count=1))
    lock = ROOT / "ui/package-lock.json"
    data = json.loads(lock.read_text())
    data["packages"][""]["version"] = version
    lock.write_text(json.dumps(data, indent=2) + "\n")


def notes(version):
    text = (ROOT / "CHANGELOG.md").read_text()
    match = re.search(rf"(?ms)^## {re.escape(version)}\b[^\n]*\n(.*?)(?=^## |\Z)", text)
    if not match or not match[1].strip():
        sys.exit(f"CHANGELOG.md has no notes for {version}")
    # On the release's own page a relative link leads nowhere.
    return match[1].strip().replace("](docs/", f"](https://github.com/alinaos-org/alina-formation/blob/v{version}/docs/")


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["version"]:
            print(read())
        case ["notes"]:
            print(notes(read()))
        case ["set", version]:
            write(version)
            print(read())
        case _:
            sys.exit(__doc__)
