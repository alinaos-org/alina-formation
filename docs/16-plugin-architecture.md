# 16 · Extensions and the Alina ecosystem

**Recommendation.** Build private interfaces with two real implementations before publishing any SDK. Offer interoperability through established protocols before adding executable plugins. The installation of a skill, tool server or runtime is a trust decision independent of the model.

## Extension ladder

| Level | Examples | Execution contract |
|---|---|---|
| Data only | Role templates, themes using allowed tokens, prompts, workflows, AGENTS.md | Bounded schema or text. No code, grants, environment expansion or automatic activation. |
| Tool and context connectors | MCP resources and tools, issue trackers, read-only memory | Versioned handles, per-call authorization, bounded responses, trust labels. |
| External agents | ACP, Codex App Server, eventually A2A peers | Dedicated process or remote session. Advertise interrupt, recovery and visibility gaps. |
| Pure transforms | Format converter, validator, tokenizer | Consider WASI components with no ambient imports, metered CPU, memory limits and explicit byte inputs. |
| Native or network providers | Vendor helper requiring an SDK | Sandboxed executable behind a private request protocol. Credential injection by trusted broker to approved destinations. No native plugin loaded in the engine. |

See [protocol field notes](research/standards.md) for current revisions, activity and failure cases. A broadly capable SDK only gets the subset of grants required by a role. If a process cannot be confined, do not make it an unattended worker.

## Package and lifecycle

Manifest fields include publisher identity, ID, version, content digest, distribution source, license, minimum host version, protocol major and features, typed operations, requested capabilities, resource limits, egress targets, data classes, supported OSes and a dependency inventory. Reject ambiguous names, escaping archives, dangling dependencies and undeclared entry points. Disable project-local discovery until trust is established.

1. Resolve a pinned artifact, verify integrity and an approved identity, show a human-readable capability diff and get a scoped decision. Signing confirms origin. It cannot prove benign behavior.
2. Start with empty authority. Negotiate version and required features before sending project data. Supply short-lived opaque handles bound to action, identity and run. No access to the full credential store, inherited home or engine database.
3. Apply bounded frames, deadlines, flow control, audit events, crash limits and cancellation. Validate outputs. A plugin cannot set its own price ceiling, approve a run or render a trusted prompt.
4. On update, review added grants, preserve the previous verified artifact and require migration tests. Pin active runs. Revocation terminates new dispatch, invalidates handles and quarantines pending output. Allow removal without deleting unrelated evidence.

**Candidates.** Evaluate [Wasmtime's isolation model](https://docs.wasmtime.dev/security.html) for transforms and [Sigstore identity verification](https://docs.sigstore.dev/cosign/system_config/installation/) for distribution. Both accessed 2026-12-16. Require an offline verification or pre-approved digest path for disconnected profiles. Reassess supply-chain policy before publishing.

## Integration without dependency

* AlinaOS may supply declarative package, launcher and profile choices. Formation must launch independently with a local profile. An optional OpenClaw gateway adapter can present a bounded task and receive progress. No permanent delegation or shared credentials.
* Loom can receive user-selected run references. Shared memory may supply reviewed, scoped facts. Keep prod, merlin, studio and rescue separate. No work data in personal memory and no personal context in work. Never mirror transcripts automatically. An unavailable service cannot block local startup.
* Local and home-lab inference use the same declared route and retention contract as remote providers. SSH, cloud and distributed workers require authenticated job submission, signed manifests, leased authority, verified artifacts and cancellation reconciliation.
* Every extension that adds a project action declares its input, scoped result, failure and recovery without requiring its custom view. Use the host's [monitorless controls](adr/075-monitorless-computing.md). Never require the extension to receive raw sensor input or grant it authority to pair devices, capture the surroundings or speak trusted confirmations.
* An always-on service may own schedules only with an expiring mandate, time zone, missed-run and overlap rules, budget and kill switch. Mobile clients default to redacted read-only status and require fresh authentication for approvals. Voice can request status and draft changes. Speech alone grants no authority. External writes require an explicit scoped grant, either preauthorized under the active policy or approved on a trusted surface.

**Acceptance.** Remove every ecosystem connection and disable networking. A local project must still open, compare installed models, save decisions and export selected artifacts.
