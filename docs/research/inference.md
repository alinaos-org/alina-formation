# Multi-model interfaces, gateways and inference engines

**Scope and evidence.** Every external link in this file was accessed **2026-12-16**. Release timestamps below are UTC where GitHub provides them. These activity signals carry no guarantee of support. A linked source snapshot shows what that revision implements. A vendor description or bug report shows what was advertised or reported. No products were installed, timed or audited. An unverified capability stays unknown. Each **Formation** paragraph is a recommendation.

## Comparison at a glance

| Product and dated evidence in 2026 | Execution and context | Auth, tools and workspace boundary | Operational cost and integration decision |
|---|---|---|---|
| [Open WebUI 0.14.0, Dec 7](https://github.com/open-webui/open-webui/releases/tag/v0.14.0) | Self-hosted, parallel columns, knowledge and memory, scheduled Python actions | Web accounts, OAuth, provider keys, CLI auth in Open Terminal. Agent chats operate on that machine | Host, inference and administrator time. Study the UI and adapter separation |
| [LibreChat 0.8.9, Nov 17](https://github.com/LibreChat-AI/LibreChat/releases/tag/v0.8.9) | Projects, agents, background children, scoped context, experimental runtime adapters | Multi-user auth, MCP, interpreter service, experimental per-chat machines and PR status | Host multiple services and pay inference/sandbox charges. Treat as a direct product competitor |
| [TypingMind, Dec 16](https://feedback.typingmind.com/changelog/) | Browser, local data, parallel comparison and named agent sequences | Bring provider keys, plugins, knowledge, MCP. Native Git isolation unverified | Personal license plus provider invoices. Study setup and draft testing |
| [Chatbox 1.25.0, Dec 11](https://github.com/chatboxai/chatbox/releases/tag/v1.25.0) | Desktop, mobile and web, local embedding, message branches | Own keys or managed plans, Work Mode file actions, MCP. Concurrent Git protection unverified | Community edition, model charges or paid plan. Study local discovery |
| [OpenRouter, Dec 15](https://openrouter.ai/blog/) | Hosted gateway, model catalog, fallback and optional panel synthesis | Key or PKCE. Additional processors and optional hosted tools. No inherent repository boundary | Inference, platform fees, optional services. Offer as explicit route |
| [LiteLLM 1.113.5, Dec 15](https://github.com/BerriAI/litellm/releases/tag/v1.113.5) | SDK or managed/self-hosted gateway, scheduling and policy | Virtual keys, upstream credentials, MCP bridge. Deployment owner controls logging | Infrastructure, provider charges and optional enterprise tier. Support existing gateways |
| [Ollama 0.40.22, Dec 5](https://github.com/ollama/ollama/releases/tag/v0.40.22) | Local scheduler, model manager, optional cloud forwarding | Local API unauthenticated by default. Server may use its own cloud identity | Local hardware or cloud. First local adapter |
| [LM Studio 0.4.31, Dec 9](https://lmstudio.ai/changelog/lmstudio) and [Bionic 1.2.6, Dec 9](https://lmstudio.ai/changelog) | GUI, headless service, companion agent, local and optional remote compute | Optional token, native state and MCP, Bionic terminal and agent controls | Proprietary app, optional cloud plans. Integrate public endpoints |
| [vLLM 0.35.0, Dec 8](https://github.com/vllm-project/vllm/releases/tag/v0.35.0) | Continuous batching, paged key/value memory and distributed serving | API key covers selected routes. Operator owns network isolation and templates | Provision GPU capacity. Preferred evaluation target for a shared server |
| [llama.cpp 1.2.0, Dec 16](https://github.com/ggml-org/llama.cpp/releases/tag/v1.2.0) | Native GGUF runtime, server slots, prompt reuse and web chat | Optional API key, opt-in server tools can reach host or separate runtime | Hardware, quantization and build testing. Prefer external server initially |

All ten have public activity in this window. No evidence in those sources requires retiring any of them. Bionic coexists with LM Studio. LibreChat's canonical repository now resolves under LibreChat-AI. Model weights, hosted services, plugins and bundled runtimes can have different terms from the code calling them. A low-level engine ordinarily leaves project memory, Git, merge coordination, approval history and rollback to its client. An optional UI or agent bundled with the server can change that assessment.

## Interfaces

### Open WebUI

The [Svelte chat implementation](https://github.com/open-webui/open-webui/blob/v0.14.0/src/lib/components/chat/Chat.svelte#L5283-L5359) creates a child message and an indexed entry per selected model. This preserves two columns even when both use the same model. It checks images against model capabilities. The [Python middleware](https://github.com/open-webui/open-webui/blob/v0.14.0/backend/open_webui/utils/middleware.py) sits between the client and providers. [Configuration](https://docs.openwebui.com/reference/env-configuration/) includes OAuth and memory injection controls. [The repository](https://github.com/open-webui/open-webui/tree/v0.14.0) links separate tooling for knowledge sync and a real-machine files, editor, terminal and Git environment.

The [Open Terminal agent guide](https://docs.openwebui.com/features/open-terminal/agents/) exposes ACP and dedicated protocol integrations with approvals and session continuation. An agent occupies a conversation alone. A missing agent can cause a default model selection. Forking the transcript leaves the working files in place. The release above adds team sharing and webhook-triggered actions under the owner's authority. [Functions](https://docs.openwebui.com/features/functions/) can execute arbitrary Python on the server. [Open WebUI Computer issue 296](https://github.com/open-webui/computer/issues/296) reports an unintended concurrent branch during a failed stream in that companion project.

**Formation.** Give each attempt its own identifier even for the same model. Require a visible route change when an agent is missing. A conversation fork needs an explicit workspace choice before writes. Treat plugins as executable dependencies. Avoid a branded fork because the [license](https://github.com/open-webui/open-webui/blob/v0.14.0/LICENSE) restricts branding changes with exceptions including a rolling 30-day threshold of 50 users and specific permission or license arrangements.

### LibreChat

The [Node agent client](https://github.com/LibreChat-AI/LibreChat/blob/v0.8.9/api/server/controllers/agents/client.js) builds memory and attachment context per run and tracks handoff activity. The [default Compose deployment](https://github.com/LibreChat-AI/LibreChat/blob/v0.8.9/docker-compose.yml) connects MongoDB, Meilisearch, a vector store and retrieval API. [The project](https://github.com/LibreChat-AI/LibreChat/tree/v0.8.9) supports multiple providers, OAuth2, LDAP and email, agent sharing, file search, and experimental skills/MCP bundles.

[Subagents](https://www.librechat.ai/docs/features/subagents) get the delegated task in a fresh window. The parent receives the result. A child that finishes late can carry a separate usage record. [Agent settings](https://www.librechat.ai/docs/features/agents) allow different image policies per agent. A [memory agent](https://www.librechat.ai/docs/features/memory) can write in the background. [Code execution](https://www.librechat.ai/docs/features/code_interpreter) returns downloadable artifacts and supports asynchronous results. Resource and egress limits belong to the sandbox operator. The November release flags machine enrollment and attached workspaces as highly experimental and documents migration requirements for MCP name reservations.

**Formation.** Benchmark against LibreChat on delegation, recovery and workspace attachment. Preserve a budget reservation for detached children. Show which memory writer proposed a change. An [MIT license](https://github.com/LibreChat-AI/LibreChat/blob/v0.8.9/LICENSE) makes selective reuse possible, but running this service topology just to manage a personal desktop introduces several backup and upgrade domains.

### TypingMind

The [personal product](https://www.typingmind.com/) advertises device-local storage by default. Its [documentation](https://docs.typingmind.com/) covers model-specific keys, custom endpoints, file training, memory, plugins, skills, MCP, cloud sync, static self-hosting and managed Teams access. The implementation language and process sandbox were not established. In [multi-agent workflows](https://docs.typingmind.com/ai-agents/build-multi-agent-workflow), mentioning named agents in order sequences the work. The [December changelog](https://feedback.typingmind.com/changelog/) shows agent draft preview, user review of suggested settings, and model-specific integrations. The [license page](https://www.typingmind.com/buy) advertises a one-time entry tier at $39 and lists multi-model parallel chats in Premium. License, sync and inference must be evaluated separately.

**Formation.** A quick serial relay should take one composer action per participant. Draft preview should show effective tools and estimated call count before spending. A browser-local transcript alone tells users little about which processors see attachments or tool output. Explicit run history, restart semantics and per-step disclosure offer a testable differentiation hypothesis. Do not assume a redistribution grant from a self-hosting option.

### Chatbox

[Community Edition](https://github.com/chatboxai/chatbox/tree/v1.25.0) supports major desktops including Linux. Its [manifest](https://github.com/chatboxai/chatbox/blob/v1.25.0/package.json) combines Electron/Vite, React, Capacitor dependencies and provider-specific AI SDK packages alongside a compatibility adapter. The [commercial app](https://chatboxai.app/en) also advertises autonomous file and tool tasks. [Plan prices](https://chatboxai.app/en/pricing) include a free tier and paid points-based tiers, with Lite showing $3.99 monthly before the annual discount. The [GPLv3 source license](https://github.com/chatboxai/chatbox/blob/v1.25.0/LICENSE) is evidence for that edition only.

The December desktop release detects local models, runs an embedding model on-device and loads MCP tools on demand. Its fixes include ignored Gemini thinking settings through compatible APIs, local database failures on mobile and Windows runtime dependencies. Branch navigation and data deletion distinctions matter as much as answer rendering. Parallel agents with isolated working directories remain unverified.

**Formation.** Put a local endpoint test beside the model selector. Make loaded tools visible and disable unsupported settings. Adopt branch-specific deletion and recovery tests. Treat the UI as design research and avoid copying GPL code without an explicit licensing decision.

## Gateways

### OpenRouter

[Model metadata](https://openrouter.ai/docs/guides/overview/models) and [pricing](https://openrouter.ai/pricing) provide a catalog for discovery and estimates. Its [PKCE flow](https://openrouter.ai/docs/guides/overview/auth/oauth) authorizes a key against the user's credits. The Standard and Business platform fees shown were 5.5% and 8%. A separately described BYOK threshold and fees apply to upstream keys. Do not apply the platform fee a second time to already purchased credits. Hosted routing implementation and internal sandbox details remain opaque.

[Routing](https://openrouter.ai/docs/guides/routing/provider-selection) supports endpoint selection, parameter requirements and fallback controls. [Residency guidance](https://openrouter.ai/blog/insights/ai-data-residency/) distinguishes routing within Europe from a strict EU boundary. [Fusion](https://openrouter.ai/docs/guides/routing/routers/fusion-router) can dispatch a parallel panel with search and fetch. An analyst identifies disagreements, gaps and blind spots. A final model receives the structured analysis and writes the answer. This offers a baseline for Council. Tool latency, additional recipients and billing can be hidden behind one friendly model label.

**Formation.** Enable by explicit choice. Require an allowlist and evidence that the route meets policy. For a controlled comparison pin one endpoint, disable fallback and request required parameter support. Exclude opaque nested panels when original outputs, dissent or strict reservation are mandatory. Treat policy filtering as one signal alongside the applicable service agreement.

### LiteLLM

The [SDK and proxy](https://github.com/BerriAI/litellm/tree/v1.113.5) normalize providers and can bridge MCP and A2A. At this revision the [Python Router](https://github.com/BerriAI/litellm/blob/v1.113.5/litellm/router.py#L1-L25) delegates routing to a Rust core. [Routing](https://docs.litellm.ai/docs/routing) covers retries, deployment balancing and optional Redis coordination. [Virtual keys](https://docs.litellm.ai/docs/proxy/virtual_keys) constrain model access and track spend with a backing database. [Licensing](https://github.com/BerriAI/litellm/blob/v1.113.5/LICENSE) separates MIT code from enterprise portions.

[Issue 36114](https://github.com/BerriAI/litellm/issues/36114) reports usage undercounting at the aggregation layer on a streaming path. Treat that as a regression test idea. A retry in the gateway multiplied by retries in each client can overspend and make provider attribution ambiguous. A gateway also sees prompts and can retain them depending on configuration.

**Formation.** Accept operator-provided endpoints and restricted virtual keys. Let exactly one layer own route retries. Demand a declared upstream policy and compare usage against provider records. Avoid packaging the proxy until a managed fleet justifies its service and dependency lifecycle.

## Local and remote inference

### Ollama

The [MIT](https://github.com/ollama/ollama/blob/v0.40.22/LICENSE) Go server [scheduler](https://github.com/ollama/ollama/blob/v0.40.22/server/sched.go) queues work and can unload runners to fit the next one. [FAQ](https://docs.ollama.com/faq) documents concurrency, memory scaling and cloud disablement. Model swaps can dominate perceived speed. The December release documents bounded conversation paging to disk specifically for MLX. Do not generalize this behavior to Linux or mistake a cache for durable agent memory.

[Authentication](https://docs.ollama.com/api/authentication) distinguishes a keyless local API from direct cloud calls and authenticated forwarding by the local daemon. [Server code](https://github.com/ollama/ollama/blob/v0.40.22/server/routes.go#L3155-L3218) routes remote models even when the client contacts localhost. A tool proposal from inference should go through Formation policy. The model server has no responsibility for the user's Git branch.

**Formation.** Integrate the HTTP service, avoid auto-downloading weights, separate cold load from tokens per second, and serialize heavy local jobs until measured. Require cloud disablement and verify actual egress boundaries per the [adapter plan](../10-model-provider-integrations.md).

### LM Studio and Bionic

[LM Studio's API table](https://lmstudio.ai/docs/developer/rest) is a counterexample to endpoint interchangeability. Native chat supports state and configured MCP integrations, but its comparison gives custom tool definitions to Responses, Chat Completions and Messages. Native v1 model listing is distinct from load, download and unload. [Token enforcement](https://lmstudio.ai/docs/developer/core/authentication) is optional and off by default. [App terms](https://lmstudio.ai/app-terms) condition integration on published interfaces and restrict redistribution.

[Bionic](https://lmstudio.ai/) adds an agent on MLX and llama.cpp with document editing, computer control and optional cloud. [Its history](https://lmstudio.ai/changelog) records coexistence, an integrated terminal, a beta headless assistant API, tool argument compatibility problems and a fix for child processes surviving cancellation. [Its plan page](https://lmstudio.ai/pricing) shows free local model support and optional $20 and $100 monthly plans. Internal Git conflict handling was not verified.

**Formation.** Support the existing runtime through documented interfaces. Show clearly whether a tool runs on the server. Keep client-controlled history for portable runs. Test cancellation through the entire process tree. Track Bionic as a competing Linux agent workstation.

### vLLM

The [Apache-2.0](https://github.com/vllm-project/vllm/blob/v0.35.0/LICENSE) [serving project](https://github.com/vllm-project/vllm/tree/v0.35.0) supports OpenAI-compatible endpoints, Anthropic Messages and gRPC. Its [V1 scheduler](https://github.com/vllm-project/vllm/blob/v0.35.0/vllm/v1/core/sched/scheduler.py) allocates work under token and cache constraints. [PagedAttention](https://arxiv.org/abs/2309.06180) addresses waste in key/value memory. Continuous batching, chunked prefill and prefix reuse target concurrent traffic. None ensures low interactive latency for one short request.

[Tool calling](https://github.com/vllm-project/vllm/blob/v0.35.0/docs/features/tool_calling.md) depends on server and parser configuration. [Security guidance](https://docs.vllm.ai/en/stable/usage/security/) distinguishes key-protected and unprotected endpoints. The model service needs a private network boundary and narrowly exposed authenticated inference routes. Weights and templates are separate deployment inputs.

**Formation.** Compare warmed shared throughput with isolated first-token latency. Record server version, model revision and parser with each capability profile. Use a controlled server in a home lab or worker pool before considering embedded deployment. Account for idle GPU time when comparing with paid calls.

### llama.cpp

[MIT-licensed](https://github.com/ggml-org/llama.cpp/blob/v1.2.0/LICENSE) native inference with a [server implementation](https://github.com/ggml-org/llama.cpp/blob/v1.2.0/tools/server/server-context.cpp) separates slots and model context. The [server reference](https://github.com/ggml-org/llama.cpp/blob/v1.2.0/tools/server/README.md) documents parallel slots, prompt cache, optional key, multimodal projector, and experimental built-in tools. Server-side file editing and command execution can reach the host if enabled without a separate runtime. The release also develops a chat client. [Issue 30961](https://github.com/ggml-org/llama.cpp/issues/30961) documents a cache restoration edge case under concurrency.

**Formation.** Use a separate inference-only service with built-in tools off. Compare identical prompts and templates with cache enabled and disabled. Embedding via FFI might lower packaging friction for one carefully chosen model but ties driver compatibility, native crashes, memory pressure and model updates to the desktop release. Revisit after profiling.

## Evidence gaps and comparison experiment

Issue reports and release fixes provide examples of failure modes. Their current status varies by deployment and version. Cross-product themes worth testing include lost stream usage, ignored model settings, hidden forwarding, cache pressure, accidental tool concurrency and incomplete cancellation. No complaint frequency can be inferred from this sample.

Use the same permitted plain-text corpus, exact model digest and quantization where available, identical rendered templates and output caps. Start with a cold single request, repeat warm, then run two and four concurrent lanes with identical and disjoint prefixes. Record queue wait, load, first visible token, decode rate, end-to-end p50/p95, peak host/GPU memory, errors, cancellation lag and cost per accepted answer. Separate client, gateway and server timing where available. Report runs without a common template as different conditions. For remote services also capture region, processor chain, cache accounting and billing reconciliation. Profile on the actual Linux machine before naming a fastest backend.
