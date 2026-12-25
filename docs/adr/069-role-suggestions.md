# ADR 069 · Suggest one tool for a development role

**2026-12-23 · Accepted for the Linux preview · B11, B14**

## Decision

Keep tool suggestions separate from [handoff review](061-supervised-roles.md) and execution. The desktop classifies the objective locally, reads the [effective priority](050-task-priorities.md) and offers the subscription clients already on the team. Only an explicit check can contact the selected clients. Send the worker a task category, priority, current project ID, recipient flags and an optional exact local model. The command accepts no brief, file, answer, role instructions, decision or approval.

A single development role can have no local reference. In that case [the worker](../../local/src/advise.rs) skips local inventory. An explicitly requested model has to match the unique installed name and digest before any subscription checks. Local only excludes subscription checks. A missing file uses the profile defaults. An unreadable file forces local checks. Reload the effective preference before checking or using a result. Discard the result on change. Keep the existing local reference requirement for chat comparisons.

Show eligibility, quota and task fit. Reuse the static policies, [paired evidence](034-shadow-routing.md) and abstention rules. In the absence of an on-device reference, require two eligible subscriptions in the same project and matching question groups. Quality and Speed remain optional. Claude needs independent manual verification of its credit settings. It receives no automatic recommendation. Exclude all clipboard destinations.

A result expires after one minute. Applying it changes the active role in the editor, clears additional recipients and grants no permission. A separate handoff preview, evidence confirmation where applicable, fresh subscription check and explicit delivery still apply. Persist one [route note](046-confirmed-routes.md) only when staging a matching request. Verify the task, exact choice and lack of extra recipients, then apply the same consistency check in the desktop, worker and archive validator. A changed brief, tool or attachment cancels attribution. A saved task stores no route note or permission.

## Evidence

The [predeclared comparison](../43-role-advice.md) kept prior simulated choices intact before opt-in Quality and Speed were enabled. [Worker tests](../../scripts/check_suggestions.py) exercise eligibility, reserve, credit fallback, model identity, tampering, replay, backup and deletion. [Desktop tests](../../scripts/check_suggestions_ui.py) exercise the complete selection, independent confirmation, preference changes and editing. These are offline fixture checks. They cannot establish live account coverage or superior answers.

## Alternatives and consequences

Always requiring an installed local model would prevent a subscription-only role from asking for advice. Treating a failed model lookup as an omitted baseline could contact an unintended account. Extending the router to all clipboard destinations would imply information the application cannot verify. A suggestion therefore has a narrower scope than manual choice. Learning from signed-in personal use still requires sufficient comparable observations.

## Reversal trigger

Disable the affected suggestions if a probe discloses brief contents, if a failure changes the requested candidate set, if a recommendation grants authority, or if a route note survives an override or is counted as a rating.
