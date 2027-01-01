# 092 · Automatic model choice

**Date:** 2026-12-27 · **Status:** implemented in Linux preview, headless and in the command line. [ADR 103](103-grok-build-and-preferred-models.md) adds a route and preferences

## Context

The owner had to name who answers and who reviews for every start. The [scorecard](../49-development-workbench.md#let-results-suggest-a-model) could suggest a model and never used it. Most requests in a run are small, and one model for all of them is either too weak for the change or heavier than finding a file needs. The owner may also not know which models a client offers this week.

## Decision

* **The owner can leave the choice open** by naming `auto` as the advisor, the reviewer or both. Naming a model works as before and is never second-guessed.
* **Formation chooses again for every request**, and records the reason in the journal and the evidence.
* **Each route is asked what it offers.** Claude Code answers its `initialize` control request, Codex its [`model/list`](https://developers.openai.com/codex/app-server) request, and the [Anthropic](https://platform.claude.com/docs/en/api/models-list) and [OpenAI](https://developers.openai.com/api/reference/resources/models/methods/list) APIs their list of models. No prompt is sent. A list is kept for a day. Gemini uses the names built into Formation.
* **The lightest model that fits is taken.** Four levels follow the makers' own line-ups. Finding files and reviewing need the first level, everything else the second. A request over 150 KB, or an earlier try that failed, needs one more.
* **The project's own results outrank that assumption** once a model has eight runs. A model whose first changes pass clearly often enough is trusted with changes, and one that clearly fails is not. A clear lead on the scorecard is followed for changes.
* **Among models that fit, the order is:** a plan with room before one at least 80 percent used, included before paid, another company's model for a review, the lighter family, the lower list price where it is known, then the plan with more room.
* **A paid route is used only when the owner names it** in the run's policy. Running out of a subscription, a refusal or an outage never leads to one. With one named, its ceilings hold as before and the reason gives the most the request can cost.
* **Another route is asked only when nothing left this computer.** That counts as a request of the run. A request that left, was stopped or was lost is never moved.
* **A model never reviews a change it wrote,** whichever way it is reached.
* **The owner can fix an exact model for a kind of request.** Nothing stands in for it.

## Alternatives

* **Apply the scorecard's suggestion.** It needs many runs before it says anything, and covers only changes.
* **Let a model choose the model.** It would cost a request each time and its reason could not be checked.
* **Always take the strongest.** It uses a plan up on requests a small model answers as well.
* **Fall back to an enabled API account.** An enabled account allows spending where the owner chose it. It does not say that a subscription may turn into a bill overnight.
* **Keep a list of models in Formation.** It would be out of date after each release. The lists come from the routes, and only the levels are built in.

## Evidence

* [`check_choose.py`](../../scripts/check_choose.py) covers the rules with synthetic clients and a synthetic provider.
* [Two live runs](../benchmarks/2026-12-27/live-automatic-choice.json) of one small goal on the Claude subscription were verified with four requests each. In the first, Formation passed over a Sonnet version without a known price and took Fable. After the fix it used Haiku to find files and review, and Sonnet for the criteria and the change. Two runs show that the choice works, not that it is good.
* The list of the real Claude Code client was read in both runs.
* The Codex request follows OpenAI's documentation, read on 2026-12-28. The real Codex client and both live lists of models were not tried. Neither list's page says whether the request is billed.

## Consequences

* The levels are a starting assumption. They were not measured, and a new model family needs a new version before it is picked.
* Reading a client's list can take up to 20 seconds before the first request of a day.
* The first change of a run counts for whoever wrote it. Later ones no longer count for a second model, because they follow a failure it did not cause.
* A client says how full its plan is only while it answers, so the figure is up to five hours old.
* The window first showed neither this choice nor its bounds. Since later on 2026-12-27 its runs page has both, and the reasons in a run's details. The command line offers `auto` and not the bounds.

## Reversal trigger

Go back to named models if automatic runs are verified clearly less often than runs with one named model over at least 20 runs each, or if one paid request is ever made that the owner had not named.
