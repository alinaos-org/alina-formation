# 109 · Edit live with an agent

**Date:** 2026-12-31 · **Status:** implemented in Linux preview. Extends [097](097-changes-to-a-finished-result.md)

## Context

A run takes one goal to a tested change without its owner. Much work is not like that: the owner looks at the change as it grows, says more, and takes a step back. T3 Code, Cursor and the clients' own terminals offer this. In Formation the owner could only write one note about a finished result.

The clients can edit files by themselves. They would do it with their own tools and permissions, in a folder Formation does not watch, and each client differently.

## Decision

* **The client gets Formation's tools and nothing else.** Claude Code takes them from a tool server inside its own control connection, and Codex as dynamic tools. Both run with their own tools off, in an empty folder. A client that reports or uses another tool is ended.
* **Every edit is a checkpoint** of a [private copy](../49-development-workbench.md#how-a-run-works). That makes going back exact, and ties each check's result to the files it ran on.
* **The ledger holds the conversation, not the client.** A client session ends with its turn. What still counts is sent as data to the next one. So another client can take over, a rewind is complete, and a lost worker loses only what it was doing.
* **A message has a recorded fate:** waiting, sent, read or not sent. It is counted against the owner's limits before it leaves. An unsent message is never sent later by itself, and nothing is sent twice.
* **A message sent while the agent works** is handed to the live session between two steps. Claude Code reports when it took it, and Codex accepts it into the turn. If the turn just ended, it opens the next one.
* **A comment names lines of a patch and travels with the quoted lines.** Formation takes the quote from its own record of that patch, and refuses lines that are not in it.
* **Only its conversation changes this copy.** The workbench's other actions refuse it.
* **A branch needs every granted check passed on exactly these files,** or an explicit choice to go without. The commit says which passed.
* **Without a screen,** a private session can read, steer, stop, go back, check and deliver. Each is read out and confirmed by the host. It cannot begin a conversation, because that chooses who answers.

## Alternatives

* **Let the client edit with its own tools in the sandbox.** More capable, but a shell then decides what is run, steps are reported differently by each client, and network and credentials would need a second boundary.
* **Keep the client's own session and resume it.** It saves input tokens. The provider's record could then not be rewound, would not survive a change of client, and would differ from what the owner sees.
* **Offer Formation's tools through a server on a port or socket.** Another program on the computer could reach it.
* **Make it part of Local chats.** Those conversations have no files, checks or branches, and their worker holds the conversation database while it answers.

## Consequences

Each turn sends the conversation again, so a long one costs more input than a resumed session would. There is no second reviewer, so this path promises less than a run, and says so. Agents miss commands such as a package manager. The owner grants a check for what they need.

**Reversal trigger:** a client drops either tool interface, or owners often leave because the agent cannot run an ordinary command.

## Evidence

[Codex app-server](https://github.com/openai/codex/blob/main/codex-rs/app-server/README.md) documents dynamic tools, `turn/steer` and `turn/interrupt`. [The Claude Agent SDK](https://github.com/anthropics/claude-agent-sdk-python/blob/main/src/claude_agent_sdk/_internal/query.py) shows the in-band tool server and the control messages. Both read 2026-12-31. One live probe of each client on that day confirmed them. `check_talk.py` covers the rest with synthetic clients.
