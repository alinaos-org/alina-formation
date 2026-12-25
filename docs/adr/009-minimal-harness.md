# ADR 009 · One model by default, optional apps and views

**2026-12-16 · Adopted for the offline prototype. The production app format remains open.** [ADR 010](010-native-desktop.md) subsequently selected the desktop toolkit.

## Context and evidence

Matt suggested thinking of the model as the CPU and an app as a skill. This is useful for deciding what to make portable. The analogy has a limit. Different models interpret instructions differently and may lack the context window, tools or output format an app needs.

Read-only inspection of Unharnessed at ce1e178 and its apps worktree at aba8644 found a small set of primitives, an app manifest, inspectable skill instructions and a separate permission boundary in `src/alina_apps.py` and `src/alina_primitives.py`. Formation can use this approach independently. No Unharnessed code, service or app installation is required.

## Decision

1. A new thread begins with one model, a prompt and explicit context. The user can attach an app. Never insert a planner, second model, judge or prior conversations implicitly. Keep provider-specific formatting in adapters.
2. An app can start as plain instructions. A future manifest can declare input types, required capabilities and optional views. Resolve capability mismatches before dispatch. Show whether a route is local, subscription or metered separately from the model. Preserve the input on a route change, subject to a fresh disclosure and cost check.
3. The host owns identity, grants, secrets, reservations, cancellation and evidence. A skill can request a tool. Only the trusted engine or OS broker can authorize its use. A model-produced control cannot change a cap, authorize a transfer or impersonate a trusted confirmation. Full autonomy follows a separately configured policy.
4. Keep visual output optional. Prefer ordinary text when it works. Use fixed host components for structured results. The [checklist experiment](../25-desktop-preview.md#agent-interfaces-and-native-desktops) needs no browser code from the app. An unsupported view leaves the original text available. A headless client can omit views altogether.

The prototype proves packet selection, synthetic streams and a bounded checklist. The operating system can later replace process supervision, windows, storage and credential access behind host interfaces. Rust currently uses the standard library. A custom kernel would need a userspace runtime or a separate protocol implementation.

## Alternatives and consequences

A mandatory multi-agent framework adds calls even to simple tasks. A separate executable per skill binds apps to a host and expands the trusted codebase. A single fixed provider prevents clean handoffs. The small interface instead requires explicit capability tests and fallbacks. The preview uses fixtures and one catalog subset. There is no general plugin loader.

Revisit after measuring representative app tasks. Add orchestration only where it improves completion or evidence quality at equal cost. Reconsider the component subset if repeated tasks require unsupported interactions or a second renderer cannot reproduce them. Keep the [desktop decision](002-desktop.md) independent.
