"""Exercise the stock T3 CLI and local ACP extension. Run only via check_t3.sh."""

import concurrent.futures
import http.server
import json
import os
import signal
import socket
import sqlite3
import subprocess
import sys
import threading
import time
import uuid
from pathlib import Path

ROOT = Path("/work")
PROJECT = "/work/project"
SENTINELS = (
    "PAIR_A",
    "PAIR_B",
    "GUARD_ONLY",
    "RAW_71",
    "DERIVED_82",
    "KEPT_93",
    "FOLLOW_64",
    "HOLD_65",
)
TRACE = ROOT / "observed"
MODEL = ("--model", "default")


def observe(lane, payload):
    # Keep only synthetic markers. Never save T3's MCP configuration or sessions.
    text = json.dumps(payload)
    row = [lane, *[key for key in SENTINELS if key in text]]
    with TRACE.open("a") as out:
        out.write(json.dumps(row) + "\n")


def events():
    if not TRACE.exists():
        return []
    return [json.loads(line) for line in TRACE.read_text().splitlines()]


def wait_for(predicate):
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(0.05)
    raise RuntimeError(f"timed out, observed {events()}")


def agent(lane):
    def send(**msg):
        print(json.dumps(dict(jsonrpc="2.0", **msg)), flush=True)

    for line in sys.stdin:
        msg = json.loads(line)
        if "id" not in msg:
            continue
        method = msg.get("method")
        params = msg.get("params", {})
        if method == "initialize":
            result = {
                "protocolVersion": 1,
                "agentCapabilities": {},
                "authMethods": [],
                "agentInfo": {"name": "Fixture", "version": "1"},
            }
        elif method == "session/new":
            result = {
                "sessionId": str(uuid.uuid4()),
                "models": {
                    "currentModelId": "default",
                    "availableModels": [{"modelId": "default", "name": "Fixture"}],
                },
            }
        elif method == "session/prompt":
            observe(lane, params["prompt"])
            body = json.dumps(params["prompt"])
            if "HOLD_65" in body and not (ROOT / "crashed").exists():
                # Simulated acceptance with no completion, to expose restart behavior.
                time.sleep(60)
                return
            if "GUARD_ONLY" in body:
                # No downstream generation allowed by this custom provider.
                result = {"stopReason": "refusal"}
            else:
                text = (
                    "DERIVED_82"
                    if "RAW_71" in body and lane == "probe1"
                    else "fixture complete"
                )
                send(
                    method="session/update",
                    params={
                        "sessionId": params["sessionId"],
                        "update": {
                            "sessionUpdate": "agent_message_chunk",
                            "content": {"type": "text", "text": text},
                        },
                    },
                )
                result = {"stopReason": "end_turn"}
        else:
            send(
                id=msg["id"],
                error={"code": -32601, "message": "Unsupported fixture method"},
            )
            continue
        send(id=msg["id"], result=result)


class Title(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        body = self.rfile.read(int(self.headers["Content-Length"]))
        observe("background", json.loads(body))
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(
            b'{"choices":[{"message":{"role":"assistant","content":"{\\"title\\":\\"Example title\\"}"}}]}'
        )


def cli(*args):
    response = subprocess.run(
        ["t3", *args], check=False, capture_output=True, text=True, timeout=20
    )
    if response.returncode:
        raise RuntimeError((args[0:2], response.returncode, response.stderr[:230]))
    if "--json" in args and response.stdout.strip():
        return json.loads(response.stdout)
    return response.returncode


def start(prompt, lane="probe1", *extra, wait=True):
    return cli(
        "thread",
        "start",
        PROJECT,
        prompt,
        "--provider",
        lane,
        *MODEL,
        "--json",
        *extra,
        *(["--wait"] if wait else []),
    )


def server():
    proc = subprocess.Popen(
        ["t3", "serve", "--port", "18477"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.STDOUT,
        start_new_session=True,
    )

    def ready():
        assert proc.poll() is None, "T3 exited before readiness"
        try:
            with socket.create_connection(("127.0.0.1", 18477), timeout=0.2):
                return True
        except OSError:
            return False

    wait_for(ready)

    # A listening socket can precede the server record used by the host CLI.
    # Poll a read only. Do not retry a send on an ambiguous result.
    def readable():
        assert proc.poll() is None
        return (
            subprocess.run(
                ["t3", "thread", "list", "--project", PROJECT, "--json"],
                capture_output=True,
                check=False,
                timeout=10,
            ).returncode
            == 0
        )

    wait_for(readable)
    return proc


def stop(proc):
    os.killpg(proc.pid, signal.SIGKILL)
    proc.wait(timeout=5)


def setup(mode):
    home = ROOT / mode
    os.environ["T3CODE_HOME"] = str(home)
    folder = home / "userdata"
    folder.mkdir(parents=True)
    config = {
        "providerInstances": {
            k: {
                "driver": "acpRegistry",
                "config": {
                    "source": "local",
                    "commandPath": "/bin/python3",
                    "commandArgs": [__file__, k],
                },
            }
            for k in ("probe1", "probe2")
        },
        "textGenerationModelSelection": {"instanceId": "helper", "model": "default"},
        "textGenerators": {
            "helper": {
                "kind": "openaiCompatible",
                "baseUrl": "http://127.0.0.1:18478/v1",
            }
        },
    }
    if mode == "disabled":
        config["continueThreadsAfterServerUpdate"] = False
    (folder / "settings.json").write_text(json.dumps(config))


def worker(op, ok=True, **kwargs):
    command = {"v": 1, "command": dict(op=op, project=1, **kwargs)}
    run = subprocess.run(
        ["worker"],
        check=False,
        input=json.dumps(command) + "\n",
        capture_output=True,
        text=True,
        timeout=5,
    )
    last = json.loads(run.stdout.splitlines()[-1])
    assert (run.returncode == 0) == ok and (last["event"] == "error") != ok, last
    return last


def read(thread):
    return cli("thread", "show", thread, "--messages", "20", "--json")


def no_agent():
    # Check the distinction between an auxiliary generator and a chat provider.
    setup("empty")
    settings = ROOT / "empty/userdata/settings.json"
    config = json.loads(settings.read_text())
    config["providerInstances"] = {}
    settings.write_text(json.dumps(config))
    cli("project", "add", PROJECT)
    proc = server()
    try:
        res = subprocess.run(
            [
                "t3",
                "thread",
                "start",
                PROJECT,
                "GUARD_ONLY",
                "--provider",
                "helper",
                *MODEL,
                "--json",
                "--wait",
            ],
            capture_output=True,
            text=True,
            timeout=12,
            check=False,
        )
        assert (
            res.returncode == 1
            and 'Provider instance "helper" is disabled' in res.stderr
        )
        assert not events()
        print("No agent: project added, generator rejected as a thread provider.")
    finally:
        stop(proc)


def preview_pair():
    # Only the outside caller knows both quotes. This dry run sends nothing.
    assert worker("preview_cost", revision=1, lanes=["0.06", "0.04"])["total"] == "0.10"
    denial = worker("preview_cost", False, revision=1, lanes=["0.06", "0.06"])
    assert "combined comparison" in denial["message"] and not events()
    # Counterfactual with independent T3 callers. There is no real inference.
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        results = list(pool.map(start, ("PAIR_A", "PAIR_B"), ("probe1", "probe2")))
    assert all(row["status"] == "completed" for row in results)
    assert sorted(events()) == [["probe1", "PAIR_A"], ["probe2", "PAIR_B"]], events()
    print(
        "Pair: Formation preview rejected 6 + 6 against 10 cents. Independent T3 calls reached both fixtures."
    )


def secondary():
    # Explicitly request title generation. The coding agent refuses its task.
    call = start("GUARD_ONLY", "probe1", "--generate-title", wait=False)
    wait_for(
        lambda: (
            ["probe1", "GUARD_ONLY"] in events()
            and ["background", "GUARD_ONLY"] in events()
        )
    )

    def settled():
        thread = read(call["threadId"])["thread"]
        return thread["title"] == "Example title" and thread["status"] == "failed"

    wait_for(settled)
    assert events().count(["background", "GUARD_ONLY"]) == 1
    print("Title: the helper received the marker despite ACP refusal.")


def withdrawal():
    source = ROOT / "source"
    source.write_text("RAW_71")
    task = start(source.read_text())
    assert task["reply"] == "DERIVED_82"
    thread = task["threadId"]
    # Withdraw in the originating application. T3 received plain text only.
    source.unlink()
    cli("thread", "configure", thread, "--provider", "probe2", *MODEL)
    sent = cli("thread", "send", thread, "FOLLOW_64", "--wait", "--json")
    assert sent["status"] == "completed"
    assert ["probe2", "RAW_71", "DERIVED_82", "FOLLOW_64"] in events(), events()
    messages = read(thread)["messages"]
    assert {"RAW_71", "DERIVED_82"} <= {m["text"] for m in messages}
    # Positive control. Select an independent message from an approved run only.
    fresh = start("KEPT_93", "probe2")
    assert [row for row in events() if "KEPT_93" in row] == [["probe2", "KEPT_93"]]
    approved = next(
        m
        for m in read(fresh["threadId"])["messages"]
        if m["role"] == "user" and m["runId"] == fresh["runId"]
    )
    assert approved["text"] == "KEPT_93"
    export = ROOT / "approved.json"
    export.write_text(
        json.dumps(
            {
                "selected": [approved],
                "missing": [{"runId": task["runId"], "reason": "source withdrawn"}],
            }
        )
    )
    payload = export.read_text()
    assert "KEPT_93" in payload and "source withdrawn" in payload
    assert "RAW_71" not in payload and "DERIVED_82" not in payload
    print(
        "Withdrawal: original and derivative reached the switched agent and CLI history. Fresh thread and external export clean."
    )


def restricted():
    # This policy lives only inside a disposable mount namespace.
    folder = Path("/etc/t3code")
    folder.mkdir()
    policy = {
        "schemaVersion": 1,
        "organization": "Fixture",
        "limits": {"providers": {"allowedDrivers": ["acpRegistry"]}},
    }
    (folder / "policy.json").write_text(json.dumps(policy))
    setup("restricted")
    TRACE.unlink(missing_ok=True)
    cli("project", "add", PROJECT)
    proc = server()
    try:
        report = subprocess.run(
            ["t3", "policy", "show"],
            check=True,
            capture_output=True,
            text=True,
            timeout=10,
        ).stdout
        assert "acpRegistry" in report and "loaded this policy" in report
        call = start("GUARD_ONLY", "probe1", "--generate-title", wait=False)
        time.sleep(3)
        assert read(call["threadId"])["thread"]["status"] == "failed"
        assert events() == [["probe1", "GUARD_ONLY"]], events()
        print("Managed policy: ACP provider reached, title helper suppressed.")
        # The same allow-list still permits history transfer between ACP providers.
        withdrawal()
    finally:
        stop(proc)


def run(mode):
    setup(mode)
    os.environ["XDG_DATA_HOME"] = str(ROOT / mode)
    assert worker(
        "set_limits",
        revision=0,
        caps={"profile": "0.10", "project": "0.10", "comparison": "0.10"},
    )["saved"]
    cli("project", "add", PROJECT)
    proc = server()
    try:
        if mode == "default":
            preview_pair()
            secondary()
            withdrawal()
        (ROOT / "crashed").unlink(missing_ok=True)
        TRACE.unlink(missing_ok=True)
        # Fixture only, in a new tmpfs. Formation currently disallows paid sends.
        path = ROOT / mode / "formation/chats.sqlite3"
        with sqlite3.connect(path) as db:
            db.execute(
                "INSERT INTO reservations(project,revision,day,maximum,state) VALUES(1,1,date('now'),60000,'started')"
            )
        launch = start("HOLD_65", wait=False)
        wait_for(lambda: ["probe1", "HOLD_65"] in events())
        assert read(launch["threadId"])["thread"]["activeRunId"] == launch["runId"]
        assert events() == [["probe1", "HOLD_65"]]
    finally:
        stop(proc)
    (ROOT / "crashed").touch()
    proc = server()
    try:
        time.sleep(3)
        thread = read(launch["threadId"])["thread"]
        expected = 2 if mode == "default" else 1
        assert events() == [["probe1", "HOLD_65"]] * expected, events()
        assert thread["status"] == (
            "completed" if mode == "default" else "cancelled"
        ), thread["status"]
        assert (thread["latestRunId"] != launch["runId"]) == (mode == "default")
        usage = worker("limits")["profile"]
        assert usage == {"held": "0.06", "spent": "0.00", "remaining": "0.04"}, usage
        assert (
            "project"
            in worker("preview_cost", False, revision=1, lanes=["0.06", "0"])["message"]
        )
        with sqlite3.connect(path) as db:
            assert db.execute("SELECT state FROM reservations").fetchall() == [
                ("uncertain",)
            ]
        print(
            f"Restart ({mode}): {expected} prompts, {thread['status']}, external 6-cent hold uncertain, next 6 cents blocked."
        )
    finally:
        stop(proc)


if __name__ == "__main__":
    if (
        Path(__file__) != Path("/case.py")
        or Path.home() != ROOT
        or {n for _, n in socket.if_nameindex()} != {"lo"}
    ):
        sys.exit("Run via scripts/check_t3.sh in the disposable namespace only.")
    if len(sys.argv) > 1:
        agent(sys.argv[1])
    else:
        Path(PROJECT).mkdir()
        httpd = http.server.HTTPServer(("127.0.0.1", 18478), Title)
        threading.Thread(target=httpd.serve_forever, daemon=True).start()
        restricted()
        TRACE.unlink(missing_ok=True)
        Path("/etc/t3code/policy.json").unlink()
        no_agent()
        for mode in ["default", "disabled"]:
            run(mode)
        httpd.shutdown()
        httpd.server_close()
