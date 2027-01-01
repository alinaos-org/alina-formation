"""Check the paid routes to xAI, Google and three routers with a stand-in.

The provider is a small server on this computer. No model, account or outside
network is used, and the worker sends it only a key that says it is synthetic.
The check covers each provider's own way to ask, count and bill, a router's
prices, one that cannot be bounded, a router that lets another model answer,
and the rule that an included route comes before every one of them.
"""

import json
import os
import sqlite3
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import check_cycle as cyc
from check_choose import AUTO
from check_cycle import EVIDENCE, GOAL, ROOT, ask, call, git, refuse
from check_grok import CLIENT as GROK_CLIENT

ROUTES = {
    "xai": ("xai_api", "grok-4.7"),
    "google": ("google_api", "gemini-4-hydrogen"),
    "orcarouter": ("orcarouter", "anthropic/claude-haiku-5.5"),
    "abliteration": ("abliteration", "arlen-1"),
    "explabs": ("explabs", "gpt-6-luna"),
}
NAMES = {
    "xai": "xAI API",
    "google": "Google API",
    "orcarouter": "OrcaRouter",
    "abliteration": "Abliteration.ai",
    "explabs": "Experiential Labs",
}
MODELS = {
    "xai": [{"id": "grok-4.7"}, {"id": "grok-9-unpriced"}],
    "google": [{"id": "models/gemini-4-hydrogen"}, {"id": "models/embedding-9"}],
    "orcarouter": [
        {"id": "anthropic/claude-haiku-5.5", "pricing": {"prompt_per_million": 0.1, "completion_per_million": 0.5}},
        {"id": "grok/grok-5-beta", "pricing": {"prompt": "0.000002", "completion": "0.000006", "input_cache_read": "0.0000002"}},
        {"id": "orcarouter/auto", "pricing": {"prompt_per_million": 1, "completion_per_million": 1}},
        {"id": "free/model", "pricing": {"prompt": "0", "completion": "0"}},
        {"id": "no/price"},
    ],
    "abliteration": [{"id": "arlen-1"}, {"id": "abliterated-model"}],
    "explabs": [
        {"id": "gpt-6-luna", "pricing": {"input_nano_usd_per_million_tokens": 100_000_000, "output_nano_usd_per_million_tokens": 500_000_000}},
    ],
}


class Provider(BaseHTTPRequestHandler):
    seen, lists, plan = [], [], {}

    def log_message(self, *_):
        pass

    def who(self):
        key = self.headers["authorization"].removeprefix("Bearer synthetic-")
        assert key in ROUTES, key
        return key

    def do_GET(self):
        who = self.who()
        assert self.path == ("/v1beta/openai/models" if who == "google" else "/v1/models"), self.path
        self.lists.append(who)
        self.say(200, {"data": MODELS[who]})

    def say(self, status, value):
        said = json.dumps(value).encode()
        self.send_response(status)
        self.send_header("content-length", str(len(said)))
        self.end_headers()
        self.wfile.write(said)

    def do_POST(self):
        who = self.who()
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        self.seen.append({"who": who, "path": self.path, "body": body, "headers": {k.lower(): v for k, v in self.headers.items()}})
        if "status" in self.plan:
            return self.say(self.plan["status"], {"error": self.plan["error"]})
        self.send_response(200)
        self.end_headers()
        text = json.dumps(EVIDENCE)
        served = self.plan.get("served", body["model"].split("/")[-1])
        if who == "xai":
            usage = {"input_tokens": 1000, "output_tokens": 60, "total_tokens": 1100, "cost_in_usd_ticks": 50_000_000}
            out = [
                {"type": "response.output_text.delta", "delta": text},
                {"type": "response.completed", "response": {"model": served, "usage": usage}},
            ]
        else:
            usage = {"prompt_tokens": 1000, "completion_tokens": 60, "total_tokens": 1100}
            usage |= {"orcarouter": {"cost_usd": 0.0009}, "explabs": {"cost": 0.000001}}.get(who, {})
            piece = {"model": served, "choices": [{"delta": {"content": text}, "finish_reason": None}]}
            last = {"model": served, "choices": [{"delta": {}, "finish_reason": "stop"}]}
            out = [piece, last, {"model": served, "choices": [], "usage": usage}]
        for event in out:
            self.wfile.write(f"data: {json.dumps(event)}\n\n".encode())
        if who != "xai" and not self.plan.get("cut"):
            self.wfile.write(b"data: [DONE]\n\n")


def test(home, port):
    data = home / "data"
    profile = data / "formation"
    (home / "bin").mkdir()
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(data),
        "LANG": "C.UTF-8",
        "PATH": str(home / "bin"),
        "FORMATION_SYNTHETIC_API": f"{port}:3",
        "XAI_API_KEY": "AMBIENT_SENTINEL",
    }
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(cyc.CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    tools = {**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])}
    found = ask(tools, action="toolchain", programs=["python3", "sh", "env"])
    project = ask(env, action="adopt", root=str(source))["project"]
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [{"name": "unit", "argv": unit, "limits": cyc.limits()}],
    }
    ask(env, action="save_runner", project=project, previous=0, runner=runner)

    def worker(**command):
        run = cyc.subprocess.run(
            [cyc.WORKER],
            input=(json.dumps({"v": 1, "command": command}) + "\n").encode(),
            env=env,
            capture_output=True,
            check=True,
        )
        return [json.loads(line) for line in run.stdout.splitlines()][-1]

    def accounts():
        return {a["provider"]: a for a in ask(env, action="accounts")["accounts"]}

    def save(provider, monthly="2"):
        ask(
            env,
            action="save_account",
            provider=provider,
            previous=accounts()[provider]["revision"],
            enabled=True,
            key_file=f"{home}/keys.env#{provider.upper()}_KEY",
            monthly=monthly,
        )

    def begin(**choosing):
        return ask(env, action="begin", project=project, goal=GOAL, policy={"consults": 8, "choosing": choosing})

    def one(advisor=AUTO, **choosing):
        """One request, what came of it and the journal. The run is dropped."""
        view = begin(**choosing)
        call(env, action="consult", run=view["id"], step=view["step"], rounds=1, advisor=advisor)
        exchanges = ask(env, action="evidence", run=view["id"])["bundle"].get("exchanges", [])
        said = " ".join(line["summary"] for line in ask(env, action="run", run=view["id"])["journal"])
        ask(env, action="discard", run=view["id"], confirmed=True)
        return (exchanges or [None])[-1], said

    def to(provider, model=None):
        client, usual = ROUTES[provider]
        return {"client": client, "model": model or usual}

    # ---- All are off at first, whatever the environment holds.
    assert all(not accounts()[p]["enabled"] for p in ROUTES), accounts()
    for provider in ROUTES:
        exchange, said = one(to(provider))
        assert not exchange["sent"] and ("is off" in said or "no price" in said), (provider, said)
    assert not Provider.seen and not Provider.lists, "Something left although every account is off."
    keys = home / "keys.env"
    keys.write_text("".join(f"{p.upper()}_KEY=synthetic-{p}\n" for p in ROUTES))
    keys.chmod(0o600)
    limits = worker(op="limits", project=project)
    caps = {"profile": "5", "project": "5", "comparison": "0"}
    worker(op="set_limits", project=project, revision=limits["revision"], caps=caps)
    for provider in ROUTES:
        save(provider)

    # ---- Each is asked in its own way and settled at the higher sum. 1,000
    # tokens went in and 100 came out, 40 of them thinking.
    cost = {
        "xai": "0.005",  # What xAI said. Its tokens alone are 0.0026.
        "google": "0.002625",  # As if the input was written to a cache.
        "orcarouter": "0.0009",  # What the router said, above 0.00015.
        "abliteration": "0.004",
        "explabs": "0.00015",  # The tokens, above what the router said.
    }
    for provider, (client, model) in ROUTES.items():
        exchange, said = one(to(provider))
        assert exchange["used"] and exchange["by"] == f"{NAMES[provider]} {model}", (exchange, said)
        assert (exchange["input_tokens"], exchange["output_tokens"]) == (1000, 100), exchange
        assert float(exchange["cost"]) == float(cost[provider]), (provider, exchange["cost"])
        sent = Provider.seen[-1]
        assert sent["who"] == provider and sent["body"]["model"] == model, sent
        path = {"xai": "/v1/responses", "google": "/v1beta/openai/chat/completions"}.get(provider, "/v1/chat/completions")
        most = "max_output_tokens" if provider == "xai" else "max_tokens"
        assert sent["path"] == path and sent["body"][most] == 32000, sent
        assert not {"tools", "plugins", "models"} & set(sent["body"]), sent["body"]
        assert ("x-orcarouter-include-cost" in sent["headers"]) == (provider == "orcarouter"), sent["headers"]
    assert Provider.lists == ["orcarouter", "explabs"], "Only a router's prices are read before a request."
    assert accounts()["orcarouter"]["models"] == ["anthropic/claude-haiku-5.5", "grok/grok-5-beta"], accounts()

    # ---- What has no price cannot be asked, and a router may not choose.
    before = len(Provider.seen)
    for model in ("orcarouter/auto", "two words"):
        view = begin()
        refuse(env, "", action="consult", run=view["id"], step=view["step"], advisor=to("orcarouter", model))
        ask(env, action="discard", run=view["id"], confirmed=True)
    for provider, model in [("orcarouter", "free/model"), ("orcarouter", "no/price")]:
        exchange, said = one(to(provider, model))
        assert not exchange["sent"] and "no price" in said, said
    with sqlite3.connect(profile / "chats.sqlite3") as db:
        db.execute("UPDATE api_prices SET day=date('now','-9 days')")
    lists = len(Provider.lists)
    assert one(to("orcarouter"))[0]["used"] and len(Provider.lists) == lists + 1, "Old prices are read again first."
    assert len(Provider.seen) == before + 1

    # ---- A refusal for one model is no reason to stop using a router.
    Provider.plan = {"status": 403, "error": {"code": "model_not_granted", "message": "SENTINEL"}}
    exchange, said = one(to("explabs"))
    assert float(exchange["cost"]) == 0 and "does not allow" in said and "SENTINEL" not in said, said
    assert not accounts()["explabs"].get("blocked")
    Provider.plan = {"status": 401, "error": {}}
    one(to("explabs"))
    assert "refused the key" in accounts()["explabs"]["blocked"]
    save("explabs")
    # A stream that ends early or another model keep the whole amount held.
    Provider.plan = {"cut": True}
    exchange, _ = one(to("google"))
    assert not exchange["used"] and float(exchange["held"]) > 0, exchange
    Provider.plan = {"served": "claude-opus-5.6"}
    exchange, said = one(to("orcarouter"))
    assert not exchange["used"] and float(exchange["held"]) > 0 and "Another model answered" in said, said
    assert accounts()["orcarouter"]["blocked"]
    save("orcarouter")
    Provider.plan = {}

    # ---- Left to choose, Formation uses them only when they are named, and
    # the included route first. A preferred model does not change that.
    before = len(Provider.seen)
    exchange, said = one()
    assert exchange is None and "Nobody can be chosen" in said and len(Provider.seen) == before, said
    wish = [{"request": "evidence", "model": "grok-5"}]
    exchange, said = one(among=["orcarouter", "explabs"], prefer=wish)
    assert exchange["by"] == "OrcaRouter grok/grok-5-beta" and "costs money, at most $" in exchange["chosen"], exchange
    grok = profile / "grok/config/synthetic"
    grok.mkdir(parents=True, mode=0o700)
    for folder in (profile / "grok", profile / "grok/config"):
        folder.chmod(0o700)
    (home / "bin/grok").write_text(GROK_CLIENT)
    (home / "bin/grok").chmod(0o700)
    (grok.parent / "auth.json").write_text("{}")
    (grok / "models").write_text(json.dumps(["grok-4.7"]))
    (grok / "answer-evidence").write_text(json.dumps(EVIDENCE))
    plan = {"status": "ok", "usedPercent": 1, "payAsYouGo": {"mode": "disabled"}, "partialFailure": None}
    (grok / "plan").write_text(json.dumps(plan))
    before = len(Provider.seen)
    exchange, said = one(among=["grok", "orcarouter"], prefer=wish)
    assert exchange["by"] == "Grok Build grok-4.7" and len(Provider.seen) == before, (exchange, said)

    for path in profile.rglob("*"):
        if path.is_file():
            raw = path.read_bytes()
            assert b"SENTINEL" not in raw and b"synthetic-orcarouter" not in raw, path
    print("PASS paid providers: synthetic server only")


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", 0), Provider)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory(prefix="formation-providers-") as tmp:
        try:
            test(Path(tmp), server.server_address[1])
        finally:
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
    sys.exit(0)
