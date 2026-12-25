# ADR 044 · Optional author notes on a saved decision

**2026-12-22 · Accepted for the native preview · B12, F08**

## Decision

Add four optional fields to the existing decision editor. Use them to explain the rationale, alternatives considered, open questions and acceptance evidence. Keep disagreement and exact citations in their existing fields. These are author entries. An acceptance note is a claim to check. It supplies neither a signature nor a verified accuracy label, routing signal, instruction to a provider or authorization. No reviewer fills the fields automatically. An existing decision's notes remain visible and editable in the draft for a proposed replacement.

[Schema 21](../../local/src/v21.sql) stores a typed set of strings with the current decision. Validate each at 2,000 characters. The same revision check, transaction, backup and deletion rules apply. A client omitting this extension retains the current values. Explicitly saving empty fields clears them. No independent log survives removal.

Keep the brief JSON and Markdown exports unchanged. Exclude these fields by default from detailed exports too. **Include decision details** in the [reviewed export](039-reviewed-evidence-export.md) opts in separately from the question. Bind this choice to preview and save. Check the final content, since an author could copy sensitive text into any field. Markdown indents author text literally. The optional JSON object is named `decision_details`. Existing external files remain outside local deletion.

## Alternatives, evidence and reversal

One unstructured conclusion made it difficult to distinguish a rejected alternative from a remaining question. Mandatory fields would slow short reviews. Generating fields from a model's private reasoning would create unsupported attribution. A second editable notes database could outlive its source. The [worker trial](../../scripts/check_details.py) exercises edits, stale revisions, older clients, export inclusion, altered tickets, restoration and erasure. The [native trial](../../scripts/check_details_ui.py) covers the keyboard, resize, save, reopen and export workflow.

Retain the previous decision and export contracts if another client cannot preserve this extension. Revisit structured acceptance evidence with independently verifiable references before using it for any quality decision.
