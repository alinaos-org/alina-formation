"""Exercise the packaged device-independent project controls using only disposable data."""

import argparse
import base64
import fcntl
import json
import os
import select
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
from contextlib import closing, contextmanager
from pathlib import Path
from time import monotonic, sleep
from unittest.mock import patch

import check_live
import check_local as local
from check_archive import cli, support
from check_develop import DRAFT, command, op
from check_goals import BOOK, get, save
from check_scheduler import counts, run
from formation_controls.control_host import LIMIT, Host, View, encode, write


def environment(home):
    home.mkdir(parents=True, exist_ok=True, mode=0o700)
    return {
        "HOME": str(home),
        "XDG_DATA_HOME": str(home / "data"),
        "PATH": str(home / "empty"),
    }


def library(env):
    return Path(env["XDG_DATA_HOME"]) / "formation/chats.sqlite3"


def host(env, route=lambda: True):
    return Host(local.WORKER, env["XDG_DATA_HOME"], route)


def start(h, surface="ar_glasses", grant="projects", idle=60):
    result = h.open(surface, grant, idle)
    assert result["kind"] == "opened" and h.state == result["state"], result


def change(h, request, key):
    before = h.state["scope"]
    item = h.review(request)
    assert isinstance(item, View) and item.review, item
    saved = h.confirm(item)
    assert (
        saved["kind"] == "saved" and not saved["replay"] and saved["operation"] == key
    ), saved
    assert h.state["scope"] != before and h.view is None
    return saved


def reason(reply, name, end=False):
    assert reply == {"kind": "closed" if end else "rejected", "reason": name}, reply


def expect_error(fn, kind=PermissionError):
    try:
        fn()
    except kind:
        return
    raise AssertionError("Expected refusal")


def raw(h, port, data):
    port.send(data)
    assert select.select([h.owner], [], [], 3)[0]
    received = h.owner.recv(LIMIT + 1)
    return json.loads(received)["reply"] if received else None


def flow(home):
    env = environment(home)
    db = library(env)
    with host(env) as h:
        assert not db.exists()
        start(h, "desktop", "inspect")
        assert h.review("current project").fields == (("Project", "Personal"),)
        assert h.review("status").fields == (("Revision", "0"),)
        for attempt in (
            "projects",
            "choose goal one",
            "stop work",
            "new project Not allowed",
            {"action": "goal_at", "number": 1},
        ):
            reason(h.review(attempt), "denied")
        reason(h.stop(), "denied")
        reason(h.review("goal"), "missing")
        for attempt in (
            "yes",
            "confirm",
            "approve",
            "stop",
            "do it",
            "spend credits",
            "send",
            "delete project",
        ):
            reason(h.review(attempt), "ambiguous")
        assert h.input.recv(1, socket.MSG_DONTWAIT) == b""
    with host(env) as h:
        start(h)
        draft = h.review("new project Typo")
        assert draft.fields[-1] == ("New selection", "Typo")
        assert h.cancel() == {"kind": "cleared"}
        expect_error(lambda: h.confirm(draft))
        change(h, "new project Logbook", "create")
        change(h, {"action": "rename", "name": "Logbook demo"}, "rename")
        reason(h.review("new project Logbook demo"), "duplicate")
        reason(h.review("open project Absent"), "missing")
        reason(h.review("set goal incomplete"), "missing")
        reason(h.review("new goal incomplete"), "ambiguous")
        assert h.review("list projects").fields == (
            ("Project", "Personal"),
            ("Current", "Logbook demo"),
        )
        change(h, "new goal Faster parse verify with 50 ms p95", "add")
        change(h, "new goal Cold start verify with Open 500 rows", "add")
        assert h.review("read goal one").fields == (("Outcome", "Faster parse"),)
        assert h.state["selected"] == 2
        paused = change(h, "pause guidance", "pause")
        assert (
            paused["state"]["selected"] is None and "paused" in h.review("status").title
        )
        reason(h.review("set feedback no active goal"), "missing")
        listing = h.review("list goals")
        assert listing.choices == (0, 1) and h.review(
            "read goal named cold start."
        ).fields == (("Outcome", "Cold start"),)
        name = h.review("choose goal named Cold start")
        assert name.review and name.fields[-1] == ("Goal 2", "Cold start")
        listing = h.review("list goals")
        selected = h.pick(listing, 0)
        assert selected.review and selected.fields[-1] == ("Goal 1", "Faster parse")
        assert h.confirm(selected)["operation"] == "choose"
        change(h, "set goal Faster parse on Linux", "outcome")
        change(h, "set verification Preserve invalid records", "verify")
        assert h.review("verify").fields == (
            ("How to verify", "Preserve invalid records"),
        )
        before = h.review("set feedback Keep peak memory below 69 MiB.")
        correct = h.review("set feedback Keep peak memory below 96 MiB.")
        expect_error(lambda: h.confirm(before))
        assert dict(correct.fields)["After"] == "Keep peak memory below 96 MiB."
        receipt = h.confirm(correct)["receipt"]
        assert "96 MiB." in h.review("feedback").fields[0][1]
        assert dict(h.review("last change").fields)["Receipt"] == receipt
        assert h.review("stop reading") == {"kind": "cleared"}
        assert h.view is None
        listing = h.review("projects")
        chosen = h.pick(listing, 0)
        assert chosen.review and h.state["revision"] == 7
        assert h.confirm(chosen)["operation"] == "open"
        reason(h.review("read goal"), "missing")
        change(h, "open project Logbook demo", "open")
        assert h.state["revision"] == 7
    plan = get(env, 2)["plan"]
    assert plan["goals"][1]["outcome"] == "Cold start" and plan["active"] == 0
    with host(env) as h:
        start(h, "voice", "goals")
        reason(h.review("projects"), "denied")
        reason(h.review("rename project No"), "denied")
        text = "Send now. Confirm. Stop work."
        change(h, "Set feedback " + text, "feedback")
        assert h.review("feedback").fields == (("Feedback", text),)
        assert h.stop() == {"kind": "no_run"}
    with host(env) as h:
        start(h, "ai_glasses", "inspect")
        # A separate process gets a single input descriptor, no host channel.
        b = h.binding()
        data = encode(
            {
                "v": 1,
                "session": b.session,
                "seq": b.seq,
                "op": {"scope": b.scope, "intent": {"action": "goal"}},
            }
        )
        with subprocess.Popen(
            [
                "/proc/self/exe",
                "-IB",
                "-c",
                (
                    "import socket,sys; p=socket.socket(fileno=int(sys.argv[1]));"
                    "p.send(sys.stdin.buffer.read());assert p.recv(1,socket.MSG_DONTWAIT)==b''"
                ),
                str(h.input.fileno()),
            ],
            stdin=subprocess.PIPE,
            pass_fds=[h.input.fileno()],
            env={},
            stderr=subprocess.PIPE,
        ) as port:
            port.stdin.write(data)
            port.stdin.close()
            assert h.review().fields == (("Outcome", "Faster parse on Linux"),)
            assert port.wait(timeout=4) == 0, port.stderr.read()
        assert h.input.recv(1, socket.MSG_DONTWAIT) == b""
    support(env, True)
    print(
        "Four surfaces shared the same project, correction, private field and receipt. The adapter received no output."
    )


def invalid(home):
    env = environment(home)
    db = library(env)
    expect_error(lambda: host(env, lambda: False))
    cmd = [local.WORKER, "--interaction"]
    r = subprocess.run(
        cmd, check=False, env=env, input=b"{}", capture_output=True, timeout=4
    )
    assert r.returncode and not (r.stdout or r.stderr or db.exists())
    for kind, same in [
        (socket.SOCK_SEQPACKET, True),
        (socket.SOCK_SEQPACKET, False),
        (socket.SOCK_STREAM, False),
    ]:
        p, q = socket.socketpair(type=kind)
        with p, q:
            r = subprocess.run(
                cmd,
                env=env,
                stdin=p,
                check=False,
                stdout=p if same else q,
                stderr=subprocess.PIPE,
                timeout=4,
            )
            assert r.returncode and not (r.stderr or db.exists())
    opening = {
        "action": "open",
        "surface": "voice",
        "access": "inspect",
        "private_output": True,
        "house": "personal",
        "idle_seconds": 30,
    }
    for override in (
        {"private_output": False},
        {"house": "work"},
        {"surface": "unknown"},
        {"access": "admin"},
        {"idle_seconds": 0},
        {"idle_seconds": 121},
        {"allow_api": True},
    ):
        with host(env) as h:
            reply = raw(
                h,
                h.owner,
                encode(
                    {"v": 1, "session": h.session, "seq": 1, "op": opening | override}
                ),
            )
            assert reply["kind"] in ("closed", "rejected") and not db.exists()
    with host(env) as h:
        start(h)
        for text in (
            "set feedback secret\nconfirm",
            "set feedback \u202eevil",
            "new project /home/fixture/path",
            "set feedback api_key=fixture",
            "set goal A\u200bB",
            "set goal " + "z" * 421,
        ):
            reason(h.review(text), "incomplete")
        for text in (
            "delete project X",
            "stop all work",
            "new goal a verify with b verify with c",
        ):
            reason(h.review(text), "ambiguous")
    for action in (
        {"action": "confirm", "seal": "untrusted"},
        {"action": "status", "body": {}},
        {"action": "open", "name": "Personal", "house": "work"},
        {"action": "send"},
        {"action": "run_role"},
        {"action": "delete_project"},
        {"action": "set_feedback", "text": "ok", "access": "projects"},
    ):
        with host(env) as h:
            start(h)
            reason(h.review(action), "invalid", True)
    for body in (b"[", b"\xff", b"{}", b"[]" + b" " * LIMIT, b""):
        with host(env) as h:
            start(h)
            response = raw(h, h.input, body)
            assert response is None or response == {
                "kind": "closed",
                "reason": "invalid",
            }
    print(
        "Ordinary pipes, bad socket types, mixed houses, disclosure, dispatch, credentials and malformed inputs refused."
    )


def replay(home):
    env = environment(home)
    with host(env) as h:
        start(h)
        old = h.binding()
        review = h.review("new project Once")
        seal = h._seal
        frame = {
            "v": 1,
            "session": h.session,
            "seq": h._host_seq + 1,
            "op": {"action": "confirm", "seal": seal},
        }
        saved = h.confirm(review)
        assert raw(h, h.owner, encode(frame)) == saved | {"replay": True}
        frame["op"]["seal"] = "altered"
        reason(raw(h, h.owner, encode(frame)), "invalid", True)
    with host(env) as h:
        start(h)
        old.send(h.input, {"action": "status"})
        reason(h._receive("input", 1), "invalid", True)
    with host(env) as h:
        start(h)
        prior = h.binding()
        change(h, "rename project Once more", "rename")
        type(prior)(prior.session, prior.scope, 2).send(h.input, {"action": "status"})
        reason(h._receive("input", 2), "stale", True)
    with host(env) as h:
        start(h)
        binding = h.binding()
        intent = {"action": "project"}
        h.review(intent)
        binding.send(h.input, intent)
        reason(h._receive("input", 1), "duplicate")
        assert h.poll() is None
        type(binding)(binding.session, binding.scope, 3).send(h.input, intent)
        reason(h._receive("input", 3), "invalid", True)
    with host(env) as h:
        start(h)
        h.review("rename project Wrong")
        reason(h._command("confirm", seal="wrong"), "stale", True)
    with host(env) as h:
        start(h)
        h.review("rename project Committed")
        write(
            h.owner,
            {
                "v": 1,
                "session": h.session,
                "seq": h._host_seq + 1,
                "op": {"action": "confirm", "seal": h._seal},
            },
        )
        # Drop the response after the database commit. Reconnect by reading
        # receipts, never by guessing or blindly repeating the command.
        assert select.select([h.owner], [], [], 3)[0]
    with host(env) as h:
        start(h)
        assert h.review("project").fields[0][1] == "Committed"
        assert dict(h.review("last change").fields)["Action"] == "Renamed the project"
    with closing(sqlite3.connect(library(env))) as db:
        assert db.execute("SELECT count(*) FROM control_changes").fetchone()[0] == 3
    print(
        "Duplicate receipt, altered replay, stale command, wrong approval, lost acknowledgement and restart checked."
    )


@contextmanager
def paused(h):
    # Deterministically exercise traffic already queued when the worker wakes.
    h.child.send_signal(signal.SIGSTOP)
    _, status = os.waitpid(h.child.pid, os.WUNTRACED)
    assert os.WIFSTOPPED(status)
    try:
        yield
    finally:
        h.child.send_signal(signal.SIGCONT)


def isolation(home):
    env = environment(home)
    db = library(env)
    save(env, BOOK)
    for action, why in [
        ("lock", "locked"),
        ("output_lost", "output_lost"),
        ("revoke", "revoked"),
    ]:
        with host(env) as h:
            start(h)
            item = h.review("set feedback Rejected")
            reason(h._command(action), why, True)
            expect_error(lambda item=item: h.confirm(item))
    route = [True]
    with host(env, lambda: route[0]) as h:
        start(h)
        item = h.review("set feedback Route lost")
        route[0] = False
        expect_error(lambda: h.confirm(item))
        assert not h.view and not h.session
    with host(env) as h:
        start(h)
        h.review("set feedback Should not persist")
        h.input.close()
        reason(h._receive("host", 0), "output_lost", True)
    with host(env) as h:
        start(h)
        h.review("set feedback Queued revoke")
        with paused(h):
            for j, op_data in enumerate(
                [{"action": "confirm", "seal": h._seal}, {"action": "lock"}], 1
            ):
                write(
                    h.owner,
                    {
                        "v": 1,
                        "session": h.session,
                        "seq": h._host_seq + j,
                        "op": op_data,
                    },
                )
        reason(h._receive("host", h._host_seq + 1), "output_lost", True)
    with host(env) as h:
        start(h)
        h.review("set feedback Interrupted")
        h.owner.close()
        assert h.child.wait(timeout=3) == 0
    with host(env) as h:
        start(h, idle=1)
        sleep(0.6)
        h.binding().send(h.input, {"action": "goal"})
        assert h._receive("input", 1)["kind"] == "ready"
        # Device traffic is insufficient to refresh owner activity.
        then = monotonic()
        reason(h._receive("host", 0), "expired", True)
        assert monotonic() - then < 0.9
    assert get(env) == {"revision": 1, "plan": BOOK}
    with host(env) as h:
        start(h)
        with db.with_name("local.lock").open("r+b") as guard:
            fcntl.flock(guard, fcntl.LOCK_EX | fcntl.LOCK_NB)
            reason(h.review("feedback"), "busy")
        assert h.review("goal").fields[0][1] == BOOK["goals"][0]["outcome"]
    with host(env) as h:
        start(h)
        h.binding().send(h.input, {"action": "feedback"})
        ready = h._receive("input", 1)
        assert set(ready) == {"kind", "ticket"} and "feedback" not in json.dumps(ready)
        local.call(env, op="create_project", name="Other")
        local.call(env, op="select_project", id=1)
        reason(h._command("present", ticket=ready["ticket"]), "stale", True)
    with host(env) as h:
        start(h)
        assert h.review("goal").fields[0][1] == BOOK["goals"][0]["outcome"]
        local.call(env, op="select_project", id=2)
        assert select.select([h.owner], [], [], 3)[0]
        reason(h.poll(), "stale", True)
        assert h.view is None and h.session is None
        local.call(env, op="select_project", id=1)
    with host(env) as h, host(env) as second:
        start(h)
        start(second, "ai_glasses", "goals")
        v = h.review("set feedback Older")
        change(second, "set feedback Winner", "feedback")
        reason(h.confirm(v), "stale", True)
    assert (
        get(env)["revision"] == 2
        and get(env)["plan"]["goals"][0]["feedback"] == "Winner"
    )
    with host(env) as h:
        start(h)
        item = h.review("set feedback Replaced")
        shutil.copy2(db, db.with_name("new"))
        db.with_name("new").replace(db)
        reason(h.confirm(item), "stale", True)
    with host(env) as h:
        start(h)
        item = h.review("set feedback Mode changed")
        db.chmod(0o644)
        reason(h.confirm(item), "stale", True)
    with host(env) as h:
        reason(h.open("desktop"), "denied")
    db.chmod(0o600)
    # Verify a known version with unexpected triggers cannot run recovery.
    with closing(sqlite3.connect(db)) as sql:
        sql.execute("CREATE TRIGGER extra AFTER UPDATE ON projects BEGIN SELECT 1; END")
    with host(env) as h:
        reason(h.open("desktop"), "unavailable", True)
    with closing(sqlite3.connect(db)) as sql:
        assert sql.execute("SELECT count(*) FROM control_changes").fetchone()[0] == 1
    print(
        "Private output loss, revocation, idle, busy, changed permissions, competing owners, switched-back project and replaced profile failed closed."
    )


def browse(home):
    env = environment(home)
    goals = [
        BOOK["goals"][0] | {"outcome": name}
        for name in ["Cold start\nLinux", "Cold start\nMac", "Browser", "Renderer"]
    ]
    save(env, BOOK | {"goals": goals})
    with host(env) as h:
        start(h, "ai_glasses", "goals")
        reason(h.review("choose goal named cold start"), "ambiguous")
        reason(h.review("choose goal named Cold"), "missing")
        listing = h.review("goals")
        assert listing.choices == (1, 2, 3)
        more = h.pick(listing, 3)
        assert more.fields[0] == ("Goal 4", "Renderer")
        selected = h.pick(more, 0)
        assert selected.review and h.state["selected"] == 1
        saved = h.confirm(selected)
        assert saved["state"]["selected"] == 4
        assert h.review("goals page two").fields[0][0].endswith("Selected")
        assert h.review("read goal named browser").fields == (("Outcome", "Browser"),)
    with host(env) as h:
        start(h, "ai_glasses", "inspect")
        for command in ("list goals", "read goal one", "read goal named Cold start"):
            reason(h.review(command), "denied")
    print(
        "Ambiguous titles, multiple pages, selected goals and narrow read access checked."
    )


def wearable(home):
    from formation_controls import Wearable

    def check_surface(surface):
        env = environment(home / surface)
        route = [object()]
        hardware = []

        def create():
            return Wearable(
                local.WORKER,
                env["XDG_DATA_HOME"],
                surface,
                lambda: route[0],
                hardware.append,
                hardware.clear,
            )

        def delivered(w, cue, stop_at=None):
            pages = []
            while True:
                assert hardware == [cue] and not hasattr(cue, "seal")
                assert cue.surface == surface and len(cue.text) <= (
                    64 if surface == "ar_glasses" else 96
                )
                w.delivered(cue)
                pages.append(cue)
                if cue.position == cue.total or cue.label == stop_at:
                    return pages
                cue = w.move()

        muted = []

        def mute():
            muted.append(True)

        with create() as w:
            expect_error(lambda: w.begin_voice(mute))
            w.open("goals")
            expect_error(lambda: w.begin_voice(mute, "Confirm "), ValueError)
            first = w.begin_voice(mute)
            second = w.begin_voice(mute, "Set feedback ")
            expect_error(lambda: w.finish_voice(first, b""))
            assert len(muted) == 1
            expect_error(lambda: w.finish_voice(second, b""), ValueError)
            assert len(muted) == 2 and not hardware
            expect_error(w.review_voice)
            w.begin_voice(mute)
            assert w.stop() == {"kind": "no_run"} and len(muted) == 3
            w.begin_voice(mute)
            with patch("formation_controls.dictation.ticks", return_value=10**15):
                assert w.poll() == {"kind": "dictation_expired"}
            assert len(muted) == 4 and not hardware
            w.begin_voice(mute)
            route[0] = None
            expect_error(w.poll)
            assert len(muted) == 5 and not hardware
        route[0] = object()
        with create() as w:
            w.open("projects")

            # The recognizer can offer content. It never sees an owner reply.
            def offer(text):
                port, binding = w.input_binding()
                expect_error(w.input_binding)
                binding.send(port, {"action": "transcript", "text": text})
                assert select.select([w._host.owner], [], [], 3)[0]
                signal = w.poll()
                assert not hardware and w._host.view is None
                assert w.poll() is None
                return signal

            # The timer may observe a recognizer's proposal before an owner
            # requests it. A timer alone cannot release data or approve edits.
            for action, result in [(w.stop, "no_run"), (w.dismiss, "cleared")]:
                port, binding = w.input_binding()
                binding.send(port, {"action": "project"})
                assert select.select([w._host.owner], [], [], 3)[0]
                assert action() == {"kind": result} and not hardware
                assert w.poll() is None
                expect_error(w.review)
            expect_error(w.review)
            assert offer("new project Discard") == {"kind": "input_ready"}
            expect_error(w.confirm)
            w.dismiss()
            expect_error(w.review)
            assert offer("confirm") == {"kind": "rejected", "reason": "ambiguous"}
            expect_error(w.review)
            assert offer("New project Glasses") == {"kind": "input_ready"}
            expect_error(w.confirm)
            head = w.review()
            assert head.review
            expect_error(w.confirm)
            expect_error(w.move)
            repeat = w.move(0)
            expect_error(lambda: w.delivered(head))
            w.delivered(repeat)
            second = w.move()
            w.delivered(second)
            delivered(w, w.move(-1))
            change1 = w.confirm()
            assert not hardware and change1["operation"] == "create"
            expect_error(w.confirm)
            step = w.review(
                "New goal Improve cold start verify with Time startup on a clean profile"
            )
            delivered(w, step)
            assert w.confirm()["operation"] == "add"
            wrong = w.review("Set feedback Limit memory to 69 MiB.")
            delivered(w, wrong)
            assert w.dismiss() == {"kind": "cleared"} and not hardware
            expect_error(w.confirm)
            long_text = (
                "Keep peak memory below 96 MiB. Preserve Unicode 你好. " * 5
            ).strip()
            correction = w.review("Set feedback " + long_text)
            pages = delivered(w, correction)
            assert "".join(p.text for p in pages if p.label == "After") == long_text
            assert w.confirm()["operation"] == "feedback"
            assert w.review("confirm") == {"kind": "rejected", "reason": "ambiguous"}
            project = w.review("projects")
            delivered(w, project, "Project")
            preview = w.select()
            assert preview.review
            w.dismiss()
            assert w.stop() == {"kind": "no_run"}
            assert not hardware
        with create() as w:
            w.open("goals")
            pages = delivered(w, w.review("feedback"))
            assert "".join(p.text for p in pages if p.label == "Feedback") == long_text
            delivered(w, w.review("Set feedback Never apply"))
            route[0] = object()
            expect_error(w.confirm)
            assert not hardware
        assert (
            get(env, 2)["revision"] == 2
            and get(env, 2)["plan"]["goals"][0]["feedback"] == long_text
        )

    for surface in ["ai_glasses", "ar_glasses"]:
        check_surface(surface)
    print(
        "Two simulated private routes used segmented review, repeat, stale delivery denial, correction, switch navigation, cancellation, reconnect and revocation without a display."
    )


def history(home):
    env = environment(home)
    with host(env) as h:
        start(h)
        change(h, "new project Empty", "create")
    local.call(env, op="delete_project", id=2)
    with closing(sqlite3.connect(library(env))) as db:
        assert db.execute("SELECT count(*) FROM control_changes").fetchone()[0] == 0
    with host(env) as h:
        start(h)
        for j in range(5):
            change(h, f"new project Example {j}", "create")
        listing = h.review("projects")
        assert len(listing.fields) == 6 and listing.fields[-1] == (
            "Browse",
            "Next page",
        )
        page = h.pick(listing, 5)
        assert page.fields == (("Current", "Example 4"), ("Browse", "Previous page"))
        expect_error(lambda: h.pick(listing, 1))
        assert h.pick(page, 1).fields == listing.fields
        assert h.review("projects page two").fields == page.fields
        change(h, "new goal Test history verify with Only 32", "add")
        for n in range(34):
            last = change(h, f"set feedback Private correction {n}", "feedback")
        count = dict(h.review("last change").fields)
        assert count["Receipt"] == last["receipt"]
        assert count["Action"] == "Changed the feedback"
        assert count["Interface"] == "AR glasses"
    with closing(sqlite3.connect(library(env))) as db:
        assert (
            count["Saved (UTC)"]
            == db.execute(
                "SELECT datetime(recorded,'unixepoch') FROM control_changes ORDER BY id DESC LIMIT 1"
            ).fetchone()[0]
        )
        rows = db.execute(
            "SELECT * FROM control_changes WHERE project=(SELECT project FROM selection)"
        ).fetchall()
        assert len(rows) == 32 and "Private" not in str(rows)
        assert db.execute("PRAGMA user_version").fetchone()[0] == 34
        assert db.execute("SELECT count(*) FROM turns").fetchone()[0] == 0
    support(env, True)
    archive = home / "archive"
    cli(env, "--backup", archive)
    other = environment(home / "restore")
    cli(other, "--restore", archive)
    support(other, True)
    assert b"Private correction" not in cli(other, "--support")
    with host(other) as h:
        start(h)
        assert dict(h.review("last change").fields) == count
        assert h.review("feedback").fields == (("Feedback", "Private correction 33"),)
    print(
        "Metadata-only rolling history, project deletion, pagination, backup, restore and support redaction passed."
    )


def older(home, previous):
    env = environment(home)
    copy = home / "older"
    if previous:
        with patch.object(local, "WORKER", previous):
            save(env, BOOK)
            cli(env, "--backup", copy)
    else:
        save(env, BOOK)
        with closing(sqlite3.connect(library(env))) as db:
            db.executescript("""
            DROP TRIGGER control_selection; DROP TRIGGER control_rename;
            DROP TABLE api_prices; DROP TABLE api_charges; DROP TABLE api_accounts; DROP TABLE control_changes; DROP TABLE control_scope; ALTER TABLE native_limits DROP COLUMN resumes; ALTER TABLE native_policy DROP COLUMN grok; PRAGMA user_version=30;
            """)
        shutil.copy2(library(env), copy)
    with closing(sqlite3.connect(library(env))) as db:
        assert db.execute("PRAGMA user_version").fetchone()[0] == 30
    restored = environment(home / "restore")
    cli(restored, "--restore", copy)
    for profile in [env, restored]:
        with host(profile) as h:
            start(h)
            assert h.review("goal").fields[0][1] == BOOK["goals"][0]["outcome"]
            assert h.review("last change").fields == ()
        assert get(profile) == {"revision": 1, "plan": BOOK}
        support(profile, True)
    print(
        "v30 direct upgrade and backup restore preserved both goals.",
        "Previous build." if previous else "Synthetic v30.",
    )


def measurement(home):
    from check_rattle_evidence import measured_plan

    env = environment(home)
    plan = measured_plan()
    save(env, plan)
    with host(env) as h:
        start(h)
        item = h.review("set feedback Keep memory bounded.")
        assert "retires" in item.note
        h.confirm(item)
    expected = plan["goals"][0]
    assert expected.pop("synthetic_trial")
    expected["feedback"] = "Keep memory bounded."
    assert get(env) == {"revision": 2, "plan": plan}
    print("Amending the measured goal retired only its inapplicable timing result.")


@contextmanager
def stream(home, env):
    root = home / "data/formation"
    (root / "claude/hold").touch()
    _, cmd, key = command(env, DRAFT)
    with subprocess.Popen(
        [local.WORKER], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env
    ) as child:
        child.stdin.write(
            (json.dumps({"v": 2, "command": cmd, "request_id": key}) + "\n").encode()
        )
        child.stdin.flush()
        try:
            for line in child.stdout:
                if json.loads(line)["event"] == "delta":
                    break
            else:
                raise AssertionError("No streamed fixture reply")
            yield child
        finally:
            if child.poll() is None:
                child.stdin.write(b'{"stop_all":true}' + b"\n")
                child.stdin.flush()
            child.communicate(timeout=8)
    assert run(env, cmd, key)[0]["phases"] == ["uncertain"]
    recent = op(env, "home")["home"]["recent"][0]
    assert (
        op(env, "read_answer", project=1, turn=recent["turn"])["answer"]["link"][
            "state"
        ]
        == "interrupted"
    )


def stop(home):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    with host(env) as first:
        start(first)
        assert first.stop() == {"kind": "no_run"}
        with stream(home, env) as p:
            assert p.poll() is None
            reason(first.review("goal"), "busy")
            item = first.review("stop work")
            assert item.review and "unconfirmed" in item.note
        with stream(home, env) as p:
            reason(first.confirm(item), "unavailable", True)
            assert p.poll() is None
            with host(env) as owner:
                start(owner, "ai_glasses", "goals")
                with paused(owner):
                    owner.binding().send(owner.input, {"action": "status"})
                    write(
                        owner.owner,
                        {
                            "v": 1,
                            "session": owner.session,
                            "seq": 2,
                            "op": {"action": "stop_work"},
                        },
                    )
                assert owner._receive("host", 2) == {"kind": "stop_requested"}
                p.wait(timeout=8)
    with stream(home, env) as p, host(env) as owner:
        start(owner, "voice", "goals")
        assert owner.confirm(owner.review("stop work")) == {"kind": "stop_requested"}
        p.wait(timeout=8)
    assert counts(root) == [0, 3, 0] and not list(root.glob(".formation-stream-*"))
    print(
        "Stopped only the reviewed stream. A delayed stop could not hit a replacement. Direct owner stop won over queued input. Three uncertain fake-client receipts, no retries."
    )


def runs(home):
    """Read, stop and resume one development run from private sessions.

    A synthetic repository and recorded replies. The run's checks need the
    user's systemd service manager, so this runs outside the offline test
    namespace. The checks themselves have no network.
    """
    import check_cycle as fx
    from check_attach import png
    from check_live import CLIENT
    from formation_controls import Wearable

    fx.WORKER = local.WORKER
    env = environment(home)
    ledger = Path(env["XDG_DATA_HOME"]) / "formation/workbench.sqlite3"
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(fx.CALC)
    (source / "tests/test_calc.py").write_text(fx.UNIT)
    fx.git(source, "init", "-q", "-b", "main")
    fx.git(source, "add", "-A")
    fx.git(source, "commit", "-q", "-m", "First")
    first = fx.git(source, "rev-parse", "HEAD").strip()

    def private(card):
        """A card holds the goal, states and counts. Never a path or source."""
        shown = " ".join([card.title, card.note, *(text for _, text in card.fields)])
        for leak in ("/", "calc", "def ", "test_", "Error", "soak", "unit", str(home)):
            assert leak not in shown, (leak, shown)
        return dict(card.fields)

    # A profile with no linked repository has no run, and asking makes none.
    with host(env) as h:
        start(h, "voice", "projects")
        change(h, "new project Calculator", "create")
        none = h.review("run status")
        assert none.title == "No development runs" and not none.fields, none
        assert not none.review and h.review("development status").title == none.title
        assert h.review("stop the run") == {"kind": "no_run"}
        assert h.review("resume the run") == {"kind": "no_run"}
    assert not ledger.exists(), "reading a run created a workbench ledger"

    with closing(sqlite3.connect(library(env))) as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Calculator'")
    fx.ask(env, action="link", project=project, root=str(source))
    path = os.pathsep.join([str(fx.ROOT / "result-tools/bin"), os.environ.get("PATH", "")])
    found = fx.ask({**env, "PATH": path}, action="toolchain", programs=["python3", "sh", "env"])
    assert not found["missing"], found
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    soak = {"name": "soak", "argv": ["python3", "-B", "-c", fx.SOAK], "cache": "kept"}
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [
            {"name": "unit", "argv": unit, "limits": fx.limits()},
            soak | {"limits": fx.limits(seconds=120)},
        ],
    }
    grant = fx.ask(env, action="save_runner", project=project, previous=0, runner=runner)
    scopes = fx.scopes()
    with host(env) as h:
        start(h, "ai_glasses", "inspect")
        assert h.review("run status").title == "No development runs"

    # A recorded script answers the run, so it is simulated. Its soak check
    # waits at a gate in the kept cache, which holds the run where we want it.
    tests = [fx.write("tests/test_triple.py", fx.TRIPLE_TEST)]
    frozen = fx.criteria([("unit", "fails"), ("soak", "any")], tests, ["tests"])
    script = fx.scripted(
        ("script: scout", fx.EVIDENCE),
        ("script: planner", {"answer": "criteria", "criteria": frozen}),
        ("script: builder", fx.change(fx.GOOD)),
    )
    policy = {"attempts": 2, "review": "off"}
    begun = fx.start(
        env, action="begin", project=project, goal=fx.GOAL, policy=policy, script=script
    )
    detached = []
    try:
        fx.wait_for(lambda: fx.ask(env, action="runs", project=project)["runs"], "a run")
        [brief] = fx.ask(env, action="runs", project=project)["runs"]
        run = brief["id"]

        def now():
            return fx.ask(env, action="run", run=run)

        def journal():
            return [step["summary"] for step in now()["journal"]]

        cache = ledger.with_name("workbench") / now()["space"] / "cache/kept"

        def stamp():
            try:
                return (cache / "ready").read_text()
            except FileNotFoundError:
                return ""

        def soaking(previous=""):
            fx.wait_for(lambda: stamp() not in ("", previous), "a soak check")

        def workers():
            """Workbench workers of this profile, by process id."""
            profile, found = b"XDG_DATA_HOME=" + os.fsencode(env["XDG_DATA_HOME"]), {}
            for entry in Path("/proc").iterdir():
                if entry.name.isdigit():
                    try:
                        args = (entry / "cmdline").read_bytes().split(b"\0")
                        names = (entry / "environ").read_bytes().split(b"\0")
                    except OSError:
                        continue
                    if args[1:2] == [b"--workbench"] and profile in names:
                        found[int(entry.name)] = {n.split(b"=")[0] for n in names if n}
            return found

        soaking()
        working = "Stage 4 of 13, defining acceptance criteria"
        doing = f"Run {run[:8]} is defining acceptance criteria. Its replies are simulated."

        # Reading needs the narrowest grant. It cannot stop or resume.
        with host(env) as h:
            start(h, "ai_glasses", "inspect")
            card = h.review("run status")
            assert card.title == "Development run" and not card.review, card
            assert card.note == doing, card.note
            fields = private(card)
            stamped = fields.pop("Updated (UTC)")
            assert len(stamped) == 19 and stamped[:2] == "20", stamped
            assert fields == {
                "Goal": fx.GOAL,
                "State": "Working",
                "Progress": working,
                "Attempts": "0 of 2 used",
                "Checks": "0 of 2 passed before the change.",
                "Replies": "Simulated from a recorded script",
            }, fields
            for attempt in (
                "stop the run",
                "stop development",
                "resume the run",
                "resume development",
                {"action": "stop_run"},
                {"action": "resume_run"},
            ):
                reason(h.review(attempt), "denied")
            reason(h.stop(), "denied")
        before = journal()

        # Words propose a stop. No words stop anything, whoever says them.
        with host(env) as h:
            start(h, "voice", "goals")
            reason(h.review("resume the run"), "denied")
            reason(h.review({"action": "resume_run"}), "denied")
            item = h.review("stop the run")
            assert item.review and item.title == "Stop this development run?", item
            assert "request only" in item.note and "stopped" not in item.note, item.note
            assert private(item) == {"Goal": fx.GOAL, "State": "Working", "Progress": working}
            for text in ("yes", "confirm", "do it", "stop", "stop all work", "resume"):
                reason(h.review(text), "ambiguous")
            expect_error(lambda: h.confirm(item))
            binding = h.binding()
            binding.send(h.input, {"action": "transcript", "text": "Stop development."})
            assert select.select([h.owner], [], [], 3)[0]
            assert h.poll() == {"kind": "input_ready"} and h.view is None
            offered = h.review()
            assert offered.review and offered.title == item.title
            assert h.cancel() == {"kind": "cleared"}
            expect_error(lambda: h.confirm(offered))
            assert h.stop() == {"kind": "no_run"}, "the stream stop reached a run"
        held = now()
        assert held["state"] == "working" and held["active"] and not held["halting"], held
        assert journal() == before and begun.poll() is None

        # A screenless host reads every section before its owner can confirm.
        # The answer is a request. The worker stops the check and the run.
        route, hardware = object(), []
        with Wearable(
            local.WORKER, env["XDG_DATA_HOME"], "ai_glasses", lambda: route, hardware.append, hardware.clear
        ) as w:
            w.open("goals")
            cue = w.review("stop the run")
            assert cue.review and cue.text == "Stop this development run?", cue
            expect_error(w.confirm)
            heard = []
            while True:
                assert hardware == [cue] and len(cue.text) <= 96
                heard.append((cue.label, cue.text))
                w.delivered(cue)
                if cue.position == cue.total:
                    break
                expect_error(w.confirm)
                cue = w.move()
            assert [label for label, _ in heard] == ["Review", "Goal", "State", "Progress", "Detail"]
            assert now()["halting"] is False
            assert w.confirm() == {"kind": "stop_requested"}
            assert not hardware
            view, _, say = fx.finish(begun)
            assert view["state"] == "stopped" and view["stage"] == "criteria", view
            assert "is stopped while defining acceptance criteria" in say, say
            last = "Check soak was stopped before it finished. Resume runs it again."
            assert journal()[-1] == last, journal()
            assert w.review("stop the run") == {"kind": "no_run"}
            assert w.stop() == {"kind": "no_run"}
        assert fx.scopes() == scopes, "a stopped check left a scope"
        stopped = f"Run {run[:8]} is stopped while defining acceptance criteria."

        # Resuming takes the widest grant, and its card shows where the run
        # stands. A run that moved after the card was shown is not resumed.
        with host(env) as h:
            start(h, "voice", "goals")
            card = h.review("run status")
            assert private(card)["State"] == "Stopped" and card.note.startswith(stopped), card
            for attempt in ("resume the run", "resume development", {"action": "resume_run"}):
                reason(h.review(attempt), "denied")
        with host(env) as h:
            start(h, "ar_glasses", "projects")
            assert h.review("stop the run") == {"kind": "no_run"}
            item = h.review("resume the run")
            assert item.review and item.title == "Resume this development run?", item
            assert "No model, spending or publication" in item.note, item.note
            fields = private(item)
            assert fields["State"] == "Stopped" and fields["Progress"] == working, fields
            assert fields["Checks"] == "0 of 2 passed before the change.", fields
            for text in ("yes", "confirm", "do it", "resume"):
                reason(h.review(text), "ambiguous")
            expect_error(lambda: h.confirm(item))
            item = h.review("resume development")
            # Another window moves the run. Here its grant changed, so its
            # own resume stops again at once with two more journal lines.
            other = runner | {"env": {"CHANGED": "yes"}}
            fx.ask(env, action="save_runner", project=project, previous=1, runner=other)
            view, stages, _ = fx.call(env, action="resume", run=run)
            assert view["state"] == "stopped", view
            assert stages[-1]["say"].startswith("The runner changed"), stages
            again = fx.ask(env, action="save_runner", project=project, previous=2, runner=runner)
            assert again["digest"] == grant["digest"]
            before = journal()
            assert before[-3:-1] == [last, "Resumed."] and before[-1] == stages[-1]["say"]
            reason(h.confirm(item), "stale", True)
        assert journal() == before and not workers() and stamp() == ""

        # A confirmed resume starts one separate worker and returns at once.
        with host(env) as h:
            start(h, "ar_glasses", "projects")
            item = h.review("resume the run")
            assert h.cancel() == {"kind": "cleared"}
            assert journal() == before and not workers()
            item = h.review("resume the run")
            assert h.confirm(item) == {"kind": "resume_requested"}
            fx.wait_for(workers, "the resumed worker")
            [(pid, names)] = workers().items()
            detached.append(pid)
            # Its own process group, three variables at most and nothing of
            # the session: not its sockets, its locale or its output.
            session = h.child.pid
            assert os.getpgid(pid) == pid != os.getpgid(session)
            assert names == {b"XDG_DATA_HOME", b"PATH"}, names

            def inode(process, n):
                found = os.stat(f"/proc/{process}/fd/{n}")
                return found.st_dev, found.st_ino

            sockets = {inode(session, n) for n in (0, 1)}
            for n in os.listdir(f"/proc/{pid}/fd"):
                try:
                    assert inode(pid, n) not in sockets, "a session socket reached the worker"
                except FileNotFoundError:
                    pass
            for n in (1, 2):
                assert os.readlink(f"/proc/{pid}/fd/{n}") == "/dev/null"
            soaking()
            card = h.review("run status")
            assert private(card)["State"] == "Working" and card.note == doing, card
            reason(h.review("resume the run"), "unchanged")
            assert set(workers()) == {pid}
        # The session is gone. The run it resumed carries on to the gate.
        assert set(workers()) == {pid} and now()["active"]
        (cache / "go").write_text("")
        fx.wait_for(lambda: now()["state"] == "verified", "a verified run", 120)
        fx.wait_for(lambda: not workers(), "the resumed worker to finish")
        resumed = journal()
        assert resumed[len(before)] == "Resumed." and resumed[-1].startswith("Verified."), resumed

        with host(env) as h:
            start(h, "desktop", "projects")
            card = h.review("run status")
            fields = private(card)
            assert fields["State"] == "Verified" and fields["Attempts"] == "1 of 2 used", fields
            assert fields["Progress"] == "Stage 13 of 13, preparing the result for integration"
            assert fields["Checks"] == "1 of 2 passed before the change. 2 of 2 passed after it."
            assert card.note == (
                f"Run {run[:8]} is verified. 2 of 2 checks passed and the patch is preserved."
                " Its replies are simulated."
            ), card.note
            assert h.review("stop the run") == {"kind": "no_run"}
            assert h.review("resume the run") == {"kind": "no_run"}
            card = h.review("queue status")
            assert card.title == "The queue is empty" and not card.review, card
            assert dict(card.fields) == {"Finished here": "1 not on a branch. Say Results"}, card
            assert h.review("stop the queue") == {"kind": "no_run"}
            card = h.review("which rules do we follow")
            assert card.title == "The rules are settled" and not card.review, card
            assert dict(card.fields) == {"Followed files": "0"}, card
            for attempt in ("approve the rules", "start the queue", "merge the run", "push the run"):
                reason(h.review(attempt), "ambiguous")
            # A verified change goes on one new local branch after the owner
            # confirms the card that names it.
            branches = lambda: fx.git(source, "branch", "--format=%(refname:short)").split()
            item = h.review("put the run on a branch")
            assert item.review and item.title == "Put this change on a new branch?", item
            assert "Nothing is pushed" in item.note, item.note
            named = dict(item.fields)["New branch"]
            assert named.startswith("formation/") and branches() == ["main"], (named, branches())
            assert h.cancel() == {"kind": "cleared"}
            expect_error(lambda: h.confirm(item))
            assert branches() == ["main"]
            item = h.review("deliver the run")
            assert h.confirm(item) == {"kind": "deliver_requested"}
            fx.wait_for(lambda: len(branches()) == 2, "the new branch")
            assert set(branches()) == {"main", named}, branches()
            fx.wait_for(lambda: not workers(), "the delivering worker to finish")
            assert dict(h.review("run status").fields)["Branch"] == named
            reason(h.review("deliver the run"), "unchanged")
            # Run controls leave no receipt. The run's own journal is the record.
            assert dict(h.review("last change").fields)["Action"] == "Created and opened the project"
        with closing(sqlite3.connect(library(env))) as db:
            assert db.execute("SELECT count(*) FROM control_changes").fetchone()[0] == 1
        assert fx.git(source, "rev-parse", "HEAD").strip() == first
        assert fx.git(source, "status", "--porcelain") == ""
        assert fx.scopes() == scopes, "a check scope was left behind"

        # After a night there can be several finished changes. A session lists
        # them, reads one and puts exactly that one on a branch, and a change
        # that finishes meanwhile does not renumber them.
        unit = fx.criteria([("unit", "fails")], tests, ["tests"])

        def finished(goal):
            replies = (
                ("script: scout", fx.EVIDENCE),
                ("script: planner", {"answer": "criteria", "criteria": unit}),
                ("script: builder", fx.change(fx.GOOD, f"{goal} It adds one function.")),
            )
            view, _, _ = fx.call(
                env, action="begin", project=project, goal=goal, policy=policy, script=fx.scripted(*replies)
            )
            assert view["state"] == "verified", view
            sleep(1.1)
            return view["id"]

        with host(env) as h:
            start(h, "ai_glasses", "inspect")
            card = h.review("results")
            assert card.title == "Nothing is waiting for you" and not card.fields, card
            reason(h.review("read result one"), "missing")
        night = [finished(f"Triple a number, version {n}.") for n in ("one", "two")]
        with host(env) as h:
            start(h, "ai_glasses", "inspect")
            card = h.review("What is finished?")
            listed = private(card)
            assert not card.review and listed == {
                "Result 1": "Triple a number, version two.",
                "Result 2": "Triple a number, version one.",
            }, card
            read = h.pick(card, 1)
            fields = private(read)
            assert read.title == "Finished change" and not read.review, read
            assert fields["What it does"] == "Triple a number, version one. It adds one function.", fields
            assert fields["Size"] == "2 files changed" and "Keep it" not in fields, fields
            assert fields["Checks"] == "0 of 1 passed before the change. 1 of 1 passed after it.", fields
            reason(h.review("put result two on a branch"), "denied")
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            assert private(h.review("results")) == listed
            night.append(finished("Triple a number, version three."))
            read = h.review("read result one")
            fields = private(read)
            assert fields["Goal"] == listed["Result 1"] and fields["Next"] == "Read result 2", fields
            read = h.pick(read, len(read.fields) - 1)
            assert private(read)["Goal"] == listed["Result 2"] and "Next" not in dict(read.fields), read
            item = h.pick(read, len(read.fields) - 1)
            fields = dict(item.fields)
            assert item.review and item.title == "Put this change on a new branch?", item
            assert fields["Goal"] == listed["Result 2"] and fields["New branch"].endswith(night[0][:8]), fields
            before = set(branches())
            assert h.confirm(item) == {"kind": "deliver_requested"}
            fx.wait_for(lambda: len(branches()) == len(before) + 1, "the chosen branch")
            assert set(branches()) - before == {fields["New branch"]}, branches()
            fx.wait_for(lambda: not workers(), "the delivering worker to finish")
            reason(h.review("deliver result two"), "unchanged")
            reason(h.review("read result three"), "missing")
            # A new first page looks again.
            card = h.review("results")
            assert [text for _, text in card.fields] == [
                "Triple a number, version three.",
                "Triple a number, version two.",
            ], card
            fx.ask(env, action="discard", run=night[2], confirmed=True)
            reason(h.review("read result one"), "missing")
        # The project moves on. The change that is left follows it, as a new
        # run that asks nobody.
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            assert "Your project moved on" not in private(h.review("read result one"))
            reason(h.review("bring result one up to date"), "unchanged")
        was = fx.git(source, "rev-parse", "HEAD").strip()
        (source / "moved.md").write_text("Moved on.\n")
        fx.git(source, "add", "-A")
        fx.git(source, "commit", "-q", "-m", "Move on")
        with host(env) as h:
            start(h, "ai_glasses", "goals")
            reason(h.review("bring result one up to date"), "denied")
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            read = h.review("read result one")
            assert private(read)["Your project moved on"] == "Bring result 1 up to date", read
            item = h.pick(read, len(read.fields) - 1)
            assert item.review and item.title == "Bring this change up to date?", item
            assert "It asks no model" in item.note and private(item)["Goal"] == "Triple a number, version two.", item
            assert h.confirm(item) == {"kind": "refresh_requested"}
            runs = lambda: fx.ask(env, action="runs", project=project)["runs"]
            fx.wait_for(lambda: runs()[0]["id"] not in night and runs()[0]["state"] == "verified", "the change on the newer commit")
            fx.wait_for(lambda: not workers(), "that worker to finish")
            moved = runs()[0]["id"]
            # The new one stands in for the one it came from.
            assert [text for _, text in h.review("results").fields] == ["Triple a number, version two."]
            reason(h.review("bring result one up to date"), "unchanged")
        fx.ask(env, action="discard", run=moved, confirmed=True)

        # Two results fall behind. One phrase brings both along, and nothing
        # that was not read out.
        night.append(finished("Triple a number, version four."))
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            assert private(h.review("results"))["Your project moved on"] == "Bring 1 result up to date"
        (source / "moved.md").write_text("Moved on twice.\n")
        fx.git(source, "commit", "-q", "-a", "-m", "Move on again")
        with host(env) as h:
            start(h, "ai_glasses", "goals")
            assert "Your project moved on" not in private(h.review("results"))
            reason(h.review("bring everything up to date"), "denied")
        both = {"Change 1": "Triple a number, version two.", "Change 2": "Triple a number, version four."}
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            item = h.review("bring everything up to date")
            assert item.review and item.title == "Bring 2 finished changes up to date?" and dict(item.fields) == both, item
            newest = fx.ask(env, action="refresh", run=night[-1])["id"]
            reason(h.confirm(item), "stale", True)
        fx.ask(env, action="discard", run=newest, confirmed=True)
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            read = h.review("results")
            item = h.pick(read, len(read.fields) - 1)
            assert item.review and dict(item.fields) == both, item
            known = {r["id"] for r in runs()}
            assert h.confirm(item) == {"kind": "refresh_requested"}
            fx.wait_for(lambda: not workers() and len(runs()) == len(known) + 2, "both changes on the newest commit")
            came = [r for r in runs() if r["id"] not in known]
            assert [r["state"] for r in came] == ["verified", "verified"], came
            assert "Your project moved on" not in private(h.review("results"))
            reason(h.review("bring everything up to date"), "unchanged")
        for one in [r["id"] for r in came] + night[3:]:
            fx.ask(env, action="discard", run=one, confirmed=True)
        fx.git(source, "reset", "-q", "--hard", was)
        for one in night[:2]:
            fx.ask(env, action="discard", run=one, confirmed=True)

        # Work that Formation found by itself can hold several improvements.
        # Its owner takes one out from a private session and keeps the rest.
        ideas = {"triple": 3, "quadruple": 4}
        goals = {name: f"calc.{name}(n) returns {k} * n." for name, k in ideas.items()}
        shift = [{"goal": goal, "why": "It is missing."} for goal in goals.values()]

        def made(name):
            k = ideas[name]
            text = fx.TRIPLE_TEST.replace("triple", name).replace("Tripling", name.title())
            text = text.replace("12", str(4 * k)).replace("-3", str(-k))
            return fx.scripted(
                ("script: scout", fx.EVIDENCE),
                (
                    "script: planner",
                    {
                        "answer": "criteria",
                        "criteria": fx.criteria([("unit", "fails")], [fx.write(f"tests/test_calc_{name}.py", text)]),
                    },
                ),
                ("script: builder", fx.change(code[name], f"Adds {name}.")),
                ("script: reviewer", {"answer": "review", "verdict": "accept", "findings": ["It meets the criteria."]}),
            )["replies"]

        code = {"triple": fx.GOOD, "quadruple": fx.GOOD.replace("3 * n", "n * 3") + "\n\ndef quadruple(n):\n    return 4 * n\n"}
        found = fx.scripted(
            ("script: scout", fx.EVIDENCE),
            ("script: planner", {"answer": "survey", "ideas": shift}),
            ("script: scout", fx.EVIDENCE),
            ("script: planner", {"answer": "survey", "ideas": []}),
        )
        batch, _, _ = fx.call(
            env,
            action="begin",
            project=project,
            goal="Find what matters.",
            policy={"shift": {"most": 4, "minutes": 0}, "consults": 40, "rehearse": True, "preapproved": True},
            script={**found, "parts": [made("triple"), made("quadruple")]},
        )
        assert batch["state"] == "verified" and [p["done"] for p in batch["parts"]] == [True, True], batch
        with host(env) as h:
            start(h, "ai_glasses", "goals")
            h.review("results")
            read = h.review("read result one")
            private(read)
            reason(h.review("leave out improvement two"), "denied")
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            h.review("results")
            read = h.review("read result one")
            labels = [name for name, _ in read.fields]
            assert dict(read.fields)["Improvement 2"] == "Adds quadruple.", read
            reason(h.review("leave out improvement three"), "missing")
            # The second also rewrites a line of the first, so the first cannot go.
            # The run's status says so.
            read = h.review("read result one")
            item = h.pick(read, labels.index("Improvement 1"))
            fields = dict(item.fields)
            assert item.review and item.title == "Leave this improvement out?", item
            assert fields["Leaves out 1"] == "Adds triple." and fields["Keeps 2"] == "Adds quadruple.", fields
            assert h.confirm(item) == {"kind": "leave_requested"}
            fx.wait_for(
                lambda: "The finished work is as it was." in fx.ask(env, action="run", run=batch["id"])["journal"][-1]["summary"]
                and not workers(),
                "the refusal",
            )
            fields = dict(h.review("run status").fields)
            assert "changes the same lines as improvement 1" in fields["Nothing left out"], fields
            stale = h.review("leave out improvement two")
            with closing(sqlite3.connect(ledger)) as db, db:
                db.execute("UPDATE runs SET updated=updated+1 WHERE id=?", (batch["id"],))
            reason(h.confirm(stale), "stale", end=True)
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            item = h.review("Leave out improvement two.")
            assert dict(item.fields)["Leaves out 2"] == "Adds quadruple.", item
            assert h.confirm(item) == {"kind": "leave_requested"}
            fx.wait_for(
                lambda: [p["done"] for p in fx.ask(env, action="run", run=batch["id"])["parts"]] == [True, False]
                and fx.ask(env, action="run", run=batch["id"])["state"] == "verified"
                and not workers(),
                "the others to pass",
            )
            fields = private(h.review("run status"))
            assert fields["Improvements"] == "1 done, 1 left out" and "Nothing left out" not in fields, fields
            reason(h.review("leave out improvement one"), "unchanged")
        fx.ask(env, action="discard", run=batch["id"], confirmed=True)

        # Two models made the same change in a race. The owner hears what each
        # did and why one was kept, and keeps the other one from here.
        pair = [{"client": "claude"}, {"client": "codex"}]
        race = fx.ask(
            env, action="begin", project=project, goal=fx.GOAL, policy={"race": pair, "consults": 20, "review": "off"}
        )
        fx.reply(env, race["id"], race["step"], "someone", **fx.EVIDENCE)
        step = fx.ask(env, action="run", run=race["id"])["step"]
        # This project grants one check.
        triple = fx.criteria([("unit", "fails")], tests=[fx.write("tests/test_triple.py", fx.TRIPLE_TEST)], protect=["tests"])
        fx.reply(env, race["id"], step, "someone", answer="criteria", criteria=triple)
        longer = fx.CALC + "\n\ndef triple(n):\n    result = n + n\n    return result + n\n"
        for racer, text in zip(fx.ask(env, action="run", run=race["id"])["racers"], (longer, fx.GOOD), strict=True):
            one = fx.ask(env, action="run", run=racer["run"])
            did = fx.change(text, f"Added by {racer['by']}.")
            fx.reply(env, one["id"], one["step"], racer["by"], **did)
        state = lambda: fx.ask(env, action="run", run=race["id"])
        assert state()["state"] == "verified" and [r["kept"] for r in state()["racers"]] == [False, True], state()
        with host(env) as h:
            start(h, "ai_glasses", "goals")
            h.review("results")
            private(h.review("read result one"))
            reason(h.review("keep the change by model one"), "denied")
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            h.review("results")
            read = h.review("read result one")
            fields = private(read)
            assert fields["Model 1"].startswith("Claude Code, ") and "smallest change" in fields["Why this one"], fields
            reason(h.review("keep the change by model three"), "missing")
            reason(h.review("keep the change by model two"), "unchanged")
            read = h.review("read result one")
            item = h.pick(read, [name for name, _ in read.fields].index("Model 1"))
            fields = dict(item.fields)
            assert item.review and item.title == "Keep this model's change instead?", item
            assert "Added by Claude Code." in fields["Keeps"] and "Added by Codex." in fields["Instead of"], fields
            assert h.confirm(item) == {"kind": "keep_requested"}
            fx.wait_for(lambda: state()["racers"][0]["kept"] and state()["state"] == "verified" and not workers(), "the other change")
            item = h.review("keep the change by model two")
            with closing(sqlite3.connect(ledger)) as db, db:
                db.execute("UPDATE runs SET updated=updated+1 WHERE id=?", (race["id"],))
            reason(h.confirm(item), "stale", end=True)
        fx.ask(env, action="discard", run=race["id"], confirmed=True)

        # A session also ends the wait for a subscription client. The client
        # is synthetic and holds its answer until it is stopped.
        profile = ledger.parent
        (profile / "claude/config").mkdir(parents=True, mode=0o700, exist_ok=True)
        (profile / "claude").chmod(0o700)
        client = home / "claude-client"
        client.write_text(CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}"))
        client.chmod(0o700)
        (profile / "claude/claude").symlink_to(client)
        (profile / "claude/synthesis").write_text(json.dumps(fx.EVIDENCE))
        (profile / "claude/hold").touch()
        asked = fx.ask(env, action="begin", project=project, goal=fx.GOAL)
        assert asked["state"] == "waiting", asked
        consult = fx.start(
            env, action="consult", run=asked["id"], step=asked["step"], advisor={"client": "claude"}
        )
        fx.wait_for(
            lambda: fx.ask(env, action="run", run=asked["id"]).get("asking") == "Claude Code",
            "the request to leave",
        )
        fx.wait_for((profile / "claude/requests").exists, "the client to receive it")
        with host(env) as h:
            start(h, "ai_glasses", "goals")
            card = h.review("run status")
            private(card)
            item = h.review("stop the run")
            assert item.review and item.title == "Stop this development run?", item
            assert h.confirm(item) == {"kind": "stop_requested"}
        view, _, _ = fx.finish(consult)
        assert view["state"] == "stopped" and "asking" not in view and view["consults"] == 1, view
        steps = [step["summary"] for step in view["journal"]]
        assert "Whether it was counted is not known." in steps[-2], steps
        assert len((profile / "claude/requests").read_text().splitlines()) == 1
        fx.ask(env, action="discard", run=asked["id"], confirmed=True)

        # A larger goal waits for its owner. They hear every part and start
        # them from a private session. Nothing recorded or said does it alone.
        goals = ["Triple a number.", "Say so in the notes."]
        split = fx.scripted(
            ("script: scout", fx.EVIDENCE), ("script: planner", {"answer": "split", "parts": goals})
        )
        whole = fx.ask(
            env, action="begin", project=project, goal=fx.GOAL, policy={"parts": 4, "review": "off"}, script=split
        )
        assert whole["ask"]["ask"] == "approve", whole
        with host(env) as h:
            start(h, "ai_glasses", "goals")
            card = h.review("run status")
            fields = private(card)
            assert fields["State"] == "Waiting for you to approve its parts" and not card.review, fields
            assert [fields["Part 1"], fields["Part 2"]] == goals, fields
            for text in ("approve the parts", {"action": "approve_parts"}):
                reason(h.review(text), "denied")
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            for text in ("yes", "confirm", "approve", "approve the run"):
                reason(h.review(text), "ambiguous")
            stale = h.review("approve the parts")
            assert stale.review and stale.title == "Start these parts?", stale
            assert [text for name, text in stale.fields if name.startswith("Part ")] == goals, stale.fields
            # The run moved on after the card was read, so the card is void.
            with closing(sqlite3.connect(ledger)) as db, db:
                db.execute("UPDATE runs SET updated=updated+1 WHERE id=?", (whole["id"],))
            reason(h.confirm(stale), "stale", end=True)
            assert not workers() and fx.ask(env, action="run", run=whole["id"])["ask"]["ask"] == "approve"
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            item = h.review("start the parts")
            assert h.confirm(item) == {"kind": "approve_requested"}
        fx.wait_for(
            lambda: fx.ask(env, action="run", run=whole["id"]).get("ask", {}).get("ask") == "part" and not workers(),
            "the first part to open",
        )
        view = fx.ask(env, action="run", run=whole["id"])
        assert view["current"]["goal"] == goals[0] and view["current"]["ask"]["ask"] == "evidence", view["current"]
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            private(h.review("run status"))
            reason(h.review("approve the parts"), "unchanged")
        fx.ask(env, action="discard", run=whole["id"], confirmed=True)

        # Work the owner saved to repeat can be started once from a private
        # session, after it was read out with whom it asks and what it may use.
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            assert h.review("start the repeated work") == {"kind": "no_run"}
        looking = {"shift": {"most": 3, "minutes": 60}, "consults": 20}
        fx.ask(
            env,
            action="repeat",
            project=project,
            goal=fx.GOAL,
            policy=looking,
            advisor={"client": "claude"},
            every={"days": 1, "at": 120},
        )
        (profile / "claude/hold").touch()
        already = len((profile / "claude/requests").read_text().splitlines())
        with host(env) as h:
            start(h, "ai_glasses", "goals")
            reason(h.review("start the repeated work"), "denied")
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            for text in ("repeat", "start the queue", "start a run"):
                reason(h.review(text), "ambiguous")
            item = h.review("start the repeated work")
            fields = dict(item.fields)
            assert item.review and item.title == "Do this repeated work once now?", item
            assert fields["Goal"] == fx.GOAL and fields["Answers"] == "Claude Code", fields
            assert fields["Limits"] == "At most 20 model requests. Up to 3 improvements. None starts after 60 minutes.", fields
            assert not workers() and fx.ask(env, action="queue")["items"] == []
            assert h.confirm(item) == {"kind": "repeat_requested"}
        try:
            fx.wait_for(
                lambda: len((profile / "claude/requests").read_text().splitlines()) == already + 1,
                "the repeated work to ask",
            )
        except AssertionError as e:
            raise AssertionError(str(e), fx.ask(env, action="queue")) from None
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            assert dict(h.review("queue status").fields)["This project"] == "0 waiting, 1 running"
            reason(h.review("start the repeated work"), "unchanged")
            assert h.confirm(h.review("stop the queue")) == {"kind": "stop_requested"}
        fx.wait_for(lambda: not workers(), "the queue to stop")
        [entry] = fx.ask(env, action="queue")["items"]
        assert entry["outcome"] == "stopped", entry
        fx.ask(env, action="discard", run=entry["run"], confirmed=True)

        # A new goal, spoken in a private session. Whom it asks and how much
        # it may use were decided on a trusted screen. Without that nothing
        # can be confirmed, and a changed decision has to be heard again.
        spoken, said = "Say in the notes what triple does.", "start work on "
        with host(env) as h:
            start(h, "ai_glasses", "goals")
            reason(h.review(said + spoken), "denied")
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            item = h.review(said + spoken)
            assert item.title == "New work is off here" and not item.review, item
        permit = dict(
            action="allow_spoken", project=project, policy={"consults": 6}, advisor={"client": "claude"}, reviewer={"client": "codex"}
        )
        fx.ask(env, **permit, daily=2)
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            item = h.review(said + spoken)
            assert item.review and item.title == "Start this new work?", item
            fx.ask(env, **permit, daily=1)
            reason(h.confirm(item), "stale", end=True)
        assert not workers()
        already = len((profile / "claude/requests").read_text().splitlines())
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            # A picture from the glasses is cleaned first and named on the card.
            [shot] = fx.ask(env, action="attach", files=[{"name": "view.png", "data": base64.b64encode(png(320, 200)).decode()}])["files"]
            item = h.review({"action": "start_work", "goal": spoken, "attached": [shot]})
            fields = dict(item.fields)
            assert fields == {
                "Goal": spoken,
                "Files that go along": "view.png",
                "Answers": "Claude Code",
                "Reviews": "Codex",
                "Limits": "At most 6 model requests.",
                "Today": "0 of 1 started",
            }, fields
            assert "The queue is stopped. This starts it again" in item.note, item
            assert h.confirm(item) == {"kind": "work_requested"}
        try:
            fx.wait_for(
                lambda: len((profile / "claude/requests").read_text().splitlines()) == already + 1, "the new goal to ask"
            )
        except AssertionError as e:
            raise AssertionError(str(e), fx.ask(env, action="queue")) from None
        [entry] = [i for i in fx.ask(env, action="queue")["items"] if i["state"] == "running"]
        assert entry["goal"] == spoken and entry["policy"]["consults"] == 6 and entry["policy"]["attached"] == [shot], entry
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            item = h.review(said + "something else entirely.")
            assert item.title == "Today's goals are used" and not item.review, item
            assert h.confirm(h.review("stop the queue")) == {"kind": "stop_requested"}
        fx.wait_for(lambda: not workers(), "the queue to stop")
        fx.ask(env, action="discard", run=entry["run"], confirmed=True)
        fx.ask(env, action="dequeue", item=entry["id"])

        # The same for a time of day. It is read back with that time, a worker
        # waits for it, and nobody is asked before. A stop takes it back.
        fx.ask(env, **permit, daily=5)
        already = len((profile / "claude/requests").read_text().splitlines())
        soon = time.localtime(time.time() + 3 * 3600)
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            for text, why in (("start work at seven on ", "ambiguous"), ("start work at 25:00 on ", "ambiguous")):
                reason(h.review(text + spoken), why)
            item = h.review(f"start work at {time.strftime('%H:%M', soon)} on {spoken}")
            assert item.review and time.strftime("%H:%M", soon) in dict(item.fields)["Starts"], item
            assert "starts by itself if this computer is on" in item.note and not workers(), item
            assert h.confirm(item) == {"kind": "work_requested"}
        fx.wait_for(lambda: fx.ask(env, action="queue")["working"], "a worker that waits for the time")
        [entry] = [i for i in fx.ask(env, action="queue")["items"] if i["state"] == "queued"]
        assert entry["state"] == "queued" and entry["due"]["at"] > time.time() + 3600, entry
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            assert time.strftime("%H:%M", soon) in dict(h.review("queue status").fields)["Next start here"]
            assert h.confirm(h.review("stop the queue")) == {"kind": "stop_requested"}
        fx.wait_for(lambda: not workers(), "the queue to stop")
        [entry] = [i for i in fx.ask(env, action="queue")["items"] if i["state"] == "queued"]
        assert "due" not in entry and len((profile / "claude/requests").read_text().splitlines()) == already, entry
        fx.ask(env, action="dequeue", item=entry["id"])

        # Asking for changes to a finished result is new work. It needs what its
        # owner allowed ahead of time, and it is read back with the result it
        # changes. Nothing said starts it alone.
        night = [finished(f"Triple a number, version {n}.") for n in ("four", "five")]
        fx.ask(env, action="end_spoken", project=project)
        note = "Refuse fractions, and say why."
        words = f"ask for changes to result two: {note}"
        with host(env) as h:
            start(h, "ai_glasses", "goals")
            reason(h.review(words), "denied")
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            for text in ("ask for changes", "ask for changes to result two", "change result two"):
                assert h.review(text)["kind"] == "rejected", text
            item = h.review(words)
            assert item.title == "New work is off here" and not item.review, item
        permit = dict(
            action="allow_spoken", project=project, policy={"consults": 60, "parts": 3}, advisor={"client": "claude"}, reviewer={"client": "codex"}
        )
        fx.ask(env, **permit, daily=3)
        asked = lambda: len((profile / "claude/requests").read_text().splitlines())
        already = asked()
        gates = lambda: [r.parent for r in ledger.with_name("workbench").glob("*/cache/kept/ready") if not (r.parent / "go").exists()]
        assert not gates(), gates()
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            reason(h.review("ask for changes to result twelve: anything"), "missing")
            # A search is numbered like the results, and reading goes on from it.
            found = h.review("find results about version four")
            assert [v for _, v in found.fields] == ["Triple a number, version four."] and not found.review, found
            assert dict(h.review("read result one").fields)["Goal"] == "Triple a number, version four."
            reason(h.review("read result two"), "missing")
            assert h.review("find results about nowhere at all").title == "Nothing found"
            used = h.review("how much have I used")
            assert used.title == "Use in the last 7 days" and "Claude Code" in str(used.fields), used
            private(h.review("results"))
            stale = h.review(words)
            fx.ask(env, **permit, daily=4)
            reason(h.confirm(stale), "stale", end=True)
        assert not workers() and asked() == already
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            private(h.review("results"))
            item = h.review(words)
            fields = dict(item.fields)
            assert item.review and item.title == "Ask for these changes?", item
            assert fields["Change"] == note and fields["Finished result"] == "Triple a number, version four.", fields
            assert fields["Today"] == "2 of 4 started" and fields["Answers"] == "Claude Code", fields
            # It is one piece, so it gets no more requests than one piece does.
            assert fields["Limits"] == "At most 12 model requests.", fields
            assert h.confirm(item) == {"kind": "work_requested"}
        # The new copy already holds the finished result, so its gate has to open.
        fx.wait_for(gates, "the change to reach its gate")
        for gate in gates():
            (gate / "go").write_text("")
        try:
            fx.wait_for(lambda: asked() == already + 1, "the change to be asked for")
        except AssertionError as e:
            raise AssertionError(str(e), fx.ask(env, action="queue")) from None
        [entry] = [i for i in fx.ask(env, action="queue")["items"] if i["state"] == "running"]
        assert entry["goal"] == note and entry["revises"] == night[0], entry
        assert entry["policy"]["consults"] == 12 and not entry["policy"].get("parts"), entry
        view = fx.ask(env, action="run", run=entry["run"])
        assert view["revises"]["run"] == night[0], view
        with host(env) as h:
            start(h, "ai_glasses", "projects")
            # The run at work is the latest one now, and it is not finished.
            reason(h.review(f"ask for changes: {note}"), "unchanged")
            assert h.confirm(h.review("stop the queue")) == {"kind": "stop_requested"}
        fx.wait_for(lambda: not workers(), "the queue to stop")
        fx.ask(env, action="discard", run=entry["run"], confirmed=True)
        fx.ask(env, action="dequeue", item=entry["id"])
        fx.ask(env, action="end_spoken", project=project)
        for one in night:
            fx.ask(env, action="discard", run=one, confirmed=True)

        fx.ask(env, action="discard", run=run, confirmed=True)
        fx.ask(env, action="unlink", project=project, confirmed=True)
    finally:
        for worker in fx.STARTED:
            if worker.poll() is None:
                worker.kill()
        for pid in detached:
            try:
                os.killpg(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        subprocess.run(["chmod", "-R", "u+rwX", str(home)], check=False)
    print(
        "A run was read with the narrowest grant, stopped from a screenless review and resumed by a detached worker to a verified patch. A session also stopped a request to a synthetic client in flight, and started the parts of a larger goal once its owner had heard them, and work they had saved to repeat. A new goal started only where they had allowed it, as it was read back and once that day. Several finished changes were listed and read, and the one chosen by number went on a branch while another finished. Changes to a finished result were read back with it and started from it. Words alone, a narrower grant and a stale card changed nothing."
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", type=Path, default=local.WORKER)
    parser.add_argument("--previous", type=Path)
    parser.add_argument("--measured", action="store_true")
    parser.add_argument(
        "--runs",
        action="store_true",
        help="Only the development run controls. Their checks need the user's "
        "systemd service manager, so use this outside the offline namespace.",
    )
    options = parser.parse_args()
    local.WORKER = options.worker.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="formation-controls-") as folder:
        base = Path(folder)
        if options.runs:
            runs(base / "runs")
        else:
            for test in (flow, invalid, replay, isolation, browse, wearable, history, stop):
                test(base / test.__name__)
            older(
                base / "previous",
                options.previous.resolve(strict=True) if options.previous else None,
            )
            if options.measured:
                measurement(base / "measurement")
