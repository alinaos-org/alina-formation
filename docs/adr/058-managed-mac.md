# ADR 058 · Manage a single attended Grok Build Mac

**2026-12-23 · Accepted for local orchestration · Live qualification pending · B09, B11, B13**

## Decision

Extend [ADR 056](056-assistant-handoffs.md) for one named environment and one immutable, simulator-only SwiftUI sample. Keep the assistant directory and editable handoffs separate. Formation owns the local lifecycle, admission checks and evidence. The operator retains control over actual cloud creation, execution, shutdown and final billing in Grok. Leave all unattended launch paths closed.

The desktop uses a [versioned request](../../local/cloud.rs) to the [local worker](../../local/src/cloud.rs). An adapter reads native account, allowance and single-agent metadata. The protocol takes no API credentials, prompt, arbitrary executable, repository or destination. Binding a folder for evidence permits three bounded local reads. It grants no execution permission. Keep Grok outside comparison routing, provider scores and conversation archives. Missing clients and unknown protocol versions must leave local work usable.

For each release, require a recent reading and explicit confirmation of the same personal subscription, zero additional credits, disabled extras, fixed included model and one empty Mac. The worker rechecks native evidence and the source digest before issuing the payload. The setup brief and test command are distinct approvals. Neither is dispatched by Formation. A plan, a zero cap, a written instruction or a terminal receipt alone cannot authorize spending.

## Evidence and alternatives

* The [macOS beta](https://docs.grok.com/build/agents-window/cloud-agent/macos) supports a blank Mac with Xcode. [Plan terms](https://docs.grok.com/build/agents-window/models-and-pricing) and [credit rules](https://grok.com/help/account-and-billing/overages) still govern the model request. Accessed 2026-12-23. See [provider evidence and local observations](../39-mac-lab.md#provider-evidence).
* The installed native send command can push local work and lacks a qualified Mac selector. The [Cloud Agents API](https://docs.grok.com/build/agents-window/cloud-agent/api/endpoints) requires a key. Using either route would widen the permission or billing scope. Desktop automation would make it difficult to establish which account, repository and model received the request. An editable prompt alone cannot reproduce the exact app.
* A real signed-in check exposed the plan, reset and remaining allowance. It reported unlimited pay-as-you-go and omitted credit and automatic refill settings. The [current subscription guide](https://docs.grok.com/x-subscription/prepaid-balance) distinguishes these settings. Reject unresolved mode signals. A synthetic CLI and private Wayland seat exercise both sides of admission. Paid fallback being disabled and a successful Apple build have yet to be established live.
* The NixOS client’s bundled helper failed to load its interpreter. A prestarted service conflicted with the usage command. Supply the runtime only inside a private mount and process namespace, with its own temporary socket and workflows off. The native client uses its own account. Avoid host configuration changes, replacement binaries, token readers and a continuously running service.

## Consequences

One local ledger stores an event per change with a revision check. A copy is recorded before the worker replies. A lost reply is uncertain and cannot trigger a repeated issue. A reported test result, matching files, a stop request, observed shutdown and reconciled billing are independent facts. An active agent record cannot establish machine state. No subsequent trial can start while closure is uncertain. Ledger deletion is local and available only after closure.

The prepared command uses a private, trial-specific directory, rechecks all six source files and attempts cleanup only for the simulator it created. Treat every returned artifact as untrusted. Account actions outside Formation including reuse of the clipboard remain outside its control.

Product artwork is separately identified in the [artwork record](../../desktop/gpui/ARTWORK.md). Fixed hashes and an optional fallback package let the directory render without a runtime fetch or account. The project remains AGPL-3.0-only.

## Reversal trigger

If client flags, billing semantics, eligibility or the blank Mac flow change, disable the affected release and retain read-only reconciliation. Extend to unattended work only after a supported subscription interface proves included-only execution, exact inputs and permissions, duplicate prevention, cancellation, machine shutdown, final usage and restart recovery on a live account. Changes to repositories, secrets, paid work, signing or distribution require independent authority.
