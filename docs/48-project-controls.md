# 48 · Project controls across devices

Manage the same project from a desktop, through dictation, with a short readback on AI glasses or with a compact card on AR glasses. Open a fresh private session whenever you change devices. The [Linux engine](../local/src/interaction/mod.rs) manages projects, goals and receipts. The host decides whether the owner is present and the output is private.

**Available in this preview.** A working Linux desktop, optional local English dictation and a headless protocol with reference hosts. Both glasses layouts on the desktop are previews. The wearable host delivers structured text to a trusted integration. No physical glasses, audio output, vendor app, remote pairing or wearer authentication has been qualified.

## Try it with example data

From a complete checkout with a built native package and a Linux Wayland session, run the following. Replace `./result` with `./result-controls` for the separate voice build.

```sh
python3 -IB scripts/preview_goals.py ./result --controls
```

This starts a temporary Logbook project without a network route, microphone, provider client or personal database. Close it to discard changes. The desktop buttons and text field work throughout the demo.

1. Choose **AR glasses**, **Edit goals** and **Start private session**. Use a private display. Read only is the default for every new session.
2. Choose **Feedback**. The first Logbook goal has a 128 MiB limit. Dismiss the result.
3. Enter `Set feedback Keep peak memory below 69 MiB.` and choose **Review**. Check the project, goal, old value and new value.
4. Choose **Correct**. Replace 69 with 96 and review it again. The first proposal can no longer be confirmed. Choose **Confirm** and check **Feedback** and **Last change**.
5. Lock the session. Choose **AI glasses**, start a read-only session and ask for `Feedback`. The saved value follows the project. Changing surfaces resets access.

The screenshots show a second synthetic Logbook created with **Manage projects**. The preloaded example only needs **Edit goals** for this change.

![Choosing the AR preview and a project grant](previews/native-controls-permissions.png)

![A review of the exact change to the memory limit](previews/native-controls-review.png)

## Use a personal project

Back up with the **previous build** before opening the new library. Close earlier Formation windows. The new worker [upgrades the database](reference.md#back-up-and-restore-a-personal-database) to version 31. Keep the older backup for rollback. Opening a private session can initialize or migrate the library even with read-only project access.

Launch `./result/bin/formation-desktop --controls`, choose **Private project controls** from the launcher menu or use **Ctrl+Shift+G** in Develop. Opening the controls window alone leaves the library closed. A successful save from this window invalidates an open handoff review in its parent. Preserve any draft before switching projects. Reload **Goals** with **F7** from the Develop draft for a change to the same project. Reopen Develop after a project switch. Existing independent windows can retain earlier views. The worker checks the active project and goal revision on a new handoff.

| Permission | What the owner can do | Examples |
|---|---|---|
| Read only | Check guidance and the current project, selected goal, verification, feedback or last local change. Read the project's development run | `Status`, `Project`, `What is the goal?`, `Verify`, `Feedback`, `Last change`, `Run status`, `Results`, `Read result two` |
| Edit goals | Also list and read other goals, change guidance and request a stop for this project's stream or its development run | `Goals`, `Read goal two`, `Choose goal named Cold start`, `New goal Reduce latency verify with Run the cold start tests`, `Set goal Cut startup time`, `Set verification Run 20 trials`, `Set feedback Use at most 96 MiB`, `Pause guidance`, `Stop the run` |
| Manage projects | Also list, create, switch or rename projects in the personal library. Resume a development run | `Projects`, `Projects page two`, `New project Logbook`, `Open project Logbook`, `Rename project Parser`, `Resume the run`, `Put result two on a branch` |

Use one command at a time. List cards offer **Open**, **Select** and **Browse** actions. A project switch or goal selection always opens a review. Goal numbers start at one. Named lookup compares a complete first line, ignores ASCII case and final sentence punctuation and refuses multiple matches. Project names follow the library's exact spelling and SQLite case rules. Check punctuation, values and units in a transcript. A command embedded inside a feedback value stays part of that value.

**Last change** shows the most recent local control action for this project, its UTC date and time, the interface, the goal revision and the receipt. Interface identifies the selected mode. A desktop preview can also save a change in glasses mode.

A project name has up to 80 characters. A goal has up to 420 each for the outcome and verification and 360 for feedback, subject to [storage limits](../local/goals.rs). The editor supports up to 12 goals. Selecting or editing a goal guides future work. Editing a measured goal retires the now-stale measurement. This interface has no operation to delete a project, start a model or a development run, answer a run, change billing, send a message or deploy. The only code it can cause to run is the [resumed checks](#development-runs) of one existing run.

![Saved feedback in a narrow AR preview](previews/native-controls-narrow.png)

## Voice input

The ordinary build takes text. For optional dictation, build the separate package from complete sources.

```sh
nix build .#voice -o result-controls
./result-controls/bin/formation-desktop --controls
```

To try dictation without opening or upgrading the personal library, use the opt-in Logbook example below. The desktop can reach your signed-in PipeWire session through its runtime directory. The network namespace, home and project database stay separate. Closing the demo normally deletes its temporary directory. The plain `--controls` example keeps its own runtime directory with no microphone.

```sh
python3 -IB scripts/preview_goals.py ./result-controls --controls --allow-microphone
```

Choose **Voice**, **Edit goals** and **Start private session**. In Logbook try “Set feedback keep every parse error.” Verify the words before confirming. Switch to the AR preview to read the saved value. Lock and close the example to finish.

For regular use, choose **Voice** and the permission needed for the task. Select **Listen once** and speak a short command. Choose **Done speaking** to finish early. Recording stops after at most eight seconds of samples. **Discard** drops it. The transcript appears in an editable field. Review separately. **Speak again** discards a pending review and starts a replacement. When an edit button supplies a prefix such as `Set feedback `, **Dictate value** fills only the remainder. Selecting **Replace by voice** starts a new draft.

Run as an ordinary user with access to PipeWire and permission to create isolated user and network namespaces. If local isolation fails, the command field remains available for text. The microphone is off at launch. Capture uses the current default PipeWire source, which may be a laptop microphone. Check the selected input before speaking. The driver requests no automatic move, fallback or reconnect. If the source disappears, check the active route before starting a new capture. Actual routing depends on the local session manager. Treat all recognized words as untrusted. Speech cannot grant access or confirm a change.

The [one-shot recorder and decoder](../desktop/gpui/src/controls/voice.rs) use anonymous memory files. The application does not save recordings or submit them to a provider. The model runs on the CPU in a separate namespace with its declared Nix inputs, no user home and no network. Failure leaves text input available. The host still controls swap, crash dumps, display capture, clipboard, accessibility services and audio routing. Use only trusted local components and private output.

A compatible authenticated host may also pipe 0.25–8 seconds of 16 kHz mono signed little-endian 16-bit PCM into `formation-desktop --transcribe-pcm`. Use nonterminal input and output. Success returns one JSON object with `v` equal to 1 and `text` containing the transcript. Empty, silent, odd-length and oversized input fail. The helper never opens the project library or submits a command.

![The local voice controls with the microphone off](previews/native-controls-voice.png)

### Have it read aloud

The same package can read on this computer. The ordinary one cannot, and shows no button for it.

* **In a private session,** press **Ctrl+S** or **Read aloud**. It is off at first. It reads what is on screen, and then each new result.
* **On a run's page,** **Ctrl+Shift+J** reads the newest [answer about the result](49-development-workbench.md#ask-a-question-about-a-result).
* **In a terminal,** `formation ask --aloud` does the same. Ctrl C ends it. It does not know when your screen locks.
* **To stop it,** press **Escape**. Locking the session or losing the output also stops it at once, and it stays off until you turn it on again. A run's page stops reading when its window is no longer the active one.

The sound goes to the output your computer uses when reading starts, and never moves to another one. Check that it is a private one first. The [voice](../desktop/gpui/src/controls/speech.rs) is espeak-ng, which is small and sounds mechanical. It runs without a network, your home folder or a file on disk, and sends no text anywhere.

A host can also pipe up to 12 KB of text into `formation-desktop --speak`. It ends with 0 when everything was said, 2 when the package has no voice, and 1 otherwise.

## Keyboard and accessibility

| Action | Shortcut |
|---|---|
| Choose Desktop, Voice, AI glasses or AR glasses while locked | F2, F3, F4 or F5 |
| Choose read only, edit goals or manage projects while locked | Ctrl+1, Ctrl+2 or Ctrl+3 |
| Start a private session or review a command | Ctrl+Enter |
| Turn reading aloud on or off, in the voice package | Ctrl+S |
| Move between controls and activate a focused button | Tab, Shift+Tab, Enter |
| Focus the command or the private result | Ctrl+K or F6 |
| Read goal, feedback, goals list or projects list | F7, F8, F9 or F10 within the grant |
| Start or finish one recording | Ctrl+M on a speech-enabled surface |
| Confirm, correct or discard | Ctrl+Y, Ctrl+E or Escape |
| Browse long results or command examples | Page Up, Page Down or F1 for examples |
| Lock and drop the session | Ctrl+L, or Escape on an empty session |
| Request interruption of the current project stream | Ctrl+period when granted |

The accessible result groups its heading, field labels, literal values and consequence. A lock, focus loss or detected loss of visibility clears the controls window, local editor history, pending review and in-progress capture. It does not clear other applications, system clipboard history or a screen reader's own queue. A desktop window's focus is only a local signal. Wearable hosts must use authenticated route and removal signals.

![A private outcome in the silent AI glasses preview](previews/native-controls-audio.png)

## Development runs

A [phone or browser](52-phone.md) shows the same runs with their changes, and uses the same arrangement for new goals.

These commands reach the selected project's [development run](../local/workbench.rs) without a screen. They act on the most recently updated run that is working, waiting for a reply or stopped. With none, **Run status** shows the latest run or says the project has none. `Results` reaches every finished change by number. To act on any other run, use the development runs window.

| Command | Permission | Review | Result |
|---|---|---|---|
| `Run status` or `Development status` | Read only | None. The card is the answer | The goal, state, `Stage N of 13` with the current activity, attempts used, checks passed before and after the change, whether replies are simulated, the UTC time of the last update and one sentence about what the run needs |
| `Stop the run` or `Stop development` | Edit goals | The goal, state and stage of the run. The owner confirms that run | `stop_requested`. The run's worker ends its current check, or its wait for a subscription client, and records the stop. `no_run` when that run has nothing in progress |
| `Resume the run` or `Resume development` | Manage projects | The fields of the status. The owner confirms that run at the step and time shown | `resume_requested`. One separate worker continues the run. `no_run` when the project has no open run |
| `Approve the parts` or `Start the parts` | Manage projects | The fields of the status with every proposed part in full. The owner confirms that run at the step and time shown | `approve_requested`. One separate worker opens the first part. No model is asked. A run that came through the queue goes back to it. `unchanged` when no parts wait for approval |
| `Put the run on a branch` or `Deliver the run` | Manage projects | The fields of the status and the new branch's name. The owner confirms that run at the step and time shown | `deliver_requested`. One separate worker adds one new branch, with one commit or one for each part, in the linked repository. Nothing is merged or pushed. `unchanged` when the run is not verified or is already on a branch |
| `Results`, `What is finished?` or `Results page two` | Read only | None. The card is the answer | The project's verified changes that are not on a branch, newest first, three to a page and numbered up to 12. Each has its goal, or for work that Formation found itself the number of improvements |
| `Read result two` | Read only | None. The card is the answer | The goal, what the change does in the words of the model that made it, how many files it touches, checks before and after, who accepted it in review, and its branch once it has one. **Next** reads the one after it |
| `Put result two on a branch` or `Deliver result two` | Manage projects | The same as `Put the run on a branch`, for that change | The same |
| `Bring the run up to date`, or `Bring result two up to date` | Manage projects | The fields of the status. The owner confirms that run at the step and time shown | `refresh_requested`. One separate worker makes [the same change on the project's newest commit](49-development-workbench.md#bring-a-finished-result-up-to-date), as a new run. No model is asked. `unchanged` when the project has not moved on. If both changed the same place, **Run status** says so |
| `Bring everything up to date` or `Bring the results up to date` | Manage projects | Every finished change that the project has moved on since, by its goal. The owner confirms exactly those | `refresh_requested`. One separate worker does the same for each of them, oldest first. One that cannot come along is left as it is. `unchanged` when there is none |
| `Leave out improvement two`, or `Leave improvement two out of result one` | Manage projects | For work that Formation found itself: what goes, what stays and the fields of the status. The owner confirms that run at the step and time shown | `leave_requested`. One separate worker puts the others together again and runs every check on them. No model is asked. If they do not pass, everything stays as it was and **Run status** says why. `missing` when the result has no such improvement, `unchanged` when only one is left or it is already on a branch |
| `Keep the change by model two`, or `Keep model two of result one` | Manage projects | For a finished [race](49-development-workbench.md#race-several-models): the change to keep and the one it replaces, each with its model, size and description, and the fields of the status. The owner confirms that run at the step and time shown | `keep_requested`. One separate worker makes that change the result. No model is asked. `missing` when that change did not pass, and `unchanged` when there is nothing to choose |
| `Queue status` | Read only | None. The card is the answer | How many runs wait and how many are running, for this project and in total. Other projects are never named. It also counts the finished changes here that are not on a branch |
| `Project rules` | Read only | None. The card is the answer | How many [rules files](49-development-workbench.md#follow-the-projects-own-rules) are followed, changed or waiting, and how many folders are closed. It names none. Approving one needs the window or a terminal, because its exact words count |
| `Start the repeated work` or `Repeat the work now` | Manage projects | The work this project [repeats](49-development-workbench.md#go-on-after-a-restart-and-repeat) (the one saved last): its goal, who answers, who reviews, the most requests, improvements and time it may use. The owner confirms | `repeat_requested`. One separate worker does it once, as it was saved. This sends the project's text to the models named. `no_run` when the project repeats nothing, `unchanged` while it is under way |
| `Ask for changes` and then what should be different, or `Ask for changes to result two` and then that | Manage projects | The change, the finished result it starts from, who answers, who reviews, the most requests and how many goals started today. The owner confirms. It needs the same permission as a new goal | `work_requested`. One separate worker starts [a new run from that result](49-development-workbench.md#ask-for-changes-to-a-finished-result) |
| `Ask about the result` and then a question, or `Ask about result two` and then that | Manage projects | The question as it was understood, the change, who answers and how many were asked today. The owner confirms. They must have [set a daily number](49-development-workbench.md#ask-a-question-about-a-result) on a trusted screen | `question_requested`. One separate worker asks one model. The run stays as it is |
| `Read the answer about the result` | Read only | None. The card is the answer | The newest question about the latest run, the answer, whose opinion it is and anything to be careful about |
| `Stop the question` | Edit goals | The question. The owner confirms | `stop_requested`. Whether the request was used is then not known |
| `Start work on` and then a goal | Manage projects | The goal as it was understood, [pictures or files](#attach-a-picture) that go along, who answers, who reviews, the most requests and how many goals started today. The owner confirms. The owner must have [allowed this for the project](49-development-workbench.md#start-a-new-goal-from-a-private-session) on a trusted screen | `work_requested`. One separate worker starts the goal as one run. This sends the goal and the project's text to the models named. Without the owner's permission, or once the day's goals are used, the card says so and nothing can be confirmed |
| `Start work at 22:30 on` and then a goal | Manage projects | The same, with the time. `10:30 pm` and `6 am` work too | The same. It [starts by itself](49-development-workbench.md#start-at-a-set-time) the next time the computer's clock shows that time. `Queue status` names the next start |
| `Find results about` and then a few words | Read only | None. The card is the answer | This project's runs that hold every one of the words, three to a page, numbered like `Results`. Runs without a finished change are listed too, and say so |
| `How much have I used?` | Read only | None. The card is the answer | What this project asked of each model in the last 7 days: requests and tokens, from Formation's own records |
| `Stop the queue` | Edit goals | The same counts. The owner confirms | `stop_requested`. The queue starts nothing more and asks its running runs, in every project, to stop. `no_run` when nothing is working |

Each command is the whole phrase. `Stop`, `Resume`, `Yes`, `Confirm` and longer sentences containing a command are refused. Numbers belong to the list a session last read, so a change that finishes meanwhile does not move them. Ask for `Results` again to see new ones.

Apart from the owner's own goal text, a model's short description of a part or a finished change, and its answer to a question, a card never contains source text, file names, patch text or check output. An answer can name files or quote code. A goal or a description that holds a home directory path, credential material or hidden characters is replaced by a notice.

A stop is a request. The session returns before the run's worker has ended its check, and it reports nothing about what ended. Ask for **Run status** afterwards. A run that lost its worker is recorded as stopped at once.

Resume applies to a stopped run, or to a working run whose worker is gone. The review is bound to the run, its state, stage, attempt, step and last update. If any of them changed before the owner confirmed, the session closes as stale and nothing starts. A run that is working with a live worker, or waiting for a reply, answers `unchanged`. After confirmation the session starts `formation-local --workbench` once, in its own process group with only `HOME`, `XDG_DATA_HOME` and `PATH`, sends it one resume request and returns without waiting. The session can close while the run continues. Resume repeats what the development runs window's resume does: it continues the existing run in its private copy with the [checks the owner already granted](../local/src/workbench/cycle.rs), sandboxed and without a network. A simulated run keeps reading its recorded replies. A run that needs a reply waits for it again. Apart from work its owner saved to repeat and new goals they allowed, no session command starts a run. None writes a reply, changes the granted checks, discards a run, adds other work to the queue, merges or pushes.

These commands write no change receipt. **Last change** stays as it was. The run's own journal records the stop, the resume, the approval and the branch.

A resumed run never asks a model. A session cannot choose a model or a limit for a request. Saved work and new goals have the ones the owner chose on a trusted screen, and the owner hears them before confirming. For anything else, only a trusted host can [ask a subscription client](49-development-workbench.md#ask-a-subscription-client) for a run's reply. A session can stop such a request while it is out. Formation then says the request was stopped and that its usage is not known.

### Edit live

These reach the selected project's newest [conversation with an editing agent](55-edit-live.md). Its owner began it, and chose who answers, in the window or a terminal.

| Command | Permission | Review | Result |
|---|---|---|---|
| `What is the agent doing?`, `Agent status` or `Read the answer` | Read only | None. The card is the answer | The conversation's title, the agent's latest words, whether it works, and how many files changed and checks passed |
| `Tell the agent` and then what | Manage projects | The message as it was understood, the conversation and who gets it. The owner confirms | `talk_requested`. One separate worker sends it. An agent that is working gets it between two steps |
| `Stop the agent` | Edit goals | The conversation. The owner confirms | `stop_requested`. What it changed is kept |
| `Take back my last message` or `Undo my last message` | Manage projects | That message. The owner confirms | `talk_requested`. The files go back to what they were before it |
| `Check the edit` | Manage projects | The conversation. The owner confirms | `talk_requested`. The granted checks run on the files as they are. No model is asked |
| `Put the edit on a branch` or `Deliver the edit` | Manage projects | The branch's name. The owner confirms | `talk_requested`. Only when every check passed on exactly these files. Otherwise `unchanged` |

The review is bound to the conversation. Going back, checking and delivering are also bound to its files, so a change in between closes the session as stale. The agent's words can name files or quote code. A long answer is cut, and one with a home directory path, credential material or hidden characters is replaced by a notice.

## Three different stops

| Control | Effect |
|---|---|
| Stop reading, dismiss or discard | Clear private output, recording or proposal. Leave existing work alone. |
| Pause guidance | After review, deselect the active goal for future handoffs. Select a goal to resume. |
| Stop work | Request interruption of the current stream for the bound project. A transcript needs review. The dedicated trusted control can request it directly. |

A fourth, **Stop the run**, asks a [development run](#development-runs) to stop after review. It never reaches a stream, and **Stop work** never reaches a run.

The [worker stop channel](../local/src/interaction/stop.rs) reaches a local stream without asking a model, including while the library's writer is busy. It covers the current streaming worker and all its lanes. A reviewed request is bound to that stream. A later run cannot inherit the request. An empty or failed channel leaves remote work and final usage unconfirmed. Check the saved turn and the provider's usage record before retrying. No command here revokes future dispatch across a fleet, stops an unrelated cloud machine or proves settlement.

## Host integration

See [ADR 076](adr/076-project-controls.md) and the [wire types](../local/interaction.rs). Keep all privileged functions in a trusted host. A physical client needs a separately qualified identity, private route, transport and removal signal. No public listening endpoint is provided.

1. Create two distinct unnamed Linux `AF_UNIX` `SOCK_SEQPACKET` pairs in the signed-in parent. Start `formation-local --interaction` with the worker's bidirectional owner endpoint at descriptor 0 and input endpoint at descriptor 1. Use a private personal data root. Close unused copies. The worker checks socket type, addresses, creator PID and user. It shuts down writes on descriptor 1 before hello.
2. Read the `hello` event from the owner socket. Version 1 uses one JSON message per packet, up to 16,384 bytes. Frame fields are `v`, `session`, `seq` and `op`. The two channels have independent sequences starting at 1. Events add `channel` and `reply` in place of `op`. Owner sequence 0 carries unsolicited lifecycle events. Reject unknown fields, versions and gaps.
3. Only the owner can `open`. Select `personal`, `private_output` true, a surface, a minimum grant and 1–120 idle seconds. There is a ten-minute absolute maximum. Only successful trusted interactions refresh idle. Discard old frames after suspension. The desktop uses the maximum idle setting.
4. Supply a separately isolated adapter only the input endpoint and the [input binding](../scripts/formation_controls/control_host.py) for the next message. Each input carries `scope` and one `intent`. A surface label is informational. Never expose the owner channel, filesystem, environment or general worker protocol to a recognizer.
5. A `ready` event contains an opaque ticket. After checking the route, the host requests `present`. Render only that card as inert text. Do not interpolate it into markup or commands. Drop it by `expires_at_ms` on the host's Linux boot clock, within 30 seconds of the proposal. A scope change, replacement database or lost route requires a fresh session. Idle hosts must keep polling.
6. Only an independent owner action can `confirm` the pending seal. A correction or new input replaces the pending proposal. The worker resolves the exact change again inside the write transaction. Successful edits rotate the scope. Replaying the most recent identical save frame returns the receipt without another write. Altered replay closes the session. After an uncertain outcome, reopen and inspect **Last change** and the current value. The last 32 changes per project contain receipt metadata only. The newest entry may refer to another change.
7. A host should treat `stop_requested`, `resume_requested`, `deliver_requested`, `refresh_requested`, `repeat_requested`, `work_requested` and `no_run` as final answers to the pending item and say only what they state. `resume_requested` means a worker was started. It does not mean the run passed or is still going. The resumed worker receives the session's `HOME`, `XDG_DATA_HOME` and `PATH` when they are set and nothing else from the session.
8. On lock, device removal, revocation or loss of privacy, stop capture, interrupt presentation, erase queued output and close both descriptors. No durable device grants are issued. A fast stop or emergency control belongs to the trusted host. Never translate an unsolicited transcript, model output or device event into privileged approval.

The [glasses host](../scripts/formation_controls/wearable_host.py) is a reference integration for an authenticated local relay. Supply a stable opaque object for exactly one owner, device, house and private route. Invalidate the object on every route change. Send one literal caption or readback section at a time. AR uses up to 64 characters per section and screenless readback uses up to 96. A real device completion callback must acknowledge each section. A repeated section requires a new acknowledgement. A separate owner action after the final section can confirm. If the review expires, request it again. Keep mute, dismiss and stop accessible independently. The reference never synthesizes speech or opens a network connection.

### Accept an external proposal

For a separate recognizer that already supplies a command, use `input_binding()` and give the isolated input process only a duplicate of the input descriptor and that binding. The recognizer can send one proposed intent. Call `poll()` on the owner loop. An `input_ready` signal carries no private content or confirmation capability. It leaves the proposal undisplayed until the owner requests `review()`. A second binding is refused while the first is outstanding. Dismiss or finish one request before starting another. A late, conflicting or superseded message may end the session. Never retry a save in response to a missing acknowledgement.

### Attach a picture

A camera's picture goes the same way as a file in the window. The host hands it to `formation-local --workbench` with [`attach`](49-development-workbench.md#give-a-goal-pictures-and-files), as base64 in `data` with a `name`. The worker removes its place and keeps it. The host puts the returned records in `attached` of a `start_work` intent. The card then has a field **Files that go along** with every name, and nothing starts before the owner confirms. Do not attach what the owner did not choose to capture. No physical camera has been tried.

### Supply a wearable recording

Both packages include the [Python reference hosts](../scripts/formation_controls/__init__.py) under `share/formation/hosts/formation_controls`. Use a trusted, isolated Python interpreter and import `Wearable` from `formation_controls` using that package directory's parent. Supply the absolute `bin/formation-local` path from the desktop package. Preserve that directory when invoking the worker so that the [dictation helper](../scripts/formation_controls/dictation.py) can find its companion. Only the voice build supports speech. The host uses the standard library on Linux.

1. Check the wearer and private route. Open the least privileged session and keep the owner event loop polling during capture and decoding. The integration supplies all real hardware events.
2. On a dedicated owner action, call `begin_voice(stop_capture)` before activating the microphone. Optionally supply a previously selected field prefix such as `"Set feedback "`. Keep the returned token private to the driver. Indicate recording, enforce an independent limit of eight seconds and provide an immediate mute.
3. Stop the microphone. Deliver one bounded PCM clip to `finish_voice(token, pcm)`, then clear the source buffer. The stop callback must tolerate the microphone already being off. Late and duplicate completions are refused. A session or route change requires a new capture.
4. The owner loop receives `dictation_ready`, `dictation_failed` or `dictation_expired` from `poll()`. An explicit owner request for `review_voice()` can then produce a review or the requested item. Confirm only after complete delivery and a separate deliberate action. A transcript alone never requests output or confirms a change. Call `dismiss()` to discard an item, `stop()` for the current stream or `close()` immediately on any loss of trust.

## Verification

Run from complete sources with a native build and the [test outputs](reference.md#verify-the-preview). Use a temporary profile or the supplied fixture scripts.

```sh
python3 -B scripts/verify_phase_two.py --text-only
python3 -B scripts/check_fresh_vm.py
python3 -B scripts/check_controls_contention.py --worker ./result/bin/formation-local
python3 -B scripts/check_controls_expiry.py --worker ./result/bin/formation-local
python3 -B scripts/check_controls.py --runs
nix build .#voice-test-tools -o result-voice-tools
python3 -IB scripts/check_controls_voice.py ./result-controls ./result-voice-tools
python3 -IB scripts/check_read_aloud.py ./result-controls ./result-voice-tools
```

The [contention test](../scripts/check_controls_contention.py) confirms two different proposed edits against the same revision at once. It checks the surviving value and receipt after each race. The separate [ten-minute expiry test](../scripts/check_controls_expiry.py) uses the real boot clock and production timeouts. It covers an edit delayed across expiry, untrusted input during idle and an active owner at the absolute deadline. The [broker and simulated wearable tests](../scripts/check_controls.py) include malformed packets, privilege limits, interrupted output, revocation, replay, changes from another window, older databases, deletion and a stopped fixture stream. With `--runs` the same script reads, stops and resumes a scripted run on a synthetic repository. That part places checks in systemd user scopes, so it runs outside the offline namespace in the suite's `runner` group. To check an actual previous build, pass `--previous /path/to/version-30/bin/formation-local` and `--worker /path/to/new/bin/formation-local` to that script in an isolated environment. The [desktop](../scripts/check_controls_ui.py) and [AT-SPI](../scripts/check_controls_a11y.py) use disposable profiles. The separate [voice check](../scripts/check_controls_voice.py) uses a pinned public speech excerpt, a virtual input and a device-free namespace. It exercises both headless hosts, the disposable example with and without microphone access, a button-only desktop save and keyboard controls for recording and discarding. See the [run record](benchmarks/2026-12-24/controls-verification.json) for results and limitations.

### Local measurements

Run with the packaged worker and [Wayland test tools](reference.md#verify-the-preview) on Linux. The [worker benchmark](../scripts/bench_controls.py) starts its own offline namespace. Use an isolated namespace for the [cycle test](../scripts/bench_controls_cycles.py) and the [five-minute observation](../scripts/bench_controls_idle.py). Both run on private headless displays with synthetic libraries.

```sh
python3 -IB scripts/bench_controls.py ./result-controls
env -i LANG=C.UTF-8 PATH="$PATH" unshare -Un --map-current-user --keep-caps bash -ec '
  ip link set lo up
  export HOME="$(mktemp -d)"
  export XDG_RUNTIME_DIR="$HOME"
  result-a11y/bin/python3 -B scripts/bench_controls_cycles.py ./result-controls
  result-a11y/bin/python3 -B scripts/bench_controls_idle.py ./result-controls
  rmdir "$HOME"
'
```

On one NixOS host on 2026-12-24, [100 fresh sessions](benchmarks/2026-12-24/controls-latency.json) committed 100 edits with no net increase in open descriptors in the calling process. Times below cover local host and worker calls on a populated synthetic library. Other checks were running, caches were left warm and input recognition, device transport, real client service and remote shutdown were outside the measurement.

| Operation | Trials | Median (ms) | 95th percentile (ms) |
|---|---:|---:|---:|
| Open session | 100 | 21.380 | 25.300 |
| Read status | 100 | 1.270 | 1.965 |
| Read details | 100 | 1.984 | 2.800 |
| Prepare a change | 100 | 1.152 | 1.712 |
| Confirm and save | 100 | 12.863 | 16.300 |
| Request stop through local acknowledgement | 32 | 1.007 | 1.621 |
| Same stop through local stream process exit | 32 | 84.804 | 88.383 |

Each stop targeted a scripted client holding the writer lease. Process exit was observed through a Linux process descriptor. An [earlier run](benchmarks/2026-12-24/controls-latency-polling.json) used a polling wait and measured 115.000 ms at the 95th percentile. Both runs used the same worker. The different observation methods preclude an improvement claim. All interrupted operations retained uncertain remote status.

In [100 read-only AR preview cycles](benchmarks/2026-12-24/controls-cycles.json) on one 1440×960 headless Wayland seat, all 11 locked samples showed one process, 54 file descriptors and 389,120 bytes of SQLite files. Proportional set size went from 142.83 MiB after warmup to 133.53 MiB at the last sample. The test opened a fresh session in the same window, requested status and locked it each time.

A [separate five-minute test](benchmarks/2026-12-24/controls-idle.json) left a project creation proposal unattended. It was visible at 25 seconds and gone at 35. The session was open at 115 seconds. At 125 seconds it was locked and the worker had exited. At 300 seconds it remained locked. A stale confirm and a fresh session left no change receipt or conversation turn. The GPUI process and its worker averaged 0.09% of one logical core. Peak sampled proportional set size was 175.70 MiB. This covers the active and locked portions of a single test. It excludes the compositor, test harness, external graphics allocations, speech and device software. It does not establish battery life or hardware response time.

## Implementation references

Checked on 2026-12-24. The transport uses [unnamed socket pairs](https://man7.org/linux/man-pages/man2/socketpair.2.html), [Unix peer credentials](https://man7.org/linux/man-pages/man7/unix.7.html), [half-close](https://man7.org/linux/man-pages/man2/shutdown.2.html), [disconnect polling](https://man7.org/linux/man-pages/man2/poll.2.html) and [a clock that includes suspend](https://man7.org/linux/man-pages/man2/clock_gettime.2.html). These mechanisms bind local processes. They do not authenticate a human.

The voice build uses [PipeWire recording](https://docs.pipewire.org/page_man_pw-cat_1.html), [stream properties](https://docs.pipewire.org/page_man_pipewire-props_7.html) and [WirePlumber's linking policy](https://pipewire.pages.freedesktop.org/wireplumber/policies/linking.html) for source behavior. [Whisper](https://github.com/openai/whisper) supplies English recognition through [whisper.cpp](https://github.com/ggml-org/whisper.cpp) and [the pinned tiny.en conversion](https://huggingface.co/ggerganov/whisper.cpp/blob/main/ggml-tiny.en.bin). The [Nix build](../flake.nix) pins the model by hash and includes both license notices. [Bubblewrap](https://github.com/containers/bubblewrap) provides isolation according to the configured mounts and namespaces. The test waveform comes from the [whisper.cpp speech sample](https://github.com/ggml-org/whisper.cpp/blob/v1.9.5/samples/jfk.wav).
