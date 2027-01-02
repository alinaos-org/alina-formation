# Other agents, and control from other apps

Formation can have any coding agent that speaks the [Agent Client Protocol](https://agentclientprotocol.com) write or review a change. In the other direction, an AI app that speaks the [Model Context Protocol](https://modelcontextprotocol.io) can control Formation. [ADR 111](adr/111-other-agents-and-outside-control.md) records the decisions.

## Add an agent

```sh
formation agent                         # what is added, and what was found here
formation agent add opencode --pays plan
formation agent sign-in opencode        # its own sign-in, if it needs one
formation agent test opencode           # start it without a question
formation improve --answers agent:opencode --reviews claude "GOAL"
```

Formation knows how to start OpenCode, Kimi Code, goose, Gemini CLI, GitHub Copilot, Cursor, Qwen Code, Cline, Auggie, Kiro CLI, Mistral Vibe, Hermes, Junie, Kilo, Devin, Amp and pi. Any other program works too:

```sh
formation agent add mine --program ~/bin/mine --arg acp --folder ~/lib/mine
```

Knowing how to start one does not mean it was tried. [What was tried](#what-was-tried) says which were.

* **Name it for each run.** `agent:NAME` uses the model it is set to, and `agent:NAME:MODEL` another that it offers. Formation never picks an agent by itself, and a run with one never goes to another computer.
* **Say who pays** with `--pays plan`, `metered` or `free`. Formation cannot see an agent's account. Without an answer it warns as if each request cost money. What an agent says a request cost is kept in the record as its own claim.
* **A daily limit** holds for each agent, 40 requests unless you set `--daily`. A request is counted before it is sent, and removing and adding the agent does not start the count again. One request can be many model calls inside the agent, which Formation cannot count.
* **Reviews need another model.** An agent can reach anybody's model, so Formation goes by the model's name. If it is not known, the agent cannot review, and nobody but you can review its work.
* **Test it** after an update. That also says so if the program does not call itself by the expected name.

## What an agent can reach

Each start gets a new [Bubblewrap](https://github.com/containers/bubblewrap) sandbox.

| It can | It cannot |
|---|---|
| Read and change a scratch copy of the one project, for a change | Change the project for any other request. The copy is then read-only |
| Keep its sign-in and settings in a private folder of its own | See your home folder, other projects, keys or another client's sign-in |
| Read the system's programs, its own program and folders you name with `--folder` | See your environment variables, or other processes |
| **Use the network, and with it services that listen on this computer** | Reach the Unix sockets of programs outside, and with them your desktop, the system bus or Docker. Before Linux 6.12 it cannot open any Unix socket, and an agent that needs one for itself does not start |
| Run commands in the copy | Make a sandbox of its own, or type into your terminal |

An agent's model is elsewhere, so it needs the network. **It can therefore send the project's text anywhere.** Add only agents you trust with the projects you name them for. An agent has no limit on memory, and may work for 40 minutes on a change.

Once every process of the agent has ended, Formation compares the copy with the checkpoint and makes an ordinary proposal of the difference. The frozen tests, your file limits, the checks without a network and the review then hold for it [as for any other reply](49-development-workbench.md#how-a-run-works). A link, a file that is not text or a Git folder it planted is refused or left out. The copy is deleted afterwards.

**Stop** asks the agent to end and then ends its sandbox. Whether its provider counted the request is not known, and the run says so. `formation agent remove NAME` deletes its private folder with its sign-in. Its account with its provider stays.

## Control Formation from another app

An app starts `formation mcp` and talks to it over standard input and output. Nothing listens on the network. In an app that reads the common JSON settings:

```json
{"mcpServers": {"formation": {
  "command": "formation",
  "args": ["mcp", "--may", "work", "--project", "shop", "--answers", "claude", "--reviews", "codex"]}}}
```

**This command line is your permission.** No tool can change it.

| `--may` | The app can |
|---|---|
| `read`, unless you say otherwise | List projects and runs, find an earlier run, follow a run, read its checks, reviews and patch |
| `work` | Also start a change, ask for changes to a result, resume and stop |
| `deliver` | Also put a verified change on a new local branch, and take that branch back |

* `--answers` and `--reviews` name who is asked. Without them it is a connected subscription, never an API account or an agent.
* `--project` limits it to some projects. `--allow`, `--deny`, `--must`, `--attempts` and `--requests` work as in `formation improve`.
* `--daily` is how many runs may be started in 24 hours, 10 unless you set it. Runs that you started count too, so restarting the app changes nothing.
* **Some steps stay yours:** approving proposed parts, allowing more requests, going on after an interrupted request, choosing checks, accounts, removing runs, opening pull requests, pushing and merging. The app is told which command you need.
* A run that stands still says why in `last_step`. `can_resume` tells the app whether it may go on with it.
* Runs go on when the app closes. `formation stop` stops them.

The app's provider sees what the app reads, which includes goals, patches and test names. Goals and patches can contain text that tries to steer the app. Formation marks them as data, and the app decides what it does with them.

The server speaks the 2026-07-28 revision of the protocol without a handshake, and 2025-11-25, 2025-06-18 and 2024-11-05 with one.

## The same without the command

`agents`, `save_agent`, `look_agent` and `remove_agent` are [headless requests](49-development-workbench.md#use-it-without-a-display). An advisor for an agent is `{"client": "agent", "model": "NAME:MODEL"}`.

## Limits

* Agents run on Linux only, with the package or the download. A plain Cargo build has no sandbox.
* The window shows runs that an agent answers, but agents are added and named on the command line.
* Formation speaks version 1 of the Agent Client Protocol. Version 2 is a draft.
* An agent's questions to a person are not passed on. It gets a one-time yes for what it asks inside the sandbox during a change, and otherwise only for reading.
* A page for a sign-in may have to be opened by hand, and a sign-in that needs a keyring or a browser on the same computer may fail.
* An agent that is installed with npm shows all of its global `node_modules` folder to itself.

## What was tried

On 2027-01-01, with a made-up project of two files and OpenCode 2.7.0:

* **A whole run by a real agent.** One of its free models found the files, wrote the criteria and made the change. Another of its free models reviewed it. The run ended verified, and the patch was right when read. It had no sign-in, and it read and edited the project only in its sandbox.
* **A refusal.** Its first model met the provider's free limit. The run paused, said so in the agent's own words, and went on later with another of its models.
* **Control from a real app.** Claude Code started `formation mcp` with `--may read`, found the paused run and said why it stood still.

Kimi Code CLI 2.12.0 started in the sandbox and asked for a sign-in, as it should. Hermes 1.1.2 started in the sandbox too. Neither has answered a run yet.

No other agent has been tried, and none with a large project.

[`check_agents.py`](../scripts/check_agents.py) tests both directions with a synthetic agent that also tries to leave its sandbox.
