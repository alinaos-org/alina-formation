"""Use Formation from a phone: pair it, start, approve, read, deliver and stop.

A private Chromium the size of a phone drives the page, and requests made by
hand try what a page never would. Every model client is a synthetic script.
Tailscale and the push service are stand-ins too, so nothing leaves this
computer, no service is installed and no setting of it changes.

  python3 scripts/check_phone.py [PACKAGE] [--pictures FOLDER]
"""

import base64
import contextlib
import http.client
import http.server
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

import check_cli as cli
import check_cycle as cyc
import check_shift as shift
from check_attach import png
from check_cycle import CALC, GOOD, ROOT, git, wait_for

ARGS = sys.argv[1:]
PICTURES = Path(ARGS.pop(ARGS.index("--pictures") + 1)).resolve() if "--pictures" in ARGS else None
PACKAGE = Path(next((a for a in ARGS if not a.startswith("--")), ROOT / "result")).resolve()
BIN = PACKAGE / "bin"
TRIPLE = cli.TRIPLE
QUADRUPLE = shift.IDEAS["quadruple"][0]
# Text from a goal is only ever text, wherever the page shows it.
TRAP = TRIPLE if PICTURES else f"{TRIPLE} <img src=x onerror=\"document.title='broken'\"><b>bold</b>"

TAILSCALE = """#!{python}
import json, pathlib, sys
here = pathlib.Path({folder!r})
a = sys.argv[1:]
with (here / "tailscale-asked").open("a") as f:
    print(" ".join(a), file=f)
serve = json.loads((here / "serve.json").read_text())
if a == ["status", "--json"]:
    print(json.dumps({{"BackendState": "Running", "Self": {{"DNSName": "computer.tail1.ts.net."}}, "CertDomains": ["computer.tail1.ts.net"]}}))
elif a == ["serve", "status", "--json"]:
    print(json.dumps(serve))
elif a[:2] == ["serve", "--bg"]:
    if (here / "refuse").exists():
        sys.exit("Access denied: serve config denied")
    port = a[2].split("=")[1]
    serve["TCP"][port] = {{"HTTPS": True}}
    serve["Web"]["computer.tail1.ts.net:" + port] = {{"Handlers": {{"/": {{"Proxy": a[3]}}}}}}
elif a[0] == "serve" and a[2] == "off":
    port = a[1].split("=")[1]
    del serve["TCP"][port], serve["Web"]["computer.tail1.ts.net:" + port]
else:
    sys.exit("not expected: " + " ".join(a))
(here / "serve.json").write_text(json.dumps(serve))
"""
# Set up before Formation came, and never Formation's to change.
THEIRS = {
    "TCP": {"443": {"HTTPS": True}},
    "Web": {"computer.tail1.ts.net:443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:9"}}}},
    "AllowFunnel": {"computer.tail1.ts.net:443": True},
}

# What a browser does with its alerts, by another implementation: RFC 8291 to
# open one and RFC 8292 to see who signed it.
BROWSER = """
const c = require("crypto"), fs = require("fs");
const b = (t) => Buffer.from(t, "base64url");
const asked = JSON.parse(fs.readFileSync(0));
if (asked.make) {
  const k = c.createECDH("prime256v1"); k.generateKeys();
  console.log(JSON.stringify({ private: k.getPrivateKey("base64url"), p256dh: k.getPublicKey("base64url"), auth: c.randomBytes(16).toString("base64url") }));
} else {
  const body = b(asked.body), salt = body.subarray(0, 16), n = body[20];
  const theirs = body.subarray(21, 21 + n), sealed = body.subarray(21 + n);
  const k = c.createECDH("prime256v1"); k.setPrivateKey(b(asked.private));
  const mac = (key, ...d) => d.reduce((h, x) => h.update(x), c.createHmac("sha256", key)).digest();
  const one = Buffer.from([1]);
  const ikm = mac(mac(b(asked.auth), k.computeSecret(theirs)), "WebPush: info\\0", k.getPublicKey(), theirs, one);
  const prk = mac(salt, ikm);
  const open = c.createDecipheriv("aes-128-gcm", mac(prk, "Content-Encoding: aes128gcm\\0", one).subarray(0, 16), mac(prk, "Content-Encoding: nonce\\0", one).subarray(0, 12));
  open.setAuthTag(sealed.subarray(-16));
  const text = Buffer.concat([open.update(sealed.subarray(0, -16)), open.final()]);
  const [, t, key] = /^vapid t=([^,]+), k=(.+)$/.exec(asked.signed);
  const [head, claims, mark] = t.split("."), raw = b(key);
  const jwk = { kty: "EC", crv: "P-256", x: raw.subarray(1, 33).toString("base64url"), y: raw.subarray(33).toString("base64url") };
  const good = c.verify("sha256", Buffer.from(head + "." + claims), { key: c.createPublicKey({ key: jwk, format: "jwk" }), dsaEncoding: "ieee-p1363" }, b(mark));
  console.log(JSON.stringify({ text: JSON.parse(text.subarray(0, text.lastIndexOf(2))), claims: JSON.parse(b(claims)), good, key }));
}
"""


def node(asked):
    done = subprocess.run([shutil.which("node"), "-e", BROWSER], input=json.dumps(asked), capture_output=True, text=True, check=False)
    assert done.returncode == 0, done.stderr
    return json.loads(done.stdout)


def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Pushes(http.server.ThreadingHTTPServer):
    """The push service of a browser's maker."""

    def __init__(self):
        self.taken, self.status = [], 201
        outer = self

        class Take(http.server.BaseHTTPRequestHandler):
            def do_POST(self):
                body = self.rfile.read(int(self.headers["Content-Length"]))
                outer.taken.append((self.path, {k.lower(): v for k, v in self.headers.items()}, body))
                self.send_response(outer.status)
                self.send_header("Content-Length", "0")
                self.end_headers()

            def log_message(self, *_):
                pass

        super().__init__(("127.0.0.1", 0), Take)
        threading.Thread(target=self.serve_forever, daemon=True).start()


class Browser:
    """A private Chromium, spoken to over a pipe."""

    def __init__(self, home):
        theirs, self.out = os.pipe()
        self.into, ours = os.pipe()

        def wire():
            # Chromium reads its orders from 3 and answers on 4.
            a, b = os.dup(theirs), os.dup(ours)
            os.dup2(a, 3)
            os.dup2(b, 4)

        program = os.environ.get("CHROMIUM") or shutil.which("chromium") or shutil.which("google-chrome")
        assert program, "Name a Chromium with CHROMIUM"
        self.child = subprocess.Popen(
            [program, "--headless=new", "--no-sandbox", "--disable-gpu", "--remote-debugging-pipe", "--no-first-run",
             "--disable-background-networking", "--disable-component-update", f"--user-data-dir={home}/browser", "about:blank"],
            env={**os.environ, "HOME": str(home)}, close_fds=False, preexec_fn=wire, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )  # fmt: skip
        cyc.STARTED.append(self.child)
        os.close(theirs)
        os.close(ours)
        self.buffer, self.count, self.events = b"", 0, []
        [page] = [t for t in self.say("Target.getTargets")["targetInfos"] if t["type"] == "page"]
        self.session = self.say("Target.attachToTarget", targetId=page["targetId"], flatten=True)["sessionId"]
        for domain in ("Page", "Runtime", "Log", "ServiceWorker"):
            self.do(f"{domain}.enable")
        self.do("Emulation.setDeviceMetricsOverride", width=390, height=844, deviceScaleFactor=2, mobile=True)
        self.do("Emulation.setTouchEmulationEnabled", enabled=True)
        self.look("dark")

    def look(self, scheme):
        self.do("Emulation.setEmulatedMedia", features=[{"name": "prefers-color-scheme", "value": scheme}])

    def read(self):
        while b"\0" not in self.buffer:
            data = os.read(self.into, 1 << 20)
            assert data, "the browser ended"
            self.buffer += data
        line, self.buffer = self.buffer.split(b"\0", 1)
        return json.loads(line)

    def say(self, method, session=None, **params):
        self.count += 1
        order = {"id": self.count, "method": method, "params": params}
        if session:
            order["sessionId"] = session
        os.write(self.out, json.dumps(order).encode() + b"\0")
        while (answer := self.read()).get("id") != self.count:
            self.events.append(answer)
        assert "error" not in answer, (method, answer["error"])
        return answer["result"]

    def do(self, method, **params):
        return self.say(method, self.session, **params)

    def js(self, text):
        done = self.do("Runtime.evaluate", expression=text, awaitPromise=True, returnByValue=True, userGesture=True)
        assert "exceptionDetails" not in done, (text, done["exceptionDetails"])
        return done["result"].get("value")

    def text(self):
        return self.js("document.body?.innerText ?? ''")

    def until(self, needle, seconds=60):
        deadline = time.monotonic() + seconds
        while needle not in (shown := self.text()):
            assert time.monotonic() < deadline, (f"{needle!r} was not shown", shown)
            time.sleep(0.1)
        fields = self.js("[...document.querySelectorAll('input,textarea,select')].map(e => e.value).join()")
        assert not any(w in shown + fields for w in ("undefined", "[object", "NaN")), (shown, fields)
        return shown

    def press(self, label, within="document", seconds=20):
        """Press a button or a link by its words, where a finger would."""
        find = (
            f"[...({within}).querySelectorAll('button,a,summary')]"
            f".find(e => (e.innerText.trim() === {json.dumps(label)} || e.getAttribute('aria-label') === {json.dumps(label)}) && !e.disabled)"
        )
        wait_for(lambda: self.js(f"!!{find}"), f"{label!r} to press in {self.text()!r}", seconds)
        place = self.js(f"(() => {{ const e = {find}; e.scrollIntoView({{block: 'center'}}); const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2, r.width, r.height] }})()")
        assert place[3] >= 24, (label, place)
        for kind in ("mousePressed", "mouseReleased"):
            self.do("Input.dispatchMouseEvent", type=kind, x=place[0], y=place[1], button="left", clickCount=1)

    def confirm(self, label, *parts):
        """Read the question on the screen, and agree."""
        wait_for(lambda: self.js("document.querySelector('dialog').open"), f"a question about {label}: {self.text()!r}")
        shown = self.js("document.querySelector('dialog').innerText")
        for part in parts:
            assert part in shown, (part, shown)
        self.press(label, "document.querySelector('dialog')")

    def fill(self, selector, text):
        self.js(f"(() => {{ const e = document.querySelector({json.dumps(selector)}); e.focus(); e.select(); }})()")
        self.do("Input.insertText", text=text)

    def go(self, place):
        self.js(f"location.hash = {json.dumps(place)}")

    def picture(self, name):
        if PICTURES:
            PICTURES.mkdir(parents=True, exist_ok=True)
            time.sleep(0.3)
            # This computer's name is nobody's business.
            self.js(
                "(() => { const all = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);"
                f" while (all.nextNode()) all.currentNode.data = all.currentNode.data.replaceAll({json.dumps(socket.gethostname())}, 'my-computer'); }})()"
            )
            (PICTURES / f"{name}.png").write_bytes(base64.b64decode(self.do("Page.captureScreenshot", format="png")["data"]))


def locks_agree():
    """The page's program uses the versions the worker was reviewed with."""
    names = lambda crate: set(re.findall(r'name = "([^"]+)"\nversion = "([^"]+)"\nsource = .+\nchecksum = "([^"]+)"', (ROOT / crate / "Cargo.lock").read_text()))
    assert names("phone") and names("phone") <= names("local"), sorted(names("phone") - names("local"))


def test(home):
    locks_agree()
    profile = home / "data/formation"
    tools = home / "bin"
    tools.mkdir()
    (tools / "claude").write_text(cli.synthetic())
    (tools / "tailscale").write_text(TAILSCALE.format(python=sys.executable, folder=str(home)))
    for program in tools.iterdir():
        program.chmod(0o700)
    (home / "serve.json").write_text(json.dumps(THEIRS))
    for sub in ("", "claude", "claude/config"):
        (profile / sub).mkdir(parents=True, exist_ok=True, mode=0o700)
    (profile / "claude/claude").symlink_to(tools / "claude")
    (profile / "claude/config/.credentials.json").write_text("{}")
    split = {"split-whole": {"answer": "split", "parts": [TRIPLE, QUADRUPLE]}, "review-whole": shift.ACCEPT}
    for key, answer in {**shift.ANSWERS, **split}.items():
        (profile / f"claude/answer-{key}").write_text(json.dumps(answer).replace('"unit"', '"python-tests"'))
    room = home / "room"
    (room / "proc/pressure").mkdir(parents=True)
    (room / "proc/meminfo").write_text("MemTotal: 64000000 kB\nMemAvailable: 32000000 kB\n")
    (room / "proc/loadavg").write_text("0.10 0.10 0.10 1/100 1\n")
    (room / "proc/pressure/memory").write_text("some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n")
    services = home / "services"
    services.mkdir()
    pushes = Pushes()
    outside = [p for p in os.environ["PATH"].split(":") if p.startswith("/")]
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(home / "data"),
        "LANG": "C.UTF-8",
        "PATH": ":".join([str(BIN), str(tools), str(ROOT / "result-tools/bin"), *outside]),
        "FORMATION_SYNTHETIC_ROOM": str(room),
        "FORMATION_SYNTHETIC_SERVICES": str(services),
        "FORMATION_SYNTHETIC_PUSH": f"http://127.0.0.1:{pushes.server_port}",
        "GIT_CONFIG_GLOBAL": "/dev/null",
    }
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    first = git(source, "rev-parse", "HEAD").strip()
    scopes = cyc.scopes()
    hold = profile / "claude/hold"

    def formation(*args, code=0):
        run = subprocess.run([cli.FORMATION, *args], env=env, cwd=source, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=240, check=False)
        assert run.returncode == code, (args, run.returncode, run.stdout[-3000:], run.stderr)
        return run.stdout + run.stderr

    def phone(*args):
        """The same with --json."""
        [event] = [json.loads(line) for line in formation("phone", *args, "--json").splitlines()]
        assert event["event"] == "phone", event
        return event

    def sent():
        path = profile / "claude/requests"
        return len(path.read_text().splitlines()) if path.exists() else 0

    here = port()
    own = f"http://localhost:{here}"

    def call(path, body=None, cookie="", raw=False, **headers):
        """One request by hand. Gives the status, the answer and its headers."""
        link = http.client.HTTPConnection("127.0.0.1", here, timeout=60)
        sends = {"Host": f"localhost:{here}", **({"Cookie": f"__Host-formation={cookie}"} if cookie else {})}
        if body is not None:
            sends |= {"Origin": own, "Content-Type": "application/json"}
        sends |= {k.replace("_", "-"): v for k, v in headers.items()}
        sends = {k: v for k, v in sends.items() if v is not None}
        link.request("GET" if body is None else "POST", path, None if body is None else json.dumps(body), sends)
        answer = link.getresponse()
        data = answer.read()
        return answer.status, data if raw else json.loads(data), answer.headers

    def pair(code, name="By hand"):
        status, answer, headers = call("/api/pair", {"code": code, "name": name})
        if status != 200:
            return None
        cookie = headers["Set-Cookie"]
        for part in ("__Host-formation=", "HttpOnly", "Secure", "SameSite=Strict", "Path=/"):
            assert part in cookie, cookie
        return cookie.split("=", 1)[1].split(";")[0]

    def serve():
        host = subprocess.Popen([BIN / "formation-phone", "--serve"], env=env, stdout=subprocess.DEVNULL)
        cyc.STARTED.append(host)

        def up():
            with contextlib.suppress(OSError):
                return call("/", raw=True)[0] == 200

        wait_for(up, "the page")
        return host

    # ---- Off until its owner turns it on, and reached by nobody until then.
    formation("link", ".")
    formation("checks", "--suggest", "--yes")
    assert "is off" in formation("phone") and not phone()["on"]
    assert "is not on" in formation("phone", "pair", code=1)
    assert "Nothing was done. Add --yes" in formation("phone", "on", code=2) and not list(services.iterdir())
    on = phone("on", "--yes", "--local", "--port", str(here))
    assert on["on"] and on["address"] == "" and on["devices"] == [], on
    unit = (services / "formation-phone.service").read_text()
    assert f'ExecStart="{(BIN / "formation-phone").resolve()}" --serve' in unit or f'ExecStart="{BIN}/formation-phone" --serve' in unit, unit
    assert "KillMode=process" in unit and "enable formation-phone.service" in (services / "asked").read_text()
    assert not (home / "tailscale-asked").exists()
    host = serve()
    listening = subprocess.run(["ss", "-Hltn", f"sport = :{here}"], capture_output=True, text=True, check=False).stdout if shutil.which("ss") else "127.0.0.1"
    assert "127.0.0.1" in listening and "0.0.0.0:%d" % here not in listening and "*:" + str(here) not in listening, listening

    # ---- What a stranger, another page or the open internet gets: nothing.
    assert call("/api/board")[0] == 401 and call("/api/board", cookie="a.b")[0] == 401
    act = {"once": "0123456789abcdef", "act": {"do": "stop_queue"}}
    assert call("/api/act", act)[0] == 401
    for wrong in ({"Host": "evil.example"}, {"Host": f"evil.example:{here}"}, {"Tailscale_Funnel_Request": "?1"}):
        assert call("/", **wrong)[0] == 403, wrong
    status, _, headers = call("/", raw=True)
    assert status == 200 and "default-src 'none'" in headers["Content-Security-Policy"] and headers["X-Frame-Options"] == "DENY"
    code = phone("pair")["pair"]["code"]
    for wrong in ({"Origin": None}, {"Origin": "https://evil.example"}, {"Content_Type": "text/plain"}):
        assert call("/api/pair", {"code": code}, **wrong)[0] == 403, wrong
    # Five wrong guesses close the code. It then works for nobody.
    for guess in ("AAAA-AAAA", "BBBB-BBBB", "CCCC-CCCC", "DDDD-DDDD", "EEEE-EEEE"):
        assert pair(guess) is None
    assert pair(code) is None
    # A right one works once.
    code = phone("pair", "--read-only")["pair"]["code"]
    viewer = pair(code.lower().replace("-", ""), "Kitchen\u202e tablet")
    assert viewer and pair(code) is None
    status, view, _ = call("/api/board", cookie=viewer)
    assert status == 200 and [p["name"] for p in view["board"]["projects"]] == ["calculator"] and view["board"]["runs"] == [], view
    assert call("/api/act", act, cookie=viewer)[0] == 403
    assert call("/api/act", act, cookie=viewer, Origin="https://evil.example")[0] == 403
    for path in ("/api/run?run=../../etc", "/api/evidence?run=" + "0" * 32):
        assert call(path, cookie=viewer)[0] == 503, path
    kept = (profile / "phone/state.json").read_text()
    assert viewer.split(".")[1] not in kept and code not in kept and (profile / "phone/state.json").stat().st_mode & 0o77 == 0

    # ---- A phone pairs from the link. The code leaves the address at once.
    browser = Browser(home)
    link = phone("pair")["pair"]["link"]
    assert link.startswith(own + "/#pair="), link
    browser.do("Page.navigate", url=link)
    browser.until("Pair this device")
    assert browser.js("location.href") == own + "/" and browser.js("document.querySelector('#code').value") == link.split("=")[1]
    browser.picture("pair")
    browser.fill("#name", "Synthetic phone")
    browser.press("Pair")
    browser.until("Nothing is going on.")
    assert browser.js("document.cookie") == ""
    devices = {d["name"]: d for d in phone()["devices"]}
    assert set(devices) == {"Kitchen tablet", "Synthetic phone"} and devices["Kitchen tablet"]["read_only"], devices

    # ---- A project takes goals only once its owner arranged that.
    browser.press("New goal")
    browser.until("does not take goals from a phone yet")
    assert "Nothing was done. Add --yes" in formation("phone", "goals", "on", code=2)
    said = formation("phone", "goals", "on", "--yes", "--daily", "6")
    assert "up to 6 goals a day in calculator" in said and "voice and glasses" in said and "claude-haiku-5-5 reviews" in said, said
    browser.until("6 of 6 goals are left for today.")

    # ---- Alerts: another implementation opens them, as a browser would.
    keys = node({"make": True})
    code = phone("pair")["pair"]["code"]
    watcher = pair(code, "Watcher")
    place = {"endpoint": "https://fcm.googleapis.com/fcm/send/watcher", "p256dh": keys["p256dh"], "auth": keys["auth"]}
    for wrong in ({"endpoint": "https://127.0.0.1/x"}, {"endpoint": "http://fcm.googleapis.com/x"}, {"auth": "AAAA"}):
        assert call("/api/alerts", {**place, **wrong}, cookie=watcher)[0] == 400, wrong
    assert call("/api/alerts/test", {}, cookie=watcher)[0] == 409
    assert call("/api/alerts", place, cookie=watcher)[0] == 200
    assert call("/api/alerts/test", {}, cookie=watcher)[0] == 200

    def alert(at, seconds=60):
        wait_for(lambda: len(pushes.taken) > at, "an alert", seconds)
        path, headers, body = pushes.taken[at]
        opened = node({"private": keys["private"], "auth": keys["auth"], "body": base64.urlsafe_b64encode(body).decode().rstrip("="), "signed": headers["authorization"]})
        assert opened["good"] and opened["claims"]["aud"] == "https://fcm.googleapis.com" and "@" not in opened["claims"]["sub"], opened
        assert opened["key"] == call("/api/me", cookie=watcher)[1]["key"] and headers["ttl"] and path == "/fcm/send/watcher"
        return opened["text"]

    assert alert(0)["body"] == "Alerts reach this device."

    # ---- A phone gives a file as its content, and never names one that is here.
    shot = {"name": "view.png", "data": base64.b64encode(png(320, 200)).decode()}
    assert call("/api/attach", shot)[0] == 401 and call("/api/attach", shot, cookie=viewer)[0] == 403
    assert call("/api/attach", {**shot, "path": "/etc/passwd"}, cookie=watcher)[0] == 400
    assert call("/api/attach", {"name": "x", "data": "AAAA"}, cookie=watcher)[0] == 409
    status, answer, _ = call("/api/attach", shot, cookie=watcher)
    assert status == 200 and answer["files"][0]["width"] == 320, answer
    browser.js("""(async () => {
      const c = document.createElement("canvas"); c.width = 2600; c.height = 1300;
      c.getContext("2d").fillRect(0, 0, 900, 900);
      const b = await new Promise((d) => c.toBlob(d, "image/png"));
      const t = new DataTransfer(); t.items.add(new File([b], "screen.png", { type: "image/png" }));
      const i = document.querySelector("#files"); i.files = t.files; i.dispatchEvent(new Event("change"));
    })()""")
    browser.until("These go to every model")
    assert "screen.png" in browser.js("document.querySelector('main').innerText")

    # ---- Start a goal, read what it means first, and watch it work.
    hold.touch()
    browser.fill("#goal", TRAP)
    browser.js("(a => { a.value = '23:59'; a.dispatchEvent(new Event('change', { bubbles: true })); })(document.querySelector('#at'))")
    browser.press("Start at 23:59")
    browser.confirm("Cancel", "starts by itself", "23:59", "claude-sonnet-5-6")
    browser.js("(a => { a.value = ''; a.dispatchEvent(new Event('change', { bubbles: true })); })(document.querySelector('#at'))")
    browser.picture("new-goal")
    browser.press("Start")
    browser.confirm("Cancel", "screen.png", "claude-sonnet-5-6", "claude-haiku-5-5 reviews", "up to 12 requests", "project's text")
    assert sent() == 0 and browser.js("document.querySelector('#goal').value") == TRAP
    browser.press("Start")
    browser.confirm("Start")
    wait_for(lambda: sent() == 1, "the first request")
    shown = browser.until("Working")
    browser.until("Waiting for")
    assert TRAP in shown and browser.js("document.querySelectorAll('main img, main b').length") == 0
    browser.picture("working")

    # ---- The page's own program restarts. Work goes on, and the page comes back.
    host.send_signal(signal.SIGKILL)
    host.wait()
    browser.until("No connection to your computer", 40)
    hold.unlink()
    host = serve()
    browser.until("Ready for you", 120)
    assert browser.js("document.querySelector('#offline').hidden") and browser.js("document.title") != "broken"
    assert sent() == 4
    [run] = [r for r in call("/api/board", cookie=viewer)[1]["board"]["runs"]]
    seen = [json.loads(line) for line in (profile / "claude/pictures").read_text().splitlines()]
    assert len(seen) == 4 and all(len(s) == 1 for s in seen), seen
    assert run["stand"] == "ready", run
    ready = alert(1)
    assert ready["body"] == "1 result is ready." and ready["open"] == f"/#run/{run['id']}" and "triple" not in json.dumps(ready), ready
    browser.picture("home")
    browser.press("Settings")
    browser.until("Turn alerts on")
    browser.picture("settings")

    # ---- Read the result and its change.
    browser.go(f"#run/{run['id']}")
    shown = browser.until("What success means")
    for part in ("Ready. Verified", "python-tests", "Failed", "Passed", "4 requests of 12 used"):
        assert part in shown, (part, shown)
    browser.picture("result")
    browser.press("Read the change")
    shown = browser.until("src/calc.py")
    for part in ("accepted change 1", "+def triple(n):", "+    return 3 * n"):
        assert part in shown, (part, shown)
    browser.picture("change")
    browser.go(f"#run/{run['id']}")

    # ---- Put it on a branch and take it back, each confirmed.
    browser.press("Put it on a branch")
    browser.confirm("Put it on a branch", "nothing is pushed", "formation/")
    browser.until("On a branch.")
    [branch] = [b.strip(" *") for b in git(source, "branch").splitlines() if "main" not in b]
    assert git(source, "show", f"{branch}:src/calc.py") == GOOD and git(source, "rev-parse", "HEAD").strip() == first
    browser.press("Take the branch back")
    browser.confirm("Take the branch back", branch)
    browser.until("Ready. Verified")
    assert git(source, "branch", "--list", branch) == ""

    # ---- A request by hand: once for each name, never on an old page, and
    # never more than this page offers.
    page = call(f"/api/run?run={run['id']}", cookie=watcher)[1]
    marks = {c["do"]: c["mark"] for c in page["can"]}
    assert set(marks) == {"deliver", "revise"} and "packet" not in json.dumps(page["run"]), page["can"]
    deliver = {"once": "a" * 32, "act": {"do": "deliver", "run": run["id"], "mark": marks["deliver"]}}
    told = [call("/api/act", deliver, cookie=watcher) for _ in range(2)]
    assert [t[0] for t in told] == [200, 200] and told[0][1] == told[1][1], told
    status, answer, _ = call("/api/act", {**deliver, "once": "b" * 32}, cookie=watcher)
    assert status == 409 and "changed since you read it" in answer["error"], answer
    for wrong in (
        {"do": "discard", "run": run["id"], "confirmed": True},
        {"action": "discard", "run": run["id"], "confirmed": True},
        {"do": "start", "project": run["project"], "goal": TRIPLE, "mark": "x", "advisor": {"client": "openai_api"}},
        {"do": "start", "project": run["project"], "goal": TRIPLE, "mark": "x", "start": {"at": 60}},
    ):
        assert call("/api/act", {"once": "c" * 32, "act": wrong}, cookie=watcher)[0] == 400, wrong
    start = {"do": "start", "project": run["project"], "goal": TRIPLE, "mark": "0" * 64}
    assert call("/api/act", {"once": "d" * 32, "act": start}, cookie=watcher)[0] == 409 and sent() == 4
    formation("undo", run["id"], "--yes")

    # ---- A goal in parts waits for its owner, who changes the list first.
    at = len(pushes.taken)
    formation("improve", "--yes", "--split", "3", "Give the calculator triple and quadruple functions.", code=3)
    need = alert(at, 90)
    assert need["body"] == "1 run needs you.", need
    browser.go("#")
    browser.until("Needs you")
    browser.picture("needs-you")
    browser.go(need["open"][1:])
    shown = browser.until("Proposed parts")
    browser.picture("parts")
    values = "[...document.querySelectorAll('.part textarea')].map(e => e.value)"
    assert browser.js(values) == [TRIPLE, QUADRUPLE], browser.js(values)
    browser.press("Leave out part 2")
    wait_for(lambda: browser.js("document.querySelectorAll('.part textarea').length") == 1, "one part to be left")
    browser.fill(".part textarea", TRIPLE + " It takes whole numbers.")
    before = sent()
    browser.press("Start these parts")
    browser.confirm("Start these parts", "claude-haiku-5-5 reviews")
    browser.until("Ready. Verified", 120)
    whole = call(f"/api/run{need['open'][1:].replace('#run/', '?run=')}", cookie=viewer)[1]["run"]
    assert [p["goal"] for p in whole["parts"]] == [TRIPLE + " It takes whole numbers."] and whole["parts"][0]["done"] and sent() > before, whole["parts"]

    # ---- Stop is said as asked, and as ended only once it has.
    hold.touch()
    before = sent()
    browser.go("#new")
    browser.until("goals are left for today")
    browser.fill("#goal", QUADRUPLE)
    browser.press("Start")
    browser.confirm("Start")
    wait_for(lambda: sent() == before + 1, "the request")
    wait_for(lambda: any(r["stand"] == "working" for r in call("/api/board", cookie=viewer)[1]["board"]["runs"]), "the run")
    [working] = [r for r in call("/api/board", cookie=viewer)[1]["board"]["runs"] if r["stand"] == "working"]
    browser.go(f"#run/{working['id']}")
    browser.press("Stop")
    browser.confirm("Stop", "What it did is kept")
    wait_for(lambda: call(f"/api/run?run={working['id']}", cookie=viewer)[1]["stand"] in ("stopped", "you"), "the stop", 60)
    hold.unlink()
    page = call(f"/api/run?run={working['id']}", cookie=watcher)[1]
    assert page["run"]["state"] in ("stopped", "waiting") and not page["run"]["active"]
    # Going on after an interrupted request needs its owner to know that.
    [again] = [c for c in page["can"] if c["do"] == "resume"]
    before = sent()
    if again.get("unsure"):
        resume = {"do": "resume", "run": working["id"], "mark": again["mark"]}
        status, answer, _ = call("/api/act", {"once": "e" * 32, "act": resume}, cookie=watcher)
        assert status == 409 and "not known" in answer["error"] and sent() == before, answer
        browser.press("Go on")
        wait_for(lambda: browser.js("document.querySelector('dialog').open"), "the question")
        assert browser.js("document.querySelector('dialog button[type=submit]').disabled")
        browser.js("document.querySelector('dialog input[type=checkbox]').click()")
        browser.confirm("Go on")
    else:
        browser.press("Go on")
        browser.confirm("Go on")
    wait_for(lambda: call(f"/api/run?run={working['id']}", cookie=viewer)[1]["stand"] in ("ready", "ended"), "the end", 120)

    # ---- Ask for changes to a result.
    browser.go(f"#run/{run['id']}")
    browser.until("Ask for changes")
    browser.fill("#note", QUADRUPLE)
    browser.press("Ask for changes")
    browser.confirm("Ask for changes", "Start a new run from this result?", "stays as it is")
    wait_for(lambda: any(r["goal"] == QUADRUPLE and r["id"] != working["id"] for r in call("/api/board", cookie=viewer)[1]["board"]["runs"]), "the new run")

    # ---- The queue as a whole.
    wait_for(lambda: not any(r["stand"] == "working" for r in call("/api/board", cookie=viewer)[1]["board"]["runs"]), "the queue to end", 120)
    formation("improve", "--queue", "--yes", TRIPLE)
    browser.go("#")
    browser.until("In the queue")
    browser.press("Start the queue")
    browser.confirm("Start the queue", "Start 1 waiting entry now?")
    wait_for(lambda: call("/api/board", cookie=viewer)[1]["board"]["queue"]["entries"] == [], "the queue", 120)

    # ---- An alert opens its run, in the browser's own alert machinery.
    browser.say("Browser.grantPermissions", origin=own, permissions=["notifications"])
    browser.js("navigator.serviceWorker.ready.then(() => true)")
    browser.js("1")
    known = [v for e in browser.events if e.get("method") == "ServiceWorker.workerVersionUpdated" for v in e["params"]["versions"]]
    worker = next(v["registrationId"] for v in reversed(known) if v["scriptURL"].endswith("/worker.js"))
    browser.do("ServiceWorker.deliverPushMessage", origin=own, registrationId=worker, data=json.dumps(ready))
    shown = "navigator.serviceWorker.ready.then(r => r.getNotifications()).then(all => all.map(n => [n.title, n.body, n.data.open]))"
    wait_for(lambda: browser.js(shown) == [["Formation", "1 result is ready.", ready["open"]]], "the alert")

    # ---- A subscription its browser took back is forgotten.
    pushes.status = 410
    assert call("/api/alerts/test", {}, cookie=watcher)[0] == 409
    assert call("/api/me", cookie=watcher)[1]["alerts"] is None

    # ---- Light, and nothing wider than a phone.
    browser.look("light")
    for place in ("#", "#new", "#settings", f"#run/{run['id']}", f"#change/{run['id']}"):
        browser.go(place)
        time.sleep(0.5)
        assert browser.js("document.documentElement.scrollWidth <= innerWidth"), place
    browser.go("#")
    browser.until("Ready for you")
    browser.picture("home-light")
    errors = [e["params"] for e in browser.events if e.get("method") == "Runtime.exceptionThrown"]
    assert not errors, errors
    blocked = [e["params"]["entry"]["text"] for e in browser.events if e.get("method") == "Log.entryAdded" and "Content Security Policy" in e["params"]["entry"]["text"]]
    assert not blocked, blocked

    # ---- Tailscale: only its own port, never one that is open to everyone.
    (home / "refuse").touch()
    said = formation("phone", "on", "--yes")
    assert "Access denied" in said and f"sudo tailscale serve --bg --https={here}" in said and phone()["address"] == "", said
    (home / "refuse").unlink()
    on = phone("on", "--yes")
    address = f"https://computer.tail1.ts.net:{here}"
    assert on["address"] == address and on["tailscale"], on
    serving = json.loads((home / "serve.json").read_text())
    assert serving["Web"][f"computer.tail1.ts.net:{here}"]["Handlers"]["/"]["Proxy"] == f"http://127.0.0.1:{here}"
    there = {"Host": f"computer.tail1.ts.net:{here}"}
    assert call("/api/board", cookie=viewer, **there)[0] == 200
    assert call("/api/forget", {}, cookie=viewer, **there)[0] == 403, "another origin"
    assert call("/api/board", cookie=viewer, Tailscale_Funnel_Request="?1", **there)[0] == 403
    assert phone("pair")["pair"]["link"].startswith(address + "/#pair=")

    # ---- Take devices back. Both are out at once.
    assert "only looks" in formation("phone") and "Nothing was done" in formation("phone", "forget", "Synthetic phone", code=2)
    formation("phone", "forget", "Synthetic phone", "--yes")
    browser.until("Pair this device", 40)
    assert "On a branch" not in browser.text()
    assert call("/api/forget", {}, cookie=watcher)[0] == 200 and call("/api/board", cookie=watcher)[0] == 401
    formation("phone", "goals", "off")
    assert "No project takes new goals" in formation("phone", "goals")

    # ---- Off: no service, no address and nobody paired. Theirs stays.
    off = phone("off", "--yes")
    assert not off["on"] and off["devices"] == [] and off["address"] == "", off
    assert call("/api/board", cookie=viewer)[0] == 401
    assert json.loads((home / "serve.json").read_text()) == THEIRS
    assert not (services / "formation-phone.service").exists()
    (services / "formation-phone.service").write_text("[Service]\nExecStart=/bin/true\n")
    assert "left it alone" in formation("phone", "on", "--yes", "--local", code=1)
    assert (services / "formation-phone.service").read_text().startswith("[Service]")

    host.terminate()
    assert git(source, "status", "--porcelain") == "" and git(source, "rev-parse", "HEAD").strip() == first
    deadline = time.monotonic() + 5
    while cyc.scopes() - scopes and time.monotonic() < deadline:
        time.sleep(0.1)
    assert cyc.scopes() <= scopes, "a check scope was left behind"
    print(
        "A browser the size of a phone paired with a code, started a goal, read and delivered its result, changed and "
        "approved parts, stopped a run and went on. Work outlived a restart of the page. Strangers, other origins, used "
        "and wrong codes, old pages, repeated requests and a device that only looks were refused. Alerts were opened by "
        "another implementation. Tailscale, the push service and every client were stand-ins."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-phone-", ignore_cleanup_errors=True) as tmp:
        try:
            test(Path(tmp))
        finally:
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
