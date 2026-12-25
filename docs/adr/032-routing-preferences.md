# ADR 032 · Routing preferences

**2026-12-22 · Accepted as a Phase 2 experiment · B09–B11**

## Decision

Extend [ADR 031](031-subscription-routing.md). Classify the draft locally with rules that prioritize requested outputs and task signals. Keep manual correction. Add an optional typed mode to the prompt-free worker request. A missing mode retains Balanced for existing clients. Reject unknown modes.

* **Balanced** uses the lowest remaining percentage plus 15 points for a matching provider.
* **Task first** prefers a matching eligible provider even at a large quota disadvantage.
* **Most allowance** picks the largest remaining percentage without a task bonus.
* **Local only** checks only the selected Ollama model and sends through the tracked single-chat path after confirmation. It never substitutes a subscription.

Code favors Codex and research favors Gemini. Writing and general work use allowance while Claude requires manual verification. Ties keep stable client order. Subscription modes require Ollama and one eligible subscription. Admission, reserve, caps, billing checks, expiry and no fallback still apply. The preference grants no authority to dispatch.

Store the mode alone in the profile's `formation/route-mode-v1.json`. Replace it atomically on selection. When unreadable, surface a warning and use Local only. A failed save affects only the current draft. A changed setting invalidates confirmation and any old preview. A new check remains explicit. Manual comparisons keep their own provider selection and approval.

## Alternatives and evidence

The [benchmark](../28-routing-benchmark.md) found task errors even after tuning and more choices of a scarce subscription with Task first. A universal quality ranking lacks evidence. A learned classifier would require a separate evaluation and could add compute or disclosure. An automatic switch at dispatch could send a question to a different account. Retain the bounded default and explicit confirmation.

## Consequences and reversal

The mode applies across projects in the same local profile. It is separate from the conversation database and its backups. Revisit for per-project policy, independently evaluated model quality, reliable Claude allowance signals or unattended operation. Recheck the classifier on independently labeled examples before claiming broader accuracy.
