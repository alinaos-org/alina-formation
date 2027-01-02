# 47 · Using Formation through glasses

**Foundational requirement · December 24, 2026.** Formation must let the owner run a project through AI or augmented reality (AR) glasses, with no separate monitor and no required keyboard. Keep the desktop, keyboard and assistive technology available by choice. [ADR 075](adr/075-monitorless-computing.md) records the decision. The [Linux project controls](48-project-controls.md) support private local project and goal edits, optional dictation and headless device hosts. Physical glasses, real microphones, private spoken output and AR displays still need qualification.

## A project away from the desk

Imagine resuming the [Logbook project](45-persistent-projects.md) after lunch. This example illustrates the intended experience. The results are fictional.

| Owner | Formation's response on a private channel |
|---|---|
| “ALINA, where did we leave Logbook?” | “The parser was 23% faster. One invalid record slipped through. I kept the previous build.” |
| “Which record?” | “An empty timestamp. The new parser accepted it. The baseline rejected it.” Offer the exact test case and the two results on request. |
| “Keep memory below ninety-six mebibytes too.” | If the device heard 69, resolve the number before amending the goal. Read back only the change and let the owner correct or discard it. |
| “Ninety-six. Keep the error check.” | Save the revised constraint within the authenticated session's scope. Retire the earlier result for this goal. Report when the coordinator accepts the revision, or label it pending offline. |
| “Only interrupt me if blocked.” | Continue the authorized rounds, then sleep. On return, summarize the last verified change, remaining issue and next wake condition. |

The owner gives direction. Models select eligible tools, implement, review and test under the [project policy](adr/074-autonomous-projects.md). Routine work inside that policy needs no continuous conversation or approval. Release only to configured, qualified destinations. A failed check or unknown charge survives a device change.

## Interaction contract

* **Screenless AI glasses.** Give one useful answer first. Offer repeat, interrupt, correct, cancel and the next level of detail. Allow navigation by project, outcome, source or test name without knowing window positions, numeric IDs or hotkeys. Avoid reading token streams, tables or diffs aloud by default.
* **AR glasses.** Show a compact card with scope, change, evidence and next action. Offer captions and a quiet input such as a deliberate frame control or switch. Expand the exact source, diff or usage on demand. Keep stop reachable with the card closed. Drop visual decoration gracefully when the overlay disappears.
* **Both paths.** Avoid required typing, a virtual keyboard, mouse, gaze precision or screen sharing. Provide an alternative to speech for essential controls, especially mute, cancel and stop. A frame button is one option. People can still use their hands and a desktop keyboard when convenient. Preserve task identity between surfaces without relaying an entire desktop.
* **Ordinary computing.** Opening a project, delegating a change, checking a result, following up with a different tool and recovering after a failure must work from the glasses. A step that still requires a manual copy, browser sign-in, a GUI-only provider setting or a phone notification is a recorded gap for that route. A phone or computer can relay the session in the background.

## What this changes across tools

| Existing workflow | Monitorless requirement | Current gap |
|---|---|---|
| [Develop](45-persistent-projects.md#one-goal-across-different-tools) | Delegate by outcome. Retain the same goal when the model changes. Identify the account, location and spending limit if asked. | Three subscription clients are attended, local inference is optional and nine destinations require manual transfer. A clipboard step breaks the journey. |
| [Independent reviews](42-develop.md#review-several-replies-in-one-brief) | Ask what failed, hear the strongest dissent or inspect an exact test, quote or diff by name. Preserve source identity and approval scope. | The desktop exposes these results through panes and selections. Project controls cover goals and recent control changes. Evidence and review still need a private device view. |
| [Assistants](38-assistants.md) and [Mac lab](39-mac-lab.md) | Identify the recipient without its icon. Before any disclosure, honor the same route, billing, shutdown and evidence rules. | A launcher or copied brief cannot confirm provider execution, a stopped machine or settled usage. |
| [A project's own rules](49-development-workbench.md#follow-the-projects-own-rules) | Hear how the rules stand, then hear a changed file in full, approve or refuse exactly those words, and take that back. | A private session reads the counts. Hearing and approving the words needs the window with a screen reader, or a terminal. The phone page shows no rules, because it settles nothing about a project. |
| [Autonomous projects](adr/074-autonomous-projects.md) | Receive an exception or outcome without supervising each round. Use eligible remote compute and retain a private local recovery path. | The persistent coordinator and automated releases remain designs. |

## One engine, several ways to use it

Use named operations, bounded responses and stable references. Keep the same [engine](08-system-architecture.md), worker adapters, project history and [authority checks](13-security-architecture.md) under each host. New work must explain what the owner can ask, what changes, how to recover and what a client can report without revealing the project. Hardware-specific rendering, speech, physical controls and network transport stay outside the engine.

For a future device, pair to one house and profile with revocable credentials. Bind a request to a current session, project, revision and unique request ID. Recognized speech and gestures propose intent. Reject ambiguity before mutation. Show or speak the specific difference for a correction. Never interpret a model reply, an ambient conversation, recorded speech, a sign in the camera view or a repeated notification as owner authority. Handle duplicate delivery through the original receipt. Refuse reuse with a different body.

Keep sensors off until deliberately enabled. Indicate active capture and provide a direct mute. Do not retain raw surroundings by default. Project sharing settings do not grant access to the room. Treat a remote speech or vision processor as a separate disclosure and payer. Never speak credentials or present private material on a shared output. On device removal, lock or route change, interrupt private output, discard queued details and require a fresh session before resuming. Revoke a lost device independently. Continue already authorized work only under its existing limits.

**Stop must work independently of a model.** Distinguish “stop reading”, “pause goal guidance” and “stop all work”. The last takes a priority path to revoke new dispatch. Report local intent, coordinator acknowledgement, actual termination and billing separately. If disconnected, say “Stop pending. Remote work may still be running.” Reconcile on reconnect before retrying effects. A mute, lost connection or depleted battery cannot stand in for a stop receipt.

## What works today

[A page for a phone or any browser](52-phone.md) shows runs and starts, approves, delivers and stops them by touch, with the computer's own screen off. Glasses that pair with a phone can show its alerts. That was not tried with any glasses.

The [interaction layer](adr/076-project-controls.md) adds personal project creation, navigation, rename, goal changes, feedback, correction, readback and a scoped stop. An input adapter can propose one action. A trusted host separately requests private output and confirms the specific change. A [Linux example](48-project-controls.md#try-it-with-example-data) works without personal accounts. The desktop previews both formats. The [wearable host](../scripts/formation_controls/wearable_host.py) can also run without a display and deliver labeled segments to a local device integration. It depends on a trusted caller to establish device identity and private output. A physical link and hardware authentication remain open.

### Earlier goal briefing

The private [Develop protocol](../local/develop.rs) has a [goal briefing](../local/src/develop/goals.rs). A trusted host with a selected project can request goal status without fetching its name, goals, history, recipients or draft text. For example, in the worker's current profile the request and response could be as follows.

```json
{"v":1,"command":{"op":"develop","request":{"action":"goal_brief","project":2}}}
```

```json
{"event":"development","view":{"kind":"goal_brief","project":2,"revision":4,"focus":"selected"}}
```

`empty` means there are no goals. `paused` means goals exist and none will guide a new handoff. `selected` means one is selected for future handoffs. These report only guidance. Job execution and shutdown have separate status.

For detail, supply the observed revision and exactly one field, `outcome`, `verify` or `feedback`. The following example gets the latest saved feedback.

```json
{"v":1,"command":{"op":"develop","request":{"action":"goal_brief","project":2,"detail":{"field":"feedback","revision":4}}}}
```

```json
{"event":"development","view":{"kind":"goal_brief","project":2,"revision":4,"focus":"selected","detail":{"field":"feedback","text":"Keep peak memory below 96 MiB."}}}
```

The reply preserves the selected text as data. A stale revision, different active project or absent selection blocks detail. If the library is busy or the saved record fails validation, withhold the text until the host can obtain a fresh result. Existing [goal editing](adr/073-project-goals.md) remains a separate operation. Opening the worker still runs normal database migration and recovery. Project IDs and revision numbers are local references. They can repeat across profiles or restored backups. Never expose the raw worker pipe to a wearable or treat the reference as a signed permission.

Run the [isolated check](../scripts/check_monitorless.py) with a current Linux package and user and network namespaces. It starts a new worker per operation with a disposable library, no desktop environment, controlling terminal or route to a model.

```sh
python3 -IB scripts/check_monitorless.py ./result
```

**Simultaneous edits.** In a [local race](../scripts/check_controls_contention.py) with disposable data, two separate sessions confirmed different values against the same revision in each of 48 rounds. One edit saved each time. Each other request reported a busy library. A new worker checked the saved value and the test compared the exact receipt and interface after each round. Only the 32 most recent receipts remained and no model turns were created. Resolve a conflict by rereading the current value before deciding whether to propose a new change.

**Concurrent access.** A [Linux exercise](benchmarks/2026-12-24/monitorless-verification.json) started four workers together for each of 24 goal changes. Each group requested status, two reads of the old feedback and one edit. The [exclusive library lock](../local/src/store.rs) refused 72 of 96 simultaneous requests. After an explicit lock refusal on an edit, the test checked that the revision was unchanged before saving it. Across the 24 confirmed changes, the worker refused all 24 subsequent requests for the old revision and returned the correct new feedback on all 24 fresh reads. This deliberately contended test measures one host. It gives no estimate of everyday response time.

A separate test ran a [scripted role](../scripts/check_develop.py) with a selected goal. Both status and detail reads were blocked during the run. An explicit stop in one run and loss of the worker in another left both receipts uncertain. In each case the goal was still selected after restart, the partial answer was marked interrupted and no new request went out.

A host should serialize ordinary library requests, combine duplicate status reads and discard superseded results before playback. Report a busy or disconnected host honestly. Keep stop on an independent priority path. Never replay an uncertain edit as a new action.

## Qualification matrix

Qualify a particular combination of device, host, input, output and provider. For every applicable row, run the journey on **screenless AI glasses** and separately on **AR glasses**. Remove external displays, keyboards and desktop pointers. Leave relay screens locked. Record device, firmware, host and route, actual steps, missed and false actions, corrections, latency, loss of connectivity and every fallback. Separate results for the headless engine, simulated inputs and real wearers. A required fallback to another screen, an unintended disclosure, a false action or a false “stopped” report fails the affected journey.

| Journey | Required evidence | Evidence today |
|---|---|---|
| Set up and recover | Enroll, unlock, choose a house, connect or skip a provider, revoke lost glasses and recover with a replacement without a desk. | Open |
| Direct a project | Create, find and switch projects, hear or view the current outcome, correct a number, reject a stale edit, pause guidance and resume after restart. | Worker and desktop tests plus two simulated wearable routes. Physical journeys open. |
| Delegate and verify | Select a permitted route, identify payer and limits, ask once, inspect dissent and exact evidence, redirect work and receive a verified result or blocker. | Open on glasses |
| Protect privacy and authority | Replay speech, inject a quoted command, change output, disable sensors, lose the device and try a revoked session. Require zero unintended effects and zero private output on an unsafe channel. | Local denial, replay, scope, route loss and profile replacement tested. Device and wearer authentication open. |
| Stop and reconnect | Interrupt a long reply, stop work under load, disconnect before acknowledgement, reconnect twice and inspect the final outcome and unsettled usage. | Scoped interruption under load and protection of a replacement stream tested with scripted clients. Remote reconciliation and hardware open. |
| Run without supervision | Let an authorized project work with glasses off. Verify bounded improvement, sleep, relevant wake, policy limits and simulated release recovery. | End-to-end trial pending |
| Optional Formation OS | On a designated target, test independent first boot, unlock, update, rollback and recovery through a trusted monitorless console. | Design only |

Report the headless operation, any simulated session and the physical device trial separately. Track a route that works only with a preconfigured account as partial. Without a qualified speech or sensor processor, keep the relevant input off and expose the remaining private controls.

**Next implementation.** Qualify an actual relay and device for enrollment, trusted control events, capture indication, immediate mute and private output loss. Start with synthetic fields and deliberately lose the route mid-review. Test each form factor independently before enabling private material. Extend project controls to exact evidence and coordinator acknowledgements.
