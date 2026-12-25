# Architectural choices

These diagrams are alternatives for evaluation. The first describes the intended direction. The [worker trace](01-formation.md) documents the narrower current implementation. The other two are proposals only. Read downward, with the final row returning results to the caller.

## A · The existing product boundary

![A. Formation contracts, policy, provider boundaries and return flow](formation.svg)

The UI depends on a local domain contract. That contract asks for a model result or delegates to a runtime. The chosen adapter owns protocol variation. Authority belongs to the local policy owner. Native sign-in, provider-specific history and service behavior stay behind the boundary. The design can remain useful offline. Existing P3–P5 work can add selected runtime operations without assuming ownership of every desktop installation.

The important distinction in an approval dialog is **what is being authorized**. Accepting a recommendation, sending it to another agent, checking out files, running a test, paying for a call and publishing a merge are separate actions. Preserve the underlying evidence and the native source reference. Mark unavailable history as missing. Never make access to an external chat a prerequisite to explaining a local decision.

## G · A limited interoperability investigation

![G. Private test driver, isolated ACP and native paths, human-reviewed report](probe.svg)

A disposable test would compare the existing Codex native dialect with Google's documented ACP surface. Both matter to the intended user, they exercise different protocols, and they have sharply different session boundaries. Start with offline transcripts made from synthetic events and the existing test kit. If AGY access is unavailable, substitute OpenCode against a controlled local endpoint and record that Google's entitlement and session behavior remain untested. Never convert an unsupported native operation to unannounced API usage.

The only candidate product behavior under G is an optional **return to the originating task** from a decision. Offer an authorized native link, supported resume or a previewed new task containing selected evidence. Show which will happen. Preserve the raw vendor ID locally, opaque to other providers. A fresh handoff has a new identity and no inherited tool or spending grant. No updater, persistent service, compatibility guarantee or shared transcript store is required. The investigation might conclude that a link alone is sufficient.

## F · A platform, if independently justified

![F. Policy broker, isolated local and remote agents, updater and receipts](platform.svg)

A single-user deployment could use a private OS socket with peer checks and one broker per security domain. A managed deployment would need authenticated devices, scoped event subscriptions, key rotation, redacted audit retention, revocation, compatibility negotiation and incident response. Consumers depend on a small versioned request and receipt contract. The service has no GPUI dependency. Adapters run outside the trusted broker and cannot write policy or approve their own requests. Installation management is a distinct privileged component. A compromised model response must never become an update instruction.

Under **E**, two separately released clients consume the same private contract. The controller would show operational attention, ownership and version health. Formation would show project evidence, work and decisions. If the second experience is only a filtered list, one optional view is cheaper. Under **B**, both concerns share a release train, but native workers would still need process isolation. Neither E nor B eliminates the difficult execution boundary.

### A minimal cross-runtime contract

| Phase | Common facts to retain | Native details that must survive |
|---|---|---|
| Discover and qualify | Verified executable or endpoint, version, owner, instance, account class, project and capabilities with evidence time | Feature flags, experimental opt-ins, supported auth and vendor limits. Unknown blocks higher privileges. |
| Create, adopt or hand off | Distinct intent, source lineage, destination, snapshot digest and writer lease | Runtime session, conversation, branch and turn IDs. Import, attach, resume and seed are separate operations. |
| Dispatch | Command ID, intended disclosure, policy version, maximum exposure, durable receipt state | Native acknowledgment, retry guarantees and accepted scope. A local receipt cannot prove remote execution. |
| Observe and steer | Sequenced events, gaps, provenance and explicit queue or steer intent | Tool call IDs, progress, reasoning controls, native summaries, diffs and job visibility. Preserve unknown fields as inert, size-limited data. |
| Grant or deny | Principal, exact action and resource, argument digest, expiry, revision, remaining authority | A protocol may ask for permission only sometimes. No callback means no assumed interception. Deny on scope mismatch or use native-only supervision. |
| End or reconcile | Store local process status, remote effects and financial settlement independently | Completion, refusal, timeout, disconnect, provider charge and native recovery metadata are different observations. |

A candidate state progression is **discovered → qualified → authorized → submitted → accepted → active ↔ waiting for input → terminal**. Any uncertain send, disconnect or ambiguous cancellation enters **unknown**. A cancel request records intent immediately. Poll or reconcile by ID before marking a remote outcome. Maintain a separate settlement state even after confirmed stop. Deduplicate locally, honor provider idempotency where available and never promise exactly-once external effects across a crash. No automatic resubmit from unknown. Record partial text as partial.

**Concurrency.** Snapshot immutable inputs, allocate one instance per account and policy context, run read-only reviewers independently, then join results with missing and conflicting evidence visible. Assign each writer a separate checkout and an isolated runtime. A worktree coordinates file changes but shares Git state and host privileges. Review patches against the same base, invalidate approvals after a rebase, run independent tests and serialize merge authority. Session ownership and permission to write a repository are different. A lease only prevents conflicts among cooperating actors. If an external editor can still write, use a private copy and treat the original as independently mutable.

**Across hosts.** Send the minimum signed task with expiry, target, workspace digest, allowed outputs, budget and monotonically increasing ownership generation. A trusted receiver must reject stale generations before effects. Block new irreversible work when renewal cannot be proven. After a network split, reconcile durable receipts and output hashes before reassigning. A noncooperating external service may continue. Keep its results quarantined until reviewed. Background jobs need explicit handles. A quiet foreground turn proves little.

## What to standardize

| Surface | Use | Boundary |
|---|---|---|
| [ACP negotiation](https://agentclientprotocol.com/protocol/initialization), [setup](https://agentclientprotocol.com/protocol/session-setup), [turns](https://agentclientprotocol.com/protocol/prompt-turn) and [protocol overview](https://agentclientprotocol.com/protocol/overview) | Preferred editor-to-agent contract where supported. Negotiate exact versions, optional history, session controls, config choices, tool updates and cancellation. | Permission callbacks can be optional. Load may replay history. Resume may omit it. The [registry](https://github.com/agentclientprotocol/registry) can seed discovery. It cannot demonstrate policy enforcement or commercial rights. |
| [MCP](https://modelcontextprotocol.io/specification/2026-07-28) | Expose narrowly scoped tools, resources and prompts to an agent. A provider can deliberately publish management tools, as Conductor does. | Does not grant control over the host that consumes tools. An untrusted MCP server must not become a policy owner. |
| [A2A](https://a2a-protocol.org/latest/specification/) | Candidate for remote services publishing capabilities and task lifecycles, streaming and artifacts. | An agent card and task ID do not confer OS access, model entitlement or universal cancellation. Add only with a real peer. |
| [JSON-RPC 2.0](https://www.jsonrpc.org/specification) | Correlate bidirectional requests and errors. | Notifications lack request IDs. There is no built-in lifecycle, replay, permission or cost guarantee. [Codex](https://developers.openai.com/codex/app-server) omits the usual version field. Keep a distinct codec. |
| [IDE sessions](https://code.visualstudio.com/docs/agents/concepts/sessions) and [extension API](https://code.visualstudio.com/api/extension-guides/chat) | Prefer documented host commands, tools, contextual selection and returning to the editor. | VS Code already marks Chat Participants deprecated for the Copilot harness. Never make private extension storage a core dependency. |
| [Desktop activation](https://specifications.freedesktop.org/desktop-entry-spec/latest/dbus.html) and [XDG RemoteDesktop](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.RemoteDesktop.html) | Launch, focus or hand control to a consenting user where supported. Use an approved portal for human input sharing. | Wayland compositor support varies. Pixels cannot reliably bind an approval to the expected task. Exclude synthetic clicks, UI scraping and private credential or session injection from unattended control. |

**Protocol strategy.** ACP plus a small number of justified native adapters can reduce integration count considerably. Keep separate typed operations for first-party features whose semantics would be lost. Expose capability-specific controls only after negotiation. A generic extension payload is useful for evidence, dangerous as an execution instruction. Keep official clients available for everything else.

## Boundaries in the wider Alina system

Local context checked outside this repository includes the AlinaOS documents *Alina north star* sections 4–6, *The agent-addressable desktop* sections 1 and 9 and *Loom super-harness* section 7.2, plus the sibling Loom README sections **Takeover** and **Data classes**, and `src/handoff.rs`. These are corroborating design and source evidence. They are not runtime checks or dependencies of Formation.

| Owner | Useful responsibility | Avoid duplicating |
|---|---|---|
| Formation | Approved project evidence, comparative evaluation, decisions and explicit delegation | A machine-wide index of private transcripts |
| Loom, when available | Cross-harness references, presence, driver claims and compact handoffs | Competing global session ownership systems. The older design describes earlier phases, while the sibling implementation contains later handoff logic. Its own docs say classification is configurable. Require a verified boundary before exchange. |
| Shared memory | Approved durable facts, revisions, provenance and withdrawal | Treating every conversation as permanent knowledge or a source of authority |
| Alina Intelligent Desktop and Agent KVM | Proposed operator surface for attention, focus and human intervention across machines | Granting control merely because a window is focused. The KVM role here is an interpretation of the brief. A definitive earlier KVM specification was not located. |
| AlinaOS | Optional process supervision, device identities, isolation, profiles, desktop broker and controlled deployment | Requiring a particular OS, gateway or custom kernel for core use |
| OpenClaw gateway and persistent agents | Optional caller or executor of a scoped job, wakeups and notifications | Two schedulers independently retrying one job, or passing chat-derived authority to a machine |

The sibling Loom handoff code can seed a new session via native calls or by writing client-specific files. That demonstrates a useful continuity experience and the fragility of private formats. Prefer supported creation or an explicit handoff packet for a distributable product. A Loom claim is coordination evidence. It cannot revoke an independent agent's provider access. Keep personal and work domains separate and fail closed when a source classification, recipient or revocation status is unknown. Without Loom, local project records and manual handoffs must still work.

**Reversible choices** include a read-only route report, an optional native link, an internal adapter, synthetic fixtures and a limited protocol trial. **Costly commitments** include a public SDK with backward compatibility, a central transcript schema, shared credentials, mandatory daemon, always-on remote service, preinstalled proprietary runtimes, another brand and accepting responsibility for automatic upgrades. Freeze a public contract only after two independent consumers have contradicted or confirmed the same assumptions.
