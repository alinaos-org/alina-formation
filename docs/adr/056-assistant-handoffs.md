# ADR 056 · Personal assistants and Grok Build

**2026-12-23 · Accepted for manual desktop handoffs · B09, B11**

## Decision

Treat a personal assistant as a destination with its own accounts, permissions and continuing activity. Treat Grok Build as a coding tool with a choice of execution environments. Keep both outside the answer scheduler, allowance ranking, verified accuracy and comparison history. The [desktop directory](../../desktop/gpui/src/assistants.rs) has no provider credentials or API client. It keeps an independent, temporary draft per entry and can copy an explicitly reviewed brief. It adds no project context or previous messages. Fixed web links open only on request without any task parameters.

For iPhone work, prepare a simulator brief and optional macOS settings. A separately confirmed action asks the installed NixOS Grok Build editor to open a new window with installed extensions disabled. Grok Bot has its own confirmation and opens without arguments. Neither fixed launcher receives a project folder, command supplied by a user, prompt, API key variable or standard input. Its account and background activity remain under the editor's own controls. There is no cloud submit action, repository change, signing, publication or remote permission grant.

## Evidence and alternatives

See the [product and local command checks](../38-assistants.md#evidence-and-limits) from 2026-12-23. The [macOS beta](https://docs.grok.com/build/agents-window/cloud-agent/macos) includes Xcode and Simulator on eligible plans. [Model pricing](https://docs.grok.com/build/agents-window/models-and-pricing) and available allowance still matter. The [Cloud Agents API](https://docs.grok.com/build/agents-window/cloud-agent/api/endpoints) documents key-based access. The installed terminal client describes automatic pushes of local changes during cloud submission. Neither route is appropriate for this no-spend, no-push pilot.

A model picker would hide persistent context, external actions and cloud execution. A browser embedded in Formation would add a second authentication surface. Keep the initial interaction explicit and usable offline. A copied instruction cannot enforce a provider's billing or behavior.

## Consequences and reversal

Existing subscriptions and logins stay unchanged. Participation in an answer comparison requires an independently qualified adapter. Reconsider managed handoff only when we can bind a supported account, included model, remaining allowance, credit veto, exact transferable inputs, machine and permissions to a request. Require a receipt, stop and reconciliation semantics and separate consent for repository changes, signing and distribution. Disable an external shortcut if its launch behavior changes.
