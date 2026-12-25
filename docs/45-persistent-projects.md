# 45 · A project that keeps working

**Product decision and research · December 23, 2026 · Pacific time.** The owner chose bounded improvement after success, automatic deployment for release-configured projects and automatic use of Rattle where beneficial with an override. [The goal editor](adr/073-project-goals.md) works in the Linux preview. [The unattended system](adr/074-autonomous-projects.md) is a design. All linked external sources in this chapter were read on December 23.

## What opening Formation should feel like

**2026-12-24.** [Pick up this project from AI or AR glasses](47-monitorless-computing.md#a-project-away-from-the-desk). The same goals, verification records, latest feedback and standing limits must follow the project. Removing the glasses ends private output. Whether a project continues depends on the existing mandate. Keep a spoken or quiet alternative to each desktop action below.

Select a project. Tell ALINA the outcome once. The default screen has the project list, one conversation, a short status line and one composer. It should answer three questions at a glance. What are we trying to achieve? What improved, with what evidence? What is happening next?

For example, start **Logbook** with “Cut the time to parse large logs by 20% without losing errors.” ALINA derives examples and checks, measures the current version, locates the expensive part and compares alternatives. A fast change that accepts invalid records is discarded. The evidence view shows why. The project can still pursue another candidate without asking the owner to choose a model, read a patch or approve each experiment.

Later, type “Keep peak memory below 96 MiB, even on nested input.” This amends the goal. Old measurements remain visible under their original criteria. They no longer qualify a result. Rerun the affected checks against the current build before selecting a replacement. The previous version may already satisfy the new limit. This example is illustrative. The actual [byte-search experiment](46-rattle.md) measures a smaller workload.

The main actions should be **Give feedback**, **Pause** and **See evidence**. A sleeping project shows the reason and the event that would restart it. Settings contain priorities, permitted locations and tools, language, resource ceilings, release target and rollback. Put comparisons, the team editor, proof details and logs behind the evidence view. The owner can go deep without becoming the scheduler. The [Codex project list](https://learn.chatgpt.com/docs/projects?surface=app) and [Claude Code desktop](https://code.claude.com/docs/en/desktop) are useful references for that familiar project and conversation layout.

## What works in the native preview

The [GPUI editor](../desktop/gpui/src/develop/goals_view.rs) keeps up to 12 goals in each project. One is active. Select **Goals** in Local chats, press **F7** in a Develop brief or launch with `--goals`. Use **Save & use** to attach the outcome, verification, latest feedback, target and language preference to future Develop previews. Changing it invalidates an earlier unsent preview. Previously shared answers keep their original context. Pausing a goal removes that context from new briefs. It does not cancel any running job.

![Two sample project goals and the development settings in the packaged Linux app](previews/native-goals-demo.png)

Run the [offline example](../README.md#try-project-goals-offline) with `--measured` for four [measured profiles](previews/native-goals-measured.png). The desktop displays the median time for each program, the sample count, the upper time ratio and the required threshold. Auto keeps Rust in all four. Changing the outcome, success test, feedback or workload clears the edited goal's comparison. A target change clears every comparison in the project when saved. These are recorded experiments on synthetic inputs. The desktop cannot measure a new project by itself.

Use `--feedback` to inspect [a second revision and its recorded decision](previews/native-goals-feedback.png). The example project requires Rattle for research. The initial wide implementation was fast on long searches, yet regressed on early matches. A new constraint protecting short and early cases caused the runner to try a hybrid. It missed two limits. The original scalar implementation stayed in place. The desktop keeps observations in a separate task so that evidence cannot rewrite the goal.

**Start from goal** fills an empty task brief. **Team templates** highlights **Optimize a kernel** when the goal fits a Rattle experiment. A saved team stays intact until a copy is explicitly chosen and saved. The six roles separate the specification, challenge cases, optimization, proof, measurement and independent review. They can be assigned to any supported destination. A role is an assignment. Two roles on the same model do not count as independent evidence.

![The optimization roles in the native template gallery](previews/native-goals-optimization.png)

| Need | Controls |
|---|---|
| Create or switch | Ctrl+N creates a goal. Ctrl+Page Up and Ctrl+Page Down browse saved entries. |
| Edit and activate | Ctrl+1, Ctrl+2 and Ctrl+3 focus outcome, verification and feedback. Ctrl+S saves and activates. |
| Change language policy | Ctrl+P shows settings. Ctrl+R cycles Auto, Required and Off. Ctrl+T cycles the project target and Ctrl+M changes the goal's workload. |
| Clear active context | Ctrl+0 pauses. Ctrl+D twice removes the selected goal. Escape cancels confirmation. Unsaved edits require a second Escape to discard. |
| Prepare work | In a blank brief use Ctrl+E, then Ctrl+I to inspect the suggested team. Ctrl+6 previews the optimization team in the gallery. Ctrl+Enter loads a copy in the gallery or previews outgoing text in the brief. |

See the [narrow view](previews/native-goals-narrow.png), [saved brief](previews/native-goals-brief.png) and [reviewed text](previews/native-goals-handoff.png). An active goal uses part of the 6,144-byte handoff allowance and requires evidence confirmation. Oversized packets are rejected without silently dropping text. Credentials and private paths do not belong in these fields.

Today a new handoff is the reminder. It reads the saved goal even after a desktop restart or a tool change. There is no background wake service. The preview cannot run submitted code, promote a candidate or deploy. It never injects goals into unrelated chats.

## One goal across different tools

[Codex goals](https://developers.openai.com/cookbook/examples/codex/using_goals_in_codex) describe an outcome that can span turns in a thread. [Claude Code goals](https://code.claude.com/docs/en/goal) are scoped to one session. Keep the canonical goal in Formation so replacing the tool or starting a clean reviewer thread cannot lose it. Pass each tool only the active revision's necessary context and its next assignment. Keep the model free to choose how to solve the task within its authority.

| Existing Develop destinations | What the Linux preview can do | What remains separate |
|---|---|---|
| Claude Code, Gemini through Antigravity, Codex | Prepare the same goal for an attended text handoff. Check each route and confirm included usage before a send. | Subscription availability, unattended access, model choice, writing files and compute all need their own checks. |
| Ollama | Use an explicitly selected local model with the same packet. | Local CPU, RAM and model use require their own permission. Local work is optional. |
| Grok Build, Cursor, GitHub Copilot, OpenCode, Unharnessed, Claude Desktop, ChatGPT, Gemini CLI, Other | Preview and manually transfer the selected text. Returns remain unverified. | No imported session, credentials, managed continuation, confirmation of billing or proof of execution. |

The [worker test](../scripts/check_goals.py) compares the goal field across these 13 recipients. It also checks that changing selected Rattle source, specifications, proof files or Bazel rules blocks a stale transfer. This is packet compatibility. The nine manual paths cannot participate in a hands-off loop today. An assistant directory entry is also distinct from an adapter.

Use a typed adapter for every route. Discover supported input, tools, identity, cancellation, usage reporting, context retention, execution site and recovery. Preserve the smallest useful interface. [ACP](https://agentclientprotocol.com/get-started/introduction) can bridge editors and agents. [MCP](https://modelcontextprotocol.io/specification/2026-07-28) can expose resources and tools. Neither protocol, by itself, establishes spending permission or deployment eligibility. Keep a direct, single-model route for simple work. More models must earn their time on checks and counterexamples.

## The unattended loop

The following behavior is proposed. Each project has one active goal revision, a prioritized queue, an accepted artifact and independent evidence. A durable coordinator owns sequencing and limits. Models own the technical choices.

1. **Define success.** Turn a request into observable behavior, allowed changes, hard constraints and a ranked objective. Separate latency, throughput, peak memory, energy, build time and operating cost. Never trade a hard limit for a faster mean. If a target is underspecified, retain the conservative baseline and explore reversible candidates.
2. **Qualify the checks.** A model working from the goal and examples produces the tests, oracle and formal claims. A different context tries to break them before seeing a proposed solution. Pin the evaluator and inputs outside the candidate's writable area. Seed critical defects and require every one to be caught. Record additional defect coverage and blind spots. A proof of the wrong claim still fails the project.
3. **Generate alternatives.** Profile the accepted baseline, find the actual bottleneck and try a different algorithm, representation or work partition first. Dispatch only useful independent candidates. Run builders and tests on isolated, resource-limited workers. Keep the harness small. Avoid mandating a meeting between models for every task.
4. **Review by outcome.** Check fresh inputs, fixed examples, differential behavior except for the intended change, formal verdicts where applicable, real target costs and end-to-end regressions. The incumbent can be wrong, so preserve an independent oracle. A reviewer receives the goal, artifact and evidence without the author's persuasive summary. An unresolved counterexample triggers another test or repair. Agreement alone never authorizes acceptance.
5. **Keep or release.** Record a reproducible artifact and its evidence, including failed alternatives. With standing authority a passing candidate replaces the project's private verified version. Only a project configured for releases can advance through a qualified canary to its named destination. Recheck the exact bytes, health signals and rollback at every transition.
6. **Continue or sleep.** After success, spend a bounded amount of spare capacity on further gains. Retain the best result. Sleep on a plateau or at a ceiling, with the reason visible. No messages to a model just to ask whether it has more ideas.

The [AlphaEvolve study](https://deepmind.google/blog/alphaevolve-a-gemini-powered-coding-agent-for-designing-advanced-algorithms/) motivates search with machine evaluation. Anthropic’s [long-running harness study](https://www.anthropic.com/research/harness-design-long-running-apps) separates creation and evaluation, and its [agent evaluation guide](https://www.anthropic.com/research/demystifying-evals-for-ai-agents) considers the resulting state as well as the trace. These are design precedents. They provide no measured benefit for Formation itself.

## When it should wake up

Proposed trial settings below are engineering choices. They do not configure the current installation or grant a budget.

* Try up to eight distinct candidates in a post-success round. Stop earlier after three consecutive attempts without a qualifying improvement, 30 minutes of compute, an owner stop, a checker failure, or a lower project, account or device limit. Failed or interrupted attempts consume their reserved allocation until the outcome is known. A lower allowance always wins.
* For a latency trial, use 5% as an illustrative minimum gain with a conservative upper bound on the paired time ratio at or below 0.95. Require unchanged correctness and no breach of the project's memory and tail-latency constraints. A goal requiring 20% is still incomplete at 5%. A useful intermediate result can become the next baseline without changing the original success threshold.
* Set aside fresh confirmation inputs. Expose only bounded diagnostics. Once confirmation results influence the next proposal they become development evidence. Rotate the inputs and keep a separate audit sample. [Adaptive holdout reuse](https://arxiv.org/abs/1506.02629) can bias repeated evaluation.
* Keep successful, waiting, blocked, paused and recovery states distinct. A project can meet the goal and still have a limited improvement round. A project with unmet goals can run out of authorized work and must report that fact. No timer may revive a stopped project.

| Event | Response |
|---|---|
| Owner revises the goal | Advance the revision, retire older pending comparisons, preserve historical evidence and re-evaluate the new contract. |
| A benchmark, CI check or health signal regresses | Deduplicate by source and revision. Reproduce the regression and reopen only affected work. |
| Relevant source, hardware, qualified model or verified workload changes | Compare the new condition with the one that put the project to sleep. Start at most one bounded round for that change. |
| Included capacity returns | Recheck payer, eligibility and remaining project allowance. Resume an eligible quota wait. Do not restart a sleeping optimization loop. |
| A tool emits another message or the project writes its own report | Record it as evidence if useful. Do not start a new round. |
| A worker vanishes or a release result is uncertain | Fence the old lease and reconcile the external receipt before any retry. A stop request, confirmed shutdown and final billing are separate observations. |

The [offline round experiment](46-rattle.md#experiment-4--when-to-stop) implements the two decision functions and exercises restart, goal changes and duplicate events in a disposable journal. The [feedback experiment](46-rattle.md#experiment-5--feedback-changes-the-decision) tests how a change to the objective alters a measured choice. Neither runs background work.

## Cloud by preference, local by choice

Put the desktop, offline state and compact evidence on Nova. Move compilation, large repositories, proof checking, tests, candidate search and long-lived sessions to eligible remote resources. Cache immutable dependencies by target, toolchain and source identity. Do not reuse arbitrary build or proof caches across trust boundaries. Avoid copying entire sessions or large artifacts back to the laptop. Keep source recovery and private exports possible without any particular cloud.

Local verification illustrates the resource cost. The three [recorded clean runs](benchmarks/2026-12-23/goals-verification.json) took 511, 521 and 649 seconds, including builds, seeded failures, correctness checks and timings. During the feedback build, one compiler process alone reached at least 8.4 GiB of resident memory. The separate development cache used about 2.1 GiB on disk. These are single-machine observations. They exclude other processes and do not establish minimum requirements or a comparison to cloud performance.

A remote model alone does not move a compiler off the laptop. Model allowance, runner time, persistent storage, transfer and the always-on coordinator are separate resources. Admit only routes with matching capabilities and an independently verified included allowance for all of them. A spent or ambiguous route waits. No automatic change of payer, local fallback, provisioned resource or account setting is implied.

| Route | Observed distinction | Decision for Formation |
|---|---|---|
| Codex | [Local project schedules](https://learn.chatgpt.com/docs/automations?surface=app) require an available machine and project. [Cloud environments](https://learn.chatgpt.com/docs/environments/cloud-environments) provide separate task workspaces. | Test a hosted checkout and its allowance separately from a local client. |
| Claude Code | [Cloud schedules](https://code.claude.com/docs/en/routines) can run on schedules and events, use subscription allowance and may use enabled overage. [Cloud sessions](https://code.claude.com/docs/en/claude-code-on-the-web) have their own execution environment. | Consider a bounded hosted assignment only after identity, credit fallback, permissions, cancellation and usage reporting are qualified. |
| Gemini | [Antigravity Remote Agents](https://antigravity.google/docs/remote-agents/) distinguishes hosted execution from controlling an existing machine. [CLI credit controls](https://antigravity.google/docs/cli/credits/) govern the CLI path. | Never infer hosted eligibility from an installed CLI. Verify the chosen remote account and reset behavior. |
| Grok Build | [Model pricing](https://docs.grok.com/build/agents-window/models-and-pricing) distinguishes included models from third-party models funded by credits. [Usage-based charges](https://grok.com/help/account-and-billing/overages) are another check. | Keep the [Mac lab](39-mac-lab.md) limited to its existing scope. Require explicit Mac target support and included machine usage before any future unattended iPhone build. |

For a project that must keep working with Nova off, select one authorized always-on coordinator. A local-only project resumes on its next launch. Use the existing journal as the first comparison point against [Temporal's event history](https://docs.temporal.io/durable-execution), [message passing](https://docs.temporal.io/encyclopedia/workflow-message-passing) and [retryable activities](https://docs.temporal.io/activity-definition). No workflow service dependency is chosen. Keep a unique action identity, project and policy versions, attempt limits, lease generation and durable receipt across reconnection. A local checkout or worktree by itself cannot contain an untrusted program.

## What automatic deployment means

For a release-configured project the standing policy names the repository, environment, authorized operation, artifact format, limits, health checks and last recoverable version. Give the build worker no release credential. A separate service verifies the same artifact digest, current goal and baseline, independent checks, provider rights and active grant. It can promote that build through a small canary, compare health to the incumbent, roll back a failure and record the result. Do not rebuild after verification. No second deployment after an uncertain acknowledgement.

If the target, authority, platform, evaluation scope or rollback is missing, retain the best private result. A newly enabled release policy does not retroactively deploy a previous candidate. For example, an algorithm first explored in Rattle may inform an independently built Rust implementation. The Rust executable needs its own verification, measurement and release checks. It inherits no proof from the Rattle experiment. Failed or unsafe irreversible migrations need a separate, explicitly qualified path. Rattle's current upstream warning excludes it from production releases. Re-evaluate that eligibility separately from benchmark performance. No deployment, push, hosted worker or schedule was created for this study.

## Independent review and resulting changes

A single explicitly requested review ran on December 23 through the included Claude Code plan. The client reported `claude-fable-5-2` for the completed turn. It received a short anonymized design description in an empty directory with tools and session persistence disabled. No checkout, credentials, personal conversations or generated code were supplied. Fable treated the language as an opaque checker. The Rattle findings come from the primary sources and local builds in [the separate experiment](46-rattle.md).

| Fable 5.2 critique | Design response |
|---|---|
| A system that requires hosted capacity may have no eligible route. | Report the missing resource and actual location. Keep a working offline mode and test one hosted path before building a cloud fleet. |
| A weak evaluator can reward broken software. | Derive criteria from owner intent, challenge them with known defects, isolate them from the builder and compare against independent behavior. Do not accept an arbitrary aggregate pass rate if a critical defect escapes. |
| Repeated testing teaches the model the answers. | Cap feedback, rotate confirmation sets and measure the difference on fresh cases. |
| Reviewer independence can be overstated. | Prefer a different model family where available. Disagreement prompts more checks. Require outcome evidence even with unanimous reviewers. |
| Self-edited goals and endless attempts mask failure. | Separate owner revisions from observations and proposals. Preserve the original baseline, numeric stop rule, last verified result and wake condition. |

Fable recommended starting with a private verified result and an owner-provided check. The owner wants model-written reviews, little intervention and automatic release for configured projects. Keep private qualification first. Models may write and test the checks from the goal and independent examples. They cannot authorize a relaxed requirement. Make the eventual release decision automatic within a qualified standing policy.

The included-plan check was consistent before and after the turn. Usage credits and fast mode were off. No API key, prepaid credit, overage, plan change or paid extra was used. Displayed usage is rounded, so this does not establish zero consumption. See [Fable on Claude plans](https://support.claude.com/en/articles/15424964-claude-fable-models-on-your-plan), [plan authentication for headless Claude Code](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan) and [fast mode](https://code.claude.com/docs/en/fast-mode).

## Next proof of usefulness

Use one small, disposable project with a known regression. Reproduce the failure, qualify the evaluator, improve a private candidate, change the goal mid-run and show that stale work loses. Kill the coordinator at each handoff, replay a duplicate completion, interrupt a worker and delay a release acknowledgement in a simulator. Repeat with no eligible route, a limit reduction and a full stop. Only then run an isolated 48-hour trial with no owner input. Score actual verified outcomes, owner interruptions per success, erroneous promotions, reverts, compute per gain and Nova's peak memory and disk use. Compare equal work locally and remotely. None of those future trials has been represented as complete.
