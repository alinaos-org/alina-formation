# What automatic compatibility can promise

**Detection and containment are feasible. Guaranteed adaptation is not.** A release can break the protocol, silently change a default tool policy, remove a model or change plan eligibility with the client binary untouched. Treat compatibility as dated evidence for individual operations. An unknown capability should remain unavailable without taking down unrelated routes.

## The update boundary

| Installation class | Permissible operating model for evaluation | Recovery limit |
|---|---|---|
| User or OS managed | Read trusted version metadata with permission, report differences, guide user to the vendor updater, requalify on change. Do not replace binaries or change settings. | Fall back to manual native use or disable only the affected feature. A user may have no downgrade path. |
| Explicitly managed and licensed | Retain verified, immutable generations, isolated state and a tested switch for **new** sessions. Publish one owner for the installation. | Revert the generation pointer only if the old release remains allowed and can read its own state. |
| Vendor-hosted | Track API version, region, account features, usage policy and release notices. Observe authorized canaries. | Select another supported endpoint only with new authority. Otherwise stop sending. No local operation rolls back the vendor. |

### Candidate process and controls

1. **Watch.** Ingest [release metadata](https://docs.github.com/en/rest/releases/releases), vendor changelogs, package manifests and [registry](https://github.com/agentclientprotocol/registry) revisions. Compare [Codex releases](https://github.com/openai/codex/releases) and [Antigravity changes](https://antigravity.google/docs/changelog/) with actual negotiated capabilities. Track changed model catalogs independently. Treat release notes as untrusted data. Detection can be automated, completeness cannot.
2. **Verify.** Check publisher, digest, architecture, signatures or attestations where available, licensing and minimum allowed security version. Separate trusted metadata and artifact roles using principles from [TUF](https://theupdateframework.io/docs/metadata/) and its [rollback and freeze analysis](https://theupdateframework.io/docs/security/). Reject unverifiable automatic promotion. Pin dependencies without confusing a pinned hash with proof of publisher identity.
3. **Stage.** For permitted managed installs use a distinct closure with [locked inputs](https://nix.dev/manual/nix/2.31/command-ref/new-cli/nix3-flake-lock) and retained [profile generations](https://nix.dev/manual/nix/2.31/command-ref/new-cli/nix3-profile-rollback). Keep explicit garbage collection roots. Test outside the development shell. Nix can reproduce selected inputs. Hosted behavior remains outside its control. Check vendor glibc expectations, dynamic loading, sandbox helpers, native sign-in and Wayland integration on the target system. Do not assume Linux qualification covers macOS keychains, Windows process trees or WSL.
4. **Isolate.** Use a disposable home, empty credentials, synthetic repository, bounded CPU, memory and time, read-only fixtures and denied network by default. [Rootless containers](https://docs.docker.com/engine/security/rootless/) and [seccomp](https://docs.docker.com/engine/security/seccomp) reduce access. Shared kernels and bind mounts still matter. Prefer a verified VM boundary for untrusted code. [Docker's sandbox documentation](https://docs.docker.com/ai/sandboxes/) illustrates both microVMs and the exposure of a shared project directory. Test for forbidden writes, network egress and leaked credentials. No host management socket or signing keys.
5. **Compare.** Run the same deterministic tests against old and candidate combinations. Reuse the [ACP test kit](https://github.com/agentclientprotocol/acp-tck/blob/main/README.md) where applicable. Diff schemas, event order, auth path, inherited settings, tool controls, cancellation, rejection, resource use, resume and recovery. Distinguish passed, failed, inapplicable and unexercised. Support recorded offline scenarios and separately approved live tests. A good answer is a poor compatibility oracle.
6. **Decide.** Evaluate each operation against its required evidence. Unknown approval behavior disables actions. A lost optional display field may allow read-only use. Never enable newly advertised tools automatically. Show what changed, evidence date, failing fixture, severity, manual fallback and reviewer. Require a new disclosure for changed data flow.
7. **Promote or quarantine.** A separate trusted release owner signs a qualified combination. Route new sessions to a small canary group. Keep active workers bound to their exact adapter, runtime and profile generation. Drain existing work without silently migrating. A forced security revocation overrides pinning. Notify the operator, contain, reconcile and record uncertainty.
8. **Recover and expire.** Roll back new assignments if allowed. Preserve old profile snapshots separately from new writes. Never replay an uncertain remote action or overwrite a native session during rollback. If state migrated irreversibly, isolate and export permitted evidence, then use a reviewed forward fix. Expire evidence after binary, service, policy, auth, OS or model changes and on a time limit appropriate to the risk.

**Illustrative test ledger** below uses invented outcomes to show decision granularity. It is not a record of vendor test results.

| Runtime tuple | Capability | Observed scenario | Result | Allowed next action |
|---|---|---|---|---|
| A / stable / Linux / synthetic | Read saved session | Replay contains all selected message IDs | Pass | Read synthetic records only |
| A / candidate / same fixture | Reject tool | Side effect after denial | Fail | Quarantine all execution paths |
| B / candidate / isolated profile | Cancel | Process exits, remote state unavailable | Unknown | Preserve receipt and reconcile |
| B / stable / local-only | Hosted usage | No hosted path exists | Inapplicable | No hosted authority |

Store the record with exact digests, protocol, OS image, adapter revision, policy version, test case IDs, expected results, timestamps, redacted observations, expiry, reviewer and revocation state. Never publish account identities, raw work logs or authentication material. For scale, 10 runtimes × 3 OS families × 2 versions × 2 account classes × 8 behaviors gives **960 possible checks** for one sweep before model variants. Start with supported tuples only. Use risk-weighted sampling for display changes and exhaustive denial tests on supported combinations. Do not run 960 paid prompts.

## AI-assisted maintenance

A plausible Claude Code change might add a new permission event or change its default. The following is a hypothetical diagnostic exercise.

| Step | Who acts | Evidence required before proceeding |
|---|---|---|
| Detect and reproduce | Release watcher and independent runner | Signed candidate identity where available, frozen failing test, old build passing or failure recorded as pre-existing |
| Investigate | A separately authorized Codex task reads a limited documentation excerpt and synthetic trace | Reproduction and explanation mapped to the affected capability, including the possibility of a service or policy change that code cannot fix |
| Propose | Isolated writer prepares a minimal adapter diff | No modification of policy, signing, deployment, credentials, baseline fixtures or acceptance criteria. No changes outside the permitted paths. |
| Challenge | Independent Antigravity task, if permitted, first predicts correct behavior from the spec, then reviews the diff | Separate context, counterexample, uncertainty and dissent retained. Two roles can still share the same mistaken premise. |
| Verify | Trusted runner outside both agents | Frozen adversarial cases, differential tests, denied permissions, interruption, malformed events, downgraded auth, compatibility with prior version, installation and recovery checks |
| Decide and release | Distinct human release owner initially | Exact artifact and dependency digest, evidence, migration and rollback plan. Require separate security review for auth, spend, permissions, updates or state changes. |
| Observe | Independent monitor | Canary errors and unauthorized effects trigger quarantine. Reconcile uncertain jobs before restoration. |

The watch and offline test stages are good automation candidates immediately **if this direction is later authorized**. Suggestions and reviews require their own data and budget policy. A document can contain prompt injection, a candidate binary can attack its runner and an adapter under repair may be the only route to its proposed reviewer. Maintain an independent runner, known-good binaries and a manual path. Freeze expected outcomes before either model sees the task. An agent may neither relax a failed assertion nor sign its own fix. Require explicit approval for any increased authority. Even optional future autonomy should keep release signing and policy modification separate.

**Long-term test.** Compare human-only and assisted maintenance on held-out breakages. Measure diagnosis time, reviewer time, false green results, rejected changes, regression rate, recovery time, additional consumption and escaped incidents. Count maintaining the evaluation corpus itself. Generalize only if the same runner and evidence format work across at least two independent protocol families and a second consumer, with measurable net effort saved. Protocol conformance is reusable. Account law, usage semantics, workspace authority and UI integration remain product-specific.
