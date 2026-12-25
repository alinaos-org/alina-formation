# ADR 055 · Compare subscription answers without a local model

**2026-12-23 · Accepted for the attended Linux pilot · B09, B11, B13**

## Decision

Add a distinct [version 2 request](../../local/protocol.rs) named `ask_subscriptions`. It requires an active project, at least two selected native clients, a caller request ID and explicit confirmation of included usage. Keep the original mixed `ask` request dependent on its verified local model. A local failure never switches the destination. Automatic routing and its history annotations still require the existing local reference.

Keep [scheduler admission](027-subscription-scheduling.md), [included usage checks](029-subscription-qualification.md), cancellation, recovery, receipts and exact decision quotes. The first column can belong to a subscription. Determine confirmation and billing by the saved origin on retry and follow-up. A request replay returns the recorded states. Starting a fresh draft creates a different request.

The desktop accepts a plain JSON draft on standard input through `--subscription-draft`. It takes the project ID, plain prompt and three provider booleans. It accepts no executable, file path field, authorization, billing route or request ID. It neither calls models nor checks usage on open. Reject a different active project. Check usage and submission remain separate actions. Revoke confirmation on edits, provider changes, new checks and visits to Assistants.

## Evidence

The ten original [pilot cases](../../scripts/review_pilot.py) range from 2,017 to 3,889 UTF-8 bytes with both excerpts at this revision. The original composer accepted 1,800 characters. A 6,144-byte live limit fits these inputs. [Worker fixtures](../../scripts/check_subscription_pair.py) verify equal prompts, rejection, idempotent replay, first-column follow-up and retry, export, credits and limits. [Packaged desktop checks](../../scripts/check_subscription_pair_ui.py) start with the first case generated from the public records in an isolated profile. They use scripted clients and a private Wayland display.

## Alternatives and consequences

Forcing a local answer would change a two-subscription comparison. Removing the local field from existing requests would give missing data a new routing meaning. Inline excerpts make the same input portable to separate native chats. They carry no tracked file references in the worker. Keep the source manifest privately and cite the line ranges in the rationale. The two-column screen supports human decisions. Automated four-answer review keeps its original requirements.

## Reversal

Disable this entry point if any supported client needs an unapproved billing route or a first-column native turn escapes admission or recovery. Revisit the separate command if a future version models every participant explicitly with compatible replay semantics.
