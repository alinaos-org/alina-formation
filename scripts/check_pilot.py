"""10-case rehearsal with fake answers. No human observations or live use."""

import csv
import io
import json
import os
import sqlite3
import tempfile
from contextlib import redirect_stdout
from datetime import datetime
from pathlib import Path
from unittest.mock import patch

import check_local as local
import review_pilot as pilot
from check_scheduler import run
from check_shared_sources import archive, profile
from verify_review import verify


def drafts(root):
    folder = root / "private"
    pilot.prepare(folder)
    profile = root / "pairs"
    (profile / "formation").mkdir(parents=True)
    with sqlite3.connect(profile / "formation/chats.sqlite3") as db:
        db.executescript("""
            CREATE TABLE projects(id INTEGER PRIMARY KEY,name TEXT);
            INSERT INTO projects VALUES(42,'Pilot'),(7,'Other');
            CREATE TABLE selection(project INTEGER);
            INSERT INTO selection VALUES(42);
        """)

    with patch.dict(os.environ, XDG_DATA_HOME=str(profile)):
        manifest = folder / "cases.json"
        original = manifest.read_bytes()
        modified = json.loads(original)
        modified[0]["sources"][0]["path"] = "/untrusted"
        manifest.write_text(json.dumps(modified))
        try:
            pilot.subscription_draft(folder, 1, "Pilot")
        except ValueError:
            pass
        else:
            raise AssertionError("Accepted a different source manifest")
        manifest.write_bytes(original)
        for number, project in [(0, "Pilot"), (11, "Pilot"), (1, "Other")]:
            try:
                pilot.subscription_draft(folder, number, project)
            except ValueError:
                pass
            else:
                raise AssertionError("Prepared an invalid case or inactive project")
        assert not list(folder.glob("*-draft.json"))
        for case in pilot.cases():
            number = case["id"]
            pilot.subscription_draft(folder, number, "Pilot")
            question = folder / f"{number:02}-question.txt"
            file = folder / f"{number:02}-draft.json"
            draft = json.loads(file.read_bytes())
            assert set(draft) == {"prompt", "project", "codex", "claude", "gemini"}
            assert (
                draft["project"] == 42
                and not draft["codex"]
                and draft["claude"]
                and draft["gemini"]
            )
            assert question.read_text() == draft["prompt"] + "\n"
            assert draft["prompt"].startswith(case["question"] + "\n\n")
            assert len(draft["prompt"].encode()) <= 6144
            for source in case["sources"]:
                a, b = source["lines"]
                data = (pilot.ROOT / source["path"]).read_bytes()
                assert (
                    b"".join(data.splitlines(keepends=True)[a - 1 : b]).decode().strip()
                    in draft["prompt"]
                )
            assert all((f.stat().st_mode & 0o777) == 0o600 for f in (file, question))
        existing = folder / "01-draft.json"
        existing.write_text("do not replace")
        try:
            pilot.subscription_draft(folder, 1, "Pilot")
        except FileExistsError:
            pass
        else:
            raise AssertionError("Overwrote a draft")
        assert existing.read_text() == "do not replace"
        assert pilot.summarize(folder)["paired_questions"] == 0
    print(
        "Ten exact subscription drafts, matching private baseline text, source and project checks and overwrite refusal passed."
    )


def worksheet(root):
    output = root / "pilot"
    pilot.prepare(output)
    assert output.stat().st_mode & 0o777 == 0o700
    assert json.loads((output / "cases.json").read_text()) == list(pilot.cases())
    assert pilot.summarize(output)["paired_questions"] == 0
    try:
        pilot.prepare(output)
    except FileExistsError:
        pass
    else:
        raise AssertionError("Existing observations replaced")
    sheet = output / "observations.csv"
    with sheet.open() as stream:
        rows = list(csv.reader(stream))
    assert len(rows) == 21
    assert [r[1] for r in rows[1::2]] == ["formation", "baseline"] * 5

    def put():
        with sheet.open("w", newline="") as out:
            csv.writer(out).writerows(rows)

    # Exercise calculations on a separate disposable file.
    rows[1][8] = "1"
    put()
    assert len(pilot.summarize(output)["alerts"]) == 1
    rows[1][8] = ""
    rows[1][9] = "2026-03-07T15:15:00-08:00"
    put()
    before = datetime.fromisoformat("2026-03-08T16:14:59-07:00")
    exact = datetime.fromisoformat("2026-03-08T16:15:00-07:00")
    incomplete = pilot.summarize(output, now=before)
    assert incomplete["formation"] == {"saved": 1, "observations": 0}
    assert incomplete["paired_questions"] == 0
    assert incomplete["pending"][0]["check_due"] is False
    assert "paid_usd" in incomplete["pending"][0]["missing_fields"]
    assert pilot.summarize(output, now=exact)["pending"][0]["check_due"] is True
    for i, value in [
        (3, "NaN"),
        (6, "6"),
        (9, "2026-03-07T12:00:00"),
        (9, "2027-01-01T00:00:00Z"),
        (10, before.isoformat()),
        (11, "1"),
    ]:
        good = rows[1][i]
        rows[1][i] = value
        put()
        try:
            pilot.summarize(output, now=exact)
        except ValueError:
            pass
        else:
            raise AssertionError("Invalid partial observation accepted")
        rows[1][i] = good
    for r in rows[1:]:
        r[3:] = [
            "2" if r[1] == "formation" else "4",
            "0",
            "1",
            "3",
            "0",
            "0",
            "2020-01-01T10:00:00Z",
            "2020-01-02T10:00:00Z",
            "1",
        ]
    put()
    sample = pilot.summarize(output)
    assert not sample["alerts"] and sample["paired_questions"] == 10
    assert not sample["pending"] and sample["formation"]["saved"] == 10
    assert sample["median_paired_difference_formation_minus_baseline"]["minutes"] == -2
    rows[1][-2] = "2020-01-02T09:59:59Z"
    put()
    try:
        pilot.summarize(output)
    except ValueError:
        pass
    else:
        raise AssertionError("Too early to count as next-day recovery")
    print(
        "Empty worksheet, balanced order, synthetic statistics, incomplete-row alert and 24-hour validation passed."
    )


def observations(root):
    folder = root / "interactive"
    pilot.prepare(folder)
    path = folder / "observations.csv"
    pristine = path.read_bytes()
    initial = ["3.2", "0", "1", "4", "", "0", "2026-03-07T15:15:00-08:00"]
    before = datetime.fromisoformat("2026-03-08T16:14:59-07:00")
    due = datetime.fromisoformat("2026-03-08T16:15:00-07:00")

    def edit(entries, *, now=before, confirm=None):
        replies = iter(entries)

        def reply(prompt):
            if confirm and prompt.startswith("Type save"):
                confirm()
            return next(replies)

        with redirect_stdout(io.StringIO()):
            result = pilot.record(folder, 1, "formation", now=now, ask=reply)
            assert next(replies, None) is None
            return result

    def refused(entries, **kwargs):
        try:
            edit(entries, **kwargs)
        except (ValueError, OSError):
            return
        raise AssertionError("Invalid, linked or stale write succeeded")

    assert not edit(initial + ["cancel"]) and path.read_bytes() == pristine
    refused(["-1"])
    refused(["1", "0", "0", "6"])
    refused(["1", "0", "0", "4", "nan"])
    refused(["1", "0", "0", "4", "0", "0", "2026-03-08T12:00:00"])
    refused(initial + ["save"], confirm=lambda: path.write_bytes(b"external change"))
    assert path.read_bytes() == b"external change"
    path.write_bytes(pristine)
    with patch.object(os, "replace", side_effect=OSError("failure")):
        refused(initial + ["save"])
    assert path.read_bytes() == pristine and len(list(folder.iterdir())) == 3
    assert edit(initial + ["save"])
    assert path.stat().st_mode & 0o777 == 0o600
    partial = pilot.summarize(folder, now=before)
    assert partial["pending"][0]["missing_fields"] == [
        "paid_usd",
        "checked_at",
        "sources_recovered",
    ]
    assert not edit([""]) and not partial["pending"][0]["check_due"]
    refused(["0", before.isoformat()], now=due)
    assert edit(["0", due.isoformat(), "0", "save"], now=due)
    report = pilot.summarize(folder, now=due)
    assert report["formation"]["observations"] == 1
    assert report["formation"]["total_recovered"] == 0
    assert not report["paired_questions"] and not edit([], now=due)
    saved = path.rename(folder / "saved")
    path.symlink_to(saved)
    refused([])
    path.unlink()
    os.link(saved, path)
    refused([])
    print(
        "Owner-only inputs, unknown cost, cancellation, concurrent edits, failed writes, linked files and delayed recovery passed."
    )


def subscription_evidence(root):
    import check_live
    from check_scheduler import counts
    from check_subscription_pair import PAIR

    home = root / "subscription-evidence"
    data = home / "data"
    env = check_live.setup(home, data)
    folder = home / "pilot"
    pilot.prepare(folder)
    local.call(env, op="subscriptions")
    journal = data / "formation/chats.sqlite3"
    original = (folder / "observations.csv").read_bytes()

    def inspect(status, quoted=None):
        report = pilot.inspect_subscription(folder, 1, "Personal")
        expected = {"case": 1, "inputs_match": True, "status": status}
        if quoted is not None:
            expected["valid_citations"] = quoted
        assert report == expected, report

    with patch.dict(os.environ, XDG_DATA_HOME=str(data)):
        pilot.subscription_draft(folder, 1, "Personal")
        inspect("no_matching_record")
        for filename in ("01-question.txt", "01-draft.json"):
            path = folder / filename
            clean = path.read_bytes()
            path.write_bytes(clean.replace(b"After", b"Alter", 1))
            try:
                pilot.inspect_subscription(folder, 1, "Personal")
            except ValueError:
                pass
            else:
                raise AssertionError("Accepted a changed input")
            path.write_bytes(clean)

        cmd = PAIR | {"prompt": pilot.prompt_for(folder, 1)}
        chat = run(env, cmd, "pilot-review-synthetic-01")[-1]
        inspect("ready_for_decision")
        key = chat["id"]
        citations = [{"turn": t["id"], "quote": t["answer"]} for t in chat["turns"]]
        decision = {
            "title": "Fixture only",
            "conclusion": "Private fixture conclusion",
            "dissent": "",
            "revision": 0,
            "citations": citations[:1],
        }
        saved = local.call(env, op="save_decision", id=key, decision=decision)[-1]
        inspect("review_citations", 1)
        decision.update(citations=citations, revision=saved["decision"]["revision"])
        local.call(env, op="save_decision", id=key, decision=decision)
        inspect("decision_with_both_citations", 2)
        first = citations[0]["turn"]

        def mutate(sql, params, status, valid=None):
            with sqlite3.connect(journal) as db:
                copy = sqlite3.connect(":memory:")
                db.backup(copy)
                db.execute(sql, params)
            try:
                inspect(status, valid)
            finally:
                with copy, sqlite3.connect(journal) as dest:
                    copy.backup(dest)
                copy.close()

        mutate(
            "UPDATE turns SET state='interrupted' WHERE id=?",
            (first,),
            "incomplete_answers",
        )
        mutate(
            "UPDATE turns SET state='streaming' WHERE id=?",
            (first,),
            "waiting_or_interrupted",
        )
        mutate(
            "UPDATE evidence SET end_byte=99999 WHERE turn=?",
            (first,),
            "review_citations",
            1,
        )
        mutate(
            "UPDATE turns SET prompt='Different' WHERE id=?",
            (first,),
            "changed_pair_or_additional_turns",
        )
        mutate(
            "UPDATE live_routes SET model='other' WHERE origin='gemini'",
            (),
            "changed_pair_or_additional_turns",
        )
        mutate(
            "UPDATE receipts SET body_hash='other'", (), "different_or_missing_receipt"
        )
        mutate(
            "INSERT INTO receipts SELECT 'second-receipt',body_hash,thread,created FROM receipts",
            (),
            "multiple_attempts",
        )
        inspect("decision_with_both_citations", 2)
        local.call(env, op="delete", id=key)
        inspect("deleted_comparison")
        assert counts(data / "formation") == [0, 1, 1]
        assert original == (folder / "observations.csv").read_bytes()
    print(
        "Private pair, exact receipt, two quote ranges, denial, interruption, duplicate and deletion checks passed."
    )


def exercise(root, server):
    env = profile(root / "sessions")
    server.multi = True
    originals = []
    cases = list(pilot.cases())
    assert len(cases) == 10
    for case in cases:
        n = case["id"]
        paths = [pilot.ROOT / s["path"] for s in case["sources"]]
        assert len(set(paths)) == 2
        a, b = [
            {"path": str(path), "lines": s["lines"]}
            for path, s in zip(paths, case["sources"], strict=True)
        ]
        question = case["question"]
        models = [local.MODEL, local.SECOND][:: 1 if n % 2 else -1]
        selection = {
            "project": 1,
            "id": None,
            "model": models[0],
            "second": models[1],
            "prompt": question,
            **a,
            "additional": [b],
        }
        snapshot = local.call(env, op="source", selection=selection)[-1]["snapshot"]
        prompt = question
        for j, (path, span) in enumerate(zip(paths, case["sources"], strict=True), 1):
            start, end = span["lines"]
            prompt += f"\n\nSelected text {j}\n" + "".join(
                path.read_text().splitlines(keepends=True)[start - 1 : end]
            )
        assert snapshot["prompt"] == prompt
        assert all(
            snapshot[k]["messages"] == [{"role": "user", "content": prompt}]
            for k in ["payload", "second_payload"]
        )
        command = {"op": "source", "selection": selection, "proof": snapshot["proof"]}
        key = f"rehearsal-case-{n:03}"
        record = run(env, command, key)[-1]
        assert len(record["files"]) == 2
        assert all(t["state"] == "complete" for t in record["turns"])
        sources = {}
        for t in record["turns"]:
            out = root / f"original-{t['id']}"
            out.write_bytes(t["answer"].encode())
            sources[t["id"]] = out
        proposal = {
            "title": f"Synthetic rehearsal {n}",
            "conclusion": "No human decision. Fixture only.",
            "dissent": "Inspect actual source material before deciding.",
            "revision": 0,
            "citations": [
                {"turn": t["id"], "quote": t["answer"].split()[0]}
                for t in record["turns"]
            ],
        }
        decision = local.call(
            env, op="save_decision", id=record["id"], decision=proposal
        )[-1]["decision"]
        for f in ["json", "markdown"]:
            options = {
                "project": 1,
                "id": record["id"],
                "format": f,
                "questions": True,
                "revision": decision["revision"],
            }
            p = local.call(env, op="preview_report", options=options)[-1]["preview"]
            exported = Path(
                local.call(
                    env, op="save_report", ticket=p["ticket"], filename=f"trial-{n}"
                )[0]["path"]
            )
            assert exported.read_bytes() == p["text"].encode()
            assert str(pilot.ROOT) not in p["text"] and str(root) not in p["text"]
            if f == "json":
                assert all(
                    item["question"] == question
                    for item in json.loads(p["text"])["attempts"]
                )
                assert verify(exported, paths, sources, p["sha256"])[
                    "all_referenced_originals_supplied"
                ]
        originals.append((record, command, key, decision))

    seen = len(server.seen)
    assert len([1 for u, _ in server.seen if u == "/api/chat"]) == 20
    backup = root / "pilot.sqlite3"
    archive(env, "--backup", backup)
    restored = profile(root / "restored")
    archive(restored, "--restore", backup)
    report = local.call(restored, op="scores", project=1)[-1]["report"]
    assert len(report["rows"]) == 2
    for row in report["rows"]:
        assert row["cited"] == row["completion"]["total"] == 10
        assert (
            row["useful"]["total"] == row["arithmetic"]["total"] == row["retries"] == 0
        )
    for previous, cmd, key, decision in originals:
        assert run(restored, cmd, key)[-1]["event"] == "receipt"
        history = local.call(restored, op="history", id=previous["id"])[-1]
        assert history["decision"] == decision and history["turns"] == previous["turns"]
        assert {s["sha256"] for s in history["files"]} == {
            s["sha256"] for s in previous["files"]
        }
    assert len(server.seen) == seen
    with sqlite3.connect(root / "restored/formation/chats.sqlite3") as db:
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
    print(
        "10 synthetic paired reviews, 20 source selections, 20 answer excerpts, 20 reviewed exports, restore, replay and zero implicit ratings passed. No human utility or next-day claim."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        worksheet(Path(tmp))
        observations(Path(tmp))
        drafts(Path(tmp))
        subscription_evidence(Path(tmp))
        server = local.fixture()
        try:
            exercise(Path(tmp), server)
        finally:
            server.shutdown()
            server.server_close()
