# 100 · Models on the owner's computer answer runs

**Date:** 2026-12-29 · **Status:** implemented on Linux. Extends [077](077-development-workbench.md), [092](092-automatic-model-choice.md) and [094](094-another-computer.md)

## Context

A development run could be answered by a signed-in subscription client, an API account or a person. Somebody with none of the first two could not see a run through. A second computer needed its own sign-in before a model could answer there. Formation already talks to Ollama for chats, over one fixed address on the same computer.

## Decision

`ollama` is one more route for a run's requests, beside the clients and the API accounts.

* **It is asked only where the owner said so.** They name it, or allow it for an automatic choice. The `formation` command also takes it when nobody else is connected, and says so before it asks. It never stands in for another route.
* **Nothing leaves the computer.** The address is fixed, redirects and proxies are off, and Ollama must report that its cloud features are disabled. On [another computer](094-another-computer.md), the Ollama there answers.
* **The shape of a reply is enforced while it is written.** [Ollama takes a JSON schema](https://docs.ollama.com/api/chat). File and check names are limited to the real ones. This only decides how an answer is written. The run still checks every field and measures the change with the owner's checks.
* **A request shows no example answer.** Small models hand an example back as if it were their own. The task is told in plain words with the goal last, and the enforced shape does the rest. It offers one kind of edit for each reply and no way to decline, because small models declined work they could do.
* **A request fits or leaves out whole files.** Formation asks how many tokens the model holds, uses at most 32,768 of them and names each file it left out. It tells Ollama to refuse a request that is too long. That is the [`truncate` field](https://github.com/ollama/ollama/blob/main/api/types.go), read on 2026-12-29.
* **One model is one opinion.** A model cannot review its own change, also under a second name with the same digest.
* **Formation assumes little of it.** An automatic choice rates such a model as the smallest kind until the project's own results say more.

## Alternatives

* **Any server with an OpenAI-compatible address.** It would reach more programs. It also brings an address and a key that the owner must judge, and no way to see that a model is local. It can be added as its own route.
* **Run a model inside Formation.** One program less to install, and a large new part to keep fast and safe on every graphics card.
* **Take it automatically when a subscription is paused.** A weaker model would then do work the owner gave to a stronger one, without being asked.

## Consequences

* A run can go from its goal to a verified change without an account, a cost or a network.
* Small models fail often. The checks and the independent review decide, as for any other author.
* A long request can take minutes on a processor. A stop does not wait for the model.
* A version of Formation from before this cannot take a run that names this route.

**Reversal trigger.** Replace the fixed route if Ollama can no longer show that a model is local, or if owners mostly run something else.

**Evidence.** [`check_own.py`](../../scripts/check_own.py), with a synthetic Ollama. Three [trials with real models](../benchmarks/2026-12-29/own-model.json) of about 0.6 billion parameters on a virtual machine: the first, with an example in each request, passed no owner's test. The last passed one of three. One [trial with a model of 7 billion](../benchmarks/2026-12-31/own-model.json) passed two of three and a repeat none. An edit that adds to a file was offered to it in two wordings, was never chosen in six first attempts, and was left out. [Project status](../../PROJECT_STATUS.md) lists the results.
