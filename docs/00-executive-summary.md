# 00 · Formation by Alina

**Foundational requirement · 2026-12-24.** [Direct the whole project through AI or AR glasses](47-monitorless-computing.md) without a monitor or required keyboard. Keep controls and recovery independent of windows and input devices. [ADR 075](adr/075-monitorless-computing.md) updates the desktop emphasis in the original brief. The [Linux project controls](48-project-controls.md) support project and goal changes, scoped stops and optional voice input. The headless hosts support two forms of private presentation. Real devices, wearer authentication and spoken output still need qualification.

**Direction since the initial brief · 2026-12-23.** Keep a project working toward measurable outcomes across tool changes. Start with the [project workflow](45-persistent-projects.md), [Rattle evidence](46-rattle.md) and [autonomous project decision](adr/074-autonomous-projects.md). The initial decision question below is now one activity within a project.

[Phase 1 preview](25-desktop-preview.md) · [Current status](../PROJECT_STATUS.md). [Rust and GPUI](adr/010-native-desktop.md) supersede the provisional desktop choice. The original decision brief follows.

*Multiple models. One mission.*

**Phase 0 decision brief · 2026-12-16 · research and design only**

## Recommendation

Build the smallest useful loop around a decision. Select the evidence once, ask two models independently, compare the answers, preserve disagreement and save a conclusion that a new agent can verify. Default to one model. Keep the second call optional and visibly priced.

A practical first question is “After a crash, which paid requests are safe to retry?” Formation should preserve the exact source revisions, show what went to each model, retain conflicting answers and reopen the accepted rationale tomorrow. That workflow is useful before Formation can execute a single shell command.

## What changed the plan

1. **The competition is further along than a feature checklist suggests.** [T3 Code](https://github.com/pingdotgg/t3code) already supports multiple agents, Linux, worktrees, remote clients and [bounded handoffs](https://github.com/pingdotgg/t3code/blob/main/docs/user/portable-handoffs.md). [Antigravity](https://antigravity.google/docs/swarm/) coordinates workers. [Conductor](https://www.conductor.build/) provides cloud isolation. [AgentFlow](https://github.com/v1xerunt/AgentFlow) already offers visual multi-agent review. Benchmark a T3 extension first.
2. **The strongest everyday substitutes are integrated suites.** [ChatGPT desktop](https://learn.chatgpt.com/docs/app) and [Claude Cowork](https://support.claude.com/en/articles/15520349-use-claude-cowork-on-web-desktop-and-mobile) combine project work and agent access. [Open WebUI, LibreChat and TypingMind](research/inference.md) cover substantial comparison and routing needs. [Competitive research](02-competitive-research.md) separates active projects from renames and sunsets.
3. **Coordination is a cost decision.** A [six-benchmark study](https://arxiv.org/abs/2512.08296v3) reports large gains and losses depending on the task. [Coding-team experiments](https://arxiv.org/abs/2610.17471) suggest spending extra compute on planning can be better than parallelizing every step. Compare with strong solo and independent sampling controls before promoting a team.
4. **Model access and account access differ.** An installed agent may use an official subscription flow. Direct API traffic has separate credentials and metering, even where [OpenAI](https://help.openai.com/en/articles/20001626-api-credits-benefit-for-eligible-chatgpt-subscriptions) or [Anthropic](https://platform.claude.com/docs/en/about-claude/api-credits-for-subscribers) offer eligible account credits. [Ollama](https://docs.ollama.com/faq) can use cloud features. Verify the daemon and network policy before claiming offline operation.

All external links accessed 2026-12-16. [Sources, methods and limits](22-research-references.md).

## Differentiation to prove

Can a user reconstruct what each model received, identify missing evidence, tell who authorized an action, see what it may cost and safely resume after interruption? Preserve source revisions, rejected alternatives, disclosure approvals and unsettled charges in one project. Test that against an existing workstation on ten personal design reviews. The finding would justify a standalone product. It remains a [hypothesis](04-market-opportunities.md).

## Architecture and experience

**Proposed stack.** A Rust headless engine with typed adapters, private IPC and a local SQLite journal. Strict TypeScript and React in a provisional Tauri 2 shell. Rust fits process supervision and a shared CLI. SQLite avoids running a service. React provides mature editor and graph components. Choose the shell only after testing Tauri against Electron on physical NixOS, Hyprland and mixed-scale 4K displays. See [technology evaluation](07-technology-evaluation.md) and [system diagram](08-system-architecture.md).

**Experience.** A quiet project sidebar, centered composer, two resizable response panes, collapsible context inspector and editable decision with linked excerpts. Keyboard-first navigation, explicit payer and destination, independent stop controls and an always-visible global stop. Later, attach a review workspace and a graph editor to the same runs. [Wireframe](14-user-experience.md).

## Delivery sequence

The [MVP](19-mvp-specification.md) combines local Ollama, a proposed Codex subscription integration, optional OpenAI Responses API, independent comparison and cited export. Proposed effort after planning is **4–6 engineer-weeks to local Single and 8–13 total to the comparison MVP**, assuming one experienced engineer. No live account or performance claims.

| Phase | Outcome |
|---|---|
| 0 | Research, decision records and validation plan |
| 1 | Packaged Linux desktop, headless engine, local chat, journal, safety and accounting |
| 2 | Independent comparisons and exportable decisions |
| 3 | Structured Relay, reusable roles and more adapters |
| 4 | Durable headless graphs, review and optional Council |
| 5 | Isolated coding workspaces and managed agents |
| 6 | Visual designer and multi-window inspection |
| 7 | Evaluated semantic retrieval and knowledge lifecycle |
| 8 | Optional full autonomy with user-set spending limits, remote workers and scheduling |
| 9 | Extension SDK and optional Alina integrations |

The [full roadmap](18-development-roadmap.md) includes dependencies, effort, risks, tests and exit criteria. [B01](20-implementation-backlog.md) is the next implementation item.

## Formation OS

Explore a [bootable distribution](23-formation-os.md) with Formation as the desktop, and a separate [original Rust kernel](24-custom-kernel.md) with revocable job groups. Use a Linux implementation as the control. These are independent studies outside the desktop MVP estimate. No OS base has been selected.

## Risks and owner decisions

The largest risks are unintended disclosure, ambiguous paid retries, overprivileged workers, false agreement between models, Linux rendering issues and duplicating a product that already suffices. A worktree coordinates changes. An independently tested sandbox must contain execution.

Matt chose open source with strong copyleft. Formation uses [AGPL-3.0-only](adr/005-license.md). Prefer his existing subscriptions wherever officially supported, offer API billing separately for each provider and allow all categories of his selected personal project data to go to those providers. [Full autonomy](adr/007-autonomy.md) includes optional unattended spending with configurable limits. No live spending amount has been authorized. [Decision timing and risk register](21-risks-and-open-questions.md).
