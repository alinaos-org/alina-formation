# ADR 050 · Task-specific priorities

**2026-12-22 · Native preview · B09–B11** · Extends [profile preferences](032-routing-preferences.md) and [shadow routing](034-shadow-routing.md).

## Decision

Allow an optional priority for each of the eight task categories. Use the local detector or the user's explicit task correction. A specific choice on the draft takes precedence, updates the existing profile-wide default and leaves task rules in place for the next draft. Saving a task rule on the separate page restores task-based selection. **Use profile** removes the selected task rule. An explicitly Local only profile suspends every subscription priority. Manual comparisons retain their separate choices.

Only the effective priority and task reach the existing engine. A task rule cannot add a candidate, change availability, grant permission or change the eligibility checks. When a corrected or reclassified task would move from a local check to a subscription check, pause before checking clients. Require **Check again** for the current task and draft. Repeating a task click cannot authorize that transition. Entering the editor or changing the priority also clears any prior check and confirmation. Confirmation and sending remain distinct.

Store only task and mode in a short list in `formation/route-tasks-v1.json` alongside the original `route-mode-v1.json`. Missing rules preserve the existing profile. A malformed preference defaults to Local only with a warning. Reject unreadable, non-regular, oversized and duplicate entries. Use private temporary files and atomic replacement. While updating the rules, lock the directory for the brief compare-and-replace operation. A writer with stale preferences must reopen the question. A preference is a draft setting and carries no authority.

## Alternatives and evidence

Storing every priority as a separate project option would couple classification to project identity and require schema migration. An opaque mix of user weights would make a saved recommendation harder to explain. Keep the existing six priorities and a single optional table in the [native shell](../../desktop/gpui/src/priorities.rs). The headless recommendation contract is unchanged.

The [isolated walkthrough](../../scripts/check_priorities_ui.py) saves Research as Local only and Code as Quality, reopens, checks a corrected task, suspends the rule under a Local only profile and clears just one entry. It records launches of the three synthetic clients, including read-only probes. Unit tests cover all tasks, old preferences, invalid files, competing writes and private file permissions. This is a usability extension, with no new inference or claim of improved router accuracy.

## Consequences and reversal

A classification error may apply an unexpected priority. Always expose the task and effective priority. Existing open drafts keep their loaded settings. A different desktop or future OS can use the same typed route request with its own preferences. Revisit profile scope if projects need different policies. Disable automatic overrides if a preference can broaden permission or trigger a remote probe after a Local only decision without a separate check.
