#!/usr/bin/env python3
"""Verify a personal login and pair a selected native session with a saved local answer."""

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKER = ROOT / "result/bin/formation-local"


def worker(op, **fields):
    command = {"v": 1, "command": {"op": op, **fields}}
    run = subprocess.run(
        [WORKER],
        input=json.dumps(command) + "\n",
        text=True,
        capture_output=True,
        timeout=45,
        check=False,
    )
    if not run.stdout:
        sys.exit("No worker response. Reopen Local chats before retrying.")
    result = json.loads(run.stdout.splitlines()[-1])
    if run.returncode or result["event"] == "error":
        sys.exit(
            result.get(
                "message", "Operation failed. Check Local chats before retrying."
            )
        )
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("provider", choices=["codex", "claude"])
    parser.add_argument(
        "chat", type=int, help="Local conversation ID in the active project"
    )
    parser.add_argument("turn", type=int, help="Completed local answer ID")
    args = parser.parse_args()
    if not WORKER.is_file():
        sys.exit("Build Formation with nix build . first.")
    source = worker("history", id=args.chat)
    thread = next(t for t in source["threads"] if t["id"] == args.chat)
    turn = next((t for t in source["turns"] if t["id"] == args.turn), None)
    if not turn or turn["state"] != "complete" or (turn["lane"] and thread["imported"]):
        sys.exit("Select a complete local answer.")
    codex = args.provider == "codex"
    if codex:
        print("Checking ChatGPT sign-in and quota online. No question is sent.")
        status = worker("check_codex")
        if status["event"] != "codex_status":
            sys.exit("Could not verify Codex.")
        allowed = status.get("included")
        print(
            {
                True: "Included usage available.",
                False: "Included usage limited.",
                None: "Included usage unknown.",
            }[allowed]
        )
    else:
        if worker("check_claude")["event"] != "claude_status":
            sys.exit("Could not verify Claude Code login.")
        print("Local Claude.ai login found. Subscription and quota are unverified.")
    print(
        "Native client charges are outside Formation. You can import an existing answer."
    )
    print("Selected question (JSON-quoted for safe display)")
    print(json.dumps(turn["prompt"], ensure_ascii=True))
    print("Use Copy question in Formation for the exact text.")
    print(
        f"If needed, open ./scripts/{args.provider}_profile.sh open in a separate terminal."
    )
    print("Completed session UUID (leave empty to cancel) > ", end="", flush=True)
    session = sys.stdin.readline().strip()
    if not session:
        return
    provider = "codex" if codex else "claude_code"
    native = {"provider": provider, ("thread_id" if codex else "session_id"): session}
    saved = worker("import_answer", id=args.chat, turn=args.turn, source=native)
    print(f"Saved comparison {saved['id']}.", flush=True)
    reopened = worker("history", id=saved["id"])
    pair = next(t for t in reopened["threads"] if t["id"] == saved["id"])
    replies = reopened["turns"]
    if not (
        pair["imported"] == provider
        and pair["parent"] == args.chat
        and len(replies) == 2
        and replies == saved["turns"]
        and replies[0]["answer"] == turn["answer"]
        and all(
            t["lane"] == i
            and t["prompt"] == turn["prompt"]
            and t["state"] == "complete"
            for i, t in enumerate(replies)
        )
    ):
        sys.exit(
            "Could not verify the saved pair. Inspect it in Local chats before retrying."
        )
    print(
        "Reopened both answers and verified the question and source. Open Local chats to review them."
    )


if __name__ == "__main__":
    main()
