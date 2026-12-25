# 01 · Product vision

**End goal · 2026-12-24.** [Monitorless, keyboard-optional computing](adr/075-monitorless-computing.md) through AI and AR glasses is foundational. Leave the desk, set a goal, let ALINA carry out the work, inspect the result and change direction without opening a laptop or phone. The desktop is one way to use the same project.

**Owner direction · 2026-12-23.** Open a project, define the outcome and let ALINA choose tools, implement, challenge the work, verify and deliver within standing limits. Continue measured improvements in bounded rounds, then sleep until a meaningful change. Prefer eligible cloud resources for heavy work. An offline desktop remains useful without a service. [Project goals and feedback](45-persistent-projects.md) are the first native slice. [Automatic release](adr/074-autonomous-projects.md) requires a configured destination and qualified recovery. [Rattle](46-rattle.md) is an optional research route.

**Formation by Alina**

*Multiple models. One mission.*

Formation is a local-first workstation for deciding, delegating and reviewing work across AI systems. The project is open source under [AGPL-3.0-only](adr/005-license.md). The first user is an engineer on NixOS who wants to carry a project between local inference, hosted models and coding agents without manually rebuilding its context.

## The problem to solve

A design decision can start in a chat, continue in a terminal agent and end as a patch. By then, it may be hard to tell which revision each participant read, what the user actually approved, whether conflicting advice was resolved, or whether a failed action still incurred a charge. Model choice helps at the start. The record of the decision matters afterwards.

**North star.** Count accepted outcomes whose sources, open issues, authority and cost can be reconstructed after restart. Track elapsed time, human review time, corrections and cost per accepted outcome alongside that count. For each glasses configuration, also count complete journeys and the steps that forced a return to another device. More tokens, agents or messages do not constitute progress.

## Three representative jobs

| Job | First action | Valuable outcome |
|---|---|---|
| Choose an architecture | Give two models the same constraints and source spans | A decision with citations, objections and a clear test that could change it |
| Hand implementation to a different specialist | Transfer the approved plan and test criteria to a fresh agent | A patch and check results linked to the same requirement, with known workspace and authority |
| Run a longer investigation | Divide independent questions, cap time and spend, wait for review | A resumable evidence set with explicit gaps and an owner for each next action |

## Product rules

* Start with a single model. Let the user add comparison, sequencing, a reusable Formation, a Council or an autonomous mandate when the task warrants it.
* Choose models per role. A planner, architect, implementer, reviewer, designer and researcher may share a provider or use different ones. Bind them to replaceable routes. A local specialist can remain local even in a mixed team.
* Prefer official subscription access and let the operator choose API billing separately for each provider. Offer [full autonomy](adr/007-autonomy.md) including unattended spending with user-set limits.
* Keep disclosure visible. File access, model execution, permission to act and authorization to spend are separate choices. Preserve disagreements and original responses under the user's retention policy.
* Make a project useful offline with installed local inference. Network features require explicit connections. AlinaOS, the OpenClaw gateway and shared memory remain optional.
* Give each project action a [monitorless path](47-monitorless-computing.md#interaction-contract). Provide a short status first and precise evidence on request. Maintain keyboard access, screen readers and high-resolution desktop layouts for sustained technical work.

## Non-goals for the first release

No new model training, hosted account system, plugin marketplace, unrestricted unattended terminal, full IDE replacement or mandatory cloud. No promise that two providers see identical hidden instructions. No credential extraction. No automatic transfer of client data to a personal profile.

**Assumptions to validate.** The owner values a durable decision more than a faster model switch, accepts some explicit approval friction, and has at least one usable local or authorized remote route. [Market tests](04-market-opportunities.md) and [MVP exit gates](19-mvp-specification.md) examine these premises.

## Optional system edition

A [Formation OS](23-formation-os.md) edition could boot directly on hardware, manage isolated projects and recover independently of the AI services. A separate [kernel study](24-custom-kernel.md) explores designing the OS around the lifetime and permissions of a job. The regular application stays portable and independently usable.
