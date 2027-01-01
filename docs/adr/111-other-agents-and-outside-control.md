# 111 · Other agents, and control from other apps

**Date:** 2026-12-31 · **Status:** implemented in Linux preview. Extends [006](006-provider-policy.md), [077](077-development-workbench.md) and [100](100-models-on-this-computer.md)

## Context

Formation had a route of its own for each client. T3 Code and others start many more agents through the Agent Client Protocol (ACP), and AI apps now control tools through the Model Context Protocol (MCP). The owner asked for both.

An ACP agent is not a model. It is a program that reads files, runs commands and calls a model whose name, price and account only it knows.

## Decision

**Agents**

* **One new client, `agent`,** with the agent's name and optionally a model. The owner adds each one, with its program and who pays.
* **An agent is untrusted code.** It runs in its own Bubblewrap sandbox with a scratch copy of the project. It gets the network, because it cannot work without. Landlock keeps it from abstract Unix sockets outside, and no folder with other sockets is shown to it. Before Linux 6.12 a kernel filter refuses every Unix socket instead. The filter also refuses terminal input and `io_uring`. Refusing every Unix socket was the first choice, until Hermes did not start because of it. Nested user namespaces are off.
* **Its files are the answer to a change.** Formation reads them after every process in the sandbox has confirmably ended. Every other request is answered in JSON like before, over a read-only copy.
* **It has its own home folder and sign-in.** Formation never copies another client's.
* **Permission requests get a one-time yes inside a change,** since the sandbox is the boundary, and otherwise only for reading. File and terminal services are not offered.
* **Independence goes by the model's name.** A model that is not known is independent of nothing.
* **Never picked automatically, and never on another computer.**

**Outside control**

* **`formation mcp` is a program the app starts,** not a service. Its command line, which the owner writes, sets what may be done, in which projects, by whom and how often. Reading is the default.
* **No tool takes a provider, a limit or an approval as an argument.** What needs the owner elsewhere still needs them.
* **The daily count is read from the ledger,** so a restart does not reset it.
* **Both protocol eras.** The current revision has no handshake, and most apps still send one.

## Alternatives

* **An adapter for each agent.** More control over each, and a new adapter to keep for each.
* **Let the agent work on the project itself, or in its own worktree.** It could reach the repository's hooks, history and the owner's other files.
* **Cut the network, with a proxy to known providers.** Each agent uses different addresses, which change, and many would fail in ways an owner cannot explain. Worth doing for agents whose addresses are published.
* **Ask the owner at every permission request.** Runs go on for hours unattended, and a yes to a shell command says little. The sandbox holds either way.
* **Use the agent's existing sign-in.** It would be simpler to start, and would hand one client's credentials to a program run by another.
* **Trust the cost an agent reports.** It is unchecked, so it is stored apart from costs that Formation measured.
* **An MCP service on a local port.** It would need its own pairing, and any page or program on the computer could try it.
* **Let the app choose the model and limits.** Text in a project could then talk the app into spending.

## Consequences

An agent can send a project's text to anyone, and can reach services on the owner's own computer. The confirmation and the guide say so. One counted request can be many model calls. Agents change often, and a start command that Formation knows can stop working.

**Reversal trigger:** an agent found to have reached something outside its sandbox, a provider that forbids this use of its agent, or an app that started work the owner's command line does not allow.

## Evidence

[What was tried](../54-other-agents-and-apps.md#what-was-tried), [`check_agents.py`](../../scripts/check_agents.py), [ACP version 1](https://agentclientprotocol.com/protocol/v1/overview), [the ACP registry](https://agentclientprotocol.com/get-started/registry) and [MCP 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28), read on 2026-12-31.
