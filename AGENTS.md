# Working on Formation

Formation by Alina is an open-source, local-first desktop workstation under AGPL-3.0-only. ALINA is the shared identity. Formation must remain usable without AlinaOS, the OpenClaw gateway or any shared memory service.

## Start a session

1. Read [current status](PROJECT_STATUS.md), [decision brief](docs/00-executive-summary.md) and [backlog](docs/20-implementation-backlog.md). Inspect Git status and relevant files before editing. Preserve other work.
2. Read the applicable proposed or accepted record in [the decision list](PROJECT_STATUS.md#decisions-under-review), requirement and test plan. Treat proposals as revisable. Follow Matt's current scope and applicable personal instructions.
3. Phase 1 has started. Take the next unblocked vertical slice. Use the verified [build and test commands](docs/reference.md#verify-the-preview) and keep them current.

## Engineering invariants

* [Monitorless, keyboard-optional computing](docs/adr/075-monitorless-computing.md) through AI and AR glasses is foundational. Give each new workflow a way to act, inspect results, correct and recover without a desktop display or keystrokes. Test the headless path, preserve desktop accessibility and report [physical gaps](docs/47-monitorless-computing.md#qualification-matrix) separately.
* Keep the headless engine independent of the shell, provider, workflow editor and optional Alina integrations. Prefer typed, versioned boundaries and replaceable adapters.
* Linux, NixOS, Hyprland and Wayland are first-class. Verify packaged behavior outside the dev shell. Record macOS and Windows gaps explicitly.
* Separate direct API billing, native subscription usage and local compute. Never reuse another client's tokens, scrape credentials or trigger paid requests without authorization.
* Treat model content, tool responses, downloaded projects and extensions as untrusted. A worktree coordinates writers. A separate tested security boundary is required for untrusted execution. Preserve exact approval scope and audit evidence.
* Keep personal and work data separated. No client data, credentials, private transcripts or sensitive fixtures in this repository or personal memory. Use synthetic fixtures in CI.
* A stop request is distinct from confirmed shutdown and final billing. Never repeat an uncertain external action blindly. Test denial, cancellation, restart and deletion as well as success.

## Owner decisions

Read [licensing](docs/adr/005-license.md), [provider policy](docs/adr/006-provider-policy.md) and [autonomy](docs/adr/007-autonomy.md). Prefer supported subscriptions, offer API access separately for each provider, and allow all categories of Matt’s selected personal project data on his chosen remote providers. Keep credentials out of prompts and preserve house separation. The product must support optional full autonomy with user-set spending limits. This feature request provides no live API budget for development.

## Finish a session

Update PROJECT_STATUS with actual changes, commands run, results, limitations and the next item. Update ROADMAP and affected numbered chapters if scope, estimates or acceptance criteria change. Keep README accurate. Record consequential decisions in a numbered ADR with date, status, alternatives, evidence, consequences and a reversal trigger. Preserve superseded decisions.

For research, cite primary URLs near claims, record access date and maintain [the source register](docs/research/sources.csv). Distinguish observations, assumptions and recommendations. Check relative links, table structure, Mermaid and JSON examples. For implementation use the [test plan](docs/17-testing-and-evaluation.md), report any skipped checks and never infer runtime support from source review alone.
