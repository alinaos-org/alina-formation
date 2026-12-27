# ADR 076 · Private project controls across devices

**2026-12-24 · Implemented in the Linux preview · Physical device qualification open**

## Decision

Put a small, versioned [interaction protocol](../../local/interaction.rs) in the local worker. Let one trusted, authenticated personal host own each short session. Give input adapters a separate, send-only channel. Give the owner a private view of the exact proposed change and require a distinct control to accept it. Recheck the same project, data, version, scope, deadline and pending review at commit. A connection or output change ends the session. Share the [project transaction](../../local/src/store.rs) and [goal writer](../../local/src/develop/goals.rs) with Develop.

The native GPUI window, a [reference Linux host](../../scripts/formation_controls/control_host.py) and [glasses controls](../../scripts/formation_controls/wearable_host.py) share those operations. Treat captions, transcripts and stored field values as data. Keep capture and presentation outside the worker. Ship local English recognition as an optional package. Do not grant model dispatch, paid usage, publication or unattended code execution through this contract. Preserve [provider policy](006-provider-policy.md), [autonomy](007-autonomy.md) and [project policy](074-autonomous-projects.md).

## Alternatives

* A remote desktop stream would make work depend on a screen layout and disclose unrelated information.
* Direct access to the general worker protocol would include provider and file operations. A recognizer needs only the bounded input vocabulary.
* A listening relay would require device enrollment, revocation, transport protection and deployment operations before useful local testing. Defer that work to a named device and host.
* Treating the words “yes” or “confirm” as authorization would let a recording or a quoted answer cause edits. Keep confirmation on the trusted control path.

## Evidence

The [qualification procedure](../48-project-controls.md#verification) checks project continuity, disclosure, corrections, interruption, restart and stale proposals. The [desktop](../../scripts/check_controls_ui.py) and [AT-SPI](../../scripts/check_controls_a11y.py) checks use private Wayland seats. The [voice check](../../scripts/check_controls_voice.py) uses an isolated virtual input. Screenless and AR tests use synthetic delivery callbacks. These results cover the local boundary.

Two design references, accessed 2026-12-24, informed the policy. OWASP discusses [binding authorization to the reviewed transaction](https://cheatsheetseries.owasp.org/cheatsheets/Transaction_Authorization_Cheat_Sheet.html) and [idle and absolute session lifetimes](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html). The specific grants, limits and protocol are Formation decisions. No independent security assessment has been performed.

## Consequences

* The host is part of the trust boundary. Linux checks the local parent and sockets. An input label, a Bluetooth connection or a wearable's microphone cannot authenticate its wearer. A compromised account or trusted host can access that account's files. Put untrusted adapters in a separate OS security boundary.
* [Schema 31](../../local/src/v31.sql) records a selection generation and up to 32 recent change receipts per project. A receipt contains metadata. It conveys no authority and cannot reconstruct an earlier draft. New workers can upgrade older supported databases. Keep a backup made by the older worker for rollback.
* A short-lived, one-purpose local socket can request interruption of the scoped stream while its worker holds the writer lock. A successful send cannot establish termination or settlement. There is no global cloud stop in this release.
* Reading and recording have separate lifetimes. A private output that has already left the process cannot be recalled. The host must clear hardware queues when interrupted. The glasses host also requires completion of every section of a change before the local owner action can confirm it.
* Linux supplies the current transport, clock, speech and packaging. A future OS can replace those adapters without duplicating the project rules. Other operating systems, external authentication and real glasses remain open under [ADR 075](075-monitorless-computing.md).

## Revision · 2026-12-24 · Development run controls

The contract now carries three operations on the selected project's [development run](../48-project-controls.md#development-runs). The original decision above stands for everything else.

* **Granted.** Read-only access can read one run's goal, state, stage, attempts, check counts and simulation flag. Goal access can send a stop request for a working run after the owner confirms the presented run. Project access can resume a stopped run, or one whose worker was lost, after the owner confirms the presented run at its exact step and last update. A resume starts one detached worker with a minimal environment and returns. That worker runs only checks the owner granted earlier, in the existing sandbox without a network.
* **Still not granted.** Starting a run, writing or approving a reply, changing granted checks or limits, discarding a run, integrating a patch, model dispatch, spending and publication. A transcript still proposes and never confirms. No schema, permission level or receipt type was added.
* **Why.** [Monitorless computing](075-monitorless-computing.md) requires a way to inspect, correct and recover a run without a display. Resume is attended execution of a previously reviewed grant. It narrows the earlier exclusion of unattended code execution and does not remove it. The alternative of resuming inside the session would hold a ten-minute session open across checks that can run longer, so the session only starts the worker.
* **Evidence.** `python3 -B scripts/check_controls.py --runs` on Linux with a synthetic repository and recorded replies: status with the narrowest grant, refused stops and resumes below their grants, a transcript that changed nothing until the owner confirmed, a stop that ended a held check, a stale resume and a confirmed resume that reached a verified patch after the session closed.
* **Consequences.** A stop reports a request, never an ended run. A stale resume closes the session. The controls choose the most recently updated open run, so a project with several open runs needs the runs window to reach the others. Run controls leave no session receipt. The run's journal is the record.
* **Reverse if** a resumed run can reach a model, a network or a check the owner did not grant, or if any session reply reports a stop or a result it did not observe.

## Revisit when

Revisit before routing sessions across machines or houses, trusting a device directly, adding execution or spending, or allowing unattended approval. Change the presentation model if the hardware cannot reliably signal route loss or complete an exact review within its deadline. Withdraw support for any combination that leaks information, permits an unintended change or reports an unverified stop as complete.
