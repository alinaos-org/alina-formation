# 08 · System architecture

**Develop · 2026-12-23.** The [role protocol](../local/develop.rs) shares typed definitions across the worker and desktop. The [worker](../local/src/develop.rs) owns the handoff text, project checks, receipts and delivery. It resolves [decision references](adr/067-decision-handoff.md) and [sets of replies](adr/070-reply-passages.md) from its own records. The shell edits a draft, presents the exact text and requests individual actions. [Suggestions](adr/069-role-suggestions.md) receive a category and candidate set without the draft. No desktop automation, network account or shared agent service is needed to inspect saved answers.

**Phase 2 implementation · 2026-12-23.** The native shell renders typed observations, requests an explanation and owns the current draft and confirmation. Classification is [shared Rust code](../local/task.rs). [Score aggregation](../local/src/scores.rs), [paired advice](../local/src/learning.rs) and [historical replay](../local/src/evidence_replay.rs) live in the standalone worker. None needs GPUI, a remote model, a shared memory system or an OS service. Client adaptation, the billing boundary, dispatch and the queue remain separate. This keeps future hosts free to replace the desktop and platform adapters. There is no Formation OS runtime qualification. [Task priorities](adr/050-task-priorities.md) stay in the shell. [Confirmed route notes](adr/046-confirmed-routes.md) in the worker carry no authorization. Replay and maintenance are explicit, local operations. The OS-dependent process and desktop adapters stay replaceable.

The [prototype](25-desktop-preview.md) tests two ways to host the same Rust session. [ADR 009](adr/009-minimal-harness.md) separates optional skill instructions and presentation from host authority. The diagram below describes the intended production system.

**Recommendation.** One headless engine with internal modules, thin hosts and separate processes only at trust or lifetime boundaries. The CLI, desktop and [glasses host](adr/076-project-controls.md) share versioned commands and outcomes. Local operation needs no daemon, hosted control plane, gateway or Alina service.

```mermaid
flowchart LR
  UI[Local UI] -->|narrow commands| Host[Desktop host]
  Host -->|private pipes| Engine
  CLI[CLI] -->|same protocol| Engine
  Glasses[AI or AR glasses] <-->|paired session| Wear[Trusted glasses host]
  Wear -->|scoped commands| Engine
  subgraph Engine[Headless engine]
    Router[Command validator] --> State[Run state machine]
    State --> Policy[Policy and reservations]
    State --> Store[(SQLite and blobs)]
    Store --> Dispatch[Outbox dispatcher]
    Context[Context compiler] --> State
    Dispatch --> Gate[Recheck grant and revision]
    Gate --> Model[Model adapters]
    Gate --> Runtime[Agent adapters]
    Gate --> Broker[Tool broker]
  end
  Model -->|scoped request| API[Local or remote inference]
  Runtime --> Child[Isolated harness]
  Broker --> Worker[Sandbox or remote worker]
  Store -->|ordered updates| Host
  Store -->|ordered updates| CLI
  Store -->|scoped results| Wear
```

## Boundaries and lifetimes

* The [glasses host](../scripts/formation_controls/wearable_host.py) translates deliberate input into named requests and divides the result into labeled sections for a private renderer. Each section must finish before advancing through an edit. Actual speech or AR display requires a qualified device. Keep recognition, device permissions and rendering replaceable. Recheck session, project and revision before output. Discard queued private content after disconnection. A future relay gets only scoped results. Never bridge a device directly to a worker pipe, a raw desktop stream or the profile database.
* The first [local operation](47-monitorless-computing.md#what-works-today) returns the current project's goal status, or one exact field at a matching revision. The [session protocol](../local/interaction.rs) adds named, reviewed edits on two inherited local channels. The host owns the private route, output and independent controls. An input adapter receives only a one-way endpoint and an expiring scope. The [worker](../local/src/interaction/mod.rs) checks current state inside the save transaction. A scoped local signal reaches a streaming worker even while that worker holds the writer lease. No network listener is added.
* The desktop host owns windows, file pickers, native secret entry and engine supervision. A renderer sees opaque handles and scoped projections. No generic file, shell, database, credential or network bridge. A separate preview origin has no desktop authority. The headless build excludes the webview.
* Start a supervised engine child with inherited private pipes. Per-profile exclusive OS lock before migrations. In v0 a separate CLI invocation requires the desktop to be closed for that profile, or a separate temporary profile. Surface a helpful lock error. Later authenticated local attachment uses a user-restricted socket or named pipe, peer validation, protocol negotiation and scoped session credentials. No listening TCP service in v0.
* The engine owns policy, budgeting, context, workflows, storage and network adapters. Built-in adapters are trusted compiled modules. Third-party code, agent binaries, terminals and tests belong beyond a process and sandbox boundary. Never pass the engine environment wholesale.
* Close window prompts to wait or cancel active work in v0. EOF triggers a bounded shutdown, outbox reconciliation on restart and no unsupervised background spending. Persistent execution requires explicit enablement, a supervisor and worker leases in P8.
* A profile binds a house, storage root, key namespace and policy. Do not mix personal and client projects. Separate OS or VM boundaries for stronger isolation. An untrusted process under the same account may access that account's data.

## Command, receipt and event contract

Versioned UTF-8 JSON frames with byte limits, request ID, schema major/minor, profile session, correlation ID and expected revision. Generate TS types from one reviewed schema and validate at both ends. Reject unsupported majors and unknown commands. Ignore additive display-only fields. Never ignore an unknown permission or required feature.

```json
{
  "v": 1, "commandId": "cmd-17", "kind": "run.start",
  "project": "formation", "expectedRevision": 6,
  "input": {"snapshot": "ctx-9", "routes": ["local-a", "api-b"], "maxOutputTokens": 1200}
}
```

1. Resolve handles server-side, freeze snapshot and route manifests, validate eligibility and obtain any required approval. An expired grant blocks execution.
2. Under one transaction compare revision, check budget across all requested lanes, write receipt, reservations, attempts, audit sequence and outbox records. Same ID and body returns the prior receipt. Different body with the same ID is a conflict.
3. Dispatch after commit. Recheck revocation, source digest, destination, deadline and remaining reservation. A receipt means accepted locally. The provider may still reject the request.
4. Multiplex by run and attempt. Bound per-lane queues. Coalesce text for display, persist chunks before acknowledging durability, prioritize stop and approval paths. Drop obsolete paint events under pressure. Retain durable state changes. Slow readers reconnect with a cursor or receive a fresh projection.
5. Distinguish provider completion, committed result, verified outcome and reconciled billing. Persist uncertain outcomes explicitly. A reviewer cannot inspect an unfinished artifact as final. See [storage](15-data-model.md) and [execution](09-agent-orchestration.md).

## Modules and growth triggers

| Module | Owns | Keep out |
|---|---|---|
| Domain and scheduler | Run transitions, dependencies, deadlines, review rules | Provider transport, arbitrary scripts |
| Context and memory | Scope-filtered search, snapshot compilation and provenance | Secrets, automatic archival of all outputs |
| Model and agent ports | Capability probes, native streaming translation, session lifetimes | Routing authority or implicit fallback |
| Policy and tool broker | Grants, OS restrictions, approval and revocation | Model-supplied permissions |
| Storage and artifacts | Transactions, blob staging, migrations and retention | External network calls inside transactions |
| Observability | Local metrics, redacted export, cause IDs | Raw prompts or high-cardinality secrets in labels |
| Extension host | Version and grant negotiation with isolated processes | Dynamic libraries inside the engine |

Split services only when requirements change. A worker on another machine receives a signed immutable job, a minimum snapshot, expiring scoped authority and a fenced lease. It returns evidence by digest. A controller validates results and handles late duplicates. No shared SQLite volume. Reassess Temporal and PostgreSQL if concurrent controllers or long-lived distributed timers become essential. [Technology tradeoffs](07-technology-evaluation.md).

## Implementation precedent

[T3 Code's transaction and ordered effect design](https://github.com/pingdotgg/t3code/blob/main/docs/internals/01_architecture.md) separates command decisions from I/O and allows post-turn checkpoints to finish. Adopt those invariants with fewer local components. [Tokio process documentation](https://docs.rs/tokio/latest/tokio/process/) motivates explicit child shutdown. Both accessed 2026-12-16.

## Operating system experiments

Keep desktop, headless policy and worker protocols portable. Model job creation, delegated rights, stop acknowledgement and result settlement as typed operations. On the proposed [installable system](23-formation-os.md) the engine uses an OS supervisor. The [kernel prototype](24-custom-kernel.md) initially implements a compatible synthetic subset. A broker owns prices, credentials and remote effects on both paths. Avoid assuming the current engine, webview or provider binaries can run natively on the custom kernel.
