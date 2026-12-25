# 21 · Risks and open questions

**Planning assessment, 2026-12-16.** Severity reflects potential harm. Likelihood is a qualitative engineering prior. Review on each phase exit and after any incident.

| Risk | Severity / likelihood | Early warning | Mitigation and owner role |
|---|---|---|---|
| Unintended remote disclosure or cross-house retrieval | Critical / medium | A local request reaches an unexpected processor | Security owner blocks route, revokes grants, instruments client and daemon, reviews caches |
| Host access via agent, tool or project | Critical / high once execution enabled | A denied operation still succeeds out of band | Runtime owner requires OS containment probes and isolated execution. Disable unsupported configurations. |
| Duplicate side effects or hidden charges | Critical / medium | Receipt exists without settlement, or retries multiply charges | Engine owner retains holds, reconciles external IDs and blocks uncertain retries |
| Data loss or impossible deletion | High / medium | Corrupt reference, WAL growth, restored deleted source | Storage owner tests migrations, consistent backups, deletion tombstones and expiry |
| Poor Linux input or rendering | High / medium | Lost focus, blank view, scaling or IME failures | Desktop owner runs early shell comparison with real monitors and records fallback |
| Provider terms, versions and pricing drift | High / high | Retired alias, changed account or stale tariff | Integration owner expires metadata, pins protocol and requalifies per route |
| False confidence in answers | High / high | Same-family judges prefer flawed outputs or omit dissent | Evaluation owner uses held-out tests, order reversal, independent human review and abstention |
| Concurrent work breaks integration | High / high | Clean patches fail together or target moved | Workspace owner serializes merge, revalidates base, retains dirty work and reruns combined tests |
| Local hardware contention | Medium / high | Two models repeatedly load or exhaust memory | Desktop owner queues lanes, shows load time separately and offers smaller installed models |
| Scope consumes the product | High / high | IDE or plugin work starts before evidence of repeat use | Product owner gates expansion on pilot outcomes and tests extension path first |
| Dependency licensing or supply chain | High / medium | Unreviewed runtime, changed license, unexplained binary | Release owner pins dependencies, inventory and identity, verifies updates and can roll back |
| Profile and scheduling complexity | High / medium | A stale remote worker continues after revocation | Operations owner uses expiring authority, task fencing, stop acknowledgements and reconciliation |

## Decisions only Matt can make

Matt has chosen [open source with strong copyleft](adr/005-license.md), [subscription-first access and remote processing of all selected personal project data](adr/006-provider-policy.md), [optional full autonomy including spending](adr/007-autonomy.md) and [monitorless, keyboard-optional operation](adr/075-monitorless-computing.md). The remaining choices are operating settings. They do not block the local foundation.

| When needed | Operator setting | Until configured |
|---|---|---|
| Before paid use | Select the account, currency, limits and permitted API fallback or overages. | No metered spend. No assumed credits. |
| When enabling autonomy | Choose the goal, resources, allowed actions, schedule and budget. Full autonomy can include external writes and paid calls without per-step prompts. | Supervised operation with no standing grants. |
| Before physical installation | Select a supported machine, recovery plan and exact target disk. | Architecture exploration and disposable virtual disks only. |

## Questions engineering should answer

* Which [glasses and host combinations](47-monitorless-computing.md#qualification-matrix) permit setup, private playback, correction, an independent stop and recovery without another screen? Test each combination and mark mandatory phone or desktop steps as gaps.
* Would a newer T3 release support group reservations and withdrawal across all paths? The [v0.1.17 trial](adr/025-t3-extension.md) keeps these responsibilities in Formation.
* Does [GPUI](adr/010-native-desktop.md) pass the physical display, accessibility, portal and input tests? Retain Electron and Tauri as comparisons.
* Which provider exposes adequate usage, cancellation, context and approved authentication? Qualify individual routes and account types.
* Can an existing workflow library recover after partial parallel completion without leaking prompts or repeating effects? Run the P4 comparison.
* What is the lowest-cost policy that meets quality gates? Run the matched-budget experiment. Which retrieval system survives revoked access? Start with pinned context and lexical search.
* Do additional markets warrant hosted services, encryption beyond the OS, multi-user administration or Windows and macOS release parity? Gather real evidence before estimating a service business.

Aider maintenance, the intended AgentFlow namesake, account-specific benefits, actual package compatibility and issue prevalence remain uncertain. These uncertainties are recorded in the [source guide](22-research-references.md).

## OS research risks

[The distribution](23-formation-os.md) adds risk of disk loss, boot failures, incompatible state after rollback and hardware support obligations. [An original kernel](24-custom-kernel.md) adds driver ownership, isolation assurance and application compatibility. Use disposable VMs first. A successful guest test cannot establish readiness for real hardware or active accounts. No host system change is part of this study.
