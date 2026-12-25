# ADR 013 · Cited project decisions and subscription imports

**2026-12-17 · Experimental · B09, B11 and B12.** Extends [local comparisons](012-local-projects-compare.md) under the existing [provider policy](006-provider-policy.md) and [spending rules](007-autonomy.md).

## Decision

Keep one editable decision per saved conversation. Store its title, conclusion, optional disagreement and one to eight references to completed answers within that thread. The worker checks each quote against the original and records the first matching UTF-8 byte range. An edit replaces the current decision atomically. A monotonic revision prevents overwriting another save, including a delete followed by recreation. The UI opens the source text in the editor. Deleting the chat removes its decision. Branches, imported comparison copies and previously exported files have independent lifetimes.

Markdown and JSON exports contain the approved decision fields and cited text, with turn identifiers, model labels, local digests when applicable, offsets and origin. A default title may include the beginning of a question. Check it before export. Markdown renders user and model text as literal blocks. Explicit exports use new owner-only files and never overwrite an existing name.

The operator can compare a completed local exchange with a reply from an external client. **Copy question** puts only the chosen prompt on the system clipboard. The user decides whether to paste it and submit it in a separate client. No conversation history, credentials or API dispatch go through that action. The new comparison stores a copy of one local exchange and the external answer. Imported conversations are read-only for inference. Branch from the local answer to continue. Neither the original local history nor the external client's added context is necessarily reproducible.

For the first connector use the installed Codex App Server to read one user-selected personal thread in a dedicated profile. Accept a ChatGPT sign-in, one completed OpenAI turn, the exact question as a single text item and one final answer. Reject unexpected actions. Drop reasoning and commentary. Treat the model name as session metadata. A supplied ChatGPT or Claude answer is explicitly manual. No import establishes historical billing or answer quality.

## Alternatives and evidence

* A detached copy of every cited answer could survive deletion but would retain extra personal data. Store offsets in the existing database and copy only selected text into explicit exports. A version archive is deferred until a retention and erasure policy covers it.
* Direct dispatch could remove the manual step. [Provider research](../10-model-provider-integrations.md#subscription-import-trial) records the potential for automatic credit consumption and the limits of account metadata. The reader has no generation method. It uses the official client over standard input and output, with network isolation, an empty environment except for the executable path and profile locations, and a bounded process lifetime. The interactive native client has a separate process and its own billing and retention.
* The [worker checks](../../scripts/check_decisions.py) cover incorrect and stale citations, Unicode offsets, denial, mixed provenance, deletion and scoped export. The [desktop checks](../../scripts/check_local_ui.py) exercise the project index, restart, edited excerpts and imported answers. See [current status](../../PROJECT_STATUS.md) for the distinction between fixture and live tests.

## Reversal triggers

Revisit the single decision per thread when a review needs multiple independent outcomes. Revisit imports when the official thread format changes. Qualify managed generation separately once enforceable spending, action isolation, cancellation and account controls satisfy B09. Require a funded trial for paid usage.
