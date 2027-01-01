"""One live development run: real models answer, Formation does the rest.

Formation asks the owner's signed-in Claude Code client, or an API account the
owner chose for this run, for every reply. This
script stands in for the owner. It makes a disposable profile and clone, links
the clone, grants the runner, sets the subscription limits, starts one run and
sends `consult`. It writes no reply, repairs none and never answers for a
model. It stops as soon as a request's outcome is uncertain.

The conversation library and the workbench ledger are disposable. Only the
managed Claude profile is real. It is mounted at its usual place in a private
mount namespace, so its sign-in is used where it is and copied nowhere.

This spends included subscription usage, and API credit when a route is named
anthropic_api or openai_api. Formation reads the key itself from the place given
by --key and holds each request against --ceiling. This script never opens it.
It never runs without --live, and it
is not part of any test suite.

A model is NAME for Claude Code, ROUTE:NAME for an API account, or `auto` to let
Formation pick one for each request. Without --among that never costs money.

Usage:
    nix build .#local-worker -o result-live-worker
    nix build .#self-runner -o result-self-runner
    python3 -B scripts/live_run.py result-live-worker --live --goal-file GOAL \
        --proposer claude-sonnet-5-6 --reviewer claude-haiku-5-5 \
        --consults 8 --allow local/src --allow local/tests --out DIRECTORY
"""

import argparse
import datetime
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from formation_controls.control_host import Host
from demo_self_development import Formation, git, refs, scopes, sha, state

ROOT = Path(__file__).resolve().parents[1]
INSIDE = "FORMATION_LIVE_INSIDE"


def enter(home):
    """Run this script again where only the client's profile is the real one."""
    real = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share") / "formation/claude"
    if real.is_symlink() or not real.is_dir():
        raise SystemExit("Set up and sign in the managed Claude profile first. See scripts/claude_profile.sh.")
    place = home / "data/formation/claude"
    place.mkdir(parents=True, mode=0o700)
    # An update may have removed the client this profile was connected to.
    # FORMATION_LIVE_CLAUDE then names another copy of the unmodified client.
    client = os.environ.get("FORMATION_LIVE_CLAUDE") or real / "claude"
    if not Path(client).exists():
        raise SystemExit("Claude Code moved. Connect it again, or name its program in FORMATION_LIVE_CLAUDE.")
    (place / "claude").symlink_to(Path(client).resolve())
    for part in ("config", "work"):
        (place / part).mkdir(mode=0o700)
    for folder in (home, home / "data", home / "data/formation"):
        folder.chmod(0o700)
    keep = ("PATH", "LANG", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS")
    env = {key: os.environ[key] for key in keep if key in os.environ} | {"HOME": str(home), INSIDE: str(home)}
    env["FORMATION_LIVE_HOME"] = str(Path.home())
    script = (
        'for part in config work; do mount --bind "$1/$part" "$2/$part"; done; shift 2; '
        'exec setpriv --bounding-set=-all --inh-caps=-all --ambient-caps=-all -- "$@"'
    )
    command = ["unshare", "-Um", "--map-current-user", "--keep-caps", "bash", "--norc", "-ec", script, "bash"]
    return subprocess.run(
        [*command, str(real), str(place), sys.executable, "-B", *sys.argv], env=env, check=False
    ).returncode


def advisor(name):
    if name == "auto":
        return {"client": "auto"}
    client, _, model = name.rpartition(":")
    return {"client": client or "claude", "model": model}


def choosing(options):
    return {"choosing": {"among": options.among}} if options.among else {}


def spoken(worker, env, formation, project, goal, options):
    """Begin the goal the way an owner without a display would: a private
    session hears it, reads it back and starts it once it is confirmed."""
    formation.ask(
        action="allow_spoken",
        project=project,
        daily=1,
        policy={"attempts": options.attempts, "consults": options.consults, "allow": options.allow} | choosing(options),
        advisor=advisor(options.proposer),
        reviewer=advisor(options.reviewer),
    )
    heard = session(worker, env, f"start work on {goal}", "work_requested")
    end = time.monotonic() + 1800
    while time.monotonic() < end:
        # The session never waits for the worker it started, so the goal joins
        # the queue a moment later.
        entry = next(iter(formation.ask(action="queue")["items"]), {})
        if entry.get("state") in ("done", "failed"):
            assert "run" in entry, entry
            return heard, formation.ask(action="run", run=entry["run"]), entry.get("note", "")
        time.sleep(2)
    raise SystemExit("The spoken goal did not end in half an hour. Its worker was left alone.")


def session(worker, env, words, answer):
    """One command in a private glasses session, reviewed and confirmed."""
    with Host(worker, env["XDG_DATA_HOME"], lambda: True) as host:
        opened = host.open("ai_glasses", "projects", 60)
        assert opened["kind"] == "opened", opened
        card = host.review(words)
        assert getattr(card, "review", False), card
        print(f"  heard {card.title} {json.dumps(dict(card.fields))}", flush=True)
        reply = host.confirm(card)
        assert reply == {"kind": answer}, reply
        return {"title": card.title, "fields": dict(card.fields), "note": card.note, "answer": answer}


def choice(formation, run, options):
    """Show whoever judges the finished shift its whole patch, and wait for the
    numbers to leave out, one JSON list for each try. An empty one ends it."""
    out, answer = Path(options.out).resolve(), Path(options.choose).resolve()
    out.mkdir(parents=True, exist_ok=True)
    tries = []
    end = time.monotonic() + 3600
    while time.monotonic() < end:
        view = formation.ask(action="run", run=run)
        (out / "finished.json").write_text(json.dumps(view, indent=2) + "\n")
        (out / "finished.patch").write_text(formation.ask(action="evidence", run=run)["bundle"]["patch"])
        for part in view["parts"]:
            if part["done"]:
                patch = formation.ask(action="evidence", run=part["run"])["bundle"]["patch"]
                (out / f"finished-{part['run'][:8]}.patch").write_text(patch)
        print(f"  waiting for the numbers to leave out in {answer}", flush=True)
        while not answer.exists() and time.monotonic() < end:
            time.sleep(1)
        if not answer.exists():
            break
        numbers = json.loads(answer.read_text())
        answer.unlink()
        if not numbers:
            break
        before = time.monotonic()
        code, events = formation.send({"action": "leave_out", "run": run, "numbers": numbers, "confirmed": True}, check=False)
        now = formation.ask(action="run", run=run)
        said = events[-1].get("message") if code else events[-1].get("say", "")
        done = [i for i, p in enumerate(now["parts"], 1) if p["done"]]
        tries.append(
            {"numbers": numbers, "left_out": not code, "said": said, "stand": done, "state": now["state"], "seconds": round(time.monotonic() - before)}
        )
        print(f"  {json.dumps(tries[-1])}", flush=True)
    return tries


def live(home, options):
    started = time.monotonic()
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(home / "data"),
        "LANG": "C.UTF-8",
        "PATH": os.pathsep.join(p for p in os.get_exec_path() if os.path.isabs(p)),
    }
    worker = str(Path(options.package).resolve() / "bin/formation-local")
    origin = refs(ROOT)
    clone = home / "formation"
    # Where this computer's own tools keep what they already downloaded.
    real = Path(os.environ["FORMATION_LIVE_HOME"])
    env |= {"CARGO_HOME": str(real / ".cargo"), "GOMODCACHE": str(real / "go/pkg/mod")}
    if options.project:
        # Another disposable project, with whatever its tools installed.
        shutil.copytree(options.project, clone, symlinks=True)
    else:
        git(ROOT, "clone", "-q", "--no-hardlinks", str(ROOT), str(clone))
        git(clone, "checkout", "-q", "--detach", options.base)
    before = state(clone)

    def main(**command):
        run = subprocess.run(
            [worker],
            input=(json.dumps({"v": 1, "command": command}) + "\n").encode(),
            env=env,
            capture_output=True,
            check=True,
        )
        return [json.loads(line) for line in run.stdout.splitlines()][-1]

    main(op="create_project", name="Formation")
    # The owner's limits: only Claude Code, and no more than this run's cap.
    policy = main(op="subscriptions")["policy"]
    saved = main(
        op="set_subscriptions",
        revision=policy["revision"],
        settings=policy["settings"] | {"daily": [0, options.consults * (1 + len(options.then)), 0]},
        clear_blocks=[False] * 3,
    )
    assert saved["policy"]["settings"]["daily"] == [0, options.consults * (1 + len(options.then)), 0], saved
    library = home / "data/formation/chats.sqlite3"
    with sqlite3.connect(library) as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Formation'")

    formation = Formation(worker, env)
    accounts = {a["provider"]: a for a in formation.ask(action="accounts")["accounts"]}
    for place in options.key:
        provider, _, path = place.partition("=")
        formation.ask(
            action="save_account",
            provider=provider,
            previous=accounts[provider]["revision"],
            enabled=True,
            key_file=path,
            monthly=options.ceiling,
        )
    if options.key:
        limits = main(op="limits", project=project)
        caps = {"profile": options.ceiling, "project": options.ceiling, "comparison": "0"}
        main(op="set_limits", project=project, revision=limits["revision"], caps=caps)
    formation.ask(action="link", project=project, root=str(clone))
    if options.runner:
        runner = json.loads(Path(options.runner).read_text())
    else:
        # What an owner would grant: Formation's own suggestion.
        offer = formation.ask(action="suggest", project=project, prepare=True)
        print("  suggested", [c["name"] for c in offer.get("runner", {}).get("checks", [])], offer["notes"], flush=True)
        runner = offer["runner"]
    grant = formation.ask(action="save_runner", project=project, previous=0, runner=runner)
    scopes_before = scopes()
    offers = []
    if "auto" in (options.proposer, options.reviewer):
        # What each route offers and whom it would ask. This asks no model.
        shown = formation.ask(action="choices", project=project, policy=choosing(options), refresh=True)
        offers = shown["offers"]
        print(f"  choices {json.dumps(shown['choices'])}", flush=True)
    goal = Path(options.goal_file).read_text().strip()
    said = []
    if options.spoken:
        heard, view, note = spoken(worker, env, formation, project, goal, options)
        said.append(heard)
    else:
        view = formation.ask(
            action="begin",
            project=project,
            goal=goal,
            policy={"attempts": options.attempts, "consults": options.consults, "allow": options.allow, "parts": options.parts}
            | choosing(options)
            | ({"race": [advisor(name) for name in options.race], "parts": 0} if options.race else {})
            | ({"shift": {"most": options.shift, "minutes": options.minutes}, "preapproved": True} if options.shift else {}),
        )
    run = view["id"]
    proposer, reviewer = advisor(options.proposer), advisor(options.reviewer)
    ended, approved = "", []
    if options.spoken and view["state"] != "verified":
        ended = note or "The run waits for its owner."
    if options.shift or options.race:
        # Formation itself decides when a shift or a race asks again and ends.
        everyone = {"advisor": proposer, "reviewer": reviewer}
        code, events = formation.send(
            {"action": "consult", "run": run, "step": view["step"], "rounds": options.consults, **everyone},
            check=False,
        )
        for event in events[:-1]:
            if event["event"] == "stage":
                print(f"  {event['say']}", flush=True)
        view = formation.ask(action="run", run=run)
        if code or view["state"] == "waiting":
            ended = events[-1].get("message") or "The run waits for its owner."
    def onward(run, view):
        """Send one request after another until the run ends or has to stop."""
        nonlocal approved
        ended, unusable = "", 0
        while view["state"] == "waiting":
            if view["ask"]["ask"] == "approve":
                # The owner's part. This script accepts what was proposed as it stands.
                approved = view["ask"]["parts"]
                print(f"  approved {json.dumps(approved)}", flush=True)
                view = formation.ask(action="approve", run=run, step=view["step"], confirmed=True)
                continue
            if view["consults"] >= options.consults:
                ended = "The run's request cap was reached."
                break
            step = view["step"]
            front = view["current"]["id"] if view["ask"]["ask"] == "part" else run
            code, events = formation.send(
                {
                    "action": "consult",
                    "run": run,
                    "step": step,
                    "advisor": proposer,
                    "reviewer": reviewer,
                    "rounds": 1,
                },
                check=False,
            )
            if code or events[-1]["event"] != "view":
                ended = f"Formation refused to ask: {events[-1].get('message', 'no reason given')}"
                break
            view = events[-1]["view"]["run"]
            last = formation.ask(action="evidence", run=front)["bundle"]["exchanges"][-1]
            print(f"  request {json.dumps(last)}", flush=True)
            if last["used"]:
                unusable = 0
                continue
            # Known outcome: the client reported what it used. Anything else is
            # uncertain, and an uncertain request is never repeated.
            if last["sent"] and "output_tokens" not in last:
                ended = "A request's outcome is uncertain, so nothing more was sent."
                break
            unusable += 1
            if not last["sent"] or unusable >= 2:
                ended = "The client gave no usable reply."
                break
        return view, ended

    if not (options.shift or options.race or options.spoken):
        view, ended = onward(run, view)
    earlier = []
    for note in options.then:
        # The owner read the finished result and wants something different.
        if view["state"] != "verified":
            break
        done = formation.ask(action="evidence", run=run)["bundle"]
        kept = ("run", "goal", "state", "criteria", "table", "attempts", "opinions", "exchanges", "journal", "files", "patch")
        earlier.append({k: done[k] for k in kept})
        print(f"  asked for changes: {note}", flush=True)
        view = formation.ask(action="revise", run=run, note=note)
        run = view["id"]
        view, ended = onward(run, view)

    followed = None
    if options.meanwhile and view["state"] == "verified":
        # The owner's project moves on while the result waits.
        git(clone, "apply", "--index", str(Path(options.meanwhile).resolve()))
        git(clone, "commit", "-q", "-m", "Move on")
        before = state(clone)
        done = formation.ask(action="evidence", run=run)["bundle"]
        kept = ("run", "goal", "state", "criteria", "table", "attempts", "opinions", "exchanges", "journal", "files", "patch")
        followed = {"project_change": Path(options.meanwhile).read_text(), "earlier": {k: done[k] for k in kept}}
        code, events = formation.send({"action": "refresh", "run": run}, check=False)
        if code:
            followed["refused"] = events[-1]["message"]
            print(f"  {events[-1]['message']}", flush=True)
            view = formation.ask(action="refresh", run=run, redo=True)
        else:
            view = events[-1]["view"]["run"]
        run = view["id"]
        view, ended = onward(run, view)

    chosen = None
    if options.choose and view["state"] == "verified" and sum(p["done"] for p in view["parts"]) > 1:
        chosen = choice(formation, run, options)
    bundle = formation.ask(action="evidence", run=run)["bundle"]
    view = formation.ask(action="run", run=run)
    unchanged = state(clone) == before
    parts = []
    for portion in view.get("parts", []):
        for made in dict.fromkeys([*portion.get("failed", []), portion.get("run")]):
            if made:
                piece = formation.ask(action="evidence", run=made)["bundle"]
                kept = ("goal", "state", "exchanges", "criteria", "table", "beside", "attempts", "opinions", "journal", "files")
                parts.append({"part": portion["goal"], "why": portion.get("why", ""), "left_out": portion.get("left", ""), "joined": portion["done"] and made == portion["run"]} | {k: piece[k] for k in kept if k in piece})
    racers = []
    for racer in view.get("racers", []):
        made = formation.ask(action="evidence", run=racer["run"])["bundle"]
        kept = ("exchanges", "attempts", "opinions", "table", "beside", "journal", "patch")
        racers.append(racer | {k: made[k] for k in kept if k in made})
    branch = ""
    if view["state"] == "verified":
        if options.spoken:
            said.append(session(worker, env, "put the run on a branch", "deliver_requested"))
            for _ in range(60):
                view = formation.ask(action="run", run=run)
                if view.get("delivered"):
                    break
                time.sleep(0.5)
        else:
            view = formation.ask(action="deliver", run=run, branch="", confirmed=True)
        branch = view["delivered"]["branch"]
        Path(options.out).mkdir(parents=True, exist_ok=True)
        git(clone, "bundle", "create", "-q", str(Path(options.out).resolve() / "result.bundle"), branch)
    with sqlite3.connect(library) as db:
        starts = dict(db.execute("SELECT origin,sum(starts) FROM native_usage GROUP BY origin"))
        blocked = [row[0] for row in db.execute("SELECT origin FROM native_limits WHERE blocked=1")]
    if "exchanges" not in bundle:
        raise SystemExit(f"The run ended before any model was asked. {ended}")
    record = {
        "schema": "formation.live-run/1",
        "label": "live",
        "date_local": datetime.date.today().isoformat(),
        "worker": Path(worker).resolve().parents[1].name,
        "runner_digest": grant["digest"],
        "base_commit": before["head"],
        "goal": bundle["goal"],
        "state": bundle["state"],
        "stage": view["stage"],
        "simulated": bundle["simulated"],
        "ended": ended or "The run finished.",
        "models": {"proposer": options.proposer, "reviewer": options.reviewer, **({"race": options.race} if options.race else {})},
        "routes": sorted({advisor(options.proposer)["client"], advisor(options.reviewer)["client"]}),
        **({"offers": offers} if offers else {}),
        "accounts": [
            {k: a[k] for k in ("provider", "monthly", "spent", "held", "requests") if k in a}
            for a in formation.ask(action="accounts")["accounts"]
        ],
        "requests_admitted": starts,
        "clients_paused_by_a_warning": blocked,
        "parts_approved_by_this_script": approved,
        **({"private_session": said} if said else {}),
        **({"owner_left_out": chosen} if chosen is not None else {}),
        **({"changed_results": earlier, "asked_for_then": options.then} if options.then else {}),
        **({"brought_up_to_date": followed} if followed else {}),
        "parts": parts,
        **({"racers": racers} if racers else {}),
        "exchanges": bundle["exchanges"],
        "authors": bundle["authors"],
        "criteria": bundle["criteria"],
        "criteria_digest": bundle["criteria_digest"],
        "table": bundle["table"],
        "beside": bundle.get("beside", []),
        "altered": bundle.get("altered", []),
        "searching": bundle.get("searching", []),
        "attempts": bundle["attempts"],
        "opinions": bundle["opinions"],
        "journal": bundle["journal"],
        "results": [
            {
                "check": r["name"],
                "checkpoint": r["checkpoint"][:12],
                "outcome": r["outcome"],
                "reason": r["detail"]["reason"],
                "output_tail": r["output"][-3000:] if r["outcome"] != "passed" else "",
            }
            for r in bundle["results"]
        ],
        "patch_sha256": bundle["patch_sha256"],
        "branch": branch,
        "files": bundle["files"],
        "wall_seconds": round(time.monotonic() - started),
        "preservation": {
            "linked_clone_unchanged": unchanged,
            "this_repository_refs_unchanged": refs(ROOT) == origin,
            "check_scopes_left": len(scopes() - scopes_before),
        },
        "done_by_this_script": (
            "Made the disposable profile and clone, linked it, granted the runner, set the limits, wrote the "
            "goal, chose the models and sent each consult. It supplied no reply. It approved proposed parts unread."
        ),
    }
    out = Path(options.out)
    out.mkdir(parents=True, exist_ok=True)
    (out / "record.json").write_text(json.dumps(record, indent=2) + "\n")
    (out / "run.patch").write_text(bundle["patch"])
    if bundle["patch"]:
        assert sha(bundle["patch"]) == bundle["patch_sha256"]
    # The open request and the raw ledger, to study what the models did.
    (out / "view.json").write_text(json.dumps(view, indent=2) + "\n")
    with sqlite3.connect(home / "data/formation/workbench.sqlite3") as source, sqlite3.connect(out / "ledger.sqlite3") as copy:
        source.backup(copy)
    print(json.dumps({key: record[key] for key in ("state", "stage", "ended", "wall_seconds", "preservation")}, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("package", help="a built package root holding bin/formation-local")
    parser.add_argument("--live", action="store_true", required=True, help="confirm that real requests may be sent")
    parser.add_argument("--goal-file", required=True)
    parser.add_argument("--proposer", required=True)
    parser.add_argument("--reviewer", required=True)
    parser.add_argument("--among", action="append", default=[], help="a route an automatic choice may take, paid ones included")
    parser.add_argument("--key", action="append", default=[], help="PROVIDER=/full/path or PROVIDER=/full/path#NAME")
    parser.add_argument("--ceiling", default="2", help="US dollars for each API account and for the day")
    parser.add_argument("--consults", type=int, required=True)
    parser.add_argument("--attempts", type=int, default=3)
    parser.add_argument("--parts", type=int, default=0, help="let a model split the goal into at most this many parts")
    parser.add_argument("--race", action="append", default=[], help="A model that races for the goal. Name 2 to 4.")
    parser.add_argument("--shift", type=int, default=0, help="let Formation find the work itself, up to this many improvements")
    parser.add_argument("--then", action="append", default=[], help="once it is verified, ask for this change to the result")
    parser.add_argument("--meanwhile", help="once it is verified, commit this patch to the clone and bring the result up to date")
    parser.add_argument("--choose", help="after a shift, wait up to an hour for this file to hold the improvements to leave out")
    parser.add_argument("--spoken", action="store_true", help="begin and deliver it from a private glasses session")
    parser.add_argument("--minutes", type=int, default=0, help="start nothing new in a shift after this long")
    parser.add_argument("--allow", action="append", default=[])
    parser.add_argument("--base", default="HEAD")
    parser.add_argument("--project", help="another disposable repository, instead of a clone of this one")
    parser.add_argument("--runner", help="a runner file. Without one, Formation's own suggestion is granted")
    parser.add_argument("--out", required=True)
    options = parser.parse_args()
    if options.spoken and (options.shift or options.parts):
        parser.error("A spoken goal is one run.")
    if options.then and (options.spoken or options.choose):
        parser.error("--then follows an ordinary run.")
    if options.proposer == options.reviewer != "auto":
        parser.error("The reviewer must be another model.")
    if INSIDE in os.environ:
        live(Path(os.environ[INSIDE]), options)
    else:
        with tempfile.TemporaryDirectory(prefix="formation-live-", ignore_cleanup_errors=True) as temp:
            raise SystemExit(enter(Path(temp)))
