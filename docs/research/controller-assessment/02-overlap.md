# How much overlaps

**Two jobs intersect at delegation.** Formation asks which result deserves acceptance and what evidence supports it. A controller asks which agent owns this task, what it can do, and whether it is still running. A fleet manager also asks which builds can safely operate tomorrow. Each question has a different failure mode and buyer.

## Reading the inventory

One primary label per narrow outcome. **V** implemented and verified in a recorded, bounded trial, **U** implemented but unverified for this exact case, **P** partially implemented, **L** planned in requirements, **S** architecturally supported by a design seam only, **M** missing, **X** architecturally conflicting with current assumptions, **R** technically restricted to cooperative products, **I** currently infeasible as a universal guarantee. X, R and I take priority where the qualifier is decisive. An unverified edge of an implemented branch is deliberately narrower than claiming an entire adapter untested.

Evidence shorthand links to [trace and tests](01-formation.md), [live routes](../../../local/src/live.rs), [imports](../../../local/src/subscriptions.rs), [Claude](../../../local/src/claude.rs), [protocol](../../../local/protocol.rs), [store](../../../local/src/store.rs), [panel](../../../local/src/blind.rs), [functional requirements F01–22](../../05-functional-requirements.md), [runtime design](../../10-model-provider-integrations.md) and [current vendor limits](03-interfaces.md).

| ID | Desired outcome | State | Evidence or missing condition |
|---|---|---|---|
| 01 | Discover installed environments | P | Named profile and executable checks in live, no OS inventory or trusted discovery of arbitrary installations. |
| 02 | Launch a fresh restricted native text agent | V | Live 352, 510, 655 and Dec 18 packaged trial. |
| 03 | Launch and own the lifecycle of a native desktop window | R | No common process, document or tab ownership interface. Focus and deep links have narrower meanings. |
| 04 | Check selected native sign-in and allowance | V | Live 881, Claude 28, Codex account checks, prior operator usage checks. Limited to those routes. |
| 05 | Import selected finished answers | V | Imports 70–130, Claude 95 onward, ADRs 013, 015 and 016. |
| 06 | Resume supported native conversations | S | Runtime contract anticipates provider IDs. Ephemeral live runs cannot be assumed resumable. |
| 07 | Attach to any existing authenticated desktop chat and steer it | I | Some clients expose their own background sessions. No shared entitlement, writer or attach contract across all ten. |
| 08 | Prompt, receive incremental text, store result | V | Worker events, live and check_live.py. |
| 09 | See live tool traces, diffs and pending actions | P | Stream progress and answers exist. Text adapters deliberately suppress tools. |
| 10 | Interrupt a lane and explicitly retry it | V | ADRs 018–019. Local stop, no blind resubmission. |
| 11 | Prove immediate remote shutdown and final charges for every lane | I | Neither process exit nor an allowance snapshot is a final provider receipt. |
| 12 | Detect a newly lost allowance during every native run | R | Preflight exists. Account and overage signals differ, can be stale and need operator checks. |
| 13 | Mediate native file and shell approvals | L | F15–17. Current decision approval authorizes no tool action. |
| 14 | Use built-in tools and preserve vendor modes | S | Separate runtime adapter envisaged. Requires per-mode grants, extension data and fallback to native UI. |
| 15 | List all eligible models dynamically | P | F02, local model verification and protocol Gemini allowlist. Defaults and catalogs do not establish per-account access. |
| 16 | Metered API dispatch as an independent route | L | F07 and ADR 006. Budget fixtures do not make an API call. |
| 17 | Use ordinary app sign-in as a general inference credential | X | Conflicts with ADR 006, profile isolation and vendor terms. Exclude. |
| 18 | Ask multiple environments the same text | V | Live 30–105 saves an identical question, alongside mandatory local comparison. Hidden context varies. |
| 19 | Compare results and preserve a decision after restart | V | Decisions, attempts, consensus, selection and export tests. |
| 20 | Assign independent reviews and combine with dissent | V | Panel 257 onward and Dec 18 live desktop review. |
| 21 | Answer a clarification and obtain a fresh proposal | V | Panel 107–256. Synthetic UI and Claude headless trials only. |
| 22 | Run the same follow-up path with live Google as combiner | U | Generic combiner dispatch exists. Dec 19 only exercised live Claude for replies. |
| 23 | Delegate arbitrary specialist responsibilities | P | Reviewer and combiner are fixed roles. F10–12 generalize. |
| 24 | Pass editable task packets between agents | P | Curated synthesis and follow-up packets exist. No general routing and revocation chain. |
| 25 | Run reusable parallel and sequential graphs | P | Fan-out and ordered assessment implemented. F13 general scheduler, joins and recovery remain. |
| 26 | Retain scoped project intelligence | P | Local projects, branches, search and decisions. F09 and F19 add expiry and derived knowledge. |
| 27 | Run multiple independent copies of the same runtime concurrently | X | Named profiles, per-origin booleans, bounded lane identities and operation lock. Requires instance IDs and isolation. |
| 28 | Coordinate simultaneous code writers and merge patches | L | F15–16. A conversation branch is distinct from a checkout and a security boundary. |
| 29 | Hold many durable live sessions through UI exits | X | Per-operation child, store lock and restart interruption. Would require different supervision and receipts. |
| 30 | Delegate across machines | L | F21. Remote inference today does not create an independently managed worker. |
| 31 | Enforce unattended authority and hard external caps | P | F05, F20 and budget reservation tests. No end-to-end native external cost ceiling. |
| 32 | Share continuity with optional Alina services | L | F22. Sibling Loom work cannot be counted as Formation delivery. |
| 33 | Monitor releases and compare installed versions | M | Build pins and research links exist, no release watcher for user runtimes. |
| 34 | Negotiate new protocol capabilities | S | Adapter boundary can expose feature flags. Specific live parsers expect known shapes. |
| 35 | Install and update managed agent binaries | M | Packaging Formation and launching a user install do not implement agent lifecycle management. |
| 36 | Automatically change user-owned installations during work | X | Incompatible with user ownership, evidence and reproducible session scope. |
| 37 | Detect breaking changes against isolated candidates | P | Synthetic client and packaged failure fixtures provide starting tests. No old/new vendor qualification pipeline. |
| 38 | Maintain a versioned, executable compatibility matrix | M | Research tables and manually recorded trials lack automatic expiry and runtime gating. |
| 39 | Preserve known-good managed agents and roll back safely | M | Project dependency pins do not restore profiles, remote state or vendor access. |
| 40 | Drain sessions across updates | M | No per-session generation ownership or durable draining supervisor. |
| 41 | Identify useful new capabilities and propose exposure | M | No schema-to-UI review process. |
| 42 | Have agents diagnose, patch and independently review adapters | M | Text review exists, no isolated code repair or promotion path. |
| 43 | Guarantee automatic compatibility with every future release | I | Unannounced server behavior, revoked entitlements, changed terms and one-way migrations remain outside client control. |

**Tally.** Of 43 outcomes, 9 have bounded verification and 1 additional path is present without that live verification. 9 are partial, 5 explicitly planned and 3 supported in design only. 7 are missing, 4 conflict with current assumptions, 2 are restricted and 3 are infeasible as stated. These counts measure coverage. They cannot estimate the percentage of code complete. Narrow tested actions get one vote just as an entire distributed system does. In particular, rows 33–43 contain no verified update outcome.

## Direct answers to the overlap questions

| Question | Assessment |
|---|---|
| 1–3. Already building it, by design, at what level? | Yes for a subset. Both model and runtime integration are explicit. The live feature mostly consumes model-like text produced by native runtimes. Product-wide control of desktop applications is outside that contract. |
| 4–5. Built versus planned? | See the tally. Count L separately from S and P. Managed coding agents are explicit. A universal updater and self-maintaining adapters have no equivalent commitment. |
| 6. Substantial changes? | Durable ownership independent of a foreground operation, command deduplication, true tool mediation, isolated execution, versioned installation state and distributed authority. |
| 7–8. Strengthen or dilute? | Keeping evidence connected to the originating task improves follow-through. A second home screen for installations, agent fleets and release incidents would make simple work harder and consume reliability effort. |
| 9–10. Same problem and user? | Partial intersection for engineers who compare before delegating. A researcher can need evidence without any terminal. An operations lead may want health and version policy without comparing answers. |
| 11. Independent success? | Formation can deliver decisions with one local model. A controller could sell reliable cross-host supervision with no synthesis. Neither proposition has demonstrated paid demand here. |
| 12. Reasons to separate? | Separate privileges, lifecycle and licensing reviews are justified. Separate brands, release trains or legal entities would need evidence of distinct buyers, deployment boundaries or incompatible distribution terms. |
