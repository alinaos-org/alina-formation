# 14 · Formation across glasses and desktop

**Primary interaction goal · 2026-12-24.** [Use Formation away from a desk](47-monitorless-computing.md#a-project-away-from-the-desk) with no required monitor or keyboard. Start with one project, one verified change and one next action. On screenless glasses, give a short answer and let the owner interrupt, correct, repeat or ask for the source. On AR glasses, offer the same facts in a quiet card, with captions and deliberate controls. A project can keep working while the interface is silent. Preserve task identity when moving to a desktop.

**[Project controls](48-project-controls.md)** open locked and default to read only. Pick a surface and a permission, then ask for just one value. A proposed change names the affected project and gives the exact difference. Correct or dismiss it, or use the separate confirmation control. The example and its [narrow card](previews/native-controls-narrow.png) use synthetic data. Optional local dictation produces editable text. The glasses views preview output without connecting a device.

**Controls by intent.** Distinguish muting playback, pausing future work and stopping an active job. State which happened, what still runs and what remains unconfirmed. For edits, resolve similar project names and uncertain numbers before changing anything. Keep corrections local until accepted under the project's policy. Do not make the wearer dictate a file path, recite a shortcut or position a desktop cursor. The examples below describe the desktop.

**Project direction · 2026-12-23.** In the Linux preview choose **Goals** from Local chats or press **F7** in Develop. [Outcome, verification and feedback](45-persistent-projects.md#what-works-in-the-native-preview) stay visible. Secondary target and language settings open with **Ctrl+P**. The [narrow layout](previews/native-goals-narrow.png) stacks the list above the editor. A suitable goal highlights [Optimize a kernel](previews/native-goals-optimization.png) without replacing the team. Aim for one primary conversation, the last measured change and a reason for waiting. Keep role details and evidence one step away. This last layout is a design target.

**Develop · 2026-12-23.** From Local chats, open [Develop](42-develop.md) with **Ctrl+6**. The selected project remains visible in the header. Ctrl+I opens [team templates](42-develop.md#start-with-a-team-template) from a task or the team editor. Ctrl+Page Up and Ctrl+Page Down reach all eight roles. Choose a role, inspect the proposed input, compare independent replies, start an explicit handoff or check a change. Use F10 on a completed subscription or role comparison to [combine exact quotes](42-develop.md#review-several-replies-in-one-brief) in a new brief. A [keyboard reference](42-develop.md#keyboard-reference) covers the tool picker, file browser, patch editor and manual clipboard path. The desktop starts no role at launch.

**Native workflow · 2026-12-23.** Press **Ctrl+4** for Local chats, then **Ctrl+P** for [Performance](29-model-performance.md). Open a model's trends, filter by date and task, or use Replay history to inspect missed suggestions. **Ctrl+L** opens the prompt and manual selection. Auto route exposes eligibility, reasons, the baseline, matched support and the priority. **Ctrl+E** switches local pair scheduling and **Ctrl+U** reviews selected files in eligible chats. Use **Ctrl+D** for the decision, **Ctrl+S** to save an ordinary edit and **Ctrl+H** to find it later. [Detailed export](32-local-reviews.md) has independent opt-ins for local questions and author notes. A proposal needs explicit approval. [F6 and F7](adr/047-answer-reading.md) support local comparison resizing and reading while answers grow. Choose [task-specific priorities](adr/050-task-priorities.md) or [compare shorter histories](37-history-windows.md). The latter affects the diagnostic view only.

Explore the [interactive walkthrough and five screen captures](25-desktop-preview.md#walkthrough). The first launch below describes the product target.

**Proposed identity.** Formation by Alina · *Multiple models. One mission.* Use a small mark of three parallel strokes ending at staggered positions, aligned to one baseline. The repeating motif is alignment across the comparison columns. Reserve the mark for the application icon and project switcher. Avoid decorative flight instruments, star fields and animated backgrounds.

## First working surface

The project opens to the last thread or a focused composer. First launch offers a local connection, a separately metered API connection or a synthetic walkthrough. No account wall, silent model download or analytics opt-in. A visible label prevents confusing sample output with real inference.

```text
 Formation   /   Engine review      Compare       2 sources     Local + API    Stop all
 ──────────────────────────────────────────────────────────────────────────────────────
 Projects      │ A   Local · installed          │ B   OpenAI · API       │ Context
 › Formation   │     Complete · 4.2 s           │     Streaming   [Stop] │ 2 included
   Threads     │                                │                        │ 1 excluded
   • Recovery  │ Keep the intent in a journal   │ Separate completion    │
   • Storage   │ before starting the request.   │ from settlement.       │ Scope
   Decisions   │ [source 1]                     │ [source 2]             │ Project only
               │                                │                        │
               │ [Use excerpt] [Continue]       │ [Use excerpt]          │ Max $0.04
               ├───────────────────────────────────────────────────────────────────────
               │ Draft decision     1 excerpt     View originals       Save & export
               │ Ask a follow-up…                         Same sources     Send to 2
```

Illustrative data. The real workspace shows route-specific settings, uncertainty and disclosures. The selected project stays visible when panes collapse. The budget shown is for the selected action, with its scope labeled.

## Interaction design

1. **Prepare.** Drop or choose individual text files. Inspect exact spans, sensitive flags, omissions, estimated tokens for each route, payer and maximum exposure. A changed selection invalidates prior consent. In local-only mode remote routes explain why they are disabled.
2. **Compare.** Equal-width resizable panes with separate selection and scrolling. Optional linked section navigation. Preserve reading position when output arrives. Sticky headers show status, time to first text, stop or retry and cost provenance. A compact difference view aligns cited claims. Show raw originals immediately. Blind review masks names after the user has reviewed destinations.
3. **Decide.** Selecting an excerpt adds a numbered source to an editable decision. Flag disagreement, write a rationale, retain rejected alternatives and save Markdown plus a structured record. Selecting a citation reopens that exact revision. Editing quoted words changes them to paraphrase. [Automatic synthesis](adr/021-automatic-synthesis.md) is a separate request against the chosen subscription. The user confirms the disclosure and included usage before sending. Approval of the resulting decision is a separate local action.
4. **Continue.** Follow up privately in a lane, fork both from the common snapshot or create a packet for a different model. Each action names its recipients. On restart, restore the last safe state with a banner for interrupted or uncertain runs and a direct link to reconciliation.
5. **Expand later.** Projects contain tabs for decisions, workflows, files and activity. Open dependency graph, agent queue, approvals, cost history and notifications on demand. Detach an inspector or review on another monitor. Keep Stop reachable everywhere. A closed secondary window restores focus to its originating pane.

## Account and autonomy controls

For each provider show **Subscription**, **API** and any available local options. Prefer an eligible subscription. Explain unsupported options and show whether overages are possible. Never relabel a metered call as subscription use. For Matt’s profile, selected private project content can travel to the chosen provider without a separate sensitivity prompt.

In **Full autonomy**, show the allowed actions, destinations, payment accounts, fallback behavior, remaining funds and any human gates before launch. Let the operator set and lower spending limits, disable paid work independently, and stop all jobs. Show settled cost, outstanding holds, remaining allowance and the next reset. A paused job explains which limit blocked it.

## Engineering workspace after the MVP

Borrow the dedicated review flow of [T3 Code](https://github.com/pingdotgg/t3code), the separation of worker status and results in [Antigravity](https://antigravity.google/docs/swarm/) and parallel chat affordances from [the inference survey](research/inference.md). Show workspace, branch, isolation, base and target prominently in review. The file tree scopes to one worker. A diff inspector groups files, tests, CI, approvals and PR status with base-change warnings. A terminal drawer labels human versus agent sessions. Local, SSH, container and preview surfaces always show execution location.

Prefer open-in-Neovim and Kitty via configured argument arrays before building a full IDE. Assess [CodeMirror](https://github.com/codemirror/dev) for lightweight editing and [Monaco](https://github.com/microsoft/monaco-editor) for richer diff and language features after measuring workers, CSP and startup. Pair [portable-pty](https://docs.rs/portable-pty/latest/portable_pty/) and [xterm.js](https://xtermjs.org/docs/guides/security/) only behind the broker. Prefer a trusted Git CLI with controlled configuration over maintaining an implementation. [git2](https://docs.rs/git2/latest/git2/) is an alternative for typed repository reads. All external links accessed 2026-12-16.

## Visual and accessibility rules

The rules and their reasons are in [decision 089](adr/089-a-designed-window.md).

* **Name a role, never a colour.** Views use the roles in [`theme.rs`](../desktop/gpui/src/theme.rs) and the shared controls in [`ui.rs`](../desktop/gpui/src/ui.rs). A brand's own artwork is the only exception.
* **One primary control for each page.** It takes the ink colour. The accent marks selection and focus. Green means success, amber needs attention and red is failure or removal, always with words.
* **Lists before cards.** Separate rows with a thin line. Keep a frame for something that is edited or decided as one thing.
* **Sentence case, no numbered tags, no decoration.** Show a shortcut as a key, and only where it helps.
* **Contrast.** Themes are corrected toward [WCAG 2.2 AA](https://www.w3.org/TR/WCAG22/). A unit test measures every built-in theme.
* **Text from 90 to 175%.** Layouts wrap instead of cutting words off.
* **Names.** Every control has an accessible name. The window checks press controls by that name.

Use Ctrl/Cmd+K for commands, Ctrl/Cmd+Enter to send, F6 for regions and a remappable stop shortcut distinct from closing a dialog. Offer a persistent stop button and separate approval inbox. Do not bind ordinary Enter to permission grants. Respect terminal key capture, desktop shortcuts and IME composition. At narrow widths collapse sidebars and switch to paired tabs. Restore layout by available logical space, tolerate Wayland placement constraints and recover detached panes after monitor removal.
