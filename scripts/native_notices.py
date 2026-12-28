"""Collect declared licenses and shipped notice files from both native vendor trees."""

import csv
import hashlib
import json
import shutil
import sys
import tomllib
from pathlib import Path

INDEX = "4ab4bb0506fae131a0391bab96d25c69ea7264c66040bba4627d0de6ddb42408"


def digest(body):
    return hashlib.sha256(body).hexdigest()


def originals(file):
    chunks = file.read_bytes().split(b"\n===== ")
    if chunks.pop() != b"End =====\n":
        raise ValueError("Incomplete upstream files")
    result = {}
    for chunk in chunks[1:]:
        key, body = chunk.split(b" =====\n", 1)
        name = key.decode("ascii")
        if digest(body) != name or name in result:
            raise ValueError("Changed or repeated upstream file")
        result[name] = body
    return result


def supplement(out, review, gaps):
    index = review / "index.csv"
    if digest(index.read_bytes()) != INDEX:
        raise ValueError("Review the supplemental notice index")
    texts = originals(review / "upstream.txt")
    used = set()
    seen = set()
    with index.open(newline="") as stream:
        rows = csv.reader(stream)
        next(rows)
        for name, version, kind, source, expected in rows:
            key = (name, version)
            folder, repo = gaps[key]
            seen.add(key)
            directory = out / "notices" / "-".join(key)
            if kind == "upstream":
                git = json.loads((folder / ".cargo_vcs_info.json").read_bytes())["git"]
                # These two crates predate the upstream repository transfer.
                if repo == "https://github.com/brendanzab/gl-rs":
                    repo = "https://github.com/rust-windowing/gl-rs"
                origin, filename = source.rsplit("/", 1)
                if origin != f"{repo}/blob/{git['sha1']}" or git.get("dirty"):
                    raise ValueError(f"Check the upstream revision for {name}")
                body = texts[expected]
                used.add(expected)
            elif kind == "header":
                # The published source has a notice but no standalone file.
                lines = int(source.split("#L1-L")[1])
                data = (folder / "src/lib.rs").read_bytes()
                body = b"".join(data.splitlines(keepends=True)[:lines])
                if digest(body) != expected:
                    raise ValueError(f"Changed source notice in {name}")
                filename = "SOURCE-HEADER.txt"
            elif kind == "declaration":
                # Keep this gap visible. Do not create an attributed license.
                continue
            else:
                raise ValueError(f"Unrecognized notice evidence for {name}")
            directory.mkdir(parents=True, exist_ok=True)
            with (directory / filename).open("xb") as output:
                output.write(body)
    if seen != gaps.keys() or used != texts.keys():
        raise ValueError("Supplemental files do not match the vendor inventory")
    shutil.copyfile(index, out / "supplemental.csv")


def collect(out, review, roots):
    entries = {}
    gaps = {}
    for root in roots:
        for file in sorted(root.glob("*/Cargo.toml")):
            crate = tomllib.loads(file.read_text())["package"]
            key = (crate["name"], crate["version"])
            declaration = crate["license"]
            if key in entries:
                if entries[key][0] != declaration:
                    raise ValueError(f"Different declarations for {key}")
                continue
            directory = out / "notices" / "-".join(key)
            files = []
            for item in sorted(file.parent.iterdir()):
                if item.is_file() and item.name.upper().startswith(
                    ("LICEN", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE", "AUTHORS")
                ):
                    directory.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(item, directory / item.name)
                    files.append(item.name)
            entries[key] = (declaration, " ".join(files))
            if not files:
                gaps[key] = (file.parent, crate["repository"].rstrip("/").removesuffix(".git"))
    out.mkdir(parents=True, exist_ok=True)
    manifest = out / "licenses.csv"
    with manifest.open("w", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(["name", "version", "declared_license", "top_level_notices"])
        for key in sorted(entries):
            writer.writerow([*key, *entries[key]])
    supplement(out, review, gaps)
    return digest(manifest.read_bytes())


if __name__ == "__main__":
    inventory = collect(Path(sys.argv[1]), Path(sys.argv[2]), map(Path, sys.argv[3:]))
    # A change in version, license expression or notice coverage needs fresh review.
    if inventory != "e0007708b1f35ecafc945e4407a5a24c3ca91867116e3ceaa621dbed2abb5ed5":
        raise SystemExit(f"Review updated native dependency inventory {inventory}")
