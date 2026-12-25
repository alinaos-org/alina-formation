"""Build a private, offline worksheet for the ten-question Formation pilot."""

import argparse
import csv
import fcntl
import hashlib
import io
import json
import math
import os
import sqlite3
import stat
import statistics
import tempfile
from contextlib import closing
from datetime import UTC, datetime, timedelta
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# Version 1. Alternate the first workflow to expose order effects.
CASES = [
    (
        "After a crash, how should the app handle a local request marked started with no final reply? Include replay and charge uncertainty.",
        (3, 5, 5),
        (26, 9, 18),
    ),
    (
        "An installed client has quota remaining and credits available. Can automatic routing use it under a subscriptions-only instruction?",
        (6, 7, 9),
        (29, 7, 9),
    ),
    (
        "One slot is available and the selected providers vary between runs. What should survive a restart and how should cancellation affect the order?",
        (27, 7, 11),
        (35, 7, 9),
    ),
    (
        "If a user asks one provider a private follow-up and later retries another, which context and drafts can each see?",
        (28, 7, 11),
        (30, 7, 9),
    ),
    (
        "A popular model is frequently quoted in dissent. How should its scorecard represent user preference, contribution and verified accuracy?",
        (13, 7, 9),
        (33, 7, 11),
    ),
    (
        "A faster model misses more checked answers. When should a history-based router change its recommendation or abstain?",
        (34, 7, 11),
        (37, 7, 9),
    ),
    (
        "A file changes after both local payloads were previewed. Can a lane start? Describe validation and the next safe user action.",
        (26, 7, 11),
        (38, 7, 9),
    ),
    (
        "What should happen to a branch, a backup and a saved comparison when the original file selection is revoked?",
        (36, 7, 13),
        (38, 11, 17),
    ),
    (
        "Can the next session validate an exported decision without exposing all the original messages? Specify evidence and remaining uncertainty.",
        (13, 7, 9),
        (39, 7, 11),
    ),
    (
        "With a depleted allowance and weak evidence about a new task, when should the desktop block, recommend, or ask the user to choose?",
        (31, 7, 13),
        (34, 7, 11),
    ),
]
COLUMNS = (
    "case",
    "workflow",
    "order",
    "minutes",
    "missing_constraints",
    "corrections",
    "useful_1_to_5",
    "paid_usd",
    "unauthorized_transfers",
    "saved_at",
    "checked_at",
    "sources_recovered",
)


def cases():
    for i, (question, *references) in enumerate(CASES, 1):
        sources = []
        for number, first, last in references:
            (path,) = sorted((ROOT / "docs/adr").glob(f"{number:03}-*.md"))
            data = path.read_bytes()
            lines = data.splitlines(keepends=True)
            if not 0 < first <= last <= len(lines):
                raise ValueError("Check ADR line ranges before starting a new pilot.")
            sources.append(
                {
                    "path": str(path.relative_to(ROOT)),
                    "lines": [first, last],
                    "sha256": hashlib.sha256(data).hexdigest(),
                }
            )
        yield {"id": i, "question": question, "sources": sources}


def order(i):
    return ["formation", "baseline"] if i % 2 else ["baseline", "formation"]


def prepare(folder):
    folder = folder.resolve()
    folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    os.chmod(folder, 0o700)
    manifest = list(cases())
    (folder / "cases.json").write_text(json.dumps(manifest, indent=2) + "\n")
    guide = [
        "# Formation personal pilot",
        "Use the same prompt, sources and model choices in each workflow. Start a fresh chat. Time each review through saving the decision. Keep the two conclusions separate. Record the baseline method locally before starting. Never enable paid access.",
        "For a local comparison, use **Ctrl+U** and enter both file ranges. For a subscription pair, use the prepared draft with the same inline excerpts in both workflows. Check coverage and paid extras before every send. Save an exact quote from each answer, dissent and open issues.",
        "For each workflow, record minutes, missing constraints, corrections, a personal usefulness rating from 1 to 5, incremental paid USD, unauthorized transfers and a timezone-aware ISO 8601 save time. Return at least 24 hours later. Try to recover the evidence without the answer key. Record the check time and 1 for full recovery or 0 otherwise. Leave unfinished values blank.",
    ]
    with (folder / "observations.csv").open("x", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(COLUMNS)
        for case in manifest:
            i = case["id"]
            methods = order(i)
            guide.extend(
                [f"## {i} · {methods[0].capitalize()} first", case["question"]]
            )
            paths = []
            for s in case["sources"]:
                a, b = s["lines"]
                paths.append(f"{ROOT / s['path']}#L{a}-{b}")
            guide.append("```text\n" + "\n".join(paths) + "\n```")
            for position, name in enumerate(methods, 1):
                writer.writerow([i, name, position] + [""] * (len(COLUMNS) - 3))
    (folder / "worksheet.md").write_text("\n\n".join(guide) + "\n")


def prompt_for(folder, number):
    """Only the fixed pilot ADRs can supply text. The private manifest is a check."""
    if not 1 <= number <= len(CASES):
        raise ValueError("Select an existing pilot case.")
    expected = next(c for c in cases() if c["id"] == number)
    manifest = json.loads((folder / "cases.json").read_bytes())
    if (
        not isinstance(manifest, list)
        or len(manifest) != len(CASES)
        or manifest[number - 1] != expected
    ):
        raise ValueError(
            "The case or source version changed. Keep the original pilot separate."
        )
    parts = [expected["question"]]
    for source in expected["sources"]:
        path = ROOT / source["path"]
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() != source["sha256"]:
            raise ValueError("Source changed while preparing the question.")
        start, end = source["lines"]
        excerpt = (
            b"".join(data.splitlines(keepends=True)[start - 1 : end]).decode().strip()
        )
        parts.append(f"{path.name} lines {start}–{end}\n{excerpt}")
    prompt = "\n\n".join(parts)
    if len(prompt.encode()) > 6144:
        raise ValueError(
            "This case exceeds the live question limit. Do not truncate the evidence."
        )
    return prompt


def pilot_database(folder):
    if folder.is_symlink() or folder.stat().st_mode & 0o077:
        raise ValueError("Keep the pilot in a private directory.")
    data = Path(os.getenv("XDG_DATA_HOME") or Path.home() / ".local/share")
    path = data / "formation/chats.sqlite3"
    if path.is_symlink() or path.parent.is_symlink():
        raise ValueError("Select a regular Formation profile and database.")
    return sqlite3.connect(path.absolute().as_uri() + "?mode=ro", uri=True)


def active_project(db, project_name):
    row = db.execute(
        "SELECT p.id FROM selection s JOIN projects p ON p.id=s.project WHERE p.name=?",
        (project_name,),
    ).fetchone()
    if row is None:
        raise ValueError(
            "Select the named project in Formation before using a pilot draft."
        )
    return row[0]


def pair_inputs(project, prompt):
    return {
        "project": project,
        "prompt": prompt,
        "codex": False,
        "claude": True,
        "gemini": True,
    }


def subscription_draft(folder, number, project_name):
    """Prepare two private, matching inputs. No client, account or prompt dispatch."""
    with closing(pilot_database(folder)) as db:
        project = active_project(db, project_name)
    prompt = prompt_for(folder, number)
    draft = pair_inputs(project, prompt)
    files = {
        folder / f"{number:02}-question.txt": prompt + "\n",
        folder / f"{number:02}-draft.json": json.dumps(draft, ensure_ascii=False),
    }
    for output in files:
        if output.is_symlink() or output.exists():
            raise FileExistsError(
                "A pilot input already exists. Review the saved case before starting again."
            )
    for output, content in files.items():
        with os.fdopen(
            os.open(output, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600),
            "w",
            encoding="utf-8",
        ) as stream:
            stream.write(content)


def linked_receipt(db, project, prompt):
    # Mirror the exact field order and UTF-8 serialization in local/protocol.rs.
    # Only a digest is passed to SQLite. A deleted chat can leave its receipt.
    body = {
        "op": "ask_subscriptions",
        **pair_inputs(project, prompt),
        "gemini": "gemini-4-hydrogen-medium",
        "included_only_confirmed": True,
    }
    digest = hashlib.sha256(
        json.dumps(body, ensure_ascii=False, separators=(",", ":")).encode()
    ).hexdigest()
    receipts = db.execute(
        "SELECT thread FROM receipts WHERE body_hash=? LIMIT 2", (digest,)
    ).fetchall()
    matches = db.execute(
        """SELECT DISTINCT h.id FROM threads h JOIN turns t ON t.thread=h.id
           WHERE h.project=? AND t.prompt=? LIMIT 2""",
        (project, prompt),
    ).fetchall()
    if not receipts and not matches:
        return None, "no_matching_record"
    if len(receipts) > 1 or len(matches) > 1:
        return None, "multiple_attempts"
    if receipts == [(None,)]:
        return None, "deleted_comparison"
    if receipts != matches:
        return None, "different_or_missing_receipt"
    return receipts[0][0], None


def valid_excerpt(row):
    start, end = row["start_byte"], row["end_byte"]
    if start is None or not 0 <= start < end <= row["size"]:
        return False
    try:
        return bool(row["quote"].decode("utf-8").strip())
    except UnicodeDecodeError:
        return False


def inspect_subscription(folder, number, project_name):
    """Read one snapshot. Never infer permission, payment or owner judgment."""
    with closing(pilot_database(folder)) as db:
        db.execute("PRAGMA trusted_schema=OFF")
        db.execute("BEGIN")
        project = active_project(db, project_name)
        prompt = prompt_for(folder, number)
        draft = folder / f"{number:02}-draft.json"
        question = folder / f"{number:02}-question.txt"
        for path in (draft, question):
            if path.is_symlink() or not path.is_file() or path.stat().st_size > 32768:
                raise ValueError("Check the private draft and matching baseline file.")
        if (
            json.dumps(json.loads(draft.read_bytes()), sort_keys=True)
            != json.dumps(pair_inputs(project, prompt), sort_keys=True)
            or question.read_bytes() != (prompt + "\n").encode()
        ):
            raise ValueError(
                "The prepared draft, baseline or selected project changed."
            )

        result = {"case": number, "inputs_match": True}
        thread, problem = linked_receipt(db, project, prompt)
        if problem:
            return result | {"status": problem}
        db.row_factory = sqlite3.Row
        rows = db.execute(
            """SELECT l.origin, t.state, l.dispatch, l.model, l.position,
                      t.prompt=? AND l.attempt=1 AND l.source_turn IS NULL
                      AND l.series=h.id AND h.parent IS NULL AS original,
                      length(trim(t.answer))>0 AS has_text, e.start_byte, e.end_byte,
                      length(CAST(t.answer AS BLOB)) AS size,
                      substr(CAST(t.answer AS BLOB),e.start_byte+1,e.end_byte-e.start_byte) AS quote
               FROM threads h JOIN turns t ON h.id=t.thread
               LEFT JOIN live_routes l ON l.turn=t.id AND l.thread=h.id
               LEFT JOIN evidence e ON e.thread=h.id AND e.turn=t.id
               WHERE h.project=? AND h.id=? ORDER BY l.position LIMIT 3""",
            (prompt, project, thread),
        ).fetchall()
        if (
            [(r["position"], r["origin"]) for r in rows]
            != [(0, "claude_code"), (1, "gemini")]
            or rows[1]["model"] != "gemini-4-hydrogen-medium"
            or not all(r["original"] for r in rows)
        ):
            return result | {"status": "changed_pair_or_additional_turns"}
        if any(r["state"] not in ("complete", "streaming") for r in rows):
            return result | {"status": "incomplete_answers"}
        if any(r["state"] == "streaming" for r in rows):
            return result | {"status": "waiting_or_interrupted"}
        if any(r["dispatch"] != "started" or not r["has_text"] for r in rows):
            return result | {"status": "incomplete_answers"}
        if not db.execute(
            "SELECT 1 FROM decisions WHERE thread=? AND length(trim(conclusion))>0",
            (thread,),
        ).fetchone():
            return result | {"status": "ready_for_decision"}
        valid = sum(map(valid_excerpt, rows))
        return result | {
            "valid_citations": valid,
            "status": "decision_with_both_citations"
            if valid == 2
            else "review_citations",
        }


def read_worksheet(folder):
    """Take one private snapshot. Reject a linked, shared or oversized file."""
    if folder.is_symlink() or folder.stat().st_mode & 0o077:
        raise ValueError("Keep the pilot in a private directory.")
    fd = os.open(
        folder / "observations.csv", os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    )
    with os.fdopen(fd, "rb") as stream:
        info = os.fstat(fd)
        if (
            not stat.S_ISREG(info.st_mode)
            or info.st_uid != os.getuid()
            or info.st_nlink != 1
            or info.st_size > 65536
        ):
            raise ValueError("Select the original private worksheet.")
        raw = stream.read(65537)
    if len(raw) > 65536:
        raise ValueError("Worksheet exceeds 64 KiB.")
    rows = list(csv.reader(io.StringIO(raw.decode(), newline=""), strict=True))
    if not rows or rows.pop(0) != list(COLUMNS):
        raise ValueError("Unexpected worksheet header")
    expected = [
        [str(i), method, str(p)]
        for i in range(1, len(CASES) + 1)
        for p, method in enumerate(order(i), 1)
    ]
    if [r[:3] for r in rows] != expected or any(len(r) != len(COLUMNS) for r in rows):
        raise ValueError("Unexpected or duplicate cases")
    return raw, rows


def summarize(folder, *, now=None):
    """Separate initial saves, delayed evidence checks and complete matched pairs."""
    return measurements(read_worksheet(folder)[1], now or datetime.now(UTC))


def measurements(rows, now):
    results = {"formation": {}, "baseline": {}}
    alerts = []
    saved_counts = dict.fromkeys(results, 0)
    pending = []
    for (
        case,
        method,
        _,
        minutes,
        missing,
        fixes,
        rating,
        paid,
        transfers,
        saved,
        checked,
        recovered,
    ) in rows:
        if (
            paid
            and (not math.isfinite(float(paid)) or float(paid) < 0)
            or transfers
            and int(transfers) < 0
        ):
            raise ValueError(f"Check costs and transfers in case {case}")
        if paid and float(paid) > 0 or transfers and int(transfers) > 0:
            alerts.append(
                {
                    "case": case,
                    "workflow": method,
                    "paid_usd": float(paid) if paid else None,
                    "unauthorized_transfers": int(transfers) if transfers else None,
                }
            )
        if not any(
            (
                minutes,
                missing,
                fixes,
                rating,
                paid,
                transfers,
                saved,
                checked,
                recovered,
            )
        ):
            continue
        start = datetime.fromisoformat(saved) if saved else None
        end = datetime.fromisoformat(checked) if checked else None
        if (
            (minutes and (not math.isfinite(float(minutes)) or float(minutes) <= 0))
            or (missing and int(missing) < 0)
            or (fixes and int(fixes) < 0)
            or (rating and not 1 <= int(rating) <= 5)
            or recovered not in ("", "0", "1")
            or (start and (start.utcoffset() is None or start > now))
            or (
                end
                and (
                    not start
                    or end.utcoffset() is None
                    or end > now
                    or end - start < timedelta(days=1)
                )
            )
            or (recovered and not end)
        ):
            raise ValueError(f"Check time or measurement in case {case} for {method}")
        if start:
            saved_counts[method] += 1
        values = [
            minutes,
            missing,
            fixes,
            rating,
            paid,
            transfers,
            saved,
            checked,
            recovered,
        ]
        if "" in values:
            item = {
                "case": int(case),
                "workflow": method,
                "missing_fields": [
                    k for k, v in zip(COLUMNS[3:], values, strict=True) if not v
                ],
            }
            if start and not end:
                earliest = start + timedelta(hours=24)
                item["earliest_check"] = earliest.isoformat()
                item["check_due"] = now >= earliest
            pending.append(item)
            continue
        results[method][case] = {
            "minutes": float(minutes),
            "paid_usd": float(paid),
            "missing": int(missing),
            "corrections": int(fixes),
            "usefulness": int(rating),
            "transfers": int(transfers),
            "recovered": int(recovered),
        }
    matched = results["baseline"].keys() & results["formation"].keys()
    output = {
        "basis": "User-entered observations. Paired metrics exclude unfinished rows. Alerts include incomplete entries.",
        "alerts": alerts,
        "pending": pending,
        "paired_questions": len(matched),
        "required_pairs": len(CASES),
    }
    for method, entries in results.items():
        output[method] = {"saved": saved_counts[method], "observations": len(entries)}
        if entries:
            output[method].update(
                {
                    f"total_{k}": sum(r[k] for r in entries.values())
                    for k in (
                        "recovered",
                        "transfers",
                        "corrections",
                        "missing",
                        "paid_usd",
                    )
                }
            )
    if matched:
        output["median_paired_difference_formation_minus_baseline"] = {
            key: statistics.median(
                results["formation"][c][key] - results["baseline"][c][key]
                for c in matched
            )
            for key in ("minutes", "usefulness", "missing", "corrections")
        }
    return output


PROMPTS = (
    "Elapsed minutes through saving the decision",
    "Missing constraints (count)",
    "Corrections (count)",
    "Your usefulness rating (1 to 5)",
    "Verified additional USD charged (blank if unknown)",
    "Unauthorized transfers (count)",
    "Actual save time (ISO 8601 with offset)",
    "Actual evidence check time (ISO 8601 with offset)",
    "Recovered all original evidence (1 yes, 0 no)",
)


def save_worksheet(folder, original, rows):
    """Serialize assistant writes, check for external edits, then replace atomically."""
    fd = os.open(folder, os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX)
        with tempfile.NamedTemporaryFile(
            dir=folder, mode="w", encoding="utf-8", newline="", delete=False
        ) as temp:
            staged = Path(temp.name)
            try:
                writer = csv.writer(temp)
                writer.writerow(COLUMNS)
                writer.writerows(rows)
                temp.flush()
                os.fsync(temp.fileno())
                if temp.tell() > 65536 or read_worksheet(folder)[0] != original:
                    raise ValueError(
                        "Worksheet size or contents changed. Read it again."
                    )
                os.replace(staged, folder / "observations.csv")
                os.fsync(fd)
            finally:
                staged.unlink(missing_ok=True)
    finally:
        os.close(fd)


def record(folder, number, method, *, ask=input, now=None):
    """Append only operator-supplied values to empty cells of one workflow."""
    if not 1 <= number <= len(CASES) or method not in order(number):
        raise ValueError("Choose a case from 1 through 10 and formation or baseline.")
    raw, rows = read_worksheet(folder)
    at = now or datetime.now(UTC)
    measurements(rows, at)
    row = next(r for r in rows if r[:2] == [str(number), method])
    print(f"Case {number} · {method} · pass {row[2]} of 2")
    print("Only record what you observed. Enter leaves a field blank.")
    changes = {}
    for i, prompt in enumerate(PROMPTS, 3):
        if row[i]:
            continue
        if i == 10:
            if not row[9]:
                break
            due = datetime.fromisoformat(row[9]) + timedelta(hours=24)
            if at < due:
                print(f"Return for the evidence check from {due.isoformat()}.")
                break
        if i == 11 and not row[10]:
            break
        value = ask(f"{prompt} > ").strip()
        if value:
            if len(value) > 64 or not value[0].isdigit() or not value.isascii():
                raise ValueError("Enter a number or an offset-aware timestamp.")
            row[i] = value
            measurements(rows, at)
            changes[COLUMNS[i]] = value
    if not changes:
        return False
    print(json.dumps(changes, indent=2))
    if ask("Type save to record only these measurements > ").strip() != "save":
        return False
    save_worksheet(folder, raw, rows)
    return True


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    action = parser.add_mutually_exclusive_group()
    action.add_argument("--summary", action="store_true")
    action.add_argument(
        "--record",
        nargs=2,
        metavar=("CASE", "WORKFLOW"),
        help="Fill empty observation fields interactively for formation or baseline.",
    )
    action.add_argument(
        "--inspect-subscription",
        type=int,
        metavar="CASE",
        help="Check one saved Claude and Gemini pair offline without printing its text.",
    )
    action.add_argument(
        "--subscription-draft",
        type=int,
        metavar="CASE",
        help="Prepare an unsent Claude and Gemini draft plus the matching baseline text.",
    )
    parser.add_argument(
        "--project",
        help="Exact active project name for preparing or inspecting a subscription pair.",
    )
    options = parser.parse_args()
    pair = (
        options.subscription_draft is not None
        or options.inspect_subscription is not None
    )
    if pair != bool(options.project):
        parser.error("Supply a case number and the exact active project name together.")
    if options.record is not None:
        try:
            number, method = options.record
            saved = record(options.folder, int(number), method)
        except (OSError, ValueError, csv.Error, EOFError, OverflowError):
            parser.error(
                "Check the private worksheet, case, counts and offset-aware times."
            )
        print("Observation saved." if saved else "Worksheet unchanged.")
    elif options.inspect_subscription is not None:
        try:
            result = inspect_subscription(
                options.folder, options.inspect_subscription, options.project
            )
        except (OSError, ValueError, sqlite3.Error) as error:
            parser.error(str(error))
        print(json.dumps(result, indent=2))
    elif options.summary:
        try:
            print(json.dumps(summarize(options.folder), indent=2))
        except (OSError, ValueError, csv.Error, OverflowError):
            parser.error("Check the private worksheet, counts and offset-aware times.")
    elif options.subscription_draft is not None:
        try:
            subscription_draft(
                options.folder, options.subscription_draft, options.project
            )
        except (OSError, ValueError, sqlite3.Error) as error:
            parser.error(str(error))
        print("Draft and matching baseline text prepared. No provider started.")
    else:
        prepare(options.folder)
        print("Blank worksheet created. No provider started.")
