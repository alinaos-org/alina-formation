# Formation by Alina

*Multiple models. One mission.*

Formation is an open-source, local-first workstation for developing software with AI tools, comparing answers and keeping the evidence behind a decision.

**The end goal is [monitorless, keyboard-optional computing through AI and AR glasses](docs/47-monitorless-computing.md).** Set a goal, let ALINA work, inspect evidence and redirect or stop a project from your glasses. The Linux preview includes [private project controls](#try-project-controls), optional offline English dictation and a headless host for each glasses format. Physical glasses, wearer identification and private spoken output still need testing.

**[Develop with a team](docs/42-develop.md)** brings roles, project files, Git changes, independent replies and checked patches together. Start with one task. Choose a supported subscription client or a local model, or bring back a reply from an external tool. Each handoff shows the exact message before it leaves Formation.

**Rust and GPUI are the primary desktop.** Local chats save projects, conversations and cited decisions on this device. [Ask once](#ask-multiple-models-live) to watch Ollama, Codex, Claude Code and Google Gemini side by side. You can also compare two local models or review existing replies offline. The demo workspace and both web versions use scripted responses. Direct metered API access is off for chats, and off for development runs until you turn it on. Native clients use their own plans. [Set subscription limits](#set-subscription-limits) before comparing.

![Home, with a field for the next improvement and the open runs](docs/previews/native-home.png)

## Start in the desktop

**[Getting started](docs/50-getting-started.md)** covers installing, connecting a model and taking your first improvement to a branch.

```sh
nix profile add .        # or: nix build . and use result/bin
formation-claude connect # sign in Claude Code for Formation
formation-desktop
```

Without a display, or over SSH, use the `formation` command. `formation setup` gets a repository ready, `formation improve "GOAL"` makes one tested change and `formation deliver` puts it on a branch. See [the terminal guide](docs/50-getting-started.md#in-a-terminal).

The window opens on **Home**. Say what Formation should work on, see what is under way and what a run still needs. **F1** finds any page by name. **[Appearance](docs/50-getting-started.md#choose-how-it-looks)** offers 22 light and dark themes, your own colours, text from 90 to 175%, fonts and spacing. The menu entry **Formation by Alina** opens the same page. Launchers with action support also offer the development runs, **Local chats**, **Develop with a team**, **Private project controls**, **Compare subscriptions**, **Personal assistants** and **Offline example**. The scripted demonstration opens only when you ask for it, or with `formation-desktop --demo`.

**Upgrading?** Close earlier Formation windows first. Before this build changes the format of your library it [keeps a private copy](docs/50-getting-started.md#upgrades-and-going-back). An older build cannot open an upgraded library.

To [compare subscriptions](docs/previews/native-subscription-menu.png) from the checkout, run the following commands in a Wayland session.

```sh
nix build .
./result/bin/formation-desktop --subscriptions
```

This opens a blank composer with Claude Code and Gemini Medium selected. No usage check, local discovery, confirmation or prompt runs at launch. You can change the selection. The [guided engineering review](docs/32-local-reviews.md#use-two-subscriptions-for-a-review) uses a separate, project-specific draft with the question and two excerpts already filled in.

## Try project controls

Open the [Logbook example](docs/48-project-controls.md#try-it-with-example-data) on Linux Wayland with an offline, disposable profile. It needs a complete checkout, a native package and permission to use Linux user and network namespaces.

```sh
python3 -IB scripts/preview_goals.py ./result --controls
```

Choose **AR glasses** and **Edit goals**, open a private session, then choose **Feedback**. Enter `Set feedback Keep peak memory below 96 MiB.` and review the exact change before confirming. Try **AI glasses** to see a silent readback. Both are previews. Close the window to discard the example.

![Reviewing a change in Project controls](docs/previews/native-controls-review.png)

For your personal library use `./result/bin/formation-desktop --controls` or **Ctrl+Shift+G** from Develop. To add push-to-talk English input, build `nix build .#voice -o result-controls` and run `./result-controls/bin/formation-desktop --controls`. Select **Voice**, start a private session and choose **Listen once**. The default microphone stays off until requested. The voice package includes a local model. No account or provider is used. The Logbook example keeps the microphone disconnected by default. To try voice in Logbook without opening your own library, run `python3 -IB scripts/preview_goals.py ./result-controls --controls --allow-microphone`. Check your default PipeWire input first.

See the [command list, permissions, keyboard controls and integration guide](docs/48-project-controls.md). These sessions can manage projects and goals, request a stream interruption and [read, stop or resume a development run](docs/48-project-controls.md#development-runs). They can [start a new goal](docs/49-development-workbench.md#start-a-new-goal-from-a-private-session) where you allowed that, or work you saved to repeat, after the models and limits are read out. They cannot choose a model, raise a limit or release software.

## Develop a project inside Formation

Link a project to a repository, describe an improvement and let Formation take it to a verified patch in a private copy. Formation freezes how success is measured, builds and tests each proposal with no network under limits you grant, rolls back what fails and keeps the evidence. A verified change goes on a new local branch only after you confirm. Your files and other branches stay as they are. A larger goal can be [split into several runs](docs/49-development-workbench.md#split-a-larger-goal), once you approve the parts. Formation can also [find the work itself](docs/49-development-workbench.md#let-formation-find-the-work), within limits you set, and [repeat that every night](docs/49-development-workbench.md#go-on-after-a-restart-and-repeat). Open the window with `formation-desktop --runs`, use [`formation` in a terminal](docs/50-getting-started.md#in-a-terminal), or send the same steps as JSON to `formation-local --workbench`.

See [how a run works, the keys, the headless actions and the limits](docs/49-development-workbench.md). This preview needs Linux with a systemd user manager. A run can ask one of your subscription clients for its proposals, inside a cap you set, and only after you confirm what will be sent. Twenty-two of the first twenty-five [live runs](docs/49-development-workbench.md#live-trials) reached a verified change. Most were small tasks, so this is not a rate to rely on. You can also turn on an Anthropic or OpenAI API account with a monthly ceiling, and queue runs across projects. Voice and glasses sessions can read a run, stop or resume it, start its proposed parts, put its verified change on a branch, read or stop the queue, and start work you saved to repeat.

## Try project goals offline

From a complete source checkout with a built native package, run the following in a Linux Wayland session with user and network namespaces available.

```sh
python3 -IB scripts/preview_goals.py ./result
```

This opens **Logbook** with two example goals and an isolated profile. Closing the demo discards its edits. It has no network route to providers or local models. In the [goal editor](docs/45-persistent-projects.md#what-works-in-the-native-preview), **Ctrl+P** reveals the project language policy and **Ctrl+S** saves and selects a goal. From a blank brief, **Ctrl+E** starts from the goal. **Ctrl+I** opens the team gallery. A matching goal highlights **Optimize a kernel**.

Add `--measured` to open four [measured search workloads](docs/46-rattle.md#experiment-3--compare-with-optimized-rust). **Ctrl+P** shows how the worker chose between Rust and Rattle for each workload. **Ctrl+Page Up** and **Ctrl+Page Down** switch goals. This example uses recorded CPU timings on synthetic data. It requires neither compiler nor provider access.

For a [change of goal](docs/46-rattle.md#experiment-5--feedback-changes-the-decision), use `--feedback` in place of `--measured`. This disposable project starts with the revised requirement and a saved assessment of a Rattle implementation. Press **Escape**, **Ctrl+B**, then **Ctrl+1** to inspect the result. No model or build runs in either demo.

For persistent use after backup, run `./result/bin/formation-desktop --goals`, choose **Goals** in Local chats or press **F7** in Develop. One active goal and its latest feedback follow the project across new development handoffs. Saving cannot start a model, build or deployment. The [Rattle trials](docs/46-rattle.md) use fixed local examples. The [unattended workflow](docs/adr/074-autonomous-projects.md) is proposed.

## Open the developer workspace

Choose **Formation by Alina → Develop with a team**, press **Ctrl+6** from a project or run `./result/bin/formation-desktop --develop`. Start with a small task such as [preventing duplicate delivery](docs/42-develop.md#example-recovery-for-an-interrupted-request). Opening the workspace leaves all tools idle.

| Goal | Action |
|---|---|
| Pick roles | **Ctrl+I** previews [six editable teams](docs/42-develop.md#start-with-a-team-template), including a Claude and Gemini debugging team. **Ctrl+T** edits them. |
| Continue work | **Ctrl+S** saves a task. **Ctrl+B** finds [earlier tasks](docs/42-develop.md#save-and-resume-a-task). |
| Choose a recipient | **Ctrl+K** opens the tool list. **Ctrl+U** [suggests a tool](docs/42-develop.md#suggest-a-tool) from the task, allowance and available history. |
| Add context | **Ctrl+O** browses a folder. **Ctrl+D** [selects a saved decision](docs/42-develop.md#reuse-a-saved-decision). **F9** opens the same selection from the decision reader. |
| Review | **Ctrl+Enter** previews the message. **Ctrl+H** in Develop [combines two to four existing replies](docs/42-develop.md#bring-independent-work-together) offline. |
| Continue a comparison | **F10** opens the original replies from an eligible comparison. **Ctrl+J** after input review lets you [quote several replies in a single brief](docs/42-develop.md#review-several-replies-in-one-brief). |

These actions do not submit prompts. The [workspace guide](docs/42-develop.md) explains subscription checks, manual returns and patch export. See [what passed and what remains unverified](docs/44-develop-verification.md).

The picker distinguishes native text requests through Claude Code, Gemini via Antigravity and Codex, a selected Ollama model, and nine manual destinations including Grok Build and Unharnessed. A found command only indicates local presence. External apps control their own billing. Formation never launches an external tool from a manual handoff or applies a patch to your checkout.

![Reviewing a proposed change on the native desktop with a synthetic project](docs/previews/native-develop-patch.png)

## Run the offline preview

On x86_64 Linux with Nix flakes and a graphical session, run from the repository root. The initial build needs dependency downloads. The first native build compiles GPUI and can take several minutes.

```sh
nix run .
```

Formation opens a scripted comparison. Press **Ctrl+N** to start a Single thread without app instructions. **Enter** sends a prompt, **Shift+Enter** adds a line and **Escape** closes a panel or stops playback. See the [native walkthrough](docs/25-desktop-preview.md#walkthrough) for screenshots and shortcuts.

## Explore model performance offline

The [native scorecard](docs/29-model-performance.md) works with saved conversations. To explore without using a personal profile or subscription, run this disposable Linux demo on Wayland. It needs user namespaces, util-linux and iproute2. The first two commands build the packages. Repeat only the last command to open the demo again.

```sh
nix build .
nix build .#bench-tools -o result-tools
./scripts/score_demo.sh
```

1. In **Synthetic lab**, press **Ctrl+P**. Use **Page Down**, **Page Up**, **Home** and **End** to read long results. Choose **By task** to switch between ratings, completion, latency, objective integer checks, citations and retries. Choose a row to compare the models on that task. **Details & trends** shows sample counts, uncertainty and recent answers. Choose [Replay history](docs/previews/native-replay.png) in the overview to test earlier suggestions on later questions. Switch between Quality and Speed or open an unfavorable result.
2. Return to Local chats with **Escape**. Press **Ctrl+L** and type `Implement a Rust iterator that groups consecutive duplicates.` Choose **Auto route**. Compare the Balanced recommendation to the two shadow suggestions. Choose **Quality** or **Speed**, then **Check again**.
3. Return to Local chats. Select **Local pairs** in the sidebar. Repeat with **Local only** and inspect the two installed model fixtures. **Select and recheck** switches the local choice and drops any previous confirmation.
4. Open **Changing leader**. Press **Ctrl+P** and choose **Replay history**. Try [Last 16](docs/previews/native-window-16.png) and **All**. These read-only comparisons use the same 40 test questions. They leave live routing unchanged.
5. Close the window to discard the temporary database. The [example dashboard](docs/previews/native-performance.png) uses invented history, allowances and client responses. The demo runs on loopback only. It cannot send your question to a real provider.

For your own saved project, run `result/bin/formation-desktop --local` and press **Ctrl+P**. No model service is required to read scores. Use **Useful** or **Missed** beside a completed original answer to record a private preference. Select it again to clear it. The [routing evaluation](docs/30-history-evaluation.md) distinguishes simulated advice from [measured local timings](docs/31-local-evaluation.md).

## Start a local conversation

**With an existing Ollama service**, run `nix run . -- --local` or choose **Local chats** with **Ctrl+4**. Use a trusted daemon on `127.0.0.1:11434` started with `OLLAMA_NO_CLOUD=1`. The worker checks cloud status and requires an installed text model with at least 8,192 context tokens. It never downloads weights or falls back to a remote model.

**With a cached Qwen3 0.6B snapshot**, run this Linux helper instead. It accepts an optional path to a single-file Safetensors snapshot. By default it looks for one matching snapshot under the Hugging Face cache. Nix first builds the desktop, Ollama and the optional llama.cpp converter. In a loopback-only network namespace the helper converts the snapshot to GGUF, imports it into a temporary Ollama store and launches Formation. Conversion runs each time, so the window can take a while to open. Closing Formation stops the temporary service. This needs user namespaces, iproute2, Python 3, curl and space for the temporary weights.

```sh
./scripts/local_session.sh
```

### Preview a file or retry a local answer

In a **Single model** or **Compare two** local chat, type a question and press **Ctrl+U**. In an existing pair choose **Both** first. Enter an absolute path such as `/home/me/notes.txt#L2-5` for lines 2 through 5. Use **Shift+Enter** to add up to four paths, one per line. Omit the suffix to include the whole file or leave the field empty to inspect the chat alone. Use a standalone UTF-8 text file up to 1 MiB. The combined local context budget is 6,144 bytes including history allowance.

Choose **Preview** to inspect the exact message content, model options, selected lines and omitted byte count. **Escape** cancels. **Ctrl+Enter** confirms the displayed request for local Ollama. Changed files or conversation context require another preview. Choose files that contain no credentials. The selected text becomes part of the saved prompt and later completed history. **Retry in branch** uses that saved prompt even if the file changes. The previous answer remains available. For a revised prompt, use **Edit & branch**.

For a local pair, **Ctrl+E** switches between parallel and one-at-a-time submission for this window. A [queued second model](docs/previews/native-serial-running.png) waits for the first client to return and is checked again before dispatch. **Cancel queued B** leaves A running. File previews bind the chosen order. See the [paired review and recovery guide](docs/32-local-reviews.md).

### Route a comparison automatically

In the [connected desktop](#ask-multiple-models-live), press **Ctrl+4** and **Ctrl+L**. Pick the Ollama model, type your question and choose a preference under **Auto route**. Formation saves the preference for this local profile. Manual comparisons use the separate provider controls above it.

| Preference | How Formation chooses |
|---|---|
| Balanced (default) | Add 15 points to the lowest remaining percentage for a task match. |
| Task first | Prefer an eligible task match even when its remaining percentage is low. |
| Most allowance | Choose the highest remaining percentage across each provider’s tightest window. |
| Quality | Prefer a reliable model with a clear advantage in matched personal ratings or integer checks. Otherwise use Balanced. |
| Speed | Prefer a reliable model that has been at least 20% faster consistently. Otherwise use Balanced. |
| Local only | Check only the chosen Ollama model. Compare historical pairs with other installed models when available. No subscription probe. |

To use different priorities for different tasks, open **Task priorities** beside Subscriptions. Choose a task and its priority. **Use profile** clears just that choice. Task settings apply to every personal project. The Local only profile overrides all subscription settings. Choosing a priority directly on the question sets the profile default and takes precedence for this draft. [See how task settings work](docs/29-model-performance.md#choose-a-priority-by-task).

For subscription modes, select the providers Formation may check. Choose **Auto route** in the top bar. Formation classifies your draft locally as General, Code, Writing, Research, Engineering, Math, Planning or Mixed. Choose a task to correct it. **Check again** respects that choice. **Detect task** returns to automatic classification. Code favors Codex and research favors Gemini when task preferences apply. Other classes use allowance as the baseline. Claude requires manual verification. Codex is ineligible if credit fallback is possible.

The [preview](docs/previews/native-history-routing.png) uses simulated quotas. Balanced, Task first and Most allowance show historical suggestions without changing the selected route. Quality and Speed are opt-in. Each needs at least eight distinct matched questions within 90 days. A strong local result can recommend Ollama alone. A subscription choice keeps Ollama alongside it. The [selection rules](docs/adr/034-shadow-routing.md) preserve refusals when there is no eligible subscription. Use Local only explicitly to work offline.

The draft stays on this device during selection. Read the reasons and check that usage is included and paid extras are off before confirming a subscription. Press the separate **Ask** button to send. A changed preference, an edit (even after undo) or 60 seconds invalidates the check. Caps, pauses, reserves and billing checks take priority. A failed check never substitutes another provider or a paid API.

After you use and send a recommendation, open **Ctrl+P → Confirmed routes**. Inspect the priority, observed outcome and previous choice under Balanced. Choose **Open chat** to check an answer before rating it. The button appears only when the current filter contains a confirmed selection. [How to interpret the counts](docs/29-model-performance.md#inspect-confirmed-routes).

### Arrange a live comparison

Open a [live comparison](#ask-multiple-models-live) or select a saved one under **Local chats**. The controls work during streaming and after reopening a comparison. The examples below use synthetic providers.

* Use **F7** or **Shift+F7** to focus the next or previous answer. A screen reader can read the model, progress, allowance, question and response. **Tab** reaches the selected model’s controls. Open **Retry** to focus its cancellation button. **Escape** returns to the answer.
* [Drag a divider](docs/previews/native-comparison-resize.png) or use **F6** and **Shift+F6** to focus one. **Left** and **Right** move it in 32-pixel steps. **Home**, a double-click on a divider or **Equal widths** resets the layout. Narrow windows reflow into pairs or a stack. Widths last for the desktop session.
* [Watch each model](docs/previews/native-comparison-stream.png) connect and answer. **Wait** measures queue time separately. The running clock starts over when a slot opens. A completed answer shows the recorded duration when available. Ollama reports local model time. Remote timing includes client startup and checks.
* A subscription card shows Formation starts and any daily cap, pause or reserve. **Prior** marks the snapshot before the run. History refreshes the counts after completion. **Check usage** refreshes provider estimates only. The [billing safeguards](docs/adr/029-subscription-qualification.md) still apply at send time.
* Choose [Show follow-ups](docs/previews/native-comparison-threads.png) to read each model’s private exchanges below its original answer. **Hide follow-ups** returns to the originals. Only the original answers go into reviews, citations and decision exports.

### Follow up with one model

Open a saved [live comparison](#ask-multiple-models-live) in **Local chats**. Choose **Follow up** under a completed answer or use **Alt+1** through **Alt+4** for columns A through D. Only that model receives your next question and its own completed exchanges.

* For Ollama, choose **Send locally**. For a subscription model, **Check usage** contacts only the selected client. Verify included coverage and disabled extras, choose [Review send](docs/previews/native-follow-confirm.png), then **Confirm & send**. Editing the question requires another review. Codex shows **Blocked · Credits available** when the worker sees possible credit fallback.
* Use **Back** or **Esc** to return to the comparison. Reopen **Follow-ups** under that model to see [the saved conversation](docs/previews/native-follow-history.png). Switch models using the [model tabs](docs/previews/native-comparison-drafts.png) or the same shortcuts. Each model keeps its own unsent draft in memory. Switching cancels the send confirmation. Leaving the comparison or starting a retry comparison clears drafts. The count includes interrupted attempts. Only completed exchanges are sent as context.
* A retry opens a separate comparison with fresh follow-up histories. The original conversations stay with the original comparison. They are searchable and deleted with that chat. Follow-ups stay out of synthesis, blind reviews and decision exports. [ADR 028](docs/adr/028-independent-follow-ups.md) describes context limits and recovery.

### Set subscription limits

In the [connected desktop](#ask-multiple-models-live), open **Local chats** with **Ctrl+4**, press **Ctrl+L**, then select **Subscriptions**. The [example panel](docs/previews/native-subscriptions.png) uses simulated plans. **Check all three** queries the clients without sending your question.

1. Set a **Daily request cap** for each provider. Leave blank for no local cap or enter zero to pause. Counts cover all personal projects in this installation and reset at midnight UTC. Retries, synthesis, each blind reviewer, the combiner and follow-up reviews count separately. Formation counts just before attempting delivery, even if a client then disconnects.
2. Set **Concurrent subscriptions** from one to three. Two is the default. Ollama runs independently. The [first native client rotates](docs/adr/035-subscription-queue.md) across comparisons, including when the selected clients change. Waiting columns can be stopped before they send.
3. **Keep above** blocks starts when any reported quota window has that percentage or less remaining. For example, 10 requires over 10% in every window. A positive reserve blocks Claude because the adapter lacks a pre-send percentage. Zero requires you to verify Claude’s allowance and disable extra usage in the native account. A usage alert pauses Claude until you check billing, select **Billing checked · Resume** and save.
4. Choose **Save controls** and **Back to question**. Your draft stays in place. A blocked provider leaves the other comparison columns available. Before a blind review sends answers, every reviewer must pass its checks and the combiner must have capacity for two attempts.

Before confirming, check the [billing safeguards for each provider](docs/adr/029-subscription-qualification.md).

* **GPT** stays blocked if Codex reports available credits or cannot establish that credit fallback is unavailable. Remaining quota alone cannot unlock it.
* **Claude** requires a manual check in the Formation Claude Code profile. Open `/usage` and verify both remaining allowance and **Usage credits are off**. Recheck after changing accounts. Formation compares the account twice during send. Its sign-in check cannot read the credit switch.
* **Gemini** uses a fresh Antigravity session with AI credit use disabled. An enabled or unreadable saved preference blocks sending. Check the dedicated profile if the panel reports a conflict.

These controls apply to Formation on this device. They cannot guarantee remaining quota after a request or control billing in another app. Confirm included coverage and turn off paid extras before sending. Leave any uncertain route disabled. [Admission rules and recovery](docs/adr/027-subscription-scheduling.md) explain what survives a restart.

### Personal assistants and Grok Build

Press **Ctrl+5** or select **Assistants**. Keep separate drafts for Meta Muse, Claude Duet, ChatGPT Dots, Grok Bot, Gemini agent and another assistant of your choice. Choose **Grok Build** for code review or iPhone Simulator work. Use **Review brief** before copying. The [guide](docs/38-assistants.md) covers external links, NixOS application launchers and macOS settings. No account or cloud agent starts when this page opens. Formation cannot enforce billing after a manual handoff.

Choose **Grok Build → Mac lab** to manage an attended trial of [Pocket Check](local/iphone/). Start with **Prepare trial** and **Check subscription**. The [walkthrough](docs/39-mac-lab.md) covers checking zero additional credits, linking one Mac, testing the exact SwiftUI sample, verifying files and recording shutdown and final usage. The operator starts and stops the Mac in Grok Build. The Linux package has read a real sign-in and weekly allowance. It blocks a handoff if the paid fallback is unclear. Live execution and the Apple build remain unqualified.

```sh
./result/bin/formation-desktop --assistants
./result/bin/formation-desktop --grok-build
./result/bin/formation-desktop --mac-lab
./result/bin/formation-local --grok-status
```

The [directory](docs/previews/native-assistants.png) shows the product characters and icons locally. The first Nix build can fetch four [hash-pinned assets](desktop/gpui/ARTWORK.md). Grok Bot uses the installed NixOS icon when available. To omit vendor downloads, use `nix build .#native-without-artwork -o result-plain`. All entries have text labels and fallback symbols.

### Ask multiple models live

**Subscriptions only.** To compare without a local answer, choose **Exclude Ollama** in Live compare. Select at least two approved subscriptions. This manual path has no automatic routing or fallback. A [private pilot draft](docs/32-local-reviews.md#use-two-subscriptions-for-a-review) skips local discovery on open and leaves usage confirmation unchecked. It accepts up to 6,144 UTF-8 bytes of plain text. Select **Show full question** above the answers to reopen long inline evidence.

On Linux with the cached Qwen3 model, launch the connected desktop from this repository.

```sh
./scripts/local_session.sh --live
```

With an existing cloud-disabled Ollama service, run `nix run . -- --live`. In **Local chats** press **Ctrl+L** or choose **Live compare**. The regular helper without `--live` keeps the entire desktop offline.

1. Type one plain text question in the [live composer](docs/previews/native-live-ready.png). For a mixed comparison select a local model and at least one remote client. Each remote client can be turned off. Gemini 4 Hydrogen defaults to Medium. Low, High and XHigh are also available on the tested installation.
2. Use your own installed clients with their native logins. For [Codex](#compare-a-subscription-answer) and [Claude Code](#compare-a-claude-code-session), use the dedicated profiles below. For Google, use `agy login` if needed, then `agy models` and `agy usage`. This preview expects Google OAuth and a Gemini quota group. The [packaged worker](docs/adr/060-packaged-supervision.md) includes Linux `setpriv`, `unshare` and `timeout`. Standalone Cargo builds require those utilities on the executable search path. The host kernel must support the required namespaces.
3. Choose [Check usage](docs/previews/native-live-usage.png) to query the selected clients without sending your question. Check the remaining allowance and disable paid extras in each client or account. Confirm included usage, then click **Ask 4 models** or the count shown. Formation cannot verify every account setting or enforce its spending caps in another client. Leave a provider off if unsure.
4. Watch the columns fill independently. Use **Stop A** through **Stop D** or **Stop all**. An interruption may leave a partial answer. Check client activity before sending again because stopping locally cannot confirm remote shutdown or billing.
5. After all columns finish or stop, choose **Retry** under one reply. Check the earlier request in the client, then confirm. Formation sends the original question to just that provider. The [new comparison](docs/previews/native-live-retry.png) keeps the other replies with their original turn IDs. **Open original** returns to the previous answers and decision. Deleting one chat leaves the other copies intact.
6. Each saved live reply shows its attempt number and local start time. Choose **Retry history** on a model with multiple saved attempts to [compare the answers](docs/previews/native-retry-history.png). Coral marks removed text and green marks additions. For three or more attempts, select **Earlier** and **Later** to change the pair. **Open chat** visits a saved comparison. **Back to answers** or **Esc** closes the history. Viewing saved attempts sends no question.
7. Select completed replies and choose **Write decision**. Save with **Ctrl+S**, then **View & export**. The [example result](docs/previews/native-live-result.png) shows a real local Qwen answer alongside three simulated remote replies.

After a stop, the worker waits for local native client cleanup. If the worker is killed, the next Linux chat database open checks for abandoned Gemini definitions and empty workspaces. Remote shutdown and billing still need confirmation in the client.

The usage indicators show the most recent checks in this session. Codex reports usage percentages. Gemini shows the lowest remaining percentage across its quota windows. Claude Code checks sign-in and shows a limit percentage when a live reply reports one. Use `/usage` in Claude Code for details. Ollama uses local compute. The usage and retry screenshots use synthetic clients.

This is an experimental personal workflow. Formation sends the same trimmed question to each selected client. Native clients may add context and retain their own records. No automatic API fallback. See the [provider checks and limitations](docs/10-model-provider-integrations.md#live-desktop-clients).

### Projects and conversations

1. Choose **New project** or select an existing one. Formation remembers the selection. Existing conversations migrate to **Personal** on first open. You can rename projects and delete empty projects other than the initial one.
2. Press **Ctrl+R** or click **Check installed models**. Pick a model and send with **Enter**. **Escape** stops the local request. The daemon may continue computing. Partial replies remain visible and stay out of later prompts.
3. Press **Ctrl+K** in Local chats to search this project's chat titles, decision titles, questions and answers. Press **Enter** to search. **Saved chats** or **Ctrl+N** returns to the library. Reopening and renaming work offline. Continuing a chat requires its saved model name and digest.
4. **Branch here** copies completed exchanges through that reply without calling a model. **Edit & branch** lets you change an earlier prompt and send it with the completed exchanges before it. Resending unchanged gives you a retry. In a comparison the branch inherits only the chosen side. The original remains available. **Delete chat** requires confirmation and leaves copies in other branches intact.

The [saved conversation list](docs/previews/native-library-page.png), [search results](docs/previews/native-library-search.png) and [decision index](docs/previews/native-library-decisions.png) show up to 32 rows per page. **Ctrl+Page Up** and **Ctrl+Page Down** move between pages. **Ctrl+Home** and **Ctrl+End** jump to the first or last page. **Enter** opens the focused row. The same shortcuts without Ctrl scroll the current page. Search always covers the selected project. Changing projects or search terms resets the conversation page.

### Compare local models

On a trusted Ollama service, choose **Compare two**, select A and B, then send once. Each side shows its own answer, timing and token counts when reported. Both requests start independently. Ollama may queue one of them. Stop either response or both. Choose **Both**, **A only** or **B only** for follow-ups. Each model receives only its own completed history.

For the isolated helper, supply a trusted second GGUF alongside the cached Qwen3 snapshot. The helper also accepts an existing checksum-verified [Qwen2.5 0.5B Instruct file](docs/10-model-provider-integrations.md#ollama-on-a-trusted-local-machine) at `target/projects/qwen2.5-0.5b-instruct-q4_k_m.gguf` when the variable is unset. The helper never downloads model weights.

```sh
FORMATION_COMPARE_GGUF=/absolute/path/to/second.gguf ./scripts/local_session.sh --compare
```

While reading, use **F6** to focus the divider and **Left**, **Right** or **Home** to adjust or reset widths. **F7** and **Shift+F7** move between the latest replies. Use **Ctrl+A** followed by **Ctrl+C** there to copy the whole reply including Markdown. For a short excerpt, drag across text within one visible block and use **Ctrl+C**. [Reading and selecting](docs/32-local-reviews.md#read-answers-as-they-arrive).

See the [local comparison design](docs/adr/012-local-projects-compare.md) and [desktop walkthrough](docs/25-desktop-preview.md#local-chats).

### Compare three saved answers

1. Open **Local chats** with **Ctrl+4**. Choose **Compare three** or press **Ctrl+J**. You need completed replies from three models in this project. For a local and two subscription answers, start with one local reply and use [Compare externally](#compare-a-subscription-answer) twice from the original chat.
2. Under any column, choose **Choose provider & answer**. Pick an Ollama reply, a Codex or Claude Code session import, or a manual ChatGPT or Claude answer. You can swap columns. Review the [selection](docs/previews/native-three-selection.png) and choose **Save comparison**. When the wording varies, check each original question before choosing **Compare different questions**.
3. All three answers start selected. Click **In decision** to omit one or **Use in decision** to restore it. Choose **Write decision** or press **Ctrl+D**, then save with **Ctrl+S**. Use **View & export** for Markdown or JSON. The [example decision](docs/previews/native-three-decision.png) uses synthetic replies.

This works offline. Selecting a provider sends nothing. **Change providers** lets you save a new comparison and leaves the old one intact. Deleting an original chat leaves comparison copies in the project. Delete those separately if needed.

### Run a blind review

Open **Local chats** and a saved live comparison with four completed answers. Choose **Blind review** above the answers, or press **Ctrl+G** and switch to **Blind review**. Finish or discard an existing pending proposal first.

1. [Choose two or three reviewers](docs/previews/native-blind-ready.png) from Codex, Claude Code and Gemini. Use **Set combiner** to choose who prepares the final draft. Each reviewer receives the question and all four answers in a different random order, including its own. Formation omits author labels. Names or identifying details inside answers remain visible.
2. Choose **Check usage**. Check every selected account's included allowance and disable paid extras. Check Claude Code with `/usage` and verify ChatGPT credit settings separately. Google credit fallback is disabled. If coverage is unclear, stop here. Changing the selection clears confirmation.
3. Confirm coverage, then choose **Send 3 requests** or **Send 4 requests**. Each reviewer gets one fresh session. The combiner gets an additional session with the four answers and the anonymous reviews. Each request uses subscription allowance. No automatic retries or API fallback.
4. Inspect the [combined proposal](docs/previews/native-blind-proposal.png), the individual recommendations and each **Full answer**. Letters refer to the saved comparison. Formation verifies the exact quoted passages. Check the guidance below and verify the interpretation and any external claims.
5. Use **Review for approval** to edit the proposed decision and citations. **Approve decision** or **Approve & replace decision** saves it locally. Ctrl+S cannot approve. Approval retains the reviews in the local decision history. Exports include reviewer attribution and the approved citations. Working notes are unchanged.

| Guidance | How to use it |
| --- | --- |
| [Withhold judgment](docs/previews/native-blind-facts.png) | Verify the disputed fact first. Missing or potentially outdated decisive evidence also triggers this advice. |
| [Clarify priorities](docs/previews/native-blind-clarify.png) | Answer the tradeoff question before choosing. The facts alone cannot settle the choice. |
| [Proceed](docs/previews/native-blind-proceed.png) | Review the proposed choice, reasons and what could change it. Nothing executes automatically. |

The [guidance rules](docs/adr/023-review-guidance.md) apply separately to each reviewer and the combiner. A factual blocker takes precedence over a preference. Earlier reviews retain their original findings. Formation labels old conflicts as unclassified.

After a stop or error, reopen the comparison to see any completed reviews. Check the native clients before discarding the attempt. Unfinished work never resumes automatically. Each request has a 64 KiB limit, including the final request after earlier reviews have run. See [ADR 022](docs/adr/022-blind-review.md).

### Answer a review question

1. Open a pending combined proposal in **Local chats** with **Ctrl+G**. Choose **Answer question** to state your priorities, **Add evidence** to report what you verified or **Add clarification** to refine a recommendation. An earlier review can also accept a clarification.
2. [Enter your reply](docs/previews/native-blind-reply.png) in up to 2,000 characters. Use [A] through [D] for the displayed answers. Include a source and date for a factual update. Keep credentials out of replies. **Cancel reply** discards the unsent text.
3. Choose **Check usage**. Verify the original combiner’s native plan, disable paid extras and check Claude’s **/usage** separately. Confirm coverage, then choose **Send 1 request**. A fresh subscription session receives the original question and four answers, the latest combined assessment, successful earlier question and reply pairs and your reply. No other reviewer is contacted. The full prompt must fit 64 KiB.
4. Compare the [updated proposal](docs/previews/native-blind-updated.png) and [resolution history](docs/previews/native-blind-history.png). Reply again if necessary. Only **Review for approval** followed by explicit approval can save or replace a decision. On failure, the prior recommendation remains available. Check native activity and usage before any new request.

A conflicting count and an expired document have separate labels. **Insufficient evidence** means a distinct required fact lacks evidence. A preference alone cannot verify a fact. Check the model’s interpretation before approving. [ADR 024](docs/adr/024-review-resolution.md) describes storage and recovery.

### Generate a proposal from four answers

Open a saved **live comparison** with four completed answers. Choose **Synthesize** or press **Ctrl+G**. The same control is in the [consensus workspace](#review-consensus-and-disagreement) after saving your edits.

1. [Choose one reviewer](docs/previews/native-synthesis-picker.png) from the exact Codex, Claude Code and Gemini models that answered. **Check usage** contacts that client without sending any answers. Check the account, remaining allowance and disabled paid extras in the native client. Claude users need to check `/usage` separately. Skip the review if coverage is unclear.
2. Confirm included usage and paid extras off, then click **Send four answers**. This consumes subscription allowance. The selected reviewer receives the question and all four full answers, including any you omitted from decision citations. Formation leaves out previous attempts, provider labels, working notes and saved decisions. It has no API or alternate provider fallback for this action.
3. Check the [proposal](docs/previews/native-synthesis-proposal.png) against **Full answer** on each source. Formation checks the four quotes verbatim. You judge whether the interpretation is fair. The pending proposal stays local across restarts. Use **Discard** to remove it.
4. Click **Review for approval** to edit the recommendation, common ground, next check, disagreement and citations. Only **Approve decision** or **Approve & replace decision** saves the result. Ctrl+S cannot approve. An existing decision and its attached snapshot are replaced only on approval. The separate working notes stay unchanged.

A review request over 64 KiB is rejected without sending. If an attempt fails or you stop it, check the provider before discarding and starting again. There is no automatic retry. The [design record](docs/adr/021-automatic-synthesis.md) covers limits and recovery. The screenshots use synthetic responses.

### Review consensus and disagreement

Open a saved live comparison or a three-answer comparison in **Local chats**. Click **Consensus & disagreement** or press **Ctrl+I**. Review works offline, including after a retry.

1. Record the priorities and constraints that matter. Choose **Add point** or click a shared word to start with matching passages. Word matches begin as context.
2. Describe the point and choose **Approach**, **Fact**, **Assumption** or **Priority**. Use the arrows to browse lines. **Source** shows the question and answer. You can trim an excerpt to any exact passage.
3. Mark each relevant passage **Supports**, **Challenges** or **Context**. Click the active role again to clear it. Consensus requires support from every answer. Opposing marks show disagreement. Missing answers and context never count for either side.
4. Record a next check and mark it checked when done. **Keep point** returns to the overview. **Ctrl+S** saves the whole workspace, including the current point. Cancel discards unsaved changes.
5. Press **Ctrl+D** to write a decision. **Attach saved notes** includes a snapshot in the decision and its exports. Keep every attached passage inside a selected citation. Later edits to the workspace stay separate until you choose **Update from workspace** and save the decision again.

The [overview](docs/previews/native-consensus.png) and [point review](docs/previews/native-disagreement.png) use synthetic answers. Each comparison keeps its own notes. Deleting the decision leaves the working notes in place. Deleting the comparison removes both from the database.

### Save a decision

In **Local chats**, choose **Use in decision** on one or more completed answers. Click **Decision** or press **Ctrl+D**. Edit the title, conclusion and disagreement. Trim each answer to one exact passage if desired. **Show source** displays the original exchange. **Ctrl+S** saves the decision. **Ctrl+H** lists this project's saved decisions, including after restarting offline.

Each chat has one editable decision with up to eight citations. Saving replaces its last version. Unsubmitted edits are temporary. Deleting the chat also deletes the decision. Export Markdown or JSON to **Downloads** to retain a copy. Check the title before exporting because it initially comes from the chat. See the [walkthrough](docs/25-desktop-preview.md#local-chats).

Expand **Decision details** to add a rationale, alternatives, open questions and acceptance evidence. [The four fields](docs/adr/044-decision-details.md) save with the decision. They stay out of both exports by default. **Include decision details** in the detailed preview adds them to the reviewed copy.

For a saved decision, [Preview detailed export](docs/previews/native-report-questions.png) lets you inspect a richer Markdown or JSON report before saving it under a fresh name. Questions are off by default. Only selected quotes and known direct file references accompany your decision. [Verify the evidence](docs/32-local-reviews.md#save-and-verify-a-decision) against explicitly supplied originals.

### Set spending limits

In **Local chats → Limits**, enter a maximum for both answers combined, a daily amount for this project and a daily amount across all projects. All three start at $0. Use USD with up to six decimal places. **Ctrl+S** saves the limits. Daily totals reset at 00:00 UTC. Local models remain available at zero.

**Test saved limits** checks two hypothetical maximum costs against the saved values. The [example](docs/previews/native-limits.png) uses $0.65 and $0.35 against a $1 comparison cap. Raising either cost by one cent blocks the pair. The test leaves no charge or hold. Direct paid API requests and unattended dispatch remain disabled. These limits cannot control spending in separate provider clients.

For an offline walkthrough of price revisions, maximum exposure and missing receipts, run `result/bin/formation-local --simulate-quote < docs/fixtures/synthetic-price-v1.json`. This [synthetic two-lane trial](docs/adr/042-synthetic-price-trial.md) uses an in-memory ledger with invented rates. It cannot access your profile, start a model or spend money.

### Compare a subscription answer

Choose **Compare externally** below a local answer. **Copy question** copies only that question. Check the native client's active account and limits before submitting it. Use a fresh chat, then enter the model name and paste the final ChatGPT or Claude answer. **Create comparison** saves a separate copy alongside the local exchange. Select either answer for a decision. External context, model identity and billing are unverified. Branch from the local answer to continue with Ollama.

For an optional **Codex** import on Linux, run the installed CLI from a terminal outside the offline helper. The [profile helper](scripts/codex_profile.sh) uses a dedicated personal Codex home at `$XDG_DATA_HOME/formation/codex` (default `~/.local/share/formation/codex`). It configures file-based credential storage managed by Codex. Keep that directory private and out of exports. Never copy sign-in files between clients.

```sh
formation-codex login
formation-codex status
```

In a normal networked launch (`nix run . -- --local`), use **Limits → Check Codex online**. The installed client checks ChatGPT sign-in and quota. Formation sends no question and saves no account details in the chat database. The offline model helper blocks this connection. An available quota cannot guarantee that the next turn will stay within included usage.

To submit a question yourself, run `formation-codex open`.

The native client is interactive. Check **/status** first. A submitted question can use credits after included usage runs out. Ask exactly the copied question once, without tools, get the thread UUID from **/status**, then exit the client. Choose **Codex · read thread** in Formation and enter that ID. The reader requires `codex`, `timeout`, `unshare` and Linux user namespaces. It reads the saved answer offline. Formation never submits the remote question or falls back to API billing. See [provider limits and verification](docs/10-model-provider-integrations.md#subscription-import-trial).

### Compare a Claude Code session

Use the installed, unmodified Claude Code client on Linux. You need Python 3, `timeout`, `unshare` and user namespaces. On first use, replace the sample path below with the absolute path to your trusted installation. Avoid launchers that supply credentials. Repeat setup if the executable moves.

```sh
formation-claude connect
formation-claude status
```

1. In **Local chats → Limits**, choose **Check Claude Code login**. This checks the local login type. Verify the personal account, plan and extra usage in Claude Code.
2. Choose **Compare externally → Claude Code · read session** under a completed local answer. Click **Copy question**.
3. Run `formation-claude open` outside the offline helper. Submit only the copied question in Claude Code. After the final answer, exit with **Ctrl+C** twice and copy the printed session UUID.
4. Enter that ID in [the import form](docs/previews/native-claude-import.png) and choose **Create comparison**. The [saved pair](docs/previews/native-claude-comparison.png) supports citations and export. Both screenshots use synthetic answers.

The dedicated home is `$XDG_DATA_HOME/formation/claude` (default `~/.local/share/formation/claude`). Keep it private. Formation checks one selected local session. Unsupported sessions can still use **Claude · paste**. [Provider limits](docs/10-model-provider-integrations.md#native-claude-code-trial) explain why Claude Code handles all submissions and billing.

### Verify a saved comparison from the terminal

After `nix build .`, [compare_session.py](scripts/compare_session.py) can finish an existing personal comparison. Run `./scripts/compare_session.py codex CHAT_ID TURN_ID` or substitute `claude`. Use the local chat and answer IDs from the worker or a decision export. Choose the same active project first. The Codex path checks the account and quota online. The Claude Code login check runs offline.

The helper displays the selected question as escaped JSON. Use **Copy question** in the desktop for the exact text. Enter the completed native session UUID at the terminal prompt. An empty line cancels. The helper imports the answer, reopens both sides in a new worker and checks the source, prompt and saved text. It sends no question to a model. If the check fails after saving, inspect Local chats before repeating it.

### Personal history

Local messages, imported replies and decisions are **plain text** in `$XDG_DATA_HOME/formation/chats.sqlite3` (normally `~/.local/share/formation/chats.sqlite3`). Use a personal profile. Deletion removes the conversation from this database, with no guarantee about backups. Demo decisions still need Markdown export to survive exit. See the [local worker design](docs/adr/011-local-single.md).

### Review history and local diagnostics

Open **Performance → Manage history** to preview a change to the current project. You can clear personal ratings, remove eligible chats older than 30, 90 or 365 days, or delete all conversations and decisions in this project. Review the counts, type the exact confirmation and choose the separate removal button. **Escape** cancels before confirmation. A change to the affected records or an expired preview requires a fresh review. This does not erase exports, backups, provider copies, limits, usage counts or replay protections. See [cleanup boundaries](docs/adr/036-cleanup-and-diagnostics.md).

In a local chat with **Linked file versions**, choose **Review removal** for one whole-file hash. The preview includes whole linked conversations, branches and saved comparisons in this project. Review the scope before confirming. Original files stay on disk. See [file removal and its limits](docs/32-local-reviews.md#remove-a-file-version-from-retained-history).

For a local support summary run `result/bin/formation-local --support`. Add an unused file name such as `--support formation-support.json` to save it privately. Only version information, database condition and aggregate counts are included. Review these before sharing. No upload, account check or recovery is performed.

### Back up and restore a personal database

Close active chats first. For a rollback copy, run the backup command with your previous package before starting the new one. Restore a rollback copy to a separate private profile with the matching previous worker. A backup made by the current worker is suitable for the current package. Run the following commands for that case from the checkout after `nix build .`. Use a new backup filename and a fresh destination. The last command opens the restored copy for inspection.

```sh
result/bin/formation-local --backup "$HOME/formation-backup.sqlite3"
restored="$(mktemp -d)"
XDG_DATA_HOME="$restored" result/bin/formation-local --restore "$HOME/formation-backup.sqlite3"
XDG_DATA_HOME="$restored" result/bin/formation-desktop --local
```

Keep the restored directory if you need it. The commands leave the original profile in place. Backups contain plaintext conversations, selections, decisions and spending settings. They exclude native sign-ins, model weights, external exports and the separate profile files `route-mode-v1.json` and `route-tasks-v1.json`. Check your priorities again after moving to a new profile. Both backup and restore [validate saved evidence](docs/adr/051-archive-validation.md) before publishing a copy. Restore only a trusted copy. A backup can contain material subsequently deleted from the active profile. See [recovery behavior and CLI protocol](docs/adr/026-local-foundation.md).

## Native GPUI development

On Nova, from the repository root, use the pinned Nix shell. The build helper verifies and adapts local copies of three GPUI crates for Rust 1.99. Use the helper for builds and tests to preserve the patched lockfile.

```sh
nix develop
cargo build --manifest-path local/Cargo.toml --target-dir desktop/gpui/target --locked
desktop/gpui/build.sh build --locked -j5
desktop/gpui/build.sh test --locked -j4
desktop/gpui/target/debug/formation-gpui
```

The default package is also available as `nix run .#native`. The [desktop decision](docs/adr/010-native-desktop.md) covers the choice and remaining qualification work.

## Comparison builds

Run `nix run .#electron` for the packaged Electron reference. Tauri hosts the same React interface. Its build commands are under [Verify the preview](#verify-the-preview).

For a standalone preview, use Node 22.23 or later with npm. Open `ui/dist/Formation.html` locally after building. This version simulates the engine in the browser and needs no server.

```sh
cd ui
npm ci
npm run build
```

## Try the workflow

1. In **Compare**, click **Replay**. Stop one answer. Retry it and choose **Use in decision** under each answer. Write a conclusion and save it.
2. Select **New thread** to start with one model and no app. Choose **Apps → Risk assessment**. Pick the tests you want and use **Add tests to draft**. Expand **View UI description** to see the optional checklist an app can supply.
3. Open **Context** to inspect the prompt and selected files. Remove the app instructions, switch models and inspect the input again. **Formation** illustrates a three-role handoff.

See the [five screens and engineering notes](docs/25-desktop-preview.md), [minimal harness decision](docs/adr/009-minimal-harness.md), [current status](PROJECT_STATUS.md) and [roadmap](ROADMAP.md). The [MVP](docs/19-mvp-specification.md) adds real routes, recovery and evidence that survives a restart.

## Verify the preview

After [building the package](#start-in-the-desktop), the menu and launch flags use the same binary. **Local chats** opens the selected project and does not start a model. From a current checkout use `./result/bin/formation-desktop --develop` to open a blank brief. A profile opened by this build uses [schema 31](local/src/v31.sql). For rollback, [back up](#back-up-and-restore-a-personal-database) with the **older worker before upgrading**. A new worker upgrades its backup copy. An older binary cannot open the upgraded database.

To check the [monitorless foundation](docs/47-monitorless-computing.md#what-works-today) on Linux, run `python3 -IB scripts/check_monitorless.py ./result` with a current build. This uses a temporary profile and Linux namespaces. It needs no desktop, terminal input, account or model. It tests the worker only.

After building the default package and the three test tool outputs below, run `python3 -B scripts/verify_phase_two.py` for the [offline Linux regression suite](docs/17-testing-and-evaluation.md). Use `--group worker` or `--group desktop` for a subset. Add `--text-only` to skip rendering the legacy speech sample. The [local dictation and session expiry checks](docs/48-project-controls.md#verification) run separately. The suite uses disposable profiles. It cannot certify live subscriptions, settle charges or measure an owner's results. The optional [fresh Linux guest](docs/17-testing-and-evaluation.md#fresh-linux-guest) runs separately with `python3 -B scripts/check_fresh_vm.py`. The `runner` group covers the [development workbench](docs/49-development-workbench.md#verification). It runs outside the network namespace because its checks need your systemd user manager, and its window check also needs the `result-a11y` tools.

Run from the repository root. For a single command to reproduce the [routing, answer and timing comparisons](docs/33-overnight-report.md), use `python3 -B scripts/check_evaluation.py`. It needs Python and the cached Rust toolchain. It reads retained measurements and runs two offline test workloads. It invokes no models, account clients or desktop.

The [isolated package test](scripts/check_isolation.py) needs Linux user namespaces, Nix and the two test outputs below. It runs the app on a private seat with a disposable home and only the application, driver and font closures mounted. The native smoke probes require a graphical session. Browser tests use Chromium from the development shell. Build the UI before compiling the Tauri test host.

```sh
nix flake check
nix build .
nix run . -- --smoke
nix build .#bench-tools -o result-tools
nix build .#accessibility-tools -o result-a11y
nix build .#isolation-tools -o result-isolation
result-a11y/bin/python3 -B scripts/check_isolation.py
result-a11y/bin/python3 -B scripts/check_assistants_ui.py
result-a11y/bin/python3 -B scripts/check_mac_lab.py
result-a11y/bin/python3 -B scripts/check_mac_lab_ui.py
result-a11y/bin/python3 -B scripts/check_native.py
unshare -Un --map-current-user --keep-caps bash -ec 'ip link set lo up
  result-tools/bin/python3 -B scripts/check_foundation.py
  result-tools/bin/python3 -B scripts/check_recovery.py
  result-a11y/bin/python3 -B scripts/check_snapshot_ui.py
  result-tools/bin/python3 -B scripts/check_local.py
  result-tools/bin/python3 -B scripts/check_projects.py
  result-tools/bin/python3 -B scripts/check_decisions.py
  result-tools/bin/python3 -B scripts/check_budget.py
  result-tools/bin/python3 -B scripts/check_quotes.py
  result-tools/bin/python3 -B scripts/check_subscription_pair.py
  result-a11y/bin/python3 -B scripts/check_subscription_pair_ui.py
  result-tools/bin/python3 -B scripts/check_subscriptions.py
  result-tools/bin/python3 -B scripts/check_followups.py
  result-a11y/bin/python3 -B scripts/check_followup_ui.py
  result-tools/bin/python3 -B scripts/check_scheduler.py
  result-a11y/bin/python3 -B scripts/check_scheduler_ui.py
  result-tools/bin/python3 -B scripts/check_routing.py
  result-a11y/bin/python3 -B scripts/check_route_ui.py
  result-a11y/bin/python3 -B scripts/check_preferences_ui.py
  for check in input session choices archive worker_exit_ui windows windows_ui priorities_ui scores breakdown learning local_history replay route_notes score_load cleanup support \
    shared_sources reports details pilot pilot_chat analysis schedule serial stalls bursts passages_ui mixed_ui scores_ui breakdown_ui history_ui \
    local_history_ui replay_ui cleanup_ui demo_ui shared_sources_ui reports_ui details_ui serial_ui look_ui; do
    result-a11y/bin/python3 -B "scripts/check_${check}.py"
  done
  result-a11y/bin/python3 -Bu scripts/check_library_ui.py
  result-a11y/bin/python3 -Bu scripts/check_accessibility.py
  result-a11y/bin/python3 -Bu scripts/check_pair_a11y.py
  result-a11y/bin/python3 -Bu scripts/check_assistants_a11y.py
  result-tools/bin/python3 -B scripts/check_live.py
  result-tools/bin/python3 -B scripts/check_consensus.py
  result-tools/bin/python3 -B scripts/check_synthesis.py
  result-tools/bin/python3 -B scripts/check_blind.py
  result-a11y/bin/python3 -B scripts/check_local_ui.py'
nix run .#electron -- --smoke
nix develop
cargo test --locked
cargo test --locked --manifest-path local/Cargo.toml
cargo test --locked --manifest-path cli/Cargo.toml
cargo test --locked --offline --manifest-path local/Cargo.toml benchmark::workload -- --nocapture
mkdir -p target
python3 -B scripts/benchmark_routing.py > target/routing.json
cmp target/routing.json docs/benchmarks/2026-12-22/routing.json
d=docs/benchmarks/2026-12-22
python3 -B scripts/analyze_choices.py "$d" > target/choice-results.json
cmp target/choice-results.json "$d/choices-effects.json"
python3 -B scripts/benchmark_positions.py "$d/positions.json" > target/position-results.json
cmp target/position-results.json "$d/position-effects.json"
desktop/gpui/build.sh test --locked -j4
cd ui
npm ci
npm test
cd ..
cargo build --manifest-path desktop/tauri/Cargo.toml --locked -j4
desktop/tauri/target/debug/formation-tauri --smoke
```

On a NixOS system with both Grok applications installed, the optional [offline launch check](scripts/check_grok_launch.py) runs with `result-a11y/bin/python3 -B scripts/check_grok_launch.py`. It uses temporary profiles in separate network namespaces. The usual Assistants check needs only stand-ins.

The Mac lab checks use a private Linux root with a simulated native client. The file chooser check uses `dbus-daemon` and `result-a11y` for an isolated test bus. No account or cloud environment is required. Run `nix build .#pocket-check -o result-pocket && cat result-pocket` for the Swift model, SwiftUI and XCTest syntax, Xcode project structure and simulated runner checks. An [iPhone Simulator run](docs/39-mac-lab.md#verify-pocket-check) requires macOS and Xcode.

The local checks use a synthetic Ollama service and temporary profiles. To run two synthetic turns with cached Qwen3 weights, use `./scripts/local_session.sh --test`. Add `--compare` with a second GGUF to test both models, private follow-ups, reopening, editing and branching in a temporary profile. The native walkthrough uses a temporary home directory and private Wayland display. Captures go to `target/native-check`. Omit `--smoke` to open the Tauri window. Run `PREVIEWS=../docs/previews npm test` inside `ui` to regenerate the web screenshots. The Rust crate also runs headlessly via `cargo run --locked` with [JSON lines on stdin](docs/25-desktop-preview.md#implementation-and-reproduction).

Checks that open the window find each control by its accessible name and press it there. Three optional tools still look for the layout from before the [designed window](docs/adr/089-a-designed-window.md) and will fail until they are converted: `check_stream_load.py`, `benchmark_visibility.py` and `check_grok_launch.py`.

The worker tests include a [synthetic Responses stream](docs/adr/048-responses-fixtures.md). The following optional workload checks take several minutes. They use a private compositor and synthetic profiles. The second one includes a five-minute idle observation. Never direct a test tool at your regular Wayland seat.

```sh
unshare -Un --map-current-user --keep-caps bash -ec '
  ip link set lo up
  result-a11y/bin/python3 -Bu scripts/check_stream_load.py
  result-a11y/bin/python3 -Bu scripts/check_dashboard_load.py'
```

To time [text and pointer together](docs/35-desktop-evaluation.md#concurrent-visibility-protocol), use the optional instrumented run below. It requires Linux `strace` with support for tracing child processes and descriptor paths. It times file synchronization in the synthetic test application. Two positive controls inject short delays. The script writes numeric results in `target/local-check/visibility.json` and discards the trace. Pass `--smoke` for just the two controls. This is separate from normal startup and does not attach to an existing session.

```sh
unshare -Un --map-current-user --keep-caps bash -ec '
  ip link set lo up
  result-a11y/bin/python3 -Bu scripts/benchmark_visibility.py'
```

## Benchmark the desktop hosts

From the repository root on x86_64 NixOS, build GPUI, Electron, the test tools and a Tauri release binary. Build the shared UI before Tauri. Run the probes outside the development shell as a regular user.

```sh
nix build .
nix build .#electron -o result-electron
nix build .#bench-tools -o result-tools
nix build .#accessibility-tools -o result-a11y
nix develop . -c bash -ec 'cd ui && npm ci --no-audit && npm test'
nix develop . -c cargo build --release --manifest-path desktop/tauri/Cargo.toml --locked -j4
result-a11y/bin/python3 -B scripts/check_scales.py
result-a11y/bin/python3 scripts/bench.py --rounds 30 --idle 0 --out target/bench/warm
result-a11y/bin/python3 scripts/bench.py --rounds 30 --fresh --idle 0 --out target/bench/fresh
result-a11y/bin/python3 scripts/bench.py --rounds 0 --idle 300 --out target/bench/idle
result-tools/bin/python3 scripts/summarize.py target/bench
```

The probes use their own Sway displays and keyboards. Scale screenshots go to `target/scale-check`. Each benchmark invocation replaces the corresponding local logs and samples. To inspect the saved run without launching any hosts, use `python3 scripts/summarize.py docs/benchmarks/2026-12-17-parity`. See the [method and results](docs/26-desktop-benchmarks.md) before comparing machines or changing the fixture.

For a separate check of idle CPU with the text cursor active, run `result-a11y/bin/python3 -B scripts/check_focus.py`. It moves focus from the prompt to the next control and back in all three hosts. Check the focus screenshots and 30-second samples in `target/bench/focus`.

For the populated GPUI startup trial, run `result-a11y/bin/python3 -B scripts/check_startup.py`. Run `result-a11y/bin/python3 -B scripts/check_cycles.py` to sample memory and SQLite size over 100 chat open and close cycles. See [Phase 1 qualification](docs/27-foundation.md) for measurements, outstanding hardware checks and the native source bundle.

### Compare the upgrade to Develop

With the [packaged app and tools](#verify-the-preview) and a trusted copy of the previous v22 package, set `PREVIOUS` to the package directory containing `bin/formation-local` and `bin/formation-desktop`. The following commands use temporary synthetic profiles on private Wayland displays. They exercise rollback and compare launch time before, during and after migration. Omit this comparison if the earlier package is unavailable. The [recorded results](docs/35-desktop-evaluation.md#upgrade-to-develop) can also be checked with `scripts/check_evaluation.py` without opening a desktop.

```sh
export PREVIOUS=/absolute/path/to/trusted-v22
unshare -Un --map-current-user --keep-caps bash -ec '
  ip link set lo up
  unset DBUS_SESSION_BUS_ADDRESS SWAYSOCK WAYLAND_DISPLAY WAYLAND_SOCKET DISPLAY XAUTHORITY
  unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME XDG_STATE_HOME
  HOME=$(mktemp -d)
  export HOME XDG_RUNTIME_DIR="$HOME"
  result-tools/bin/python3 -B scripts/check_develop_migration.py --previous "$PREVIOUS/bin/formation-local"
  result-a11y/bin/python3 -B scripts/check_develop_startup.py --previous "$PREVIOUS"
  result-a11y/bin/python3 -B scripts/check_develop_startup.py --previous "$PREVIOUS" --reuse
  rmdir "$HOME" 2>/dev/null || true
'
```

## Reading guide

| Interest | Documents |
|---|---|
| Use it | [Getting started](docs/50-getting-started.md) · [Development workbench](docs/49-development-workbench.md) · [Voice and glasses](docs/48-project-controls.md) |
| Product | [Vision](docs/01-product-vision.md) · [Competition](docs/02-competitive-research.md) · [Matrix](docs/03-feature-comparison-matrix.md) · [Opportunities](docs/04-market-opportunities.md) |
| Requirements | [Functional](docs/05-functional-requirements.md) · [Quality](docs/06-nonfunctional-requirements.md) · [Testing](docs/17-testing-and-evaluation.md) |
| Design | [Technology](docs/07-technology-evaluation.md) · [Architecture](docs/08-system-architecture.md) · [Orchestration](docs/09-agent-orchestration.md) · [Provider integrations](docs/10-model-provider-integrations.md) |
| Runtime | [Memory](docs/11-context-and-memory.md) · [Workflows](docs/12-workflow-engine.md) · [Security](docs/13-security-architecture.md) · [Data](docs/15-data-model.md) · [Extensions](docs/16-plugin-architecture.md) |
| Execution | [Detailed phases](docs/18-development-roadmap.md) · [Backlog](docs/20-implementation-backlog.md) · [Risks and owner decisions](docs/21-risks-and-open-questions.md) · [Agent guide](AGENTS.md) |
| Model selection | [Scorecard](docs/29-model-performance.md) · [Original benchmark](docs/28-routing-benchmark.md) · [Shadow routing](docs/30-history-evaluation.md) · [Local measurements](docs/31-local-evaluation.md) · [Review pilot](docs/32-local-reviews.md) |
| Monitorless computing | [AI and AR glasses](docs/47-monitorless-computing.md) · [Interaction design](docs/14-user-experience.md) · [Decision](docs/adr/075-monitorless-computing.md) |
| Project goals | [Persistent projects and feedback](docs/45-persistent-projects.md) · [Rattle trials](docs/46-rattle.md) |
| Development | [Engineering outcomes](docs/41-engineering-review.md) · [Tools, teams and patches](docs/42-develop.md) · [Development workbench](docs/49-development-workbench.md) · [Decision](docs/adr/077-development-workbench.md) |
| Phase 2 results | [Overnight report](docs/33-overnight-report.md) · [Scheduling](docs/34-scheduling-experiment.md) · [Desktop trials](docs/35-desktop-evaluation.md) · [Answer keys](docs/36-answer-keys.md) · [History windows](docs/37-history-windows.md) |
| Evidence | [Research guide](docs/22-research-references.md) · [Source register](docs/research/sources.csv) · [Workstations](docs/research/workstations.md) · [Orchestration](docs/research/orchestration.md) · [Inference](docs/research/inference.md) · [Standards](docs/research/standards.md) |

## Formation OS research

Two independent studies explore [installation on bare hardware](docs/23-formation-os.md) and [a custom operating system and Rust kernel](docs/24-custom-kernel.md). The first targets a bootable workstation. The second tests job isolation and revocation against Linux. Neither is implemented.

## Technical direction

Formation keeps its own authority over decisions, spending and recovery. [The T3 Code evaluation](docs/adr/025-t3-extension.md) tested an optional integration on Linux. To repeat with the pinned release archive and packaged worker, run `scripts/check_t3.sh /path/to/t3-0.1.17-linux-x64.tar.gz`. The test uses disposable profiles and synthetic agents. T3 is optional and no sign-in is needed.

The headless Rust prototype runs independently of GPUI. The native desktop and the two web hosts use the same synthetic fixtures and [declarative app controls](docs/25-desktop-preview.md#agent-interfaces-and-native-desktops). The [local worker](local/src/main.rs) owns SQLite and Ollama. Remote adapters and qualification on macOS and Windows remain ahead.

## Account and automation choices

Formation will prefer officially supported subscriptions, with optional metered API access per provider and local inference. [Full autonomy](docs/adr/007-autonomy.md) will be opt-in and support unattended spending within user-set limits.

## License

Formation by Alina is licensed under the [GNU Affero General Public License, version 3 only](LICENSE) (SPDX `AGPL-3.0-only`). See [the licensing decision](docs/adr/005-license.md) for scope and rationale. Third-party materials retain their own terms.

Last reviewed 2026-12-18.
