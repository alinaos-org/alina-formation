# 55 · Edit live with an agent

Talk with Claude Code or Codex while it edits your project in a private copy. You see each step and the change as it grows. Say more while it works, comment on lines, and go back to any message with the files as they were then. Your repository changes only when you put the result on a branch.

Use [a run](49-development-workbench.md) instead when you know what you want and would rather read one tested result later. A conversation has no tests written first and no second model as a reviewer. You are the reviewer.

## Start

You need a linked project and Claude Code or Codex signed in. [Getting started](50-getting-started.md) does both.

**In the window,** open **Edit live** in the left column, press **Ctrl 7**, or run `formation-desktop --edit`. Write what you want and press Enter.

**In a terminal,** go to the project's folder:

```sh
formation chat "Refuse a negative amount in transfer"
```

`formation chat` without words turns the terminal into the conversation. Type while it works. `/stop`, `/back 7`, `/forward`, `/diff`, `/check` and `/quit` do what they say.

## While it works

* **Say more at any time.** The agent gets it between two of its steps. Each message shows whether it waits, has left, was read or was not sent.
* **Stop.** What it changed so far is kept.
* **Close the window.** The work goes on, and the conversation is there when you come back.

## Comment on lines

Press a line in the change, or hold Shift and press another for several. Write your comment and press Ctrl Enter. Add as many as you like, up to 32. They go along with your next message, each with the lines it is about. Without a pointer, press **Comment** beside a file and write the lines as `src/pay.py:40-42`.

If the files change while you write, the page keeps showing what you commented on and says so.

```sh
formation chat --on src/pay.py:40-42="Use the helper above"
```

A `~` before the number means a line that was removed.

The same comments work on a finished [run](49-development-workbench.md#ask-for-changes-to-a-finished-result). There they start a new run from that result: press the lines in its change, or use `formation revise --on`.

## Go back

**Go back to here** beside one of your messages returns the files to what they were before it. The agent no longer knows of anything after that point. **Take it back** undoes this until you say something new.

## Keep the result

The change shows which of your [granted checks](49-development-workbench.md#use-the-runs-page) passed on exactly these files. The agent can run them, and so can you. Then put it on a new branch. Formation adds one commit with the conversation's title and names the checks that passed. If not all did, it says so and asks again. Nothing is merged or pushed.

## By voice or glasses

In a [private session](48-project-controls.md#edit-live) you can hear where the newest conversation stands, say more, stop it, go back one message, run the checks and put the result on a branch. You begin a conversation in the window or a terminal.

## Keys

| Key | Action |
|---|---|
| Enter, Shift Enter | Send, or start a new line |
| Ctrl . | Stop |
| Ctrl M | Let the other client answer from now on |
| Ctrl R, Ctrl Shift R | Go back to before your last message, or take that back |
| Ctrl J | In a narrow window: the change, or the conversation |
| Ctrl L | Only what changed since your last message, or all of it |
| Ctrl Shift K | Run the checks |
| Ctrl P, Ctrl Shift P | Put it on a branch, or take the branch back |
| Ctrl Enter | Confirm what is asked, or add a comment |
| Ctrl N, Esc | All conversations |
| Ctrl Delete | Remove the conversation and its copy |
| Page Up, Page Down, F5, F6 | Scroll, read again, read the status |

## What the agent can do

It gets eight tools, all Formation's own: list, read and search files, edit, write and delete a file, run a check you granted, and read the change. Its own tools are turned off. It has no shell, no network through Formation, and no way to your folder. Checks run in the [same sandbox](49-development-workbench.md#how-a-run-works) as in a run. If the client reports any other tool, or uses one, Formation ends it.

Each message starts a request on your subscription and counts toward [your limits](reference.md#set-subscription-limits). The client reads the files it asks for, so their text goes to its provider. Formation keeps the whole conversation on your computer and sends what still counts again each time the client starts.

When your plan is full, the conversation ends and says when the client can be asked again. The same happens when Claude reports that the plan is nearly used and does not rule out paid use. Your message is not sent later by itself. Send another one after the reset.

## Limits

* Claude Code and Codex only. API accounts, Gemini, Grok Build, [added agents](54-other-agents-and-apps.md) and local models cannot hold a conversation yet.
* No real client has held one yet. So far it was tested with synthetic clients.
* The [page for your phone](52-phone.md) shows runs. It does not show or continue a live conversation yet.
* It works on this computer, not on [another one](49-development-workbench.md#run-on-another-computer).
* One project at a time in a conversation, and one agent at a time in its copy.
* An agent ends after 300 steps. Say more to go on.
* A very long conversation is shortened from the start before it is sent again. You still see all of it.
* The change starts from the commit the project was at when the conversation began.

## Verification

[`check_talk.py`](../scripts/check_talk.py) plays both clients with synthetic scripts: the eight tools and what they refuse, messages sent while the agent works, comments, going back and forward, stopping, a lost worker, a paused subscription, a client that reaches for something else, branches, and the commands of a private session. [`check_talk_ui.py`](../scripts/check_talk_ui.py) does the owner's part in the packaged window by keyboard. Neither asks a model.

[ADR 109](adr/109-edit-live.md) has the reasons.
