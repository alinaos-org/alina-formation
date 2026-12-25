"""Cross-check detailed decision JSON against explicitly supplied local originals.

An optional expected SHA-256 should come from the preview, independently of
the copy. File and answer paths must be supplied by the owner. Never resolve
paths, routes, executable instructions or URLs from an exported document.
"""

import argparse
import hashlib
import json
import os
import stat
from pathlib import Path


def require(ok, message):
    if not ok:
        raise ValueError(message)


def read(path, limit):
    with os.fdopen(
        os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "rb"
    ) as fh:
        require(
            stat.S_ISREG(os.fstat(fh.fileno()).st_mode), "Expected a regular local file"
        )
        raw = fh.read(limit + 1)
    require(len(raw) <= limit, "File exceeds the size limit")
    raw.decode("utf-8")
    return raw


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def unique_fields(pairs):
    fields = dict(pairs)
    require(len(fields) == len(pairs), "Ambiguous JSON object")
    return fields


def is_hash(value):
    return (
        isinstance(value, str)
        and len(value) == 64
        and all(c in "0123456789abcdef" for c in value)
    )


def verify(report, sources, answers, expected=None):
    raw = read(report, 128 * 1024)
    if expected is not None:
        require(expected == digest(raw), "Report differs from the preview")
    doc = json.loads(raw, object_pairs_hook=unique_fields)
    require(
        type(doc["version"]) is int
        and doc["version"] == 2
        and isinstance(doc["attempts"], list)
        and isinstance(doc["evidence"], list)
        and 1 <= len(doc["evidence"]) <= 8,
        "Need detailed Formation decision JSON version 2",
    )
    if "decision_details" in doc:
        details = doc["decision_details"]
        require(
            isinstance(details, dict)
            and set(details)
            == {"rationale", "alternatives", "open_questions", "acceptance_evidence"}
            and all(
                isinstance(s, str)
                and len(s) <= 2000
                and not any(
                    (ord(c) < 32 and c not in "\t\n") or 127 <= ord(c) < 160 for c in s
                )
                for s in details.values()
            ),
            "Invalid decision details",
        )
    required = {}
    turns = set()
    checked = 0
    for record, attempt in zip(doc["evidence"], doc["attempts"], strict=True):
        turn = record["turn"]
        require(
            type(turn) is type(attempt["turn"]) is int
            and turn > 0
            and attempt["turn"] == turn,
            "Unmatched turn",
        )
        require(is_hash(attempt["answer_sha256"]), "Invalid answer hash")
        require(
            attempt["staged_request_sha256"] is None
            or is_hash(attempt["staged_request_sha256"]),
            "Invalid request hash",
        )
        require(
            isinstance(attempt["direct_file_ranges"], list)
            and len(attempt["direct_file_ranges"]) <= 4,
            "Invalid file selections",
        )
        require(
            attempt["question_omitted"] is (attempt["question"] is None)
            and (attempt["question"] is None or isinstance(attempt["question"], str)),
            "Inconsistent question",
        )
        require(
            attempt["file_contents_omitted"] is True
            and attempt["answer_excerpts_only"] is True,
            "Invalid scope",
        )
        turns.add(turn)
        start, end = record["start_byte"], record["end_byte"]
        require(
            type(start) is type(end) is int
            and 0 <= start < end <= 4 * 1024 * 1024
            and isinstance(record["quote"], str)
            and record["quote"].strip()
            and end - start == len(record["quote"].encode()),
            "Invalid excerpt length",
        )
        if turn in answers:
            original = read(answers[turn], 4 * 1024 * 1024)
            require(
                digest(original) == attempt["answer_sha256"], "Answer content changed"
            )
            require(
                original[start:end] == record["quote"].encode(),
                "Quote differs at the recorded offset",
            )
            checked += 1
        for span in attempt["direct_file_ranges"]:
            first, last = span["first_line"], span["last_line"]
            require(
                type(first) is type(last) is int and 0 < first <= last,
                "Invalid line numbers",
            )
            sha = span["file_sha256"]
            require(
                is_hash(sha),
                "Invalid file hash",
            )
            required[sha] = max(last, required.get(sha, 0))
    require(set(answers) <= turns, "Unexpected answer number")
    found = set()
    for file in sources:
        data = read(file, 1024 * 1024)
        sha = digest(data)
        require(sha in required, "Unrecognized or changed source")
        require(
            required[sha] <= data.count(b"\n") + int(not data.endswith(b"\n")),
            "Range exceeds supplied file",
        )
        found.add(sha)
    return {
        "matched_file_versions": len(found),
        "referenced_file_versions": len(required),
        "checked_excerpts": checked,
        "total_excerpts": len(doc["evidence"]),
        "report_hash_matched": expected is not None,
        "all_referenced_originals_supplied": found == set(required)
        and set(answers) == turns,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("--expected-sha256")
    parser.add_argument("--source", type=Path, action="append", default=[])
    parser.add_argument(
        "--answer", nargs=2, action="append", default=[], metavar=("TURN", "FILE")
    )
    parser.add_argument("--require-all", action="store_true")
    args = parser.parse_args()
    try:
        answers = {int(t): Path(p) for t, p in args.answer}
        require(len(answers) == len(args.answer), "Duplicate answer")
        info = verify(args.report, args.source, answers, args.expected_sha256)
    except (
        OSError,
        ValueError,
        TypeError,
        KeyError,
        AttributeError,
        RecursionError,
        OverflowError,
    ):
        parser.error(
            "A file is inaccessible, invalid or different from the recorded evidence."
        )
    print(json.dumps(info, indent=2))
    if args.require_all and not info["all_referenced_originals_supplied"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
