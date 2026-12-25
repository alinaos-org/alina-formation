# Workstations and coding agents

**Research snapshot · 2026-12-16.** All external links here were accessed on this date. The date in the table is a **signal of activity**, usually a public release note or source change, in 2026 unless specified. It is neither a guaranteed latest version nor a certification of support. Dates for commits are UTC. This is documentation and source review, without installation, performance testing or paid-account trials. Public code may lead packaged releases.

## What the comparison changes

**Assessment.** For this project the strongest direct baseline is T3 Code. A single interface over several logged-in agents, switching during a thread, delegating, working in separate branches, and monitoring remotely are all available. For code-first use, add Zed and VS Code to the evaluation. For work spanning spreadsheets, private documents and code, compare Claude Cowork and the ChatGPT desktop app. For delegated work that continues on another computer, compare Conductor, Paradev, Emdash and Devin. For coordination itself, test against Antigravity's swarm board.

**Proposed test of differentiation.** Take a private requirement and two selected files through comparison, disagreement, implementation and independent review. Change provider mid-task, withdraw one file, interrupt a command, then resume. Can the operator identify exactly which content crossed each boundary, which output superseded which, which actions may already have happened and what remains payable? Time the recovery and count unsupported claims accepted. Include existing products with their best documented configuration. No claim that these products cannot do this has been established.

## Comparison matrix

Evidence for each row follows below. “Agent” in the payment column means the underlying harness manages access. Product accounts, infrastructure charges and model inference can coexist. “Commercial” means this review found a vendor distribution or hosted offering and assumes no right to embed its code. Repository licenses refer only to the designated code, subject to file-level exceptions. Blank evidence is written as unknown or qualified in the notes. A permission prompt, separate conversation, branch and OS sandbox have different effects.

| Product under review | Activity signal | Principal surface and context | Parallel work, tools and boundary | Access and cost | Source or distribution |
|---|---|---|---|---|---|
| Claude Desktop | Dec 15 desktop notes | Chat, Code, Cowork, local connectors | Desktop mediates local access, OS feature gaps | Account, free chat and paid modes | Commercial |
| Claude Code | Dec 15 repo push | Terminal, IDE, project rules and auto memory | Subagents, experimental teams, worktrees, shell sandbox | Claude account, API or supported cloud routes | Rights reserved |
| Claude Cowork | Oct 6 change, live support page | Files, scheduled tasks and cloud sessions | Connected folders via desktop, plan-specific locality | Paid Claude plan | Commercial |
| Codex desktop | Dec 10 app 26.1209 | ChatGPT projects, Codex, file previews | Parallel worktrees, scheduled work, local or remote | ChatGPT allowance, eligible overage | Commercial desktop |
| Codex CLI | Dec 15 release notes | Terminal, structured App Server | Approvals, sandbox, tools, subagents | ChatGPT or API key | Apache-2.0 CLI |
| Google Antigravity | Dec 15 app 2.41.1 | App, IDE, CLI, artifacts and board | Swarms, shared or separate copies, terminal sandbox | Google plan quotas, credits | Commercial app |
| Conductor | Dec 11 version 0.105.0 | Mac and cloud workspaces, shared review | Multiple harnesses, local worktrees or cloud microVMs | Agent plus workspace plan | Commercial |
| Cursor → Grok Build | Dec 7 cloud update | IDE, Agents Window, project history | Local worktrees, team cloud VM, private approvals | Grok subscription, third-party charges | Commercial |
| Windsurf → Devin Desktop | Dec 15 version 3.17.21 | Editor, local and cloud handoff | ACP, SSH worktrees, folder prompts | Devin quota and extensions to usage | Commercial |
| VS Code + GitHub Copilot | Dec 9 version 1.150 | Editor and Agents window, debugger context | Sessions across hosts, worktrees and sandbox profiles | GitHub plan, credits, optional keys | MIT Code-OSS, separate services |
| Zed | Dec 16 repo push | Rust editor, built-in or external threads | ACP, worktrees, terminal policy | Hosted, API, supported login or local | Mainly GPL-3.0-or-later |
| OpenCode | Dec 16 source | Terminal and native desktop development build | Plan/build agents, subagent and layered rules | Provider credentials, local or hosted | MIT |
| T3 Code | Dec 16 source | Desktop, mobile and web clients of one server | Handoffs, worktrees, ACP, harness-specific policy | Installed agent login | MIT |
| Emdash Classic | Dec 16 source | Electron, local SQLite, SSH, issues and PRs | Branch per agent, lifecycle hooks | CLI credentials plus host costs | Apache-2.0 Classic |
| Superset → Paradev | Dec 16 source | Terminal, chat, Git review, host service | Worktrees, remote hosts and cloud machines | Agent plus optional paid workspace | MIT repo |
| Cline | Dec 13 source | Shared SDK, editor, CLI and desktop | Teams, tool approvals, checkpoints | Own keys, local or inference credits | Apache-2.0 |
| Roo Code | May 15 shutdown | Historical editor modes | Grouped tools, MCP, files | Router retired | Apache-2.0 archive |
| Aider | May 22 source, uncertain cadence | Terminal, selected files, ranked repository map | Architect/editor, tests, auto commits | API or local | Apache-2.0 |
| Continue | Final 2.0.0 announced | Extensions, CLI, YAML roles | Context providers, MCP, IDE tools | Provider configuration, app login removed | Apache-2.0, maintenance ended |
| goose | Dec 16 source | General desktop, CLI or agent subprocess | ACP, MCP, session cancellation | Local or provider | Apache-2.0 |

## Direct orchestration competitors

### T3 Code

[Repository and installation](https://github.com/pingdotgg/t3code) cover Linux including Nix, remote access, mobile approval, ACP, handing work between agents and diff-to-PR workflows. The product drives installed agents under the user's existing login. That says nothing about another application's authorization to reuse credentials. The [permission guide](https://github.com/pingdotgg/t3code/blob/main/docs/user/permission-modes.md) documents a full-access default, administrator caps, provider-dependent interpretation and prompts on specific Git hooks. Approval of a built-in operation and approval of its shell equivalent can take different paths.

The [architecture](https://github.com/pingdotgg/t3code/blob/main/docs/internals/01_architecture.md) puts provider processes, secrets, Git, terminals and state on the machine that owns the workspace. An Electron renderer is a client like any other. [EventSink](https://github.com/pingdotgg/t3code/blob/0ee5a0a3c9e8f2a67fe5e92865aadad8735eb5b8/apps/server/src/orchestration-v2/EventSink.ts) commits events, projections, command receipts and pending effects together. [EffectWorker](https://github.com/pingdotgg/t3code/blob/0ee5a0a3c9e8f2a67fe5e92865aadad8735eb5b8/apps/server/src/orchestration-v2/EffectWorker.ts) runs effects after commit. Stop has separate execution capacity. The replay window is bounded, so projections must survive upgrades. The provider finishing and the checkpoint becoming available are separate milestones. Its design rejects a workspace revert if the provider conversation cannot be rolled back.

T3's [portable handoffs](https://github.com/pingdotgg/t3code/blob/main/docs/user/portable-handoffs.md) transfer bounded history by default, with a 16,000-token history allowance, separate byte ceiling, command outcomes and later retrieval of omitted messages. Attachments, reasoning traces and raw tool state are excluded. [Budget and delivery tests](https://github.com/pingdotgg/t3code/blob/0ee5a0a3c9e8f2a67fe5e92865aadad8735eb5b8/apps/server/src/orchestration-v2/ContextHandoffBudget.test.ts) cover multilingual input, JSON escaping, prior occupancy, deduplication and ambiguous delivery. [Usage reporting](https://github.com/pingdotgg/t3code/blob/main/docs/user/usage.md) distinguishes API-equivalent estimates from subscription quotas, offers configurable pricing, retains scanned history for 92 days by default and documents exclusions. Permission to analyze agent history is a separate user decision.

**Recommendation.** Compare Formation's explicit evidence packet against this working history-selection design. Apply disclosure rules to subsequent history retrieval as well as the first packet. Never grant access to a full thread by including a reference. Reuse the ordering and failure model as a design reference. Model committed intent, observed effect, provider completion and verified result separately. A reviewable fork from an older snapshot could serve when the original conversation cannot rewind. Benchmark the MIT server as a possible integration before implementing a general-purpose coding shell. Test a renderer reconnect during checkpoint creation.

### Emdash

[Emdash Classic](https://github.com/generalaction/emdash) is the open desktop line. The [team offering](https://emdash.com/) also advertises ACP and execution on customer infrastructure or hosted compute. Treat them as distinct licensing and hosting choices. Classic's [desktop manifest](https://github.com/generalaction/emdash/blob/1a13200ab703fcd116d84074a4e11bd141efbc07/apps/emdash-desktop/package.json) uses Electron and React. Its README documents Linux builds, local SQLite, OS-keychain SSH credentials, ticket integrations, CLI detection, PR/CI review and optional telemetry. Provider processes may transmit code despite local app storage. Status reporting can involve edits to a user's CLI configuration.

The [worktree plan compiler](https://github.com/generalaction/emdash/blob/1a13200ab703fcd116d84074a4e11bd141efbc07/apps/emdash-desktop/src/core/primitives/workspaces/api/compile-worktree-git-plan.ts) produces a serializable plan used for preview and provisioning, including different PR branch and fetch cases. The [worktree lifecycle](https://github.com/generalaction/emdash/blob/main/agents/workflows/worktrees.md) treats ignored files as explicit carry-overs. Preparation waits for copying, and cleanup waits for canceled copies to exit. Copy-on-write reduces duplication where supported.

**Recommendation.** Preview a single immutable plan, request explicit consent for any global hooks, revalidate inputs at execution and default to no ignored-file transfer. Measure warm worktree setup and cancellation on Linux filesystems with and without reflinks. No hard containment of every CLI or comprehensive inference price was established.

### Superset and Paradev

The [former repository](https://github.com/superset-sh/superset) now resolves to [Paradev](https://github.com/ParadevAI/Paradev). Its README explicitly records the rename. Local workspaces are free. Remote access and automations are paid, cloud workspaces require higher plans, and underlying agents retain their own plan or keys. macOS is primary, Linux is experimental and Windows availability was explicitly excluded at review. The [Electron client](https://github.com/ParadevAI/Paradev/blob/a8cd3b02fb9d9b238e065bc899c514786e3badeb/apps/desktop/package.json) exposes terminal, changes, browser preview and chat. The CLI, MCP and skills also expose orchestration to other agents. Resume, status and usage support differ across harnesses.

The host [rejects the shared checkout when an independent one is required](https://github.com/ParadevAI/Paradev/blob/a8cd3b02fb9d9b238e065bc899c514786e3badeb/packages/host-service/src/trpc/router/workspace-creation/shared/require-independent-worktree.ts). [Checkpoint code](https://github.com/ParadevAI/Paradev/blob/a8cd3b02fb9d9b238e065bc899c514786e3badeb/packages/host-service/src/chat-v3/gitCheckpoints.ts) tracks prompts whose intervals overlap, marks shared snapshots and serializes snapshot operations off the main event loop. This is evidence that parallel chats can make attribution ambiguous even within a managed workspace.

**Recommendation.** Record the actual writer, expose ambiguous provenance, and prevent a one-click agent-specific rollback if it could undo another writer. Never give a subagent permission to delegate broader access through an orchestration tool.

### Conductor

[Product and changelog](https://www.conductor.build/) show a multi-user workspace, cloud microVMs, several first-party harnesses and collaborative prompting. [Harness documentation](https://www.conductor.build/docs/reference/harnesses) distinguishes workspace, session, executable, model and billing account. A managed executable can often be replaced by an installed one. [Provider setup](https://www.conductor.build/docs/guides/providers) gives a useful counterexample to uniform auth. The documented local Antigravity route includes Google sign-in, while cloud workspaces require a Gemini API key.

The [cloud FAQ](https://www.conductor.build/docs/cloud/faq) specifies Vercel sandboxes, 4 vCPU, 8 GB RAM, 32 GB ephemeral storage, GitHub repositories and US East hosting. Local sessions end when the Mac app closes. Cloud sessions can continue. Access is plan-gated, with no incremental cloud compute fee stated at review and usage pricing contemplated. The [local workflow](https://www.conductor.build/docs/concepts/git-worktrees) uses worktrees. Its [permission model](https://www.conductor.build/docs/reference/security-and-permissions) grants local agents the user's OS access and describes cloud-to-local file sync. Full session-export semantics remain unknown.

**Recommendation.** Make host, execution lifetime, data region, Git remote and model billing explicit before dispatch. Measure restore cost with large dependency trees. A hosted workspace eligible for one repository may be inappropriate for another.

### Google Antigravity

The [changelog](https://antigravity.google/docs/changelog/) separates the App, IDE, CLI and SDK. The December 15 App entry covers browser launch, enterprise URL controls, plugin additions, plan refresh and reduced background writes. [Plans](https://antigravity.google/docs/plans/) tie quotas and model selection to account and tier. Gemini is central, with partner models on eligible plans. Account-plan access is distinct from API authorization.

The [swarm guide](https://antigravity.google/docs/swarm/) describes a coordinator, workers, a board, directed posts, waiting and terminated members, a roster with model and status, and quota pauses. The coordinator can choose a different available model for a worker. Working copies are shared by default, separate copies are possible and worker removal can remove that copy. The [settings](https://antigravity.google/docs/settings/) and [permissions documentation](https://antigravity.google/docs/permissions/) distinguish terminal sandbox, network and review controls. No code-level basis here for assuming blanket containment of every tool or a portable swarm state format.

**Recommendation.** Borrow the roster plus filtered message history. Require explicit writer ownership before parallel edits. Freeze an artifact manifest before removing a worker. Show quota pauses separately from waits for approval. Measure idle writes with several background runs.

### Cursor and Grok Build

The [November 30 announcement](https://forum.cursor.com/t/cursor-is-now-grok-build/179623/1) combines the products under Grok Build and describes a rewritten Agents Window independent of the editor's VS Code internals. Its responsiveness claims remain unbenchmarked here. [December 7 release notes](https://cursor.com/changelog) describe agents on team-owned cloud VMs where the teammate currently steering can determine billing, attribution and private approvals. Personal environments have exceptions. Local history, extensions, worktrees and their disk impact appear in the [operator guide](https://grok.com/help/troubleshooting/install-issues). [Pricing](https://grok.com/pricing) lists a limited free tier and paid access, with separate third-party model billing on applicable plans.

**Recommendation.** Track the requester, policy authority, resource owner and payer independently, even in a one-user prototype. Do not infer an entitlement from the visible model name. Offer storage inspection and retain dirty worktrees until explicitly resolved. Full cloud policy internals remain unknown.

### Windsurf and Devin Desktop

[Windsurf's editor page](https://windsurf.com/editor) identifies the transition to [Devin Desktop](https://devin.ai/desktop), which advertises ACP, repository context retrieval, agent coordination, PR workflows and handoff between local and cloud execution. The [desktop changelog](https://docs.devin.ai/desktop/changelog) documents Linux, macOS and Windows, remote SSH and WSL worktrees, approval for adding folders, fixes to local tool approval buttons and redaction of local paths in uploaded memory. [Pricing](https://devin.ai/pricing) lists a light free quota and Pro at USD 20/month, with multiple model families, cloud use and additional usage purchases.

**Recommendation.** Show the memory and filesystem delta when moving a session to another host. Test a local-only account in every approval state. A marketed continuous context does not establish how much history, retrieval state or tool identity actually moves. Implementation internals and cross-harness sandbox equivalence are unverified.

## First-party assistants and coding runtimes

### Claude Desktop

The [Linux beta announcement](https://claude.com/changelog/claude-desktop-linux-beta), [desktop releases](https://claude.com/changelog?surface=desktop) and [installation guide](https://support.claude.com/en/articles/10065433-install-claude-desktop) establish a current Linux product. Ubuntu and Debian are named, with apt updates available. Native Wayland global entry relies on the desktop portal. Computer use is absent on Linux at review. The desktop is a common surface for chat on free and paid accounts, Code and Cowork on paid plans, and extensions providing local MCP servers. [Pro](https://claude.com/pricing) is advertised at USD 20 monthly before any separately priced usage. See the next two sections for the separate execution models. The shell's internal implementation, renderer privileges and durable storage schema are unverified.

**Recommendation.** A global hotkey needs a focused-window fallback and portal diagnostics. Surface local connector privileges separately from chat and file attachments. Let the same project contain a conversation, structured document and coding session, with a visible switch in authority before tools become available.

### Claude Cowork

[Anthropic's cross-device guide](https://support.claude.com/en/articles/15520349-use-claude-cowork-on-web-desktop-and-mobile) documents an important change. Since October 6, new Pro, Max and Ultra tasks run in the cloud. Older local tasks can finish locally. Account-persisted files and sessions follow the user. Selected folders stay on the computer, but the running desktop app can supply copies of requested files to cloud tasks. Scheduled work can run remotely. Organization settings can differ. A Git-specific merge model, service internals and hard guarantees about model context deletion were not established.

**Recommendation.** Distinguish file origin, location of tools, location of copied bytes and inference endpoint. Display all four before an upload. Disconnecting a folder cannot by itself retract a previous transmission. Test a recurring job after the workstation disconnects and after access is revoked.

### Claude Code

[Repository](https://github.com/anthropics/claude-code), [license](https://github.com/anthropics/claude-code/blob/main/LICENSE.md) and [changelog](https://github.com/anthropics/claude-code/blob/6db6a63d593b8ec418e01b68639f16b63ca2f21c/CHANGELOG.md) document a commercial terminal and IDE coding harness with Git workflows, plugins, hooks and MCP. Version 2.1.348 includes a stopped-background-work restart fix. [Authentication](https://code.claude.com/docs/en/authentication) includes account, API and supported cloud-provider pathways with precedence and managed controls. These are harness access mechanisms. No direct entitlement for Formation is inferred.

[Instructions and auto memory](https://code.claude.com/docs/en/memory) have different origins. [Worktree sessions](https://code.claude.com/docs/en/worktrees) separate edits. [Experimental agent teams](https://code.claude.com/docs/en/agent-teams) add individual context windows, peer communication, task state and lifecycle hooks. The docs warn of resume and shutdown problems, coordination costs and higher token use, especially for closely coupled edits. [Bash sandbox documentation](https://code.claude.com/docs/en/sandboxing) explicitly says shell restrictions do not cover native file tools and warns about broad read access. Linux, macOS and WSL2 shell support is documented.

**Recommendation.** Treat a harness as a separately authorized program. Use an outer execution boundary if claiming confinement. Store explicit instructions separately from inferred memory. Preserve a cancellation record across restart. Prefer one writer and independent read-only reviewers on a shared module.

### OpenAI Codex desktop

The [original Codex app](https://openai.com/index/introducing-the-codex-app/) emphasized concurrent projects, diffs and worktrees. The [current desktop documentation](https://learn.chatgpt.com/docs/app) places Codex in ChatGPT alongside projects, document previews, computer interaction and scheduled tasks. The [Linux guide](https://learn.chatgpt.com/docs/linux/linux-app) lists Ubuntu, Debian, Fedora and Arch. It documents experimental native Wayland, XWayland preference where available, and possible focus, positioning, floating-window and shortcut gaps. This is especially relevant to Hyprland and multiple monitors.

[App 26.1209 on December 10](https://learn.chatgpt.com/docs/changelog) added PR history controls and test-diff preferences. It reports preserving the last good snapshot on incomplete checkout, requeuing stalled steering requests and fixing Linux and Windows terminal shortcuts under Cyrillic layouts. These are concrete cases for restoring user intent and testing international input.

[Worktrees](https://learn.chatgpt.com/docs/environments/git-worktrees) let scheduled tasks and parallel chats use dedicated directories in Git repositories. The execution host retains the checkout when controlled remotely. [Plan documentation](https://learn.chatgpt.com/docs/pricing) lists Plus at USD 20/month and explains included usage, credits and eligible overage. The CLI's license cannot be assumed for the desktop. The [approval and sandbox documentation](https://learn.chatgpt.com/docs/agent-approvals-security) separates OS limits and prompts.

**Recommendation.** Use the same project shell for comparison and artifact review. Indicate where files and commands actually reside, particularly when a task is controlled remotely. Give non-Git folders their own explicit snapshot strategy before enabling parallel writes.

### Codex CLI and App Server

The [open CLI](https://github.com/openai/codex) provides ChatGPT sign-in or separate API billing. The [Rust workspace](https://github.com/openai/codex/tree/main/codex-rs) is a source reference for tool execution and the terminal UI. [App Server](https://learn.chatgpt.com/docs/app-server) exposes structured client interaction, streaming events, approval requests and thread state. Default stdio uses newline-delimited JSON with a JSON-RPC dialect omitting the version field. Its WebSocket mode is marked experimental. The [source README](https://github.com/openai/codex/blob/5158940af5b2ca4289ee7b273f1b3daeb320aa8f/codex-rs/app-server/README.md) illustrates a compatibility trap. Managed human checkpoints in the interactive CLI can require explicit experimental client negotiation in App Server. An incapable client may see a rejection.

The [December 15 changelog](https://developers.openai.com/codex/changelog) includes fixes to missing tool and subagent activity in JSON output, uncertain message delivery after reconnect, and overlapping writable paths. Thus structured execution output can also vary by version.

**Recommendation.** Prefer App Server over terminal scraping for interactive Codex. Pin the binary and negotiate supported methods. Validate cancellation, approval replay, missing events, server overload and indeterminate delivery with recorded non-sensitive fixtures. Treat one-shot JSON output as a separate capability.

## Editor-centered alternatives

### VS Code and GitHub Copilot

The [Code-OSS README](https://github.com/microsoft/vscode) distinguishes the MIT source from the Microsoft distribution. Its [manifest](https://github.com/microsoft/vscode/blob/91167fc3d153329699ce4ad469ce14a0899f1645/package.json) shows TypeScript and Electron, generated Codex protocol checks and MCP SDK dependencies. [Agent workflows](https://code.visualstudio.com/docs/agents/overview) range from inline edits to an Agents window spanning worktrees and remote hosts. [December 9 release notes](https://code.visualstudio.com/updates/v1_150) describe experimental multi-root sessions and remote model keys/routers, debugger attachments and reusable sandbox profiles. [Approvals](https://code.visualstudio.com/docs/agents/run/approvals) depend on the harness. [Copilot Pro](https://github.com/features/copilot/plans) was listed at USD 10/user/month with USD 15 monthly total credits and access to third-party agents. Available credits and subscription price are separate figures.

**Recommendation.** Open selected artifacts in the user's editor and retain navigation back to the originating run. Defer replicating debugging, extension hosting and language services. Expose a tool-specific explanation of why an action ran, especially when remote and local policies differ. Treat live debugger context as sensitive and transient.

### Zed

The [Rust editor](https://github.com/zed-industries/zed) targets Linux, macOS and Windows, with primarily GPL-3.0-or-later source and specifically marked Apache components. [Model access](https://zed.dev/docs/ai/overview) includes hosted, provider keys, supported subscriptions, gateways and local models. [Pricing](https://zed.dev/pricing) lists personal use of own keys and external agents at no Zed charge, Pro at USD 10/month with USD 5 included tokens, and hosted overage at list price plus 10%.

The [agent panel](https://zed.dev/docs/ai/agent-panel) surfaces tool use in streaming threads, a fresh thread seeded with a summary, and a worktree picker. [External agents](https://zed.dev/docs/ai/external-agents) generally own their own login and billing. Its ACP history import skips sessions without a working directory and deduplicates previously imported ones. The [terminal policy](https://github.com/zed-industries/zed/blob/94963a084a8d8af389f44932d9ae0f967212548b/crates/agent/src/sandboxing.rs) gates actual sandbox behavior by feature, platform and user settings. This code concerns native agent terminal commands.

**Recommendation.** Preserve a distinction between a fresh thread seeded by a summary and resuming original agent state. Key imports by account, host, harness and native session ID. Quarantine unscoped sessions. Use ACP first, and review the license of each candidate crate independently.

### Cline

[Cline](https://github.com/cline/cline) now spans CLI, VS Code, JetBrains, desktop and a shared SDK. The README advertises desktop on macOS and Windows. It documents planning and acting, project rules, skills, teams, terminal and browser tools, approval or auto-approval, plugins, MCP and headless execution. Models include multiple APIs, gateways and local Ollama or LM Studio. [Individual pricing](https://cline.bot/pricing) distinguishes free software use, own keys and inference credits. Desktop feature parity on Linux is unproven.

The [SDK guide](https://github.com/cline/cline/blob/main/docs/sdk/guides/permission-handling.mdx) specifies automatic approval for tools omitted from the policy. The [VS Code adapter](https://github.com/cline/cline/blob/main/apps/vscode/src/sdk/sdk-tool-policies.ts) explicitly routes named tools and discovered MCP tools back through its approval callback so UI changes can take effect during a session. Embedding this SDK without a corresponding policy adapter would change the trust model.

The [TypeScript restore implementation](https://github.com/cline/cline/blob/df56020eed56a6f375e39f04746968d41d0b4df6/sdk/packages/core/src/session/checkpoint-restore.ts) preserves untracked files before a destructive restoration, uses a private Git reference and separates commit from rollback. This is more involved than reverting the last tracked diff.

**Recommendation.** Treat undo as a reviewed operation with its own recoverable backup, explicit coverage for untracked paths and a preview of files left outside the snapshot. Test concurrent manual edits. Evaluate the SDK behind a process boundary if it saves provider work. Confirm policy enforcement independently of UI approval settings.

### OpenCode

The [active Anomaly repository](https://github.com/anomalyco/opencode) advertises Nix, terminal and desktop, build and plan modes and a general subagent. The unrelated [archived Go namesake](https://github.com/opencode-ai/opencode) points to [Crush](https://github.com/charmbracelet/crush/commit/1f4dbf7ff792ddc2eae22b9bb515bc2145b8d708), which had a December 16 commit. The [provider guide](https://opencode.ai/docs/providers/) uses a models.dev catalog, provider connection and model selection, including Ollama. [Go plans](https://opencode.ai/docs/console/go/) start at USD 10/month. The [HTTP API](https://opencode.ai/docs/build/api) labels its documented surface experimental.

The [development desktop](https://github.com/anomalyco/opencode/blob/b8ad488cd5679d1ff8b9803ad4241285180e6959/packages/desktop/README.md) uses Rust and Rune with GPU backends. Its speed claims are vendor claims. It documents offscreen snapshots and scripted input while deliberately omitting automated tests in that workspace. The TypeScript [permission implementation](https://github.com/anomalyco/opencode/blob/b8ad488cd5679d1ff8b9803ad4241285180e6959/packages/core/src/permission/policy.ts) distinguishes ordered overrides from saved approvals that only settle an ask. Artifact publication requires an explicit allow. [Compaction](https://github.com/anomalyco/opencode/blob/b8ad488cd5679d1ff8b9803ad4241285180e6959/packages/core/src/session/compaction.ts) can preserve message IDs for verbatim content or use a native replacement window. [Snapshots](https://opencode.ai/docs/snapshots/) attempt before/after model-step capture and stage undo.

**Recommendation.** Treat model catalogs as hints subject to capability checks. Preserve exact evidence separately from compressed context. Require distinct approval for publishing and never let a remembered allow override an organizational deny. Compare native UI alternatives on actual rendering, accessibility and IME behavior.

## Prior art with lifecycle constraints

### Roo Code

[Official sunset notice](https://github.com/RooCodeInc/Roo-Code-Docs/blob/main/docs/sunset.md) covers extension, cloud and router on May 15. The [archive](https://github.com/RooCodeInc/Roo-Code) points to Cline and Zoo Code. [Zoo Code had a December 16 provider compatibility change](https://github.com/Zoo-Code-Org/Zoo-Code/commit/56fd3a74d0589eb685718fd1996b3d9753c66a70). The original team's [Roomote](https://roomote.dev/) describes a self-hostable Linux web app with provider and sandbox choices. It is a different deployment path.

In the archived extension, [mode selection](https://github.com/RooCodeInc/Roo-Code/blob/main/src/shared/modes.ts) composes tool groups with always-available tools. [Provider types](https://github.com/RooCodeInc/Roo-Code/blob/main/src/shared/api.ts) include endpoint, API key and local model configuration. The historical mode-driven workflow separated planning, code, explanation, debugging and custom roles. MCP extended the tool set. Current hosted pricing is inapplicable.

**Recommendation.** Retain the role-template idea but compute effective tool access separately, including implicit tools. Do not depend on retired identity, billing or router services. Test opening exported teams with a missing provider.

### Continue

The [maintainer statement](https://github.com/continuedev/continue) and [archival notice](https://github.com/continuedev/continue/issues/12629) identify 2.0.0 as final for the CLI and editor integrations, with app authentication and anonymous telemetry removed. The project described itself as read-only. [Repository metadata](https://api.github.com/repos/continuedev/continue) still showed a December 9 push and no archive flag at retrieval. The inspected [default-branch tip](https://github.com/continuedev/continue/commit/5522c6f44ca0ac3528b37244818fbfa39b5af470) was a July documentation change. Push recency alone is insufficient evidence of maintenance.

[YAML model roles](https://github.com/continuedev/continue/blob/main/docs/customize/model-roles/00-intro.mdx) assign chat, autocomplete, edit, apply, embedding and reranking separately. The [loader](https://github.com/continuedev/continue/blob/main/core/config/yaml/models.ts) resolves provider classes and settings. The [diff context provider](https://github.com/continuedev/continue/blob/main/core/context/providers/DiffContextProvider.ts) includes unstaged changes by default and the [tool inventory](https://github.com/continuedev/continue/blob/main/core/tools/builtIn.ts) spans editing, terminal, web and rules. These operations have different disclosure risks.

**Recommendation.** Distinguish human responsibilities from inference roles such as reranking and edit application. Preview unstaged material and apply outbound policy per role. Evaluate Cline or Zed for active integration. Use Continue as design history.

### Aider

The [repository](https://github.com/Aider-AI/aider) remained unarchived, with a [May 22 default-branch commit](https://github.com/Aider-AI/aider/commit/5dc9490bb35f9729ef2c95d00a19ccd30c26339c). Current maintenance remains uncertain. No official successor was established. Aider pairs a terminal conversation and selected files with [provider or local models](https://aider.chat/docs/llms.html), [automatic Git commits and undo](https://aider.chat/docs/git.html), and [lint and test feedback](https://aider.chat/docs/usage/lint-test.html). Its [architect mode](https://aider.chat/docs/usage/modes.html) separates proposal from edit translation. Two calls introduce both additional inference cost and a translation error surface.

The Python [repository map](https://github.com/Aider-AI/aider/blob/5dc9490bb35f9729ef2c95d00a19ccd30c26339c/aider/repomap.py) uses syntax tags, weighted references, PageRank and a token budget. It is a practical retrieval baseline for code before embedding everything. No containment or parallel merge guarantees were established.

**Recommendation.** Compare file selection, lexical retrieval, symbol ranking and embeddings under identical token limits. Compare one model against architect plus editor by patch correctness, changed lines and total cost. Make commits explicit in a shared repository.

## Additional reusable runtime

### AAIF goose and oi-kit

The [goose repository](https://github.com/aaif-goose/goose) describes coding and general knowledge work, local inference or provider connections, MCP, persisted conversations and a reusable Rust runtime. Its [desktop build](https://github.com/aaif-goose/goose/blob/main/ui/desktop/README.md) uses Electron and React to launch the bundled CLI and communicate over ACP. The application sees prompts, streamed output, tool activity and permission requests. The [active-run registry](https://github.com/aaif-goose/goose/blob/aef2817a3b4c8262d8eac9ccd93948bebc571a88/crates/goose/src/agents/active_run.rs) uses session-scoped cancellation tokens and tests competition between prompt and live runs. The project describes oi-kit as alpha and gives the integrating application control over policy and storage.

[Experimental subrecipes](https://github.com/aaif-goose/goose/blob/main/documentation/docs/guides/recipes/subrecipes.md) become tools with parameters and separate session state, returning outputs without sharing conversation history. Nesting is excluded. The [tool permission guide](https://github.com/aaif-goose/goose/blob/main/documentation/docs/guides/managing-tools/tool-permissions.md) describes per-tool overrides and recommends fewer than 25 tools enabled for performance. Test how tool selection affects latency and accuracy before setting a threshold for Formation.

**Recommendation.** Try goose as an external ACP backend before embedding its runtime. Compare time to first working tool approval, cancellation under load, session restart, local resource use and supported event fidelity. Ensure the orchestrator can replace the backend without migrating all project memory. An in-process model saves a service dependency while competing for memory and GPU resources with the desktop.

## Reported friction and validation plan

These issue reports and engineering disclosures identify failure modes. Their frequency is unknown. A report may describe a fixed defect or a particular version. Reproduce the failure class using synthetic projects before assigning relative reliability.

| Evidence | Risk to a Formation operator | Proposed regression |
|---|---|---|
| [T3 #14343](https://github.com/pingdotgg/t3code/issues/14343) and [#54236](https://github.com/pingdotgg/t3code/issues/54236) | A handoff updates a path without moving execution, or an active prompt blocks the transfer | Move while busy, verify old process exit, workspace ID and new process working directory before allowing writes |
| [Claude Code #26265](https://github.com/anthropics/claude-code/issues/26265) and agent-team limitations | Resumed lead may lack the original teammates | Restart during review, reconcile each child and require an explicit replacement if missing |
| [Codex #46538](https://github.com/openai/codex/issues/46538) and Linux guide | Lost keyboard input or focus on Linux | Exercise IBus, composition, paste, split panes and cross-monitor focus with Wayland and XWayland |
| [Zed #57355](https://github.com/zed-industries/zed/issues/57355) | Repeated prompts encourage broad approvals | Count prompts per task and allow tightly scoped, expiring grants only where policy permits |
| [Grok disk guide](https://grok.com/help/troubleshooting/install-issues) and Emdash lifecycle | Checkpoints, histories and copied dependencies accumulate | Measure disk growth after 100 sessions, preserve dirty branches, simulate cleanup interruption |
| [Antigravity changelog](https://antigravity.google/docs/changelog/) and OpenCode [polling fix](https://github.com/anomalyco/opencode/commit/b8ad488cd5679d1ff8b9803ad4241285180e6959) | Background sessions consume resources even without useful output | Record idle wakeups, writes, reconnect traffic and input latency at 1, 4 and 12 sessions |

**Measurement limits.** No cross-product benchmark or verified market share is available from this review. For a purchasing or integration decision, pin versions and fixtures, separate cold and warm starts, and report medians and tail latencies for stream rendering, switching long threads, worktree creation, cancellation and crash recovery. Report subscription spend, incremental credits, API tokens, machine-hours and review time separately. If a vendor hides usage or execution boundaries, record the unknown instead of assigning zero cost or assuming isolation.
