# 103 · Grok Build and preferred models

**Date:** 2027-01-01 · **Status:** implemented in Linux preview, headless, in the command line and in the window

## Context

The owner asked that Formation use the best model for each job from any provider they have, with included subscriptions before paid APIs. Until now a run could ask three subscription clients, two paid APIs and Ollama. The owner also has a Grok plan. Its client, Grok Build, reaches xAI's models and those of Anthropic, OpenAI, Google and others under one allowance. The owner named Grok 5 for AI research. On 2026-12-31 it was in beta, and neither the plan nor the public API offered it.

## Decision

* **Grok Build is an included route** beside Claude Code, Codex and Gemini, called `grok`. Its model is always named, because its own default can change to another maker's model.
* **It has its own sign-in for Formation,** made with `formation-grok connect`. The owner's usual sign-in is never read or copied.
* **A plan that could start to cost money is not used up.** Grok Build goes on into pay-as-you-go by itself when the owner has that on. Before every question Formation reads the client's own report with `grok usage --json`, which sends no prompt. Nothing is sent from 90 percent on, or once anything extra was billed in the period. With pay-as-you-go off the whole plan can be used. A report that is missing, partial or from an API key also stops the question.
* **The client is an agent, and it only answers here.** Every tool is denied, it has one turn, an empty folder, and no memory, web search, helpers or settings of other clients. An answer that took a second turn is refused.
* **The model that answered has to be the one asked for.** Anything else counts as sent and is not used.
* **What a question leaves in the profile is removed** when it ends. After a crash, the first question an hour later removes it.
* **The maker follows the model's name, not the route.** Claude Opus through Grok Build and through Claude Code is one opinion and never reviews its own change. Two makers' models of one plan can review each other.
* **The owner can prefer a model for a kind of request** by its name or how it begins, such as `grok-5` for finding work. It is taken from the day an allowed route offers it. Until then, and after a try that did not work, the usual choice is made. Unlike a fixed model, others stand in for it. Included routes still come first, so preferring a model never leads to a bill.
* **The command line gains the bounds of a choice,** `--among` and `--prefer`.

## Alternatives

* **Use the owner's own Grok sign-in.** It would mix Formation's questions with the owner's settings and history.
* **Count requests, as for the other clients.** A count says nothing about when a plan starts to bill. The client's report does. A daily count can be added.
* **Rank models by public scores in Formation.** Scores differ between sources and change each month. On the day of this decision one research ranking put Grok 5 first and a general one did not. The owner's preference and the project's own results decide instead.
* **Name Grok 5 as the default for research now.** Nobody could ask it yet.

## Evidence

* [`check_grok.py`](../../scripts/check_grok.py) covers the rules with a synthetic client.
* Four questions to the real client, version 2.0.31, on the owner's plan and usual sign-in, outside Formation: a listing question to `grok-4.7` that ended at its one turn, a sum to `grok-4.7` and one to `claude-sonnet-5-6`, both right, and one that was stopped. The plan reported no extra cost. Their format is what the adapter reads.
* **The whole route has not been tried live in Formation,** because it needs the owner's own sign-in to the new profile.
* [Grok models and prices](https://docs.grok.com/docs/models), read on 2026-12-31, say that during the beta only selected enterprise teams have Grok 5 in the API.

## Consequences

* A question carries about 8,000 to 10,000 tokens of the client's own instructions and takes some seconds longer to start.
* Formation stops a question by ending the client. A helper process that the client starts ended by itself within 20 seconds.
* One question could pass the last tenth of a small plan. The next report would then show what was billed, and Formation stops there.
* Other use of the same plan, in Grok's own apps, can use it up between the report and the question.
* Grok Build has no daily limit in Formation yet. Comparisons in Local chats do not offer it.
* A model whose family Formation does not know is picked only when the owner prefers it.

## Reversal trigger

Take the route out if one question is ever billed beyond the plan, if the client runs a tool in spite of the rules, or if xAI's terms stop allowing its own client to be used this way.
