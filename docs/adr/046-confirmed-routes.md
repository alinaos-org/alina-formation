# ADR 046 · Show which route the owner confirmed

**2026-12-22 · Native preview · B09–B11, B13**

## Decision

Separate [retrospective replay](040-comparison-replay.md) from evidence of actual selections. When the desktop submits a new confirmed Auto route choice, take the chosen destination and annotation from the same current preview. Add an optional typed annotation to the version 2 send or ask request. Store it atomically with the chosen original turn in [schema 22](../../local/src/v22.sql). The local reference of a subscription comparison gets no annotation. Preserve earlier request hashes by omitting absent fields. Leave existing history, manual selections, retries, private follow-ups, branches and discarded previews unmarked.

The annotation records the mode, whether the task was set manually, the baseline origin and, for Quality and Speed, the matched sample count and whether the evidence rule produced a winner. The existing turn supplies task, actual model, start state, observed timing and outcome. Keep no draft, explanation text, quota snapshot, old rating or rejected suggestion in this table. Neither the learning code nor permission checks consume annotations. The [worker](../../local/src/route_notes.rs) validates the shape and destination against the command. Treat this as the desktop's account of its action. It is neither an independently authenticated policy trace nor a grant to start a client.

Show filtered counts per mode, separately labeled personal and exact integer results, and up to 24 recent selections. Stopped starts, unstarted requests and unknown dispatches have separate counts. Only actual, non-stopped starts enter completion rates. Deleting the original deletes its note. Editing a rating changes observed results without changing the recorded selection. User-set tasks are labeled.

## Alternatives and evidence

Replaying current rules cannot reproduce the earlier default model, evidence, quota or operator judgment. Saving every preview would retain unused history. Logging every lane would credit a comparison baseline as a second choice. Preserve one short annotation instead.

The [protocol test](../../scripts/check_route_notes.py) checks upgrade from the previous schema, malformed and incompatible fields, absence of authority, request replay, cap refusal, selected-only counts, filters, project isolation, rating updates and deletion. The [desktop test](../../scripts/check_history_ui.py) uses only scripted clients. No original ratings are inferred from a mode.

## Consequences and reversal

Observed outcomes are selected by the operator, task, quota and available models. Comparing their averages cannot estimate a causal advantage over a rejected choice. Revise the annotation if more than one destination can be chosen per recommendation. Remove it if it changes learning inputs, grants authority, survives deletion of the original or misattributes a manual choice.
