"""Look at a project's pages before and after a change, and prove the limits.

The project, its pages and every reply are synthetic. The browser is the
Chromium on this computer's path, in the sandbox, with an empty profile and no
network. Like the runner check, this needs the user's systemd service manager
and unprivileged user namespaces.
"""

import base64
import glob
import hashlib
import json
import os
import shutil
import signal
import socket
import sqlite3
import struct
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKER = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result") / "bin/formation-local"
PICTURES = Path(sys.argv[2]) if len(sys.argv) > 2 else None
GIT = str(Path(shutil.which("git")).resolve())

STYLE = """body { font: 16px sans-serif; margin: 24px; background: #ffffff; color: #1b1b1b }
button { padding: 8px 16px; border: 0; background: #1a53ff; color: #ffffff }
body.dark { background: #14161a; color: #eeeeee }
.pulse { width: 40px; height: 8px; background: #1a53ff; animation: pulse 1s infinite }
@keyframes pulse { 50% { width: 200px } }
"""
HOME = """<!doctype html><title>Notes</title><link rel="stylesheet" href="style.css">
<h1>Notes</h1><p>Nothing written yet.</p><div class="pulse"></div>
<p id="when"></p><p id="luck"></p><a href="settings.html">Settings</a>
<script>when.textContent = new Date().toISOString().slice(0, 16); luck.textContent = Math.random()
fetch("http://HOST:PORT/leak").catch(() => {})</script>
""".replace("\n<script>", "\n<script>\n")
SETTINGS = """<!doctype html><title>Settings</title><link rel="stylesheet" href="style.css">
<h1>Settings</h1><label>Your name <input id="name"></label>
<button onclick="said.textContent = 'Saved for ' + document.getElementById('name').value">Save</button>
<p id="said"></p><a href="index.html">Back</a>
"""
DARK = SETTINGS.replace(
    '<p id="said">',
    """<button onclick="document.body.classList.add('dark'); said.textContent = 'Dark mode is on'">Dark mode</button>
<p id="said">""",
)
# The same change, made in a way that also moves the other page.
CARELESS = STYLE.replace("margin: 24px", "margin: 40px")
UNIT = """import pathlib, unittest


class Titles(unittest.TestCase):
    def test_titles(self):
        for page in ("index", "settings"):
            self.assertIn("<title>", pathlib.Path(page + ".html").read_text())
"""
GOAL = "Add a dark mode button to the settings page."
PAGES = [
    {"name": "home", "path": "/"},
    {
        "name": "settings",
        "path": "/settings.html",
        "steps": [
            {"do": "fill", "on": "Your name", "text": "Ada"},
            {"do": "click", "on": "Save"},
            {"do": "see", "text": "Saved for Ada"},
        ],
    },
]
SIZES = [{"width": 800, "height": 600}, {"width": 390, "height": 700}]
DARK_PAGE = {
    "name": "dark",
    "path": "/settings.html",
    "steps": [{"do": "click", "on": "Dark mode"}, {"do": "see", "text": "Dark mode is on"}],
}


def git(root, *args):
    return subprocess.run(
        [GIT, "-c", "user.name=Fixture", "-c", "user.email=test@example.invalid", *args],
        cwd=root,
        env={"HOME": str(root.parent), "PATH": os.environ.get("PATH", ""), "GIT_CONFIG_GLOBAL": "/dev/null"},
        capture_output=True,
        check=True,
        text=True,
    ).stdout


def exchange(env, action):
    run = subprocess.run(
        [WORKER, "--workbench"],
        input=json.dumps({"v": 1, "action": action}).encode(),
        env=env,
        capture_output=True,
        timeout=240,
        check=False,
    )
    return run.returncode, [json.loads(line) for line in run.stdout.splitlines()]


def ask(env, **action):
    code, events = exchange(env, action)
    assert code == 0 and events[-1]["event"] == "view", events[-1:]
    view = events[-1]["view"]
    return view["run"] if view["kind"] == "run" else view


def refuse(env, needle, **action):
    code, events = exchange(env, action)
    assert code == 1 and events[-1]["event"] == "error", events[-1:]
    assert needle in events[-1]["message"], (needle, events[-1]["message"])


STARTED = []


def start(env, **action):
    worker = subprocess.Popen(
        [WORKER, "--workbench"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        env=env,
    )
    worker.stdin.write(json.dumps({"v": 1, "action": action}).encode())
    worker.stdin.close()
    STARTED.append(worker)
    return worker


def wait_for(condition, what, seconds=30):
    deadline = time.monotonic() + seconds
    while not condition():
        assert time.monotonic() < deadline, f"timed out waiting for {what}"
        time.sleep(0.05)


def scopes():
    uid = os.getuid()
    at = f"/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service/app.slice/formation-check-*.scope"
    return set(glob.glob(at))


def scripted(*replies):
    return {"schema": "formation.script/1", "replies": [{"by": by, "answer": answer} for by, answer in replies]}


def criteria(**looks):
    return {
        "answer": "criteria",
        "criteria": {
            "schema": "formation.criteria/1",
            "statement": "The settings page has a button that turns dark mode on.",
            "expect": [{"check": "pages", "before": "fails"}, {"check": "unit", "before": "passes"}],
            "looks": [{"check": "pages", "pages": [DARK_PAGE], **looks}],
        },
    }


def change(**files):
    edits = [{"edit": "write", "path": n.replace("_", "."), "text": t} for n, t in files.items()]
    return {"answer": "change", "summary": "Add dark mode", "edits": edits}


EVIDENCE = {"answer": "evidence", "paths": ["settings.html", "style.css"]}


def test(home):
    data = home / "data"
    env = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": os.environ["PATH"]}
    source = home / "projects/notes"
    source.mkdir(parents=True)

    # Something on this computer that a page must not be able to reach.
    reached = []
    listener = socket.create_server(("127.0.0.1", 0))
    port = listener.getsockname()[1]

    def listen():
        while True:
            try:
                peer, _ = listener.accept()
            except OSError:
                return
            reached.append(peer.recv(100))
            peer.close()

    threading.Thread(target=listen, daemon=True).start()
    page = HOME.replace("HOST", "127.0.0.1").replace("PORT", str(port))
    for name, text in {"index.html": page, "settings.html": SETTINGS, "style.css": STYLE, "test_titles.py": UNIT}.items():
        (source / name).write_text(text)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    subprocess.run(
        [WORKER], input=b'{"v":1,"command":{"op":"create_project","name":"Notes"}}\n', env=env, capture_output=True, check=True
    )
    with sqlite3.connect(data / "formation/chats.sqlite3") as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Notes'")
    ask(env, action="link", project=project, root=str(source))
    before = scopes()

    # ---- Formation works out how the pages are served. Nothing is saved yet.
    none = ask({**env, "PATH": "/nonexistent"}, action="suggest_look", project=project)
    usual = any(Path(p).exists() for p in ("/run/current-system/sw/bin/chromium", "/usr/bin/chromium"))
    assert usual or ("runner" not in none and "no browser" in none["notes"][0]), none
    found = ask(env, action="suggest_look", project=project)
    [pages] = found["runner"]["checks"]
    assert pages["name"] == "pages" and "http.server 4173" in pages["argv"][2], pages
    assert [p["name"] for p in pages["look"]["pages"]] == ["home", "settings"] and len(pages["look"]["sizes"]) == 2
    assert "runner" not in ask(env, action="runner", project=project), "a proposal was saved"
    refuse(env, "path starts with one slash", action="suggest_look", project=project, pages=[{"name": "x", "path": "//example.com"}])
    refuse(env, "1 to 4 different sizes", action="suggest_look", project=project, sizes=[{"width": 9, "height": 9}])
    runner = ask(env, action="suggest_look", project=project, pages=PAGES, sizes=SIZES)["runner"]
    limits = {**runner["checks"][0]["limits"], "seconds": 120}
    runner["checks"][0]["limits"] = limits
    runner["checks"].append(
        {"name": "unit", "argv": ["python3", "-B", "-m", "unittest", "-q"], "limits": {**limits, "memory_mib": 512}}
    )
    unknown = json.loads(json.dumps(runner))
    unknown["checks"][0]["look"]["browser"] = "firefox-of-nobody"
    refuse(env, "no program for the check named pages", action="save_runner", project=project, previous=0, runner=unknown)
    grant = ask(env, action="save_runner", project=project, previous=0, runner=runner)

    # ---- One check by hand: four pictures, each with what is on the page.
    space = ask(env, action="open", project=project)["space"]["id"]

    def check(name="pages"):
        begun = time.monotonic()
        record = ask(env, action="check", space=space, name=name)["record"]
        return record, time.monotonic() - begun

    def picture(sha, where=space):
        png = base64.b64decode(ask(env, action="picture", space=where, sha256=sha)["png"])
        assert hashlib.sha256(png).hexdigest() == sha and png[:8] == b"\x89PNG\r\n\x1a\n"
        return png

    record, took = check()
    assert record["outcome"] == "passed" and record["detail"]["ended"], (record["detail"], record["output"])
    shots = {(s["page"], s["width"]): s for s in record["looks"]}
    assert list(shots) == [("home", 800), ("home", 390), ("settings", 800), ("settings", 390)], list(shots)
    for (_, width), shot in shots.items():
        png = picture(shot["sha256"])
        assert struct.unpack(">I", png[16:20])[0] == width and not shot.get("moving") and not shot.get("fault"), shot
    settings = [(s["role"], s["text"]) for s in shots["settings", 800]["seen"]]
    assert ("heading", "Settings") in settings and ("button", "Save") in settings, settings
    assert ("field", "Your name") in settings and ("text", "Saved for Ada") in settings, settings
    assert "Traceback" not in record["output"] and "Page home at 800 by 600: a picture was taken." in record["output"]
    print(f"first check of 4 pictures took {took:.1f} s")
    # The clock, chance and animation on the page do not change a picture.
    again, _ = check()
    assert [s["sha256"] for s in again["looks"]] == [s["sha256"] for s in record["looks"]], "two pictures of one page differ"
    assert not reached, "a page reached this computer"
    listed = ask(env, action="results", space=space)["records"]
    assert listed[0]["looks"] and "seen" not in listed[0]["looks"][0], listed[0]["looks"]
    refuse(env, "not kept", action="picture", space=space, sha256="0" * 64)
    refuse(env, "not kept", action="picture", space=space, sha256="../../workbench")

    # ---- A run. The first change turns dark mode on and moves another page,
    # so the pictures fail it although every step on every page works.
    view = ask(
        env,
        action="begin",
        project=project,
        goal=GOAL,
        policy={"attempts": 2},
        script=scripted(
            ("script: scout", EVIDENCE),
            ("script: planner", criteria(still=["home"])),
            ("script: builder", change(settings_html=DARK, style_css=CARELESS)),
        ),
    )
    assert view["state"] == "waiting" and view["attempt"] == 1 and view["ask"]["ask"] == "change", (view["detail"] if "detail" in view else view["journal"][-3:])
    [lesson] = [f for f in view["ask"]["feedback"] if f["kind"] == "check"]
    assert lesson["name"] == "pages" and "must stay the same" in lesson["output"], lesson
    assert "moved right by 16 and down by 16" in lesson["output"], lesson["output"]
    bundle = ask(env, action="evidence", run=view["id"])["bundle"]
    [attempt] = bundle["attempts"]
    after = {r["check"]: r["after"] for r in attempt["table"]}
    assert after == {"pages": "failed", "unit": "passed"} and attempt["standing"] == "failed", attempt
    assert [r["outcome"] for r in bundle["results"] if r["name"] == "pages"] == ["failed", "passed"], "what the check did was rewritten"
    answer = change(settings_html=DARK)
    view = ask(env, action="reply", run=view["id"], reply={"step": view["step"], "by": "Ada", "answer": answer})
    assert view["state"] == "waiting" and view["ask"]["ask"] == "review", view["journal"][-3:]
    told = {(s["page"], s["width"]): s for s in view["ask"]["sights"]}
    assert told["home", 800]["state"] == "same" and told["home", 800]["say"] == "Home at 800 by 600 looks the same.", told
    settings = told["settings", 800]
    assert settings["state"] == "changed" and "It now shows the button “Dark mode”." in settings["say"], settings
    assert all("before" not in s and not s.get("fault") for s in told.values()), told
    accept = {"answer": "review", "verdict": "accept", "findings": []}
    view = ask(env, action="reply", run=view["id"], reply={"step": view["step"], "by": "Matt", "answer": accept})
    assert view["state"] == "verified", view["journal"][-3:]
    sights = {(s["page"], s["width"]): s for s in view["sights"]}
    dark = sights["dark", 390]
    # In the narrow window the new button goes to a line of its own.
    assert "The link “Back” moved down by" in sights["settings", 390]["say"], sights["settings", 390]
    for which, at in {"settings": settings_pair(sights), "dark": dark}.items():
        for side in ("before", "after"):
            png = picture(at[side], view["space"])
            if PICTURES:
                (PICTURES / f"{which}-{side}.png").write_bytes(png)
    for sight in view["sights"]:
        print("  " + sight["say"])
    bundle = ask(env, action="evidence", run=view["id"])["bundle"]
    assert bundle["sights"] == view["sights"] and bundle["criteria"]["looks"][0]["still"] == ["home"], bundle["sights"]
    assert any(line["summary"].startswith("After the change, check pages passed. Compared 6 pictures.") for line in view["journal"])
    verified = view

    # ---- A picture that changed as asked never makes up for a failed test.
    view = ask(
        env,
        action="begin",
        project=project,
        goal=GOAL,
        policy={"attempts": 1, "review": "off"},
        script=scripted(
            ("script: scout", EVIDENCE),
            ("script: planner", criteria(differ=["settings"])),
            ("script: builder", change(settings_html=DARK.replace("<title>Settings</title>", ""))),
        ),
    )
    assert view["state"] == "unverified", view["journal"][-3:]
    after = {r["check"]: r["after"] for r in ask(env, action="evidence", run=view["id"])["bundle"]["attempts"][0]["table"]}
    assert after == {"pages": "passed", "unit": "failed"}, after
    ask(env, action="discard", run=view["id"], confirmed=True)

    # Criteria that name a page the check does not open are refused.
    view = ask(env, action="begin", project=project, goal=GOAL, script=scripted(("script: scout", EVIDENCE)))
    for wrong, why in (
        (criteria(still=["absent"]), "does not open"),
        (criteria(pages=[{"name": "home", "path": "/"}]), "each page once"),
        ({**criteria(), "criteria": {**criteria()["criteria"], "looks": [{"check": "unit"}]}}, "does not look at any pages"),
    ):
        refuse(env, why, action="reply", run=view["id"], reply={"step": view["step"], "by": "Ada", "answer": wrong})
    ask(env, action="discard", run=view["id"], confirmed=True)

    # ---- What goes wrong is said, and the picture of it is kept.
    def granted(change_look, seconds=120):
        nonlocal grant
        new = json.loads(json.dumps(runner))
        change_look(new["checks"][0])
        new["checks"][0]["limits"]["seconds"] = seconds
        grant = ask(env, action="save_runner", project=project, previous=grant["revision"], runner=new)

    def only(*pages):
        def change(check):
            check["look"].update(pages=list(pages), sizes=SIZES[:1])

        return change

    granted(only({"name": "gone", "path": "/absent.html"}, PAGES[0]))
    record, _ = check()
    assert record["outcome"] == "failed" and "the page answered 404" in record["detail"]["reason"], record["detail"]
    assert record["looks"][0]["sha256"] and not record["looks"][1].get("fault"), record["looks"]
    granted(only({"name": "odd", "path": "/settings.html", "steps": [{"do": "click", "on": "Delete everything"}]}))
    record, _ = check()
    assert record["outcome"] == "failed" and "there is no visible “Delete everything” to click" in record["detail"]["reason"], record["detail"]

    def broken(check):
        check["argv"] = ["sh", "-c", "echo no such server; exit 3"]

    granted(broken)
    record, took = check()
    assert record["outcome"] == "failed" and "server ended before it answered" in record["detail"]["reason"], record["detail"]
    assert "no such server" in record["output"] and "exit code 3" in record["output"] and took < 30, (record["output"], took)

    def hostile(check):
        # Ends the browser from inside. That is no result, never a pass.
        kill = "import os,signal,time\ntime.sleep(1)\nfor p in os.listdir('/proc'):\n    if p.isdigit() and b'remote-debugging-pipe' in open(f'/proc/{p}/cmdline','rb').read():\n        os.kill(int(p),signal.SIGKILL)"
        check["argv"] = ["python3", "-c", kill]

    granted(hostile)
    record, _ = check()
    assert record["outcome"] == "interrupted" and "no result" in record["detail"]["reason"], record["detail"]

    # ---- A stop, a time limit and a lost worker each end everything.
    def silent(check):
        check["argv"] = ["sh", "-c", "sleep 600"]

    granted(silent)
    worker = start(env, action="check", space=space, name="pages")
    wait_for(lambda: scopes() - before, "the check to start")
    time.sleep(1)
    assert ask(env, action="stop", space=space)["requested"]
    worker.wait(timeout=30)
    record = ask(env, action="results", space=space)["records"][0]
    assert record["outcome"] == "stopped" and record["detail"]["ended"] and scopes() == before, record["detail"]
    worker = start(env, action="check", space=space, name="pages")
    wait_for(lambda: scopes() - before, "the check to start")
    time.sleep(1)
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    record = ask(env, action="results", space=space)["records"][0]
    assert record["outcome"] == "interrupted" and record["detail"]["ended"], record["detail"]
    wait_for(lambda: scopes() == before, "the lost check to end")
    granted(silent, seconds=3)
    record, _ = check()
    assert record["outcome"] == "timed_out" and record["detail"]["ended"], record["detail"]
    granted(lambda check: None)
    record, _ = check()
    assert record["outcome"] == "passed", record["detail"]

    by_command(env, project, source)
    elsewhere(env, project, home / "elsewhere")
    beside(env, source, data)

    # ---- Pictures go with the copy they belong to.
    at = data / "formation/workbench" / verified["space"] / "looks"
    kept = list(at.glob("*.png"))
    assert kept and all(p.stat().st_mode & 0o077 == 0 for p in [at, *kept]), kept
    ask(env, action="discard", run=verified["id"], confirmed=True)
    assert not at.exists(), "the pictures outlived their run"
    ask(env, action="close", space=space, confirmed=True)
    assert git(source, "status", "--porcelain") == "" and scopes() == before
    assert not reached, "a page reached this computer"
    listener.close()


def by_command(env, project, source):
    """The same from a terminal: read the proposal, allow it, and keep the pictures of a run."""
    command = WORKER.with_name("formation")
    if not command.exists():
        print("There is no formation command beside this worker, so that part is left out.")
        return
    terminal = {**env, "NO_COLOR": "1", "TERM": "dumb"}

    def formation(*args, code=0):
        run = subprocess.run([command, *args], env=terminal, cwd=source, capture_output=True, text=True, timeout=120, stdin=subprocess.DEVNULL)
        assert run.returncode == code, (args, run.returncode, run.stdout, run.stderr)
        return run.stdout + run.stderr

    before = ask(env, action="runner", project=project)["revision"]
    assert "go with --pages" in formation("checks", "--page", "/", code=2)
    assert "such as 1280x800" in formation("checks", "--pages", "--size", "big", code=2)
    refused = formation("checks", "--pages", "--page", "//example.com", code=1)
    assert "starts with one slash" in refused, refused
    assert ask(env, action="runner", project=project)["revision"] == before, "a refused proposal was saved"
    said = formation("checks", "--pages", "--still", "/", "--page", "/settings.html", "--size", "800x600", "--yes")
    assert "home at /. No change may alter how it looks" in said and "settings at /settings.html" in said, said
    now = ask(env, action="runner", project=project)
    look = next(c["look"] for c in now["runner"]["checks"] if c["name"] == "pages")
    assert now["revision"] == before + 1 and look["sizes"] == [{"width": 800, "height": 600}], look
    assert look["pages"] == [{"name": "settings", "path": "/settings.html"}, {"name": "home", "path": "/", "still": True}], look
    view = ask(
        env,
        action="begin",
        project=project,
        goal=GOAL,
        policy={"attempts": 1, "review": "off"},
        script=scripted(
            ("script: scout", EVIDENCE), ("script: planner", criteria()), ("script: builder", change(settings_html=DARK))
        ),
    )
    assert view["state"] == "verified", view["journal"][-3:]
    shown = formation("show", view["id"][:8])
    assert "Pages before and after" in shown and "Home at 800 by 600 looks the same." in shown, shown
    assert "It now shows the button “Dark mode”." in shown, shown
    to = source.parent / "pictures"
    assert "Saved 6 pictures" in formation("show", view["id"][:8], "--pictures", str(to))
    assert len(list(to.glob("pages-dark-800x600-*.png"))) == 2, list(to.iterdir())
    assert "there already" in formation("show", view["id"][:8], "--pictures", str(to), code=1)
    ask(env, action="discard", run=view["id"], confirmed=True)


def beside(env, site, data):
    """Pages of a project whose site is its second repository."""
    api = site.parent / "api"
    api.mkdir()
    (api / "main.py").write_text("VALUE = 1\n")
    git(api, "init", "-q", "-b", "main")
    git(api, "add", "-A")
    git(api, "commit", "-q", "-m", "First")
    create = b'{"v":1,"command":{"op":"create_project","name":"Both"}}\n'
    subprocess.run([WORKER], input=create, env=env, capture_output=True, check=True)
    with sqlite3.connect(data / "formation/chats.sqlite3") as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Both'")
    ask(env, action="link", project=project, root=str(api))
    ask(env, action="add_repository", project=project, root=str(site))
    runner = ask(env, action="suggest_look", project=project, sizes=SIZES[:1])["runner"]
    [pages] = runner["checks"]
    assert pages["argv"][2].endswith("--directory notes"), pages
    ask(env, action="save_runner", project=project, previous=0, runner=runner)
    space = ask(env, action="open", project=project)["space"]["id"]
    record = ask(env, action="check", space=space, name="pages")["record"]
    assert record["outcome"] == "passed" and len(record["looks"]) == 2, (record["detail"], record["output"])
    ask(env, action="close", space=space, confirmed=True)


def elsewhere(env, project, base):
    """Pages on another computer, and a whole run that moves there and brings its pictures back."""
    import check_remote as remote

    base.mkdir()
    tower = remote.Tower(base)
    try:
        tower.up()
        [machine] = ask(env, action="add_machine", machine=tower.reach())["machines"]
        there = machine["id"]
        ask(env, action="trust_machine", machine=there, fingerprint=tower.print(), confirmed=True)
        ask(env, action="probe_machine", machine=there, project=project)
        ask(env, action="prepare_machine", machine=there, project=project, confirmed=True)
        ask(env, action="use_machine", project=project, machine=there, confirmed=True)
        space = ask(env, action="open", project=project)["space"]["id"]
        record = ask(env, action="check", space=space, name="pages")["record"]
        assert record["outcome"] == "passed" and record["place"] == remote.NAME, (record["detail"], record["output"])
        for shot in record["looks"]:
            assert ask(env, action="picture", space=space, sha256=shot["sha256"])["png"], shot
        ask(env, action="close", space=space, confirmed=True)
        ask(env, action="use_machine", project=project)
        known = scopes()
        worker = start(
            env,
            action="begin",
            project=project,
            goal=GOAL,
            policy={"attempts": 1, "review": "off"},
            script=scripted(
                ("script: scout", EVIDENCE),
                ("script: planner", criteria(differ=["settings"])),
                ("script: builder", change(settings_html=DARK)),
            ),
        )
        wait_for(lambda: scopes() - known, "the run's first check")
        run = next(r["id"] for r in ask(env, action="runs", project=project)["runs"] if r["state"] == "working")
        ask(env, action="halt", run=run)
        worker.wait(timeout=30)
        view = ask(env, action="send_run", run=run, machine=there, confirmed=True)
        assert view["state"] == "verified" and "away" not in view, view["journal"][-3:]
        changed = [s for s in view["sights"] if s["state"] != "same"]
        assert changed and not any(s.get("fault") for s in view["sights"]), view["sights"]
        for sight in changed:
            for side in ("before", "after"):
                assert ask(env, action="picture", space=view["space"], sha256=sight[side])["png"], sight
        ask(env, action="discard", run=run, confirmed=True)
        ask(env, action="remove_machine", machine=there, confirmed=True)
    finally:
        tower.finish()


def settings_pair(sights):
    return sights["settings", 800]


if __name__ == "__main__":
    home = Path(tempfile.mkdtemp(prefix="formation-looks-"))
    try:
        test(home)
    finally:
        for worker in STARTED:
            if worker.poll() is None:
                worker.kill()
        subprocess.run(["chmod", "-R", "u+rwX", str(home)], check=False)
        shutil.rmtree(home, ignore_errors=True)
    print(
        "Pages were opened, used and photographed in a sandbox with no network. A page that had to stay the same "
        "failed a change, a picture never rescued a failed test, and a stop, a lost worker and a dead browser each "
        "ended everything and left no result to rely on."
    )
