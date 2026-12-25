# 25 · Formation Desktop preview

**Large projects · December 23.** [Find a saved conversation](previews/native-library-page.png), [search older answers](previews/native-library-search.png) and [open the oldest decision](previews/native-library-decisions.png). The lists retain full project search and [page controls](../README.md#projects-and-conversations). [Worker exit](adr/053-worker-replies.md) now precedes the first usable frame of the new result. See the [desktop study](35-desktop-evaluation.md#large-projects).

**Desktop walkthrough · December 23.** [Choose a priority for a task](previews/native-rule-saved.png), [review actual selections](previews/native-route-log.png), [compare shorter histories](previews/native-window-narrow.png) and [read a reply while its neighbor grows](previews/native-passages-anchor-1.png). See the [packaged walkthrough and results](33-overnight-report.md).

**Performance and review · 2026-12-22.** Run [the disposable demonstration](../README.md#explore-model-performance-offline). Compare the [dashboard](previews/native-performance.png), [task breakdown](previews/native-task-ratings.png), [replay](previews/native-replay.png) and [routing explanation](previews/native-history-routing.png). [Local reviews](32-local-reviews.md) include [paired source selection](previews/native-paired-preview.png), [serialized starts](previews/native-serial-running.png) and [reviewed exports](previews/native-report-questions.png). All screenshots use synthetic projects. Provider identities and numbers in them are examples.

**Routing preferences · 2026-12-22.** [Select a mode](../README.md#route-a-comparison-automatically) before checking the draft. The [routing example](previews/native-routing.png) uses synthetic quota data. Local only skips subscription checks and opens a local chat.

**Phase 2 routing · 2026-12-22.** [Preview a recommendation](previews/native-routing.png) and [try the workflow](../README.md#route-a-comparison-automatically). The displayed percentages are synthetic. Use F7 and Shift+F7 to inspect each answer with a screen reader.

**Phase 2 comparison · 2026-12-21.** [Arrange the workspace](../README.md#arrange-a-live-comparison) during streaming or in saved live chats. [Private exchanges](previews/native-comparison-threads.png) appear under their original answers on request. These previews use synthetic providers.

**Phase 1 engineering notes · 2026-12-17.** [Rust and GPUI](adr/010-native-desktop.md) are the primary desktop. [Run locally](../README.md#run-the-offline-preview) or open the screenshots. The views below use fixtures. [Local chats](../README.md#start-a-local-conversation) is a separate native view for real Ollama conversations. The demo opens a comparison to make the differences visible. New threads start with one model and no app.

## Local chats

Choose **Ctrl+4** for personal local conversations. The [live Qwen3 capture](previews/native-local.png) shows a response from the packaged desktop using Ollama in an isolated network namespace. For a [real comparison](previews/native-comparison-local.png), choose **Compare two**, then select two distinct models. The capture shows Qwen2.5 0.5B Instruct and Qwen3 0.6B answering the same question locally. The reported durations include daemon work. They are not a speed benchmark.

Choose **B only** to ask the second model a private follow-up. **Both** sends the next prompt to each model with its own history. **Edit & branch** sends a revised prompt to the selected model. **Branch here** copies completed exchanges without dispatch. Search this project's titles and message text with **Ctrl+K** and return to the library with **Ctrl+N**.

Open [Limits](previews/native-limits.png) to save comparison and daily caps, test a hypothetical pair or explicitly check the dedicated Codex account. The screenshot uses a disposable profile. [Setup and limitations](../README.md#set-spending-limits) explain the $0 defaults and the boundary between Formation and external clients.

### From answers to decisions

1. [Choose one or both replies](previews/native-citations.png) with **Use in decision**. Choose **Decision** or press **Ctrl+D**.
2. Enter a title, conclusion and any unresolved disagreement. Keep full answers or trim them to exact excerpts. **Ctrl+S** saves.
3. **Ctrl+H** opens this project's [saved decisions](previews/native-saved-decision.png). Use **Show source** to cross-check each citation and **Edit** to revise the decision. Export Markdown or JSON to Downloads. The example uses two live Qwen responses and a synthetic review question.
4. [Compare externally](previews/native-subscription-import.png) starts from one local answer. Copy the question, use a separate provider client and bring the answer back for review. The [setup guide](../README.md#compare-a-subscription-answer) covers the read-only Codex connector and manual ChatGPT and Claude paths. [Claude Code · read session](previews/native-claude-import.png) pairs one local answer with a user-selected native session. See the [Claude Code guide](../README.md#compare-a-claude-code-session).

### Live comparison

Press **Ctrl+L** in Local chats to [choose native clients](previews/native-live-ready.png). The desktop uses one question for two to four providers. Each column reports its own progress. Medium windows use two rows for four clients. Narrow windows stack the replies. Save [one decision](previews/native-live-result.png) using any complete replies. These examples use local Qwen3 and simulated remote clients. [Launch and spending guidance](../README.md#ask-multiple-models-live) covers the connected helper.

Use [Check usage](previews/native-live-usage.png) before submitting. Once all providers settle, **Retry** opens a confirmation for one model. In the [linked comparison](previews/native-live-retry.png), copied replies identify their source chat. Both images use synthetic data.

Choose **Retry history** on a saved model card. The [wide example](previews/native-retry-history.png) compares the first and third attempts. The [narrow example](previews/native-retry-narrow.png) stacks an interrupted second reply over the completed third reply. Both use synthetic data. Identical answers get an explicit message. Very large rewrites use a single highlighted block. The [history record](adr/019-retry-history.md) describes timestamps and deletion.

### Blind review

Open [Blind review](../README.md#run-a-blind-review) on a completed live comparison. The [subscription picker](previews/native-blind-ready.png) shows the number of requests before sending. Compare the [combined proposal](previews/native-blind-proposal.png) with the [narrow view](previews/native-blind-narrow.png) and [saved decision](previews/native-blind-approved.png). These examples use simulated clients.

Compare a [factual conflict](previews/native-blind-facts.png), an [unresolved tradeoff](previews/native-blind-clarify.png) and a [recommendation to proceed](previews/native-blind-proceed.png). The [rules](adr/023-review-guidance.md) apply separately to each independent report and the combined proposal.

### Resolve a decision

[Answer a question](previews/native-blind-reply.png), inspect the [updated recommendation](previews/native-blind-updated.png) and compare the [original recommendation and dissent](previews/native-blind-history.png). The [follow-up workflow](../README.md#answer-a-review-question) uses one confirmed subscription request per reply. The screenshots use simulated clients.

### Automatic synthesis

Choose **Synthesize** on a completed four-way comparison. The [reviewer picker](previews/native-synthesis-picker.png) shows the destination and subscription confirmation. Compare the [proposed decision](previews/native-synthesis-proposal.png) with the [stacked layout](previews/native-synthesis-narrow.png). All three examples use simulated replies. [Review and approval steps](../README.md#generate-a-proposal-from-four-answers) explain the separate send and save controls.

### Consensus and disagreement

Use **Ctrl+I** in a saved comparison to open the [review workspace](previews/native-consensus.png). Select **Review** on a [disputed point](previews/native-disagreement.png) to inspect the highlighted positions alongside the exact passages. The [narrow layout](previews/native-consensus-narrow.png) wraps positions and stacks source cards. All three captures use synthetic answers. See the [review and export steps](../README.md#review-consensus-and-disagreement).

### Three answers in one decision

In Local chats, **Ctrl+J** opens [provider and answer selection](previews/native-three-selection.png). Save three completed replies in the active project. If questions differ, the review shows each version above its answer. On narrow displays, A, B and C stack in order. Use the inclusion buttons and **Write decision** to choose evidence. Save with **Ctrl+S** to return to the [combined review](previews/native-three-decision.png). Both examples use synthetic replies. See the [steps and retention rules](../README.md#compare-three-saved-answers).

The comparison walkthrough below uses the scripted workspace. [Launch instructions](../README.md#start-a-local-conversation) cover the existing-service and cached-weight options.

## Walkthrough

| View | Try this | What happens |
|---|---|---|
| [Single](previews/native-single.png) | Click **Single** and **Context**. Open **View request JSON**. Remove the app instructions, then remove a file. | The logical input shrinks. Switching model labels preserves the remaining input. This is before provider formatting. |
| [Compare](previews/native-compare.png) | Select **Workspace isolation**, then **Compare** and **Replay**. Stop one side and retry it. | The other side continues. Sample prose follows the column, so swapping model names cannot measure model quality. |
| [Decision](previews/native-decision.png) | Choose **Use in decision** in each answer. Write a conclusion, save and open **Decisions**. | Export a Markdown copy before closing. Reloading clears the session. Changing examples or asking a new question clears the current draft. |
| [App](previews/native-review.png) | Open **Single → Apps → Risk assessment**. Check two tests and click **Add tests to draft**. Expand **View UI description**. | A sample declaration becomes a checklist. Only chosen labels enter the draft. No money or settings change. |
| [Formation](previews/native-formation.png) | Select **Formation** and replay the handoffs. Change the reviewer. | A timer illustrates architect, reviewer and integrator roles. No model delegates work. |

### Native controls

* **Ctrl+1 / 2 / 3** opens Home, Workspace or the [Apps gallery](previews/native-apps.png). **Ctrl+B** toggles the sidebar. **Ctrl+K** searches the examples. **Ctrl+N** creates a blank, direct thread.
* **Alt+1 / 2 / 3** chooses Single, Compare or Formation. Click a model to change it. **Ctrl+I** shows Context. **Enter** sends from the prompt and **Shift+Enter** inserts a newline. **Escape** dismisses the active view or stops playback.
* Use **Tab** and **Shift+Tab** to move between controls. Drag across response text and use **Ctrl+C** to copy a selection. The native text fields support selection, clipboard operations, undo and redo.
* **Ctrl+D** opens the draft. **Ctrl+S** saves an open draft for this session. **Ctrl+H** opens Decisions. Choose an export there or press **Ctrl+E** for the newest saved decision. Native exports use `~/Downloads/formation-decision.md`, adding a number to avoid overwriting existing files.

GPUI uses native pages for search, model selection, apps and history. On small screens, Context or the draft can take the full workspace. Compare the [web layout](previews/compare.png) and [web checklist](previews/app.png). Both interfaces use scripted answers and the same restricted checklist. Only the two web hosts share React.

The [packaged test](../scripts/check_native.py) drives the native window on private Wayland, checks the text of four exported decisions, probes both answers and Replay at four scales, and captures widths from 390 to 1920 pixels. Run it with the [verification commands](../README.md#verify-the-preview). Physical input methods, assistive technology and mixed-display behavior still need testing.

## Agent interfaces and native desktops

Primary sources checked 2026-12-16. The closest match to the Google language described is A2UI. There are two independent choices here. What can the agent describe, and what draws the window?

| Candidate | Observed design | Recommendation for Formation |
|---|---|---|
| [Google A2UI](https://a2ui.org/concepts/overview/) and [catalogs](https://a2ui.org/concepts/catalogs/) | Agents describe components using a catalog shared with a renderer. The client can restrict supported types. | Use a small optional subset for questions, tradeoff lists and review forms. Keep ordinary text as the default to avoid spending tokens on layout. |
| [GPUI](https://github.com/zed-industries/gpui) | Zed's GPU-accelerated Rust toolkit has a separate platform crate with a Wayland feature. The maintainers flag pre-1.0 API changes. | First native candidate for a comparison pane. Test long selectable transcripts, keyboard focus, IME, screen readers, integrated GPU load during local inference and fallback behavior before choosing. |
| [Slint](https://slint.dev/faqs) | A declarative UI language with Rust bindings and embedded targets. | Consider for a small recovery console or constrained OS experiment. Embedded support alone cannot establish feasibility on our own kernel. |
| [Flutter and A2UI](https://flutter.dev/blog/a2ui-launch) | A first-party Dart renderer can consume A2UI and validate component placement. | Useful reference if compatibility matters more than a Rust-only desktop. We would maintain another runtime and a Rust bridge. |
| [MCP Apps](https://apps.extensions.modelcontextprotocol.io/api/documents/overview.html) | A tool server can supply a web view in a sandboxed frame with a message bridge. | Reserve for specialized third-party views. Requires a separate web isolation boundary, more host code and fallback behavior on a native shell. |
| [Google Stitch](https://blog.google/innovation-and-ai/models-and-research/google-labs/stitch-ai-ui-design/) | A design canvas for generating and connecting screens. | Potential authoring aid. It does not determine runtime, policy or model access. |

**Experiment.** The [JSON example](../examples/budget.a2ui.json) follows the [basic catalog](https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json) message shapes for a single Column, one Text and up to eight literal CheckBoxes. The [validator](../ui/src/surface.ts) permits exactly one create and one update in display order. It checks version, catalog, IDs, fields, types and bounds. The [host](../ui/src/Review.tsx) draws ordinary controls and appends selected text on an explicit click. The catalog identifier is never fetched. No HTML, actions, expressions, data bindings, nested layouts or dynamic catalog downloads are supported. The fixture was authored locally. Full conformance and live generation remain untested.

**Update on 2026-12-17.** The [initial native trial](../PROJECT_STATUS.md#native-checkpoint) and [three-host comparison](26-desktop-benchmarks.md) preceded the expanded native desktop. Keep Electron and Tauri as references during [physical desktop qualification](17-testing-and-evaluation.md#desktop-selection-experiment).

## Implementation and reproduction

The [engine](../engine/src/lib.rs) takes one UTF-8 JSON object per line through [stdio](../engine/src/main.rs), or the equivalent string in process. This example prepares a direct packet with one synthetic source.

```json
{"v":1,"run":"example","op":"prepare","input":{"app":"architecture","direct":true,"models":["qwen"],"prompt":"Review the workspace policy.","sources":["policy"]}}
```

The app ID selects a replay fixture even in direct mode. Only the prompt and sources enter this direct packet. Change the operation to `start` to allocate one or two sample streams. Read using `{"v":1,"run":"example","op":"read","lane":0,"offset":0}` and advance by the number of Unicode scalar values received. Cancel using `{"v":1,"run":"example","op":"cancel","lane":0}`. A conflicting repeat of the run ID is rejected. Frames have a 32 KiB limit and the session permits 256 runs. Restart clears the demo. The browser simulates playback without these engine limits.

**Machine.** NixOS 27.05.20261201.c555305, kernel 6.18.66, Core Ultra 7 155H, 22 logical CPUs, about 30 GiB RAM and integrated Intel graphics. Hyprland on Wayland with one 1920 × 1200 output at 60 Hz and scale 1. The flake targets x86_64-linux.

**Initial trials on 2026-12-16.** The later Tauri smoke check shows the window and measures layout.

| Trial | Observed | Limit |
|---|---|---|
| Engine | Five tests cover packet selection, route substitution, malformed input, idempotency, independent stop, replay and CLI frame recovery. | No persisted receipts, worker lifecycle or profile lock. |
| Chromium | Offline walkthrough, Markdown download, checklist, invalid component cases and width checks at 1920 × 1200, 1280 × 800, 820 × 680 and 390 × 844. Screenshots at 1440 × 960. No page HTTP requests observed. | Browser simulation. No OS-wide egress assertion. |
| Electron | Nix package started outside the dev shell. Hidden renderer displayed two articles and started a run via isolated preload and private child stdio. | No release signing, full desktop interaction or performance measurements. |
| Tauri | Debug build in the Nix shell performed the same hidden DOM and start probe via an in-process Rust command. | Packaging and matched process topology still required. |
| Rebuild | Rebuilt engine and renderer outputs matched on this host. Rust and npm locks and Nixpkgs pinned. | A second clean system and cross-platform builds remain open. |

**Release work.** The engine dependency metadata lists MIT, Apache-2.0, Unlicense and Unicode-3.0 terms in several combinations. The npm lock also lists ISC and OFL-1.1. The renderer build collects notices for the runtime packages and fonts. Audit distributable artifacts, all three hosts, transitive dependencies and corresponding source before release. See [ADR 005](adr/005-license.md).

**Initial trial limitations.** No macOS or Windows run, multi-display scaling, IME, assistive technology, portals, suspend, fault injection, actual model, credentials or spending trial. No local Ollama service was available during the check. See the [current status](../PROJECT_STATUS.md) for subsequent local work.
