"""Check installed native notices against the local review without any network."""

import csv
import tempfile
from collections import defaultdict
from pathlib import Path

from native_notices import INDEX, digest, originals

ROOT = Path(__file__).resolve().parents[1]
REVIEW = ROOT / "desktop/gpui/notices"
INSTALLED = ROOT / "result/share/doc/formation/third-party"


def check():
    with (INSTALLED / "licenses.csv").open(newline="") as stream:
        crates = list(csv.DictReader(stream))
    gaps = {(r["name"], r["version"]) for r in crates if not r["top_level_notices"]}
    assert len(crates) == 693 and len(gaps) == 55
    for crate in crates:
        folder = INSTALLED / "notices" / f"{crate['name']}-{crate['version']}"
        for item in crate["top_level_notices"].split():
            assert (folder / item).is_file()

    index = INSTALLED / "supplemental.csv"
    assert index.read_bytes() == (REVIEW / "index.csv").read_bytes()
    assert digest(index.read_bytes()) == INDEX
    bodies = originals(REVIEW / "upstream.txt")
    seen = defaultdict(set)
    used = set()
    with index.open(newline="") as stream:
        for row in csv.DictReader(stream):
            key = (row["name"], row["version"])
            kind = row["evidence"]
            seen[kind].add(key)
            folder = INSTALLED / "notices" / "-".join(key)
            if kind == "declaration":
                assert not folder.exists() and not row["sha256"]
                continue
            if kind == "upstream":
                body = (folder / Path(row["source"]).name).read_bytes()
                assert body == bodies[row["sha256"]]
                used.add(row["sha256"])
            else:
                assert kind == "header"
                body = (folder / "SOURCE-HEADER.txt").read_bytes()
            assert digest(body) == row["sha256"]
    assert set.union(*seen.values()) == gaps and used == bodies.keys()
    assert len(seen["upstream"]) == 50 and len(seen["header"]) == 4
    assert seen["declaration"] == {("seahash", "4.1.0")}

    raw = (REVIEW / "upstream.txt").read_bytes()
    with tempfile.TemporaryDirectory() as folder:
        copy = Path(folder) / "copy"
        for changed in (raw[:-1], raw.replace(b"License", b"LICENse", 1)):
            copy.write_bytes(changed)
            try:
                originals(copy)
            except ValueError:
                continue
            raise AssertionError("Accepted altered notice text")
    print(
        "Verified 638 packages with notices, 50 with upstream files, 4 with headers and one open declaration."
    )


if __name__ == "__main__":
    check()
