# 016 · Compare three completed answers in one project

**2026-12-17 · Experimental for B11 and B12**

## Decision

Let the operator select three completed replies in the active project and save an independent comparison. Use one existing [decision record](013-decisions-and-subscription-imports.md) for the entire selection. The worker copies replies, questions and available usage from storage in one transaction. It records each original chat, turn, source type, model label and local digest. A provider choice selects a saved reply. The operation has no inference or billing step.

Prefer an exact common question across Ollama, Codex and Claude Code. Display different wording before saving and require the explicit comparison action for that case. Matching text does not establish equivalent history, system instructions or billing. Keep manual entries distinct from native session imports.

## Evidence and alternatives

The [signed-in trial](../10-model-provider-integrations.md#signed-in-comparison-trial) produced two valid pairs with one instruction difference. A strict three-way equality requirement would hide that distinction or force an extra request. References to the original chats alone would make a saved decision lose evidence on deletion. Extending the streaming dispatcher would require cancellation and settlement guarantees beyond this review operation.

## Consequences

[Schema 6](../../local/src/v6.sql) stores three ordered sources independently of live chat lanes. Snapshots consume extra space and survive deletion of their inputs. Deleting the snapshot removes its citations and decision. Other chats and exported files remain. A provider change creates a new comparison. The original decision stays with its exact inputs. A deleted input has to be replaced when building another comparison.

[Worker fixtures](../../scripts/check_subscriptions.py) check project isolation, prompt differences, deletion and export. The [desktop test](../../scripts/check_local_ui.py) swaps providers and edits the same decision after restart.

## Reversal trigger

Revisit copying if storage measurements or erasure requirements favor shared immutable records with explicit retention rules. Add live routes separately once authority, provider limits, cancellation and final billing can be verified.
