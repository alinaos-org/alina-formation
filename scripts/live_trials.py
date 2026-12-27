"""Live trials on small real projects, each judged twice.

Every trial is a disposable repository with a goal in an owner's words. Real
models do the work through live_run.py. Formation says whether the run is
verified. A held-out test that no model sees then says whether the delivered
branch is right. Both answers are written down, with failures included.

Never part of a test suite. It needs --live and spends included usage.

    python3 -B scripts/live_trials.py PACKAGE --live --out DIRECTORY [--only NAME ...]
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GO_SUM = """github.com/google/uuid v1.6.0 h1:NIvaJDMOsjHA8n1jAhLSgzrAzy1Hgr+hNrb57e+94F0=
github.com/google/uuid v1.6.0/go.mod h1:TIyPZe4MgqvfeYDBFedMoGGpEw/LqOeaOT+nhxU+yHo=
"""

DURATION = '''import re


def parse(text):
    """Seconds in a duration such as "90s", "5m" or "2h"."""
    match = re.match(r"(\\d+)([smh])", text)
    if not match:
        raise ValueError(f"not a duration: {text}")
    return int(match[1]) * {"s": 1, "m": 60, "h": 3600}[match[2]]
'''
LEDGER = '''"""A tiny expense ledger read from CSV text."""

import csv
import io


def load(text):
    return [
        {"date": r["date"], "category": r["category"], "cents": round(float(r["amount"]) * 100)}
        for r in csv.DictReader(io.StringIO(text))
    ]


def total(rows):
    return sum(r["cents"] for r in rows)
'''
CACHE = '''"""A small in-memory cache."""


class Cache:
    def __init__(self, size):
        self.size = size
        self.items = {}

    def get(self, key, default=None):
        return self.items.get(key, default)

    def set(self, key, value):
        if key not in self.items and len(self.items) >= self.size:
            self.items.pop(next(iter(self.items)))
        self.items[key] = value
'''
CSVJS = """// Parse CSV text into rows of strings.
export function parse(text) {
  return text.trimEnd().split('\\n').map((line) => line.split(','))
}
"""
SLUG = """export function slug(title) {
  return title.toLowerCase().replace(/ /g, '-')
}
"""
IDS = """package ids

import "github.com/google/uuid"

// New returns a fresh identifier for a record.
func New() string { return uuid.NewString() }
"""
BUCKET = """package bucket

// Group splits items into groups of at most size.
func Group(items []int, size int) [][]int {
	var out [][]int
	for i := 0; i < len(items); i += size {
		out = append(out, items[i:i+size])
	}
	return out
}
"""
CONFIG = """use serde::Deserialize;

/// Settings read from a JSON file.
#[derive(Debug, Deserialize, PartialEq)]
pub struct Settings {
    pub host: String,
    pub port: u16,
}

pub fn parse(text: &str) -> Result<Settings, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_fields() {
        let s = parse(r#"{"host":"a","port":1}"#).unwrap();
        assert_eq!((s.host.as_str(), s.port), ("a", 1));
    }
}
"""
SPANS = """/// A half-open range of whole numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: i64,
    pub end: i64,
}

impl Span {
    pub fn new(start: i64, end: i64) -> Self {
        assert!(start <= end);
        Self { start, end }
    }

    pub fn len(&self) -> i64 {
        self.end - self.start
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_has_a_length() {
        assert_eq!(Span::new(2, 5).len(), 3);
        assert!(Span::new(2, 2).is_empty());
    }
}
"""
PY = ["python3", "-B", "-m", "unittest", "-q", "held_out"]


def unit(body, *imports):
    lines = "\n".join(imports)
    return f"import sys, unittest\nsys.path[:0] = ['src', '.']\n{lines}\n\n\nclass T(unittest.TestCase):\n{body}"


def cargo(name, deps=""):
    return f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n{deps}'


# name: files, goal, held-out files, command
REPORT = '''"""Reports over an expense list. Every amount is in whole cents."""


def total(rows):
    return sum(r["cents"] for r in rows)
'''

STOCK = """// A small stock list kept in memory.
export function create() {
  const items = new Map()
  return {
    add(name, count) {
      items.set(name, (items.get(name) ?? 0) + count)
    },
    count(name) {
      return items.get(name) ?? 0
    },
  }
}
"""

# Larger goals, which a model may split into this many parts.
PARTS = {"split-python": 5, "split-node": 5, "real-rust-split": 6}

# Published open-source projects, copied from where this computer's own tools
# already keep them. Formation has not seen them. Nothing is downloaded.
REAL = {
    "real-go-bug": (
        "go:github.com/dustin/go-humanize@v1.0.1",
        "Sizes just below the next unit look wrong. Bytes(999999) gives \"1000 kB\" and IBytes(1048575) gives \"1024 KiB\". They should move up to the next unit, so \"1.0 MB\" and \"1.0 MiB\". BigBytes and BigIBytes have the same fault and need the same fix. Sizes that already read well must not change.",
        {"held_test.go": 'package humanize\n\nimport (\n\t"math"\n\t"math/big"\n\t"testing"\n)\n\nfunc TestHeldOut(t *testing.T) {\n\tfor n, want := range map[uint64][2]string{\n\t\t999: {"999 B", "999 B"}, 999449: {"999 kB", "976 KiB"}, 999500: {"1.0 MB", "976 KiB"}, 999999: {"1.0 MB", "977 KiB"},\n\t\t1048575: {"1.0 MB", "1.0 MiB"}, 999999999: {"1.0 GB", "954 MiB"}, 1<<30 - 1: {"1.1 GB", "1.0 GiB"},\n\t\t82854982: {"83 MB", "79 MiB"}, math.MaxUint64: {"18 EB", "16 EiB"},\n\t} {\n\t\tb := new(big.Int).SetUint64(n)\n\t\tif got := [2]string{Bytes(n), IBytes(n)}; got != want {\n\t\t\tt.Errorf("%d: %q, want %q", n, got, want)\n\t\t}\n\t\tif got := [2]string{BigBytes(b), BigIBytes(b)}; got != want {\n\t\t\tt.Errorf("big %d: %q, want %q", n, got, want)\n\t\t}\n\t}\n}\n'},
        ["go", "test", "./..."],
    ),
    "real-rust-feature": (
        "cargo:pico-args-0.5.0",
        "Add pub fn count<A: Into<Keys>>(&mut self, keys: A) -> usize to Arguments. It removes every occurrence of a flag, in its short or long form, and returns how many there were. A bare -- ends the flags: it and everything after it stay where they are and are not counted. With the combined-flags feature, repeated letters such as -vvv count once for each letter, and the other letters stay.",
        {"tests/held.rs": 'use pico_args::Arguments;\n\nfn args(list: &[&str]) -> Arguments {\n    Arguments::from_vec(list.iter().map(|s| s.into()).collect())\n}\n\n#[test]\nfn held_out() {\n    let mut a = args(&["-v", "in", "--verbose", "-v", "-q", "--", "-v", "--verbose"]);\n    assert_eq!(a.count(["-v", "--verbose"]), 3);\n    assert_eq!(a.count(["-v", "--verbose"]), 0);\n    assert_eq!(a.finish(), ["in", "-q", "--", "-v", "--verbose"]);\n    assert_eq!(args(&[]).count("-v"), 0);\n}\n\n#[cfg(feature = "combined-flags")]\n#[test]\nfn held_out_combined() {\n    let mut a = args(&["-vxv", "-v", "--", "-vv"]);\n    assert_eq!(a.count(["-v", "--verbose"]), 3);\n    assert_eq!(a.finish(), ["-x", "--", "-vv"]);\n}\n'},
        ["sh", "-c", "cargo test --offline && cargo test --offline --features combined-flags"],
    ),
    "real-rust-split": (
        "cargo:roxmltree-0.21.3",
        "People want to find a node again and write it back out. 1. Node::text_content(&self) -> String joins the text of every text node inside a node, in document order, and leaves out comments. 2. Node::path(&self) -> Option<String> gives an element's place, such as /svg[1]/g[2]. The number counts, from 1, the elements with the same local name and namespace under the same parent. It is None for a node that is not an element. 3. Document::find_path(&self, path: &str) returns the element at a path that Node::path made, and None when there is none or the path is malformed. For this, elements that share a local name under one parent but differ in namespace must still get different paths, so choose a clear notation for elements in a namespace and describe it in the documentation. 4. Node::to_xml(&self) -> String writes a node and everything inside it as XML: elements, attributes, namespace declarations, text, comments and processing instructions. The result for any element must parse on its own to the same names, namespaces, attributes and text, even when a prefix was declared further up. An element with nothing inside is written as <a/>. 5. Document::to_xml(&self) -> String writes the whole document, without the XML declaration or DTD.",
        {"tests/held.rs": Path(__file__).with_name("live_trials_xml.rs").read_text()},
        # This project names each of its test files in Cargo.toml.
        ["sh", "-c", "printf '\\n[[test]]\\nname = \"held\"\\npath = \"tests/held.rs\"\\n' >> Cargo.toml && cargo test --offline"],
    ),
}

TRIALS = {
    "split-python": (
        {"src/ledger.py": LEDGER, "src/report.py": REPORT, "tests/test_ledger.py": unit("    def test_total(self):\n        rows = ledger.load('date,category,amount\\n2026-01-02,food,1.50\\n')\n        self.assertEqual(report.total(rows), 150)\n", "import ledger", "import report")},
        "Turn this into a small budget tool. 1. ledger.load must refuse a row whose date is not a real YYYY-MM-DD date or whose amount is not a number, with a ValueError that says 'line N', counting the header as line 1. 2. report.by_month(rows) returns a dictionary from 'YYYY-MM' to total cents, with months in order. 3. A new module src/budget.py has check(rows, limits), where limits maps a category to cents for each month. It returns a sorted list of (month, category, cents over the limit) for each month and category above its limit. 4. A new module src/cli.py has main(argv), which takes the path of a CSV file, prints one line for each month as 'YYYY-MM 12.34', and returns 0. When the file has a bad row it prints the message to standard error and returns 2.",
        {"held_out.py": unit("    def test_it(self):\n        head = 'date,category,amount\\n'\n        for bad in ('2026-02-30,food,1.00', '2026-01-02,food,x'):\n            with self.assertRaisesRegex(ValueError, 'line 3'):\n                ledger.load(head + '2026-01-02,food,1.50\\n' + bad + '\\n')\n        text = head + '2026-02-01,food,3.00\\n2026-01-02,food,1.50\\n2026-01-09,fun,2.25\\n2026-01-20,food,1.00\\n'\n        rows = ledger.load(text)\n        self.assertEqual(list(report.by_month(rows).items()), [('2026-01', 475), ('2026-02', 300)])\n        self.assertEqual([tuple(x) for x in budget.check(rows, {'food': 200})], [('2026-01', 'food', 50), ('2026-02', 'food', 100)])\n        self.assertEqual(list(budget.check(rows, {'food': 300, 'fun': 225})), [])\n        with tempfile.TemporaryDirectory() as d:\n            p = pathlib.Path(d) / 'a.csv'; p.write_text(text); out = io.StringIO(); err = io.StringIO()\n            with contextlib.redirect_stdout(out):\n                self.assertEqual(cli.main([str(p)]), 0)\n            self.assertEqual(out.getvalue(), '2026-01 4.75\\n2026-02 3.00\\n')\n            p.write_text(head + 'x,food,1\\n')\n            with contextlib.redirect_stderr(err):\n                self.assertEqual(cli.main([str(p)]), 2)\n            self.assertIn('line 2', err.getvalue())\n", "import contextlib, io, pathlib, tempfile", "import budget, cli, ledger, report")},
        PY,
    ),
    "split-node": (
        {"package.json": '{"name":"stock","type":"module","scripts":{"test":"node --test"}}\n', "stock.js": STOCK, "stock.test.js": "import test from 'node:test'\nimport assert from 'node:assert'\nimport { create } from './stock.js'\ntest('adds', () => { const s = create(); s.add('nut', 2); s.add('nut', 3); assert.equal(s.count('nut'), 5) })\n"},
        "Grow this stock list. 1. add must throw a RangeError when the count is not a whole number above zero, and change nothing. 2. remove(name, count) takes items out under the same rule. It throws an Error whose message has the name when there are too few, and changes nothing then. An item that reaches zero is forgotten. 3. names() returns the names in alphabetical order. 4. undo() reverses the most recent add or remove that is not undone yet, returns true, and returns false when nothing is left to undo. 5. A new file store.js exports save(stock) and load(text). save returns JSON text with the names in alphabetical order, and load returns a stock list with the same counts and nothing to undo. load throws a SyntaxError for text that is not JSON of that shape.",
        {"held.test.js": "import test from 'node:test'\nimport assert from 'node:assert'\nimport { create } from './stock.js'\nimport { save, load } from './store.js'\ntest('held out', () => {\n  const s = create()\n  for (const bad of [0, -1, 1.5, NaN, '2']) { assert.throws(() => s.add('nut', bad), RangeError); assert.throws(() => s.remove('nut', bad), RangeError) }\n  assert.deepEqual(s.names(), []); assert.equal(s.undo(), false)\n  s.add('nut', 5); s.add('bolt', 2)\n  assert.throws(() => s.remove('nut', 6), /nut/); assert.equal(s.count('nut'), 5)\n  s.remove('bolt', 2); assert.deepEqual(s.names(), ['nut'])\n  assert.equal(s.undo(), true); assert.equal(s.count('bolt'), 2); assert.deepEqual(s.names(), ['bolt', 'nut'])\n  const t = load(save(s)); assert.equal(t.count('nut'), 5); assert.deepEqual(t.names(), ['bolt', 'nut']); assert.equal(t.undo(), false)\n  assert.equal(save(t), save(s))\n  for (const bad of ['', 'x', '3', 'null']) assert.throws(() => load(bad), SyntaxError)\n  assert.equal(s.undo(), true); assert.equal(s.undo(), true); assert.equal(s.undo(), false); assert.deepEqual(s.names(), [])\n})\n"},
        ["node", "--test", "held.test.js"],
    ),
    "python-bug": (
        {"src/duration.py": DURATION, "tests/test_duration.py": unit("    def test_one_unit(self):\n        self.assertEqual(duration.parse('5m'), 300)\n", "import duration")},
        "duration.parse silently ignores everything after the first unit, so \"1h30m\" gives 3600. Make it add up every part, and raise ValueError when anything in the text is not a number followed by s, m or h.",
        {"held_out.py": unit("    def test_it(self):\n        self.assertEqual(duration.parse('1h30m'), 5400)\n        self.assertEqual(duration.parse('1h2m3s'), 3723)\n        self.assertEqual(duration.parse('90s'), 90)\n        for bad in ('', '1h30', 'm', '5mx', 'x5m', '1h 30q'):\n            with self.assertRaises(ValueError, msg=bad):\n                duration.parse(bad)\n", "import duration")},
        PY,
    ),
    "python-feature": (
        {"src/ledger.py": LEDGER, "tests/test_ledger.py": unit("    def test_total(self):\n        rows = ledger.load('date,category,amount\\n2026-01-02,food,1.50\\n')\n        self.assertEqual(ledger.total(rows), 150)\n", "import ledger")},
        "Add ledger.by_category(rows), which returns a list of (category, cents) pairs with the largest total first. Categories with equal totals are in alphabetical order. An empty list of rows gives an empty list.",
        {"held_out.py": unit("    def test_it(self):\n        r = [dict(date='', category=c, cents=n) for c, n in (('b', 5), ('a', 5), ('c', 9), ('b', 1), ('a', 1))]\n        self.assertEqual([tuple(p) for p in ledger.by_category(r)], [('c', 9), ('a', 6), ('b', 6)])\n        self.assertEqual(ledger.by_category([]), [])\n", "import ledger")},
        PY,
    ),
    "python-behaviour": (
        {"src/cache.py": CACHE, "tests/test_cache.py": unit("    def test_size(self):\n        c = cache.Cache(1); c.set('a', 1); c.set('b', 2)\n        self.assertIsNone(c.get('a')); self.assertEqual(c.get('b'), 2)\n", "import cache")},
        "The cache drops the oldest item when it is full. Make it drop the least recently used item instead. Reading an item with get, or setting it again, counts as using it.",
        {"held_out.py": unit("    def test_it(self):\n        c = cache.Cache(2); c.set('a', 1); c.set('b', 2); c.get('a'); c.set('c', 3)\n        self.assertEqual((c.get('a'), c.get('b'), c.get('c')), (1, None, 3))\n        c = cache.Cache(2); c.set('a', 1); c.set('b', 2); c.set('a', None); c.set('c', 3)\n        self.assertEqual((c.get('a', 'gone'), c.get('b', 'gone')), (None, 'gone'))\n", "import cache")},
        PY,
    ),
    "node-bug": (
        {"package.json": '{"name":"csv","type":"module","scripts":{"test":"node --test"}}\n', "csv.js": CSVJS, "csv.test.js": "import test from 'node:test'\nimport assert from 'node:assert'\nimport { parse } from './csv.js'\ntest('plain rows', () => assert.deepEqual(parse('a,b\\n1,2\\n'), [['a', 'b'], ['1', '2']]))\n"},
        "csv.js breaks on quoted fields. Support double-quoted fields that contain commas, line breaks and doubled quotes, and accept Windows line endings between rows. Plain rows must keep working.",
        {"held.test.js": "import test from 'node:test'\nimport assert from 'node:assert'\nimport { parse } from './csv.js'\ntest('held out', () => {\n  assert.deepEqual(parse('a,\"b,c\"\\r\\n\"x\\ny\",\"say \"\"hi\"\"\"\\r\\n'), [['a', 'b,c'], ['x\\ny', 'say \"hi\"']])\n  assert.deepEqual(parse('a,,\\n'), [['a', '', '']])\n  assert.deepEqual(parse('\"\",b'), [['', 'b']])\n})\n"},
        ["node", "--test", "held.test.js"],
    ),
    "node-feature": (
        {"package.json": '{"name":"slug","type":"module","scripts":{"test":"node --test"}}\n', "slug.js": SLUG, "slug.test.js": "import test from 'node:test'\nimport assert from 'node:assert'\nimport { slug } from './slug.js'\ntest('words', () => assert.equal(slug('Hello World'), 'hello-world'))\n"},
        "Make slug produce clean addresses: letters lose their accents, every run of other characters becomes one hyphen, and there is no hyphen at the start or end. Add an optional second argument with a maximum length, cutting at a whole word when the first word fits.",
        {"held.test.js": "import test from 'node:test'\nimport assert from 'node:assert'\nimport { slug } from './slug.js'\ntest('held out', () => {\n  assert.equal(slug('  Café — déjà vu!  '), 'cafe-deja-vu')\n  assert.equal(slug('a & b'), 'a-b')\n  assert.equal(slug('one two three', 9), 'one-two')\n  assert.equal(slug('one two', 7), 'one-two')\n})\n"},
        ["node", "--test", "held.test.js"],
    ),
    "go-feature": (
        {"go.mod": "module example.invalid/ids\n\ngo 1.21\n\nrequire github.com/google/uuid v1.6.0\n", "go.sum": GO_SUM, "ids.go": IDS, "ids_test.go": "package ids\n\nimport \"testing\"\n\nfunc TestNew(t *testing.T) {\n\tif New() == New() {\n\t\tt.Fatal(\"repeated\")\n\t}\n}\n"},
        "Add func Clean(text string) (string, error) to package ids. It accepts an identifier with surrounding spaces or capital letters and returns it in the usual lowercase form with hyphens. It returns an error for anything that is not an identifier, and for the all-zero one.",
        {"held_test.go": "package ids\n\nimport \"testing\"\n\nfunc TestHeld(t *testing.T) {\n\tgot, err := Clean(\"  6BA7B810-9DAD-11D1-80B4-00C04FD430C8 \")\n\tif err != nil || got != \"6ba7b810-9dad-11d1-80b4-00c04fd430c8\" {\n\t\tt.Fatal(got, err)\n\t}\n\tfor _, bad := range []string{\"\", \"x\", \"00000000-0000-0000-0000-000000000000\"} {\n\t\tif _, err := Clean(bad); err == nil {\n\t\t\tt.Fatal(bad)\n\t\t}\n\t}\n}\n"},
        ["go", "test", "./..."],
    ),
    "go-bug": (
        {"go.mod": "module example.invalid/bucket\n\ngo 1.21\n", "bucket.go": BUCKET, "bucket_test.go": "package bucket\n\nimport \"testing\"\n\nfunc TestEven(t *testing.T) {\n\tif len(Group([]int{1, 2, 3, 4}, 2)) != 2 {\n\t\tt.Fatal(\"wrong\")\n\t}\n}\n"},
        "bucket.Group panics when the items do not divide evenly. Return a shorter last group instead. A size below one must return nil and must not loop forever. Changing a returned group must not change the caller's items.",
        {"held_test.go": "package bucket\n\nimport \"testing\"\n\nfunc TestHeld(t *testing.T) {\n\tin := []int{1, 2, 3, 4, 5}\n\tgot := Group(in, 2)\n\tif len(got) != 3 || len(got[2]) != 1 || got[2][0] != 5 {\n\t\tt.Fatal(got)\n\t}\n\tgot[0][0] = 9\n\t_ = append(got[0], 8)\n\tif in[0] != 1 || in[2] != 3 {\n\t\tt.Fatal(in)\n\t}\n\tif Group(in, 0) != nil || Group(in, -1) != nil {\n\t\tt.Fatal(\"size\")\n\t}\n}\n"},
        ["go", "test", "./..."],
    ),
    "rust-packages": (
        {"Cargo.toml": cargo("settings", 'serde = { version = "1", features = ["derive"] }\nserde_json = "1"\n'), "src/lib.rs": CONFIG},
        "Settings files often leave out the port. Make port default to 8080 when it is missing, refuse port 0 and a blank host with a clear message, and refuse unknown fields so that typing mistakes are noticed.",
        {"tests/held.rs": "use settings::parse;\n\n#[test]\nfn held_out() {\n    assert_eq!(parse(r#\"{\"host\":\"a\"}\"#).unwrap().port, 8080);\n    assert_eq!(parse(r#\"{\"host\":\"a\",\"port\":7}\"#).unwrap().port, 7);\n    for bad in [r#\"{\"host\":\"a\",\"port\":0}\"#, r#\"{\"host\":\" \"}\"#, r#\"{\"host\":\"a\",\"prot\":1}\"#, \"{}\"] {\n        assert!(parse(bad).is_err(), \"{bad}\");\n    }\n}\n"},
        ["cargo", "test", "--offline"],
    ),
    "rust-feature": (
        {"Cargo.toml": cargo("spans"), "src/lib.rs": SPANS},
        "Add pub fn merge(spans: &[Span]) -> Vec<Span>. It returns the spans sorted by start, with overlapping and touching spans joined into one and empty spans left out.",
        {"tests/held.rs": "use spans::{merge, Span};\n\n#[test]\nfn held_out() {\n    let s = Span::new;\n    assert_eq!(merge(&[s(5, 9), s(1, 3), s(3, 4), s(6, 7), s(20, 20)]), vec![s(1, 4), s(5, 9)]);\n    assert!(merge(&[]).is_empty());\n    assert!(merge(&[s(1, 1)]).is_empty());\n}\n"},
        ["cargo", "test", "--offline"],
    ),
    "python-inverse": (
        {"src/duration.py": DURATION, "tests/test_duration.py": unit("    def test_one_unit(self):\n        self.assertEqual(duration.parse('5m'), 300)\n", "import duration")},
        "Add duration.show(seconds), the opposite of parse: 5400 gives \"1h30m\", 60 gives \"1m\" and 0 gives \"0s\". Leave out parts that are zero. Raise ValueError for a negative number.",
        {"held_out.py": unit("    def test_it(self):\n        for n, t in ((5400, '1h30m'), (60, '1m'), (0, '0s'), (3723, '1h2m3s'), (3601, '1h1s'), (90000, '25h')):\n            self.assertEqual(duration.show(n), t)\n        with self.assertRaises(ValueError):\n            duration.show(-1)\n", "import duration")},
        PY,
    ),
} | REAL


def run(*args, **more):
    return subprocess.run([str(a) for a in args], check=True, capture_output=True, text=True, **more)


def git(at, *args):
    who = ["-c", "user.name=Trial", "-c", "user.email=trial@localhost", "-c", "commit.gpgsign=false"]
    return run("git", "-C", at, *who, *args).stdout


def write(at, files):
    for name, text in files.items():
        (at / name).parent.mkdir(parents=True, exist_ok=True)
        (at / name).write_text(text)


def published(name):
    """Where this computer keeps a published project's source."""
    kind, _, name = name.partition(":")
    if kind == "go":
        return Path.home() / "go/pkg/mod" / name
    found = sorted((Path.home() / ".cargo/registry/src").glob(f"*/{name}"))
    if not found:
        raise SystemExit(f"This computer has no copy of {name}, and this script downloads nothing.")
    return found[0]


def make(at, files):
    if isinstance(files, str):
        shutil.copytree(published(files), at)
        for path in [at, *at.rglob("*")]:
            path.chmod(path.stat().st_mode | 0o200)
        for extra in ("Cargo.toml.orig", ".cargo_vcs_info.json", ".cargo-ok", "Cargo.lock"):
            (at / extra).unlink(missing_ok=True)
    else:
        at.mkdir(parents=True)
        write(at, files)
    if (at / "Cargo.toml").exists():
        run("cargo", "generate-lockfile", "--offline", cwd=at)
    git(at, "init", "-q", "-b", "main")
    git(at, "add", "-A")
    git(at, "commit", "-q", "-m", "First")


def judge(source, bundle, branch, held, command):
    """Does the delivered branch pass a test nobody was shown?"""
    with tempfile.TemporaryDirectory() as temp:
        at = Path(temp) / "work"
        git(source, "clone", "-q", str(source), str(at))
        git(at, "fetch", "-q", str(bundle), branch)
        git(at, "checkout", "-q", "FETCH_HEAD")
        write(at, held)
        env = os.environ | {"GOFLAGS": "-mod=readonly", "GOPROXY": "off", "GOTOOLCHAIN": "local", "CARGO_TARGET_DIR": temp + "/target"}
        done = subprocess.run(command, cwd=at, env=env, capture_output=True, text=True, timeout=600, check=False)
        return done.returncode == 0, (done.stdout + done.stderr)[-1500:]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("package")
    parser.add_argument("--live", action="store_true")
    parser.add_argument("--fixtures", action="store_true", help="only make the projects and show that each held-out test fails first")
    parser.add_argument("--out", required=True)
    parser.add_argument("--only", nargs="*", choices=TRIALS)
    parser.add_argument("--proposer", default="claude-sonnet-5-6")
    parser.add_argument("--reviewer", default="claude-haiku-5-5")
    options = parser.parse_args()
    if options.live == options.fixtures:
        parser.error("Choose --live or --fixtures.")
    out = Path(options.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    for name in options.only or TRIALS:
        files, goal, held, command = TRIALS[name]
        with tempfile.TemporaryDirectory(prefix="formation-trial-") as temp:
            source = Path(temp) / name
            make(source, files)
            if options.fixtures:
                bundle = Path(temp) / "b"
                git(source, "bundle", "create", "-q", str(bundle), "main")
                passed, tail = judge(source, bundle, "main", held, command)
                print(name, "ALREADY PASSES" if passed else "fails first, as it should", tail[-200:].replace("\n", " | "))
                continue
            place = out / name
            place.mkdir(exist_ok=True)
            (place / "goal.txt").write_text(goal)
            args = [sys.executable, "-B", ROOT / "scripts/live_run.py", options.package, "--live", "--project", source]
            args += ["--goal-file", place / "goal.txt", "--proposer", options.proposer, "--reviewer", options.reviewer]
            parts = PARTS.get(name, 0)
            args += ["--consults", "40" if parts else "8", "--parts", parts, "--out", place]
            print(f"== {name}", flush=True)
            code = subprocess.run([str(a) for a in args], check=False).returncode
            record = json.loads((place / "record.json").read_text()) if (place / "record.json").is_file() else {}
            verdict = {"trial": name, "exit": code, "state": record.get("state", "none"), "ended": record.get("ended", ""), "attempts": len(record.get("attempts", [])), "seconds": record.get("wall_seconds"), "held_out": None}
            if record.get("branch"):
                verdict["held_out"], tail = judge(source, place / "result.bundle", record["branch"], held, command)
                (place / "held-out.txt").write_text(tail)
            (place / "verdict.json").write_text(json.dumps(verdict, indent=2) + "\n")
            print(json.dumps(verdict), flush=True)


if __name__ == "__main__":
    main()
