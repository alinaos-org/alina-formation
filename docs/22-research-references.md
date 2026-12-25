# 22 · Research references and verification method

**The original survey dates to 2026-12-16.** See individual records for subsequent checks, including the [T3 extension evaluation](adr/025-t3-extension.md) on 2026-12-21. The [source register](research/sources.csv) lists distinct URLs, access dates and the Markdown files citing them. Inline citations and linked research notes supply the claim context. Observed version, release or commit dates in the reports are separate from access dates. Pages, plans, default branches and redirects can change.

## Evidence map

| Question | Where the evidence lives | Selected primary sources |
|---|---|---|
| How can an app describe UI independently of the shell? | [Desktop experiments](25-desktop-preview.md) | [A2UI catalogs](https://a2ui.org/concepts/catalogs/), [GPUI](https://github.com/zed-industries/gpui) |
| What can an existing workstation already do? | [Desktop and CLI dossiers](research/workstations.md) | [T3 internals](https://github.com/pingdotgg/t3code/blob/main/docs/internals/01_architecture.md), [Antigravity swarm](https://antigravity.google/docs/swarm/), [ChatGPT Linux](https://learn.chatgpt.com/docs/linux/linux-app), [Claude Cowork](https://support.claude.com/en/articles/15520349-use-claude-cowork-on-web-desktop-and-mobile) |
| What can be delegated or reused? | [Pinned orchestration snapshots](research/orchestration.md) | [LangGraph](https://github.com/langchain-ai/langgraph), [Microsoft Agent Framework](https://github.com/microsoft/agent-framework), [OpenHands](https://github.com/OpenHands/OpenHands), [Invoker](https://github.com/Neko-Catpital-Labs/Invoker) |
| What runs locally and who pays? | [Inference](research/inference.md) and [account and API contracts](10-model-provider-integrations.md) | [Ollama FAQ](https://docs.ollama.com/faq), [Codex login](https://learn.chatgpt.com/docs/auth), [Claude Code terms](https://code.claude.com/docs/en/legal-and-compliance), [OpenRouter routing](https://openrouter.ai/docs/guides/routing/provider-selection) |
| What changed in interoperability? | [Standards comparison](research/standards.md) | [MCP July revision](https://blog.modelcontextprotocol.io/posts/2026-07-28/), [ACP releases](https://github.com/agentclientprotocol/agent-client-protocol/releases), [A2A specification](https://a2a-protocol.org/latest/specification/), [Skills](https://agentskills.io/specification), [AGENTS.md](https://agents.md/) |
| Does adding agents improve outcomes? | [Council research](research/orchestration.md#council-design-and-evidence) and [experiment design](17-testing-and-evaluation.md) | [Scaling study](https://arxiv.org/abs/2512.08296v3), [coding teams](https://arxiv.org/abs/2610.17471), [debate controls](https://arxiv.org/abs/2609.35875), [judge bias](https://arxiv.org/abs/2406.07791) |
| What are the architecture constraints? | [Technology](07-technology-evaluation.md), [storage](15-data-model.md), [workflows](12-workflow-engine.md) | [Tauri capabilities](https://v2.tauri.app/security/capabilities/), [Electron security](https://www.electronjs.org/docs/latest/tutorial/security/), [SQLite WAL](https://www.sqlite.org/wal.html), [Temporal Rust](https://github.com/temporalio/sdk-rust/releases) |
| How do we evaluate memory and authority? | [Memory](11-context-and-memory.md) and [security](13-security-architecture.md) | [LongMemEval](https://arxiv.org/abs/2410.10813), [AgentDojo](https://arxiv.org/abs/2406.13352), [Git worktrees](https://git-scm.com/docs/git-worktree), [bubblewrap policy](https://github.com/containers/bubblewrap/blob/main/SECURITY.md) |

## Method and confidence

Three parallel investigations covered workstations, orchestration, and provider infrastructure. A cross-cutting review examined protocols, runtime selection, storage, safety and product overlap. Search located projects, then official manuals, repositories, implementation files, releases, issues and papers supported the assessments. Source inspection sampled relevant paths. It was neither a full code audit nor an installation test.

* **Documented or observed** means a primary source described the behavior or a cited revision contained the implementation. An implementation on a development branch may differ from a packaged product. Vendor performance and usage claims are attributed, not independently measured.
* **Activity** requires a dated release, commit, changelog, support or other explicit signal where available. Live documentation is weaker evidence. A maintainer's sunset notice outweighs a recent bot push. Ambiguous cases remain unresolved. A newer competitor is not automatically a successor.
* **Reported limitation** means a linked issue, product caveat or engineering discussion. An issue can be closed or platform-specific. No frequency, affected-population estimate or complaint ranking follows from this sample.
* **Research result** describes the cited task, comparison and reported outcome. Some papers are preprints. A matched call count, matched tokens, matched money and matched elapsed time answer different questions.
* **Assumption, recommendation, experiment and open question** describe Formation planning. Scores, budgets, phase estimates and interface examples are proposals unless explicitly marked measured. Lack of published detail stays unknown.

## Refresh policy

Recheck terms, access, model lifecycle, price, data handling and source licenses before enabling an integration or distributing binaries. Pin the exact commit, dependency version, notice file and supported OS for any component adopted. Recheck major protocol and shell releases at each phase boundary. Record fresh access dates on changed claims. Regenerate the register from Markdown links, retaining historical dates for unchanged observations. Count URLs as locations, not independent corroboration. The GitHub metadata API rate-limited a Continue recheck after initial retrieval. Its maintainer notice and repository documentation were also examined.

## Additional decision research

The [license decision](adr/005-license.md) records the OSI definition, AGPL terms and version choice. [Account policy](adr/006-provider-policy.md) links official authentication restrictions. [Formation OS](23-formation-os.md) covers installable base systems, release tooling and recovery. [The independent kernel study](24-custom-kernel.md) covers Rust, kernel architecture, resource control, virtual machines and driver portability. Each is included in the source register.
