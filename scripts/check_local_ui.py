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
from bench import HOSTS, ROOT, display, host_env, process
from check_local import fixture
from check_native import Walkthrough
from check_subscriptions import SESSION, install

OUT = ROOT / "target/local-check"


def project_ready(probe):
    # Subpixel rasterization may leave even the brightest stroke just shy of
    # solid mint. Inspect aligned RGB triples, not substrings crossing pixels.
    data = probe.pixels("374,18 243x25")
    return any(
        abs(r - 128) <= 5 and abs(g - 224) <= 5 and abs(b - 199) <= 5
        for r, g, b in zip(data[::3], data[1::3], data[2::3], strict=True)
    )


@contextmanager
def desktop(home, log):
    with display(log) as env:
        env = host_env(env, "gpui", home / "profile")
        env["HOME"] = str(home)
        with process(["formation-test-pointer"], env, log) as pointer:
            sleep(0.2)
            assert pointer.poll() is None
            with process(HOSTS["gpui"], env, log) as proc:
                probe = Walkthrough(env, "gpui", proc)
                probe.ready()
                probe.shortcut("4")
                # The first migration can outlast a fixed delay, especially
                # under load. Wait for an actual project name in the header.
                probe.until(
                    lambda: project_ready(probe),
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
        probe.click(510, 322)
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
        probe.click(510, 414)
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
        probe.click(510, 414)
        sleep(0.25)
        probe.capture("reopened")
        probe.click(1360, 90)
        probe.capture("confirm")
        probe.click(1265, 90)
        sleep(0.4)
        probe.capture("deleted")
        assert states(path) == []
    print("Local desktop send, restart, reopen, interruption and deletion passed.")


def compare(home, log, server):
    path = home / "profile/DATA/formation/chats.sqlite3"
    server.kind = "normal"
    server.multi = True
    with desktop(home, log) as probe:
        probe.click(1190, 95)
        probe.type_text("Field notes")
        probe.press("Return")
        sleep(0.45)
        probe.click(590, 235)
        sleep(0.55)
        probe.click(485, 322)
        probe.click(485, 378)
        probe.type_text("A synthetic comparison")
        probe.press("Return")
        probe.until(lambda: states(path) == ["complete"] * 2, "comparison")
        sleep(0.35)
        probe.capture("dual")
        probe.click(550, 914)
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
        probe.click(510, 315)
        sleep(0.35)
        probe.capture("open-pair")
        assert len(server.seen) == before
        probe.click(1335, 230)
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
        probe.click(550, 378)
        sleep(0.5)
        probe.capture("fork")
        assert states(path) == ["complete"] * 5
        assert (
            len([body for path, body in server.seen[before:] if path == "/api/chat"])
            == 1
        )
        # Follow both parent links back to the original comparison.
        probe.click(1075, 92)
        sleep(0.45)
        probe.click(1075, 92)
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
        probe.click(1302, 925)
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
        p.click(590, 235)
        sleep(0.55)
        p.click(485, 322)
        p.click(485, 378)
        p.type_text("A synthetic question")
        p.press("Return")
        p.until(lambda: states(path) == ["complete"] * 2, "both answers")
        sleep(0.4)
        p.capture("citable")
        p.click(517, 403)
        p.click(1085, 403)
        p.shortcut("d")
        p.capture("editing-decision")
        p.type_text("Choose the first approach.")
        p.click(520, 210)
        p.shortcut("a")
        p.type_text("Selected option")
        p.click(520, 450)
        p.type_text("The alternative is faster.")
        p.click(520, 730)
        assert bytes.fromhex("80e0c7") in p.pixels("422,714 6x50"), (
            "first excerpt must be focused"
        )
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
        p.click(490, 211)
        sleep(0.4)
        p.capture("read-review")
        p.click(1250, 92)
        sleep(0.4)
        (exported,) = (home / "Downloads").glob("formation-review*.json")
        data = json.loads(exported.read_text())
        assert data["title"] == "Selected option"
        assert data["dissent"] == "The alternative is faster."
        assert [c["quote"] for c in data["evidence"]] == ["Hello", "Other world"]
        p.press("Escape")
        sleep(0.4)
        p.click(650, 405)
        p.capture("external")
        p.click(590, 345)
        p.click(500, 461)
        p.type_text("Fixture")
        p.click(500, 560)
        p.type_text("Manual example")
        p.click(1355, 90)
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
        p.click(590, 235)
        sleep(0.55)
        p.click(485, 322)
        p.click(485, 378)
        p.type_text("A synthetic question")
        p.press("Return")
        p.until(lambda: states(path) == ["complete"] * 2, "both answers")
        sleep(0.4)
        before = len(server.seen)
        p.click(650, 405)
        p.click(965, 347)
        p.capture("claude-import")
        p.click(520, 519)
        p.type_text(SESSION)
        p.click(1355, 90)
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
        p.click(390, 417)
        p.capture("three-filter")
        p.click(390, 210)
        p.capture("three-swap")
        p.click(1350, 290)
        p.click(1350, 484)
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
        p.click(105, 515)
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
        p.click(103, 515)
        sleep(0.45)
        p.shortcut("g")
        sleep(0.3)
        p.click(340, 360)
        sleep(0.25)
        p.click(320, 525)
        sleep(0.55)
        p.click(540, 525)
        sleep(0.3)
        p.capture("synthesis-picker")
        assert counts() == [1, 1, 1]
        p.click(1340, 529)
        sleep(1)
        p.capture("synthesis-proposal")
        saved = history()
        assert saved["synthesis"]["proposal"] == check_synthesis.PROPOSAL
        assert not saved["decision"] and counts() == [2, 1, 1]
    with desktop(home, log) as p:
        p.click(103, 515)
        sleep(0.45)
        p.shortcut("g")
        sleep(0.3)
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "570x940")
        sleep(0.35)
        p.capture("synthesis-narrow")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.35)
        p.click(1310, 158)
        sleep(0.4)
        p.shortcut("a")
        p.type_text("Approve a limited pilot on Monday.")
        p.shortcut("s")
        sleep(0.3)
        assert history()["decision"] is None
        p.click(1340, 88)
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
        p.click(103, 515)
        sleep(0.5)
        p.click(835, 160)
        sleep(0.3)
        p.click(822, 380)
        p.click(315, 582)
        # Usage checks are asynchronous. At 1440x960 the end of the
        # confirmation label and then the mint Send button mark two distinct
        # states. Wait for both and never repeat a consent or send click.
        p.until(
            lambda: sum(v > 111 for v in p.pixels("603,570 58x25")[::3]) > 50,
            "blind review usage confirmation",
        )

        def send_enabled():
            return p.pixels("1308,568 62x26").count(bytes.fromhex("80e0c7")) > 600

        assert not send_enabled()
        p.click(537, 582)
        p.until(send_enabled, "enabled blind review Send after confirmation")
        p.capture("blind-ready")
        assert counts() == [1, 1, 1]
        p.click(1320, 582)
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
        p.click(103, 515)
        sleep(0.45)
        p.shortcut("g")
        sleep(0.35)
        p.click(1340, 158)
        sleep(0.4)
        p.shortcut("s")
        sleep(0.3)
        assert history()["decision"] is None
        p.click(1340, 88)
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
            p.click(103, 515)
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
        p.click(103, 515)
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
        p.click(103, 515)
        sleep(0.45)
        p.shortcut("g")
        sleep(0.35)
        p.click(325, 425)
        p.type_text(reply)
        p.click(320, 588)
        sleep(0.6)
        p.click(510, 588)
        p.click(821, 335)
        p.press("End")
        p.type_text(".")
        p.click(1340, 588)
        assert history()["synthesis"] == original and counts() == [2, 3, 2]
        p.click(510, 588)
        p.capture("blind-reply")
        p.click(1340, 588)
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
        p.click(103, 515)
        sleep(0.45)
        p.shortcut("g")
        sleep(0.35)
        p.click(1340, 158)
        sleep(0.35)
        p.click(1340, 88)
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
        p.click(103, 515)
        sleep(0.45)
        p.click(1190, 681)  # Remove the fourth citation before reviewing.
        p.click(1060, 161)
        sleep(0.35)
        p.capture("consensus")
        p.click(1365, 526)
        sleep(0.35)
        p.capture("consensus-point")
        p.click(1360, 640)  # Mark the verification step complete.
        sleep(0.2)
        p.shortcut("s")
        sleep(0.55)
        notes = check_consensus.call(env, op="history", id=h["id"])[-1]["deliberation"]
        assert notes["points"][1]["resolved"]
        p.click(1190, 681)  # Re-include the fourth citation.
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
        p.click(103, 515)
        sleep(0.45)
        p.shortcut("i")
        sleep(0.3)
        p.click(369, 779)  # Shared word "pilot".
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
    # At 1440x960 the number of local models and the draft height move
    # the confirmation row. Sample just inside its left and right edges.
    column = p.pixels("259,630 1x290")
    band = [
        630 + i
        for i in range(290)
        if column[3 * i : 3 * i + 3] == bytes.fromhex("29313b")
    ]
    assert 30 <= len(band) <= 42 and len(band) == band[-1] - band[0] + 1, band
    y = band[len(band) // 2]

    def ready():
        return p.pixels(f"1408,{y - 7} 1x15") == bytes.fromhex("80e0c7") * 15

    assert not ready()
    return y, ready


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
        p.click(1245, 363)
        sleep(0.65)
        assert not list((data / "formation").glob("*/requests"))
        row, ready = live_controls(p)
        p.click(400, row)
        p.until(ready, "enabled Ask after manual confirmation")
        p.capture("live-ready")
        assert not [v for v in server.seen[before:] if v[0] == "/api/chat"]
        p.click(1360, row)
        p.until(lambda: len(states(db)) == 4, "live comparison started")
        sleep(0.7)
        p.capture("live-stream")
        # A quiet client must still advance its clock without a new delta.
        region = "786,302 41x20"
        before_tick = p.pixels(region)
        sleep(0.45)
        assert p.pixels(region) != before_tick
        p.until(lambda: states(db) == ["complete"] * 4, "four completed answers")
        sleep(0.4)
        p.capture("live-complete")
        p.click(1375, 523)
        p.capture("live-retry-confirm")
        p.click(300, 321)
        assert len(states(db)) == 4
        p.click(1375, 523)
        (data / "formation/antigravity/revise").touch()
        p.click(1310, 321)
        p.until(lambda: states(db) == ["complete"] * 8, "single Gemini retry")
        sleep(0.4)
        p.capture("live-retried")
        p.click(1210, 641)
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
        probe.click(998, 30)
        sleep(0.4)
        for y, value in [(240, "1"), (304, "3"), (360, "6")]:
            probe.click(1150, y)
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
        probe.click(998, 30)
        sleep(0.4)
        for x, value in [(490, "0.65"), (700, "0.40"), (700, "0.35")]:
            probe.click(x, 505)
            probe.shortcut("a")
            probe.type_text(value)
            if x == 700:
                probe.click(870, 502)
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
