# ADR 078 · A direct API route with a ceiling the owner sets

**2026-12-25 · Implemented in the Linux worker and the run window · Checked with a synthetic provider · Three live calls on 2026-12-26**

This applies [ADR 004](004-access.md), [ADR 006](006-provider-policy.md) and [ADR 007](007-autonomy.md) to development runs. Ordinary chats still have no API route.

## Decision

Give a development run two more ways to ask for a reply: the Anthropic Messages API and the OpenAI Responses API. Each is its own adapter and its own choice. Both are off until the owner turns one on.

* **A visible choice.** The owner names the route and the exact model. Every view and spoken line says which account pays. Nothing moves from a subscription to an API, from an API to a subscription, or between providers.
* **A ceiling first.** Each account has a monthly ceiling set by the owner. The existing daily limits for the project and the profile also apply. Before a request leaves, Formation reserves the most it could cost. A request that does not fit is not sent.
* **The bound is computed, not estimated.** Every byte of the request counts as one token at the dearest input price, plus the full output limit of 32,000 tokens. The provider enforces that output limit.
* **Settled from the provider's own count.** A finished reply replaces the reservation with the reported tokens at the recorded prices. A refusal the provider does not bill releases it. When the outcome is unknown, after a stop, a timeout or a lost worker, the whole reservation stays held.
* **Pause on surprise.** A credit, quota or key refusal, use beyond the bound, or an answer from a different model pauses that account until the owner turns it on again. Formation never retries.
* **Keys stay in a file.** The owner gives the path of a private file that holds one key. Or the owner names one entry of a private settings file, as `/full/path#NAME`, so an existing secret needs no second copy. Formation keeps only that entry. It reads the key in the process that makes the call and never prints, stores or logs it. It takes no key from the environment or from another application. The subscription clients still start without any provider key.
* **Prices expire.** Prices come from the providers' pages with the date they were read. After 90 days Formation refuses to spend until they are checked again. A model without a recorded price cannot be used.
* **One model is one opinion.** A model reached through a subscription and through an API counts as the same reviewer.

Requests use no tools, no proxy, no redirect and no stored conversation. Certificates are checked against roots built into the package.

## Alternatives

* **A gateway for every provider.** It adds a processor and hides which account pays.
* **Provider command-line tools with a key.** They add their own context and can pick up other credentials.
* **Rely on the provider's own limit.** It is worth setting too. It cannot be tested here, and it stops at the account and not at the project.
* **Estimate tokens with a tokenizer.** Tokenizers change by model. A byte bound is loose and safe.
* **Release the reservation after a stop.** The provider may still bill work it had begun.

## Evidence

[`check_api.py`](../../scripts/check_api.py) runs the packaged worker against a synthetic provider on the loopback address. It covers success, refusal, a reached ceiling, a timeout, a stop and a restart. That address is used only with a key marked synthetic. Unit tests cover the arithmetic. The seven added TLS packages were reviewed for the [notices](../40-native-notices.md). Prices and error rules were read on 2026-12-25 from [Anthropic](https://platform.claude.com/docs/en/about-claude/pricing) and [OpenAI](https://developers.openai.com/api/docs/pricing).

On 2026-12-26 each provider answered one small live call, and an OpenAI model reviewed a change that Claude had proposed. The three calls settled at $0.011236 in total. See the [status](../../PROJECT_STATUS.md#live-calls). The amounts come from reported tokens and list prices and were not compared with a bill. No live refusal, stop or timeout has been seen.

## Consequences

* Formation's ceiling covers only what Formation sends. Other programs that use the same key are not counted.
* The bound is far above the usual cost, so a small ceiling can refuse a request that would have fitted.
* A held reservation counts for the rest of the month even if the provider billed nothing.

**Reconsider** if a provider changes how it bills an interrupted request, if the bound refuses ordinary work, or if a price page can be read by a program in a supported way.
