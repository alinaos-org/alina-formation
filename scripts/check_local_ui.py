"""Restart the native desktop on private displays, using only a synthetic server and profile."""

import json
import os
import sqlite3
import tempfile
from contextlib import contextmanager
from pathlib import Path
from time import sleep
from unittest.mock import patch

import check_blind
import check_consensus
import check_live
import check_native
import check_synthesis
from accessible import display, matches, plain
from bench import ROOT, example, host_env, process
from check_local import fixture
from check_native import Walkthrough
from check_subscriptions import SESSION, install

OUT = ROOT / "target/local-check"


def project_ready(probe, store):
    """Local chats are open and offer a project that the database holds."""
    if not store.exists():
        return False
    try:
        with sqlite3.connect(f"file:{store}?mode=ro", uri=True) as db:
            projects = [name for (name,) in db.execute("SELECT name FROM projects")]
    except sqlite3.OperationalError:
        return False  # The first migration is still running.
    tree = probe.elements()
    return bool(matches(tree, "Live compare", "button")) and any(
        matches(tree, name, "button") for name in projects
    )


@contextmanager
def desktop(home, log):
    with display(log) as env:
        env = host_env(env, "gpui", home / "profile")
        env["HOME"] = str(home)
        with process(["formation-test-pointer"], env, log) as pointer:
            sleep(0.2)
            assert pointer.poll() is None
            with process(example(), env, log) as proc:
                probe = Walkthrough(env, "gpui", proc)
                probe.ready()
                probe.shortcut("4")
                # The first migration can outlast a fixed delay, especially
                # under load. Wait for an actual project name in the header.
                probe.until(
                    lambda: project_ready(probe, home / "profile/DATA/formation/chats.sqlite3"),
                    "active local project",
                    12,
                )
                sleep(0.15)
                yield probe


def states(path):
    if not path.exists():
        return []
    with sqlite3.connect(path) as db:
        return [s for (s,) in db.execute("SELECT state FROM turns ORDER BY id")]


def exercise(home, log, server):
    path = home / "profile/DATA/formation/chats.sqlite3"
    with desktop(home, log) as probe:
        assert not server.seen
        probe.shortcut("r")
        sleep(0.35)
        probe.capture("models")
        probe.tap("example:latest")
        probe.capture("new")
        probe.type_text("A synthetic question")
        probe.press("Return")
        probe.until(lambda: states(path) == ["complete"], "first saved reply")
        sleep(0.25)
        probe.capture("response")
        assert states(path) == ["complete"], states(path)
    before = len(server.seen)
    with desktop(home, log) as probe:
        probe.capture("restored")
        probe.tap("A synthetic question, example:latest, chat 1")
        probe.capture("opened")
        assert len(server.seen) == before
        server.kind = "hold"
        probe.type_text("A synthetic follow up")
        probe.press("Return")
        probe.until(lambda: states(path) == ["complete", "streaming"], "follow-up")
        sleep(0.25)
        probe.capture("stream")
        assert states(path) == ["complete", "streaming"]
        probe.press("Escape")
        sleep(0.3)
        probe.capture("stop")
        server.release.set()
        probe.shortcut("n")
        sleep(0.35)
        probe.capture("saved")
        assert states(path) == ["complete", "interrupted"]
        probe.tap("A synthetic question, example:latest, chat 1")
        sleep(0.25)
        probe.capture("reopened")
        probe.tap("Delete chat")
        probe.capture("confirm")
        probe.tap("Delete permanently")
        sleep(0.4)
        probe.capture("deleted")
        assert states(path) == []
    print("Local desktop send, restart, reopen, interruption and deletion passed.")


def compare(home, log, server):
    path = home / "profile/DATA/formation/chats.sqlite3"
    server.kind = "normal"
    server.multi = True
    with desktop(home, log) as probe:
        probe.tap("New project")
        probe.type_text("Field notes")
        probe.press("Return")
        sleep(0.45)
        probe.tap("Compare two")
        sleep(0.55)
        probe.tap("example:latest")
        probe.tap("other:latest")
        probe.type_text("A synthetic comparison")
        probe.press("Return")
        probe.until(lambda: states(path) == ["complete"] * 2, "comparison")
        sleep(0.35)
        probe.capture("dual")
        probe.tap("B only")
        probe.type_text("Private follow up")
        probe.press("Return")
        probe.until(lambda: states(path) == ["complete"] * 3, "private follow up")
        with sqlite3.connect(path) as db:
            assert db.execute("SELECT lane FROM turns ORDER BY id").fetchall() == [
                (0,),
                (1,),
                (1,),
            ]
    before = len(server.seen)
    with desktop(home, log) as probe:
        probe.shortcut("k")
        probe.type_text("OTHER world")
        probe.press("Return")
        sleep(0.5)
        probe.capture("found")
        probe.tap("A synthetic comparison, example:latest")
        sleep(0.35)
        probe.capture("open-pair")
        assert len(server.seen) == before
        probe.tap("Edit & branch", nth=1)
        probe.capture("edit")
        probe.shortcut("a")
        probe.type_text("A revised question")
        probe.press("Return")
        probe.until(
            lambda: states(path) == ["complete"] * 4, "edited branch", timeout=20
        )
        sleep(0.3)
        probe.capture("edited")
        with sqlite3.connect(path) as db:
            assert db.execute("SELECT prompt FROM turns ORDER BY id").fetchall() == [
                ("A synthetic comparison",),
                ("A synthetic comparison",),
                ("Private follow up",),
                ("A revised question",),
            ]
            original, branch = db.execute(
                "SELECT id,parent,model FROM threads ORDER BY id"
            ).fetchall()
            assert branch[1] == original[0] and branch[2] == "other:latest"
        probe.tap("Branch here")
        sleep(0.5)
        probe.capture("fork")
        assert states(path) == ["complete"] * 5
        assert (
            len([body for path, body in server.seen[before:] if path == "/api/chat"])
            == 1
        )
        # Follow both parent links back to the original comparison.
        probe.tap("Open original")
        sleep(0.45)
        probe.tap("Open original")
        sleep(0.45)
        server.release.clear()
        server.kind = "hold_second"
        probe.type_text("A cancellable pair")
        probe.press("Return")
        probe.until(
            lambda: states(path) == ["complete"] * 6 + ["streaming"],
            "second response pending",
        )
        sleep(0.35)
        probe.capture("stop-lane")
        probe.tap("Stop B")
        probe.until(
            lambda: states(path) == ["complete"] * 6 + ["interrupted"],
            "stop second model",
        )
        server.release.set()
        sleep(0.35)
        probe.capture("stopped-lane")
    print(
        "Project, restart, two models, private follow-up, search, editing, offline fork and independent stop passed."
    )


def decisions(home, log, server):
    server.multi = True
    server.kind = "normal"
    home.mkdir()
    path = home / "profile/DATA/formation/chats.sqlite3"
    with desktop(home, log) as p:
        p.tap("Compare two")
        sleep(0.55)
        p.tap("example:latest")
        p.tap("other:latest")
        p.type_text("A synthetic question")
        p.press("Return")
        p.until(lambda: states(path) == ["complete"] * 2, "both answers")
        sleep(0.4)
        p.capture("citable")
        p.tap("Use in decision")
        p.tap("Use in decision")
        p.shortcut("d")
        p.capture("editing-decision")
        p.type_text("Choose the first approach.")
        p.tap("Decision title")
        p.shortcut("a")
        p.type_text("Selected option")
        p.tap("What remains disputed?")
        p.type_text("The alternative is faster.")
        p.tap("Exact excerpt")
        assert "focused" in p.find("Exact excerpt").states, "first excerpt must be focused"
        p.shortcut("a")
        p.type_text("Hello")
        p.shortcut("s")
        sleep(0.5)
        p.capture("saved-decision")
        with sqlite3.connect(path) as db:
            assert db.execute("SELECT count(*) FROM evidence").fetchone() == (2,)
    before = len(server.seen)
    with desktop(home, log) as p:
        p.shortcut("h")
        sleep(0.5)
        p.capture("decision-index")
        p.tap("Selected option, chat 1")
        sleep(0.4)
        p.capture("read-review")
        p.tap("Export JSON")
        sleep(0.4)
        (exported,) = (home / "Downloads").glob("formation-review*.json")
        data = json.loads(exported.read_text())
        assert data["title"] == "Selected option"
        assert data["dissent"] == "The alternative is faster."
        assert [c["quote"] for c in data["evidence"]] == ["Hello", "Other world"]
        p.press("Escape")
        sleep(0.4)
        p.tap("Compare externally")
        p.capture("external")
        p.tap("Claude · paste")
        p.tap("Model shown in the provider client")
        p.type_text("Fixture")
        p.tap("Paste the final answer here")
        p.type_text("Manual example")
        p.tap("Create comparison")
        p.until(lambda: states(path) == ["complete"] * 4, "imported comparison")
        sleep(0.4)
        p.capture("imported")
        with sqlite3.connect(path) as db:
            assert db.execute(
                "SELECT imported FROM threads ORDER BY id DESC LIMIT 1"
            ).fetchone() == ("claude",)
            assert db.execute(
                "SELECT answer FROM turns ORDER BY id DESC LIMIT 1"
            ).fetchone() == ("Manual example",)
        assert before == len(server.seen)
    print(
        "Citations, dissent, restart, JSON export and external answer comparison passed."
    )


def claude_code(home, log, server):
    path = home / "profile/DATA/formation/chats.sqlite3"
    server.multi = True
    with desktop(home, log) as p:
        install(
            dict(os.environ, XDG_DATA_HOME=str(path.parent.parent)),
            "A synthetic question",
        )
        p.tap("Compare two")
        sleep(0.55)
        p.tap("example:latest")
        p.tap("other:latest")
        p.type_text("A synthetic question")
        p.press("Return")
        p.until(lambda: states(path) == ["complete"] * 2, "both answers")
        sleep(0.4)
        before = len(server.seen)
        p.tap("Compare externally")
        p.tap("Claude Code · read session")
        p.capture("claude-import")
        p.tap("Session UUID printed after exit")
        p.type_text(SESSION)
        p.tap("Create comparison")
        p.until(lambda: states(path) == ["complete"] * 4, "Claude Code import")
        sleep(0.4)
        p.capture("claude-mixed")
        with sqlite3.connect(path) as db:
            assert db.execute(
                "SELECT imported,claude_session FROM threads ORDER BY id DESC LIMIT 1"
            ).fetchone() == ("claude", 1)
        assert len(server.seen) == before
    print("Claude Code session import and no local redispatch passed.")


def three_way(home, log, server):
    import check_local as local
    from check_decisions import FIXTURE

    data = home / "profile/DATA"
    data.mkdir(parents=True)
    path = data / "formation/chats.sqlite3"
    env = dict(
        os.environ,
        HOME=str(home),
        XDG_DATA_HOME=str(data),
        PATH=f"{home}:{os.environ['PATH']}",
    )
    install(env, "Question")
    cli = home / "codex"
    cli.write_text(FIXTURE)
    cli.chmod(0o700)
    chat = local.call(env, op="send", project=1, model=local.MODEL, prompt="Question")[
        -1
    ]
    for source in [
        {"provider": "codex", "thread_id": SESSION},
        {"provider": "claude_code", "session_id": SESSION},
    ]:
        local.call(
            env,
            op="import_answer",
            id=chat["id"],
            turn=chat["turns"][0]["id"],
            source=source,
        )
    before = len(server.seen)
    with desktop(home, log) as p:
        p.shortcut("j")
        sleep(0.4)
        p.capture("three-selection")
        p.tap("Choose provider & answer")
        p.capture("three-filter")
        p.tap("Codex · 1")
        p.capture("three-swap")
        p.tap("Swap with B")
        p.tap("Save comparison")
        p.until(lambda: states(path) == ["complete"] * 8, "saved three answers")
        sleep(0.35)
        p.capture("three-saved")
        p.shortcut("d")
        p.type_text("Keep the three alternatives")
        p.shortcut("s")
        sleep(0.45)
        p.capture("three-decision")
        with sqlite3.connect(path) as db:
            assert [
                r[0]
                for r in db.execute(
                    "SELECT origin FROM comparison_sources ORDER BY position"
                )
            ] == ["codex", "ollama", "claude_code"]
            assert db.execute("SELECT count(*) FROM evidence").fetchone() == (3,)
    with desktop(home, log) as p:
        p.tap("Compare · Question")
        sleep(0.4)
        p.shortcut("d")
        p.shortcut("a")
        p.type_text("Revised after restart")
        p.shortcut("s")
        sleep(0.4)
        with sqlite3.connect(path) as db:
            assert db.execute("SELECT conclusion FROM decisions").fetchall() == [
                ("Revised after restart",)
            ]
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "820x680")
        sleep(0.3)
        p.capture("three-narrow")
    assert before == len(server.seen)
    print("Three-way selection, provider swap, one cited decision and restart passed.")


def synthesis(home, log, server):
    env, path, h = check_synthesis.setup(home)
    before = len(server.seen)

    def counts():
        return [
            len((path.parent / n / "requests").read_text().splitlines())
            for n in check_synthesis.PROVIDERS
        ]

    def history():
        return check_synthesis.call(env, op="history", id=h["id"])[-1]

    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.tap("Live · Should we release the offline editor on Friday?")
        sleep(0.45)
        p.shortcut("g")
        sleep(0.3)
        p.tap("Select reviewer")
        sleep(0.25)
        p.tap("Check usage")
        sleep(0.55)
        p.tap("Confirm included usage")
        sleep(0.3)
        p.capture("synthesis-picker")
        assert counts() == [1, 1, 1]
        p.tap("Send four answers")
        sleep(1)
        p.capture("synthesis-proposal")
        saved = history()
        assert saved["synthesis"]["proposal"] == check_synthesis.PROPOSAL
        assert not saved["decision"] and counts() == [2, 1, 1]
    with desktop(home, log) as p:
        p.tap("Live · Should we release the offline editor on Friday?")
        sleep(0.45)
        p.shortcut("g")
        sleep(0.3)
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "570x940")
        sleep(0.35)
        p.capture("synthesis-narrow")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.35)
        p.tap("Review for approval")
        sleep(0.4)
        p.shortcut("a")
        p.type_text("Approve a limited pilot on Monday.")
        p.shortcut("s")
        sleep(0.3)
        assert history()["decision"] is None
        p.tap("Approve decision")
        sleep(0.5)
        p.capture("synthesis-approved")
        approved = history()
        assert (
            "synthesis" not in approved
            and approved["decision"]["reviewer"] == h["turns"][1]["id"]
        )
        assert (
            approved["decision"]["conclusion"] == "Approve a limited pilot on Monday."
        )
        assert (
            approved["turns"] == h["turns"]
            and len(approved["decision"]["citations"]) == 4
        )
    assert len(server.seen) == before and counts() == [2, 1, 1]
    print(
        "Reviewer selection, plan check, proposal, restart, editing and explicit approval passed."
    )


def blind_review(home, log, server):
    env, path, h = check_blind.setup(home)
    before = len(server.seen)

    def counts():
        return [
            len((path.parent / name / "requests").read_text().splitlines())
            for name in check_synthesis.PROVIDERS
        ]

    def history():
        return check_blind.call(env, op="history", id=h["id"])[-1]

    def ready():
        with sqlite3.connect(path) as db:
            return db.execute(
                "SELECT count(*) FROM syntheses WHERE proposal IS NOT NULL"
            ).fetchone() == (1,)

    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.tap("Live · Should we release the offline editor on Friday?")
        sleep(0.5)
        p.tap("Blind review")
        sleep(0.3)
        p.tap("Set combiner")
        p.tap("Check usage")
        # Usage checks are asynchronous. The confirmation and then the Send
        # button mark two distinct states. Wait for both and never repeat a
        # consent or send click.
        p.until(
            lambda: p.shows("Confirm included usage and extras off for all"),
            "blind review usage confirmation",
        )

        def send_enabled():
            send = p.find("Send 4 requests", role="button")
            return send and "enabled" in send.states

        assert not send_enabled()
        p.tap("Confirm included usage and extras off for all")
        p.until(send_enabled, "enabled blind review Send after confirmation")
        p.capture("blind-ready")
        assert counts() == [1, 1, 1]
        p.tap("Send 4 requests")
        p.until(ready, "combined proposal")
        sleep(0.45)
        p.capture("blind-proposal")
        saved = history()
        assert (
            saved["decision"] is None
            and saved["synthesis"]["blind"]["combined"]["insufficient"]
            and saved["synthesis"]["blind"]["combined"]["action"] == "withhold"
        )
        assert counts() == [2, 3, 2]
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "570x940")
        sleep(0.35)
        p.capture("blind-narrow")
    with desktop(home, log) as p:
        p.tap("Live · Should we release the offline editor on Friday?")
        sleep(0.45)
        p.shortcut("g")
        sleep(0.35)
        p.tap("Review for approval")
        sleep(0.4)
        p.shortcut("s")
        sleep(0.3)
        assert history()["decision"] is None
        p.tap("Approve decision")
        sleep(0.55)
        p.capture("blind-approved")
        decision = history()["decision"]
        assert decision["blind"] == saved["synthesis"]["blind"]
        assert decision["conclusion"].startswith(
            "Withhold judgment · Insufficient evidence"
        )
        assert "What to verify first" in decision["conclusion"]
        assert (
            decision["reviewer"] == h["turns"][2]["id"]
            and len(decision["citations"]) == 4
        )
    assert counts() == [2, 3, 2] and before == len(server.seen)
    # Reopen the other two outcomes with an existing decision. Merely
    # viewing a fresh proposal must never replace the approved hold.
    for scenario, action in [("claude", "clarify"), ("antigravity", "proceed")]:
        (path.parent / "claude/scenario").write_text(scenario)
        pending = check_blind.call(env, **check_blind.command(h))[-1]["synthesis"]
        assert pending["blind"]["combined"]["action"] == action
        with desktop(home, log) as p:
            p.tap("Live · Should we release the offline editor on Friday?")
            sleep(0.45)
            p.shortcut("g")
            sleep(0.35)
            p.capture("blind-" + action)
        assert history()["decision"] == decision
        check_blind.call(
            env, op="discard_synthesis", id=h["id"], project=1, synthesis=pending["id"]
        )
    assert counts() == [4, 7, 4] and before == len(server.seen)
    # A checkable contradiction can block a choice even with both gap flags off.
    home = home / "facts"
    env, path, h = check_blind.setup(home)
    with sqlite3.connect(path) as db:
        db.executemany(
            "UPDATE turns SET answer=? WHERE id=?",
            [
                (
                    "Ship Friday because all support shifts are covered.",
                    h["turns"][0]["id"],
                ),
                ("One Friday support shift is unfilled.", h["turns"][3]["id"]),
            ],
        )
    before = len(server.seen)
    pending = check_blind.call(env, **check_blind.command(h))[-1]["synthesis"]
    combined = pending["blind"]["combined"]
    assert combined["conflict"] == {"factual": "unresolved", "priorities": "none"}
    assert combined["action"] == "withhold" and not combined["insufficient"]
    assert not combined["outdated"]
    with desktop(home, log) as p:
        p.tap("Live · Should we release the offline editor on Friday?")
        sleep(0.45)
        p.shortcut("g")
        sleep(0.35)
        p.capture("blind-facts")
    assert history()["decision"] is None and len(server.seen) == before
    print(
        "Blind review, explicit dispatch, narrow layout, restart and approval passed."
    )


def resolution(home, log, server):
    env, path, h = check_blind.setup(home)
    (path.parent / "claude/scenario").write_text("claude")
    original = check_blind.call(env, **check_blind.command(h))[-1]["synthesis"]
    before = len(server.seen)

    def counts():
        return [
            len((path.parent / name / "requests").read_text().splitlines())
            for name in check_synthesis.PROVIDERS
        ]

    def history():
        return check_blind.call(env, op="history", id=h["id"])[-1]

    def updated():
        with sqlite3.connect(path) as db:
            return (
                db.execute("SELECT id FROM syntheses").fetchone()[0] != original["id"]
            )

    reply = "Wait for Monday. Support coverage matters more than speed"
    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.tap("Live · Should we release the offline editor on Friday?")
        sleep(0.45)
        p.shortcut("g")
        sleep(0.35)
        p.tap("Answer question")
        p.type_text(reply)
        p.tap("Check usage")
        sleep(0.6)
        p.tap("Confirm included usage and extras off")
        p.until(lambda: p.shows("Send 1 request"), "Send after confirmation")
        send = p.point(p.find("Send 1 request"))
        p.tap("Your answer or verification result")
        p.press("End")
        p.type_text(".")
        assert not p.shows("Send 1 request")
        p.click(*send)  # An edit takes the approval away.
        assert history()["synthesis"] == original and counts() == [2, 3, 2]
        p.tap("Confirm included usage and extras off")
        p.capture("blind-reply")
        p.tap("Send 1 request")
        p.until(updated, "new proposal id")
        sleep(0.85)
        p.capture("blind-updated")
        result = history()
        assert result["decision"] is None and counts() == [2, 4, 2]
        panel = result["synthesis"]["blind"]
        assert panel["combined"] == original["blind"]["combined"]
        assert panel["resolutions"][0]["reply"]["answer"] == reply + "."
        assert panel["resolutions"][0]["report"]["action"] == "proceed"
    with desktop(home, log) as p:
        p.tap("Live · Should we release the offline editor on Friday?")
        sleep(0.45)
        p.shortcut("g")
        sleep(0.35)
        p.tap("Review for approval")
        sleep(0.35)
        p.tap("Approve decision")
        sleep(0.6)
        p.capture("blind-history")
        decision = history()["decision"]
        assert decision["blind"] == panel
        assert decision["conclusion"].startswith(
            "Proceed\nSchedule the pilot for Monday"
        )
        assert "[A] still favors Friday" in decision["dissent"]
    assert counts() == [2, 4, 2] and len(server.seen) == before
    print("Reply edits, confirmation, update, preserved dissent and approval passed.")


def consensus(home, log, server):
    env, _path, h = check_consensus.setup(home)
    notes = check_consensus.sample(h)
    check_consensus.call(
        env, op="save_deliberation", id=h["id"], project=1, notes=notes
    )
    before = len(server.seen)
    with desktop(home, log) as p:
        p.tap("Live · Should we release the offline editor on Friday?")
        sleep(0.45)
        p.tap("Remove Gemini answer from decision")  # Remove the fourth citation before reviewing.
        p.tap("Consensus & disagreement")
        sleep(0.35)
        p.capture("consensus")
        p.tap("Review", nth=1)
        sleep(0.35)
        p.capture("consensus-point")
        p.tap("Mark checked")  # Mark the verification step complete.
        sleep(0.2)
        p.shortcut("s")
        sleep(0.55)
        notes = check_consensus.call(env, op="history", id=h["id"])[-1]["deliberation"]
        assert notes["points"][1]["resolved"]
        p.tap("Include Gemini answer in decision")  # Re-include the fourth citation.
        p.shortcut("d")
        p.type_text("Release on Monday.")
        for _ in range(3):  # Disagreement, decision details, attach saved notes.
            p.press("Tab")
        sleep(0.25)
        p.capture("consensus-attach-focus")
        p.press("Return")
        sleep(0.25)
        p.capture("consensus-attachment")
        p.shortcut("s")
        sleep(0.55)
        p.capture("consensus-saved")
        saved = check_consensus.call(env, op="history", id=h["id"])[-1]["decision"]
        assert saved and saved["deliberation"] == notes and len(saved["citations"]) == 4
    with desktop(home, log) as p:
        p.tap("Live · Should we release the offline editor on Friday?")
        sleep(0.45)
        p.shortcut("i")
        sleep(0.3)
        p.tap("pilot")  # Shared word "pilot".
        sleep(0.25)
        p.type_text("Try a pilot.")
        p.shortcut("s")
        sleep(0.55)
        reopened = check_consensus.call(env, op="history", id=h["id"])[-1]
        assert reopened["decision"] == saved
        points = reopened["deliberation"]["points"]
        assert len(points) == 4 and points[-1]["claim"] == "Try a pilot."
        assert [x["stance"] for x in points[-1]["positions"]] == ["context"] * 3
        p.shortcut("i")
        sleep(0.3)
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "570x940")
        sleep(0.35)
        p.capture("consensus-narrow")
    assert len(server.seen) == before
    print(
        "Consensus, disagreement, citation selection, verification, snapshot and restart passed."
    )


def live_controls(p):
    """How to confirm included usage, and the Ask button once it can be pressed."""

    def confirm():
        p.tap("Confirm included usage and paid extras off")

    def ready():
        return any(
            e.role == "button" and "enabled" in e.states and plain(e.name).startswith("ask ")
            for e in p.elements()
        )

    assert p.shows("Confirm included usage and paid extras off") and not ready()
    return confirm, ready


def live_comparison(home, log, server):
    data = home / "profile/DATA"
    env = check_live.setup(home, data)
    db = data / "formation/chats.sqlite3"
    for provider in ["codex", "claude", "antigravity"]:
        (data / "formation" / provider / "slow").touch()
    before = len(server.seen)
    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.shortcut("l")
        sleep(0.45)
        p.type_text(check_live.PROMPT)
        p.tap("Check usage")
        sleep(0.65)
        assert not list((data / "formation").glob("*/requests"))
        confirm, ready = live_controls(p)
        confirm()
        p.until(ready, "enabled Ask after manual confirmation")
        p.capture("live-ready")
        assert not [v for v in server.seen[before:] if v[0] == "/api/chat"]
        p.tap("Ask 4 models")
        p.until(lambda: len(states(db)) == 4, "live comparison started")
        sleep(0.7)
        p.capture("live-stream")
        # A quiet client must still advance its clock without a new delta.
        region = p.region("Column B. Codex")
        before_tick = p.pixels(region)
        sleep(0.45)
        assert p.pixels(region) != before_tick
        p.until(lambda: states(db) == ["complete"] * 4, "four completed answers")
        sleep(0.4)
        p.capture("live-complete")
        p.tap("Retry Gemini only")
        p.capture("live-retry-confirm")
        p.tap("Cancel retry for Gemini")
        assert len(states(db)) == 4
        p.tap("Retry Gemini only")
        (data / "formation/antigravity/revise").touch()
        p.tap("Confirm included usage and paid extras off. Retry Gemini only")
        p.until(lambda: states(db) == ["complete"] * 8, "single Gemini retry")
        sleep(0.4)
        p.capture("live-retried")
        p.tap("Retry history for Gemini")
        sleep(0.45)
        p.capture("live-history")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "760x920")
        sleep(0.4)
        p.capture("live-history-small")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.4)
        p.press("Escape")
        sleep(0.25)
        for name, count in [("codex", 1), ("claude", 1), ("antigravity", 2)]:
            assert (
                len((data / "formation" / name / "requests").read_text().splitlines())
                == count
            )
        assert sum(path == "/api/chat" for path, _ in server.seen[before:]) == 1
        p.shortcut("d")
        p.type_text("Keep all four.")
        p.shortcut("s")
        sleep(0.4)
        with sqlite3.connect(db) as conn:
            assert conn.execute("select count(*) from evidence").fetchone() == (4,)
            assert conn.execute(
                "select count(distinct prompt) from turns"
            ).fetchone() == (1,)
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1000x820")
        sleep(0.4)
        p.capture("live-medium")
    print("One question, four streaming columns and one saved decision passed.")


def limits(home, log, server):
    path = home / "profile/DATA/formation/chats.sqlite3"
    before = len(server.seen)
    with desktop(home, log) as probe:
        probe.tap("Limits")
        sleep(0.4)
        for field, value in enumerate(["1", "3", "6"]):
            probe.tap("USD", nth=field)
            probe.shortcut("a")
            probe.type_text(value)
        probe.shortcut("s")
        sleep(0.4)
        with sqlite3.connect(path) as db:
            assert db.execute(
                "SELECT revision,daily FROM spending_policy"
            ).fetchone() == (1, 6000000)
            assert db.execute(
                "SELECT comparison,daily FROM project_limits"
            ).fetchone() == (1000000, 3000000)
    with desktop(home, log) as probe:
        probe.tap("Limits")
        sleep(0.4)
        for field, value in [(3, "0.65"), (4, "0.40"), (4, "0.35")]:
            probe.tap("USD", nth=field)
            probe.shortcut("a")
            probe.type_text(value)
            if field == 4:
                probe.tap("Test saved limits")
                sleep(0.45)
                probe.capture("limits-over" if value == "0.40" else "limits-at-cap")
        with sqlite3.connect(path) as db:
            assert db.execute("SELECT count(*) FROM reservations").fetchone() == (0,)
        assert before == len(server.seen)
    print("Limits saved, reopened and tested without local dispatch or residual holds.")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as folder, (OUT / "run.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(folder), log, server)
            compare(Path(folder), log, server)
            decisions(Path(folder) / "decisions", log, server)
            limits(Path(folder) / "limits", log, server)
            claude_code(Path(folder) / "claude", log, server)
            three_way(Path(folder) / "triple", log, server)
            live_comparison(Path(folder) / "live", log, server)
            consensus(Path(folder) / "consensus", log, server)
            synthesis(Path(folder) / "synthesis", log, server)
            blind_review(Path(folder) / "blind", log, server)
            resolution(Path(folder) / "resolution", log, server)
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
