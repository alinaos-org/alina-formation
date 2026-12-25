# ADR 075 · Make monitorless, keyboard-optional computing foundational

**2026-12-24 · Owner requirement accepted · Device design proposed · Linux worker slice implemented**

## Decision

Formation's end goal is to let the owner work through AI and augmented reality (AR) glasses without a separate monitor. A physical keyboard is optional. A complete journey must also work without typing on a virtual keyboard, aiming a desktop pointer or consulting a phone screen. This applies to Formation itself and any [Formation OS](008-formation-os.md). It starts with the first project action and includes recovery.

Keep [Rust and GPUI](010-native-desktop.md) as the primary desktop. Retain full keyboard access, screen readers and large displays for people who choose them. The original keyboard-first brief describes that desktop. New workflows must expose their meaning, controls and results independently of any one interface. This extends [the minimal harness](009-minimal-harness.md) across providers, tools and optional extensions. It brings monitorless interaction into the foundation ahead of the optional P9 integrations.

## Design and boundaries

Design for two independently testable paths. Screenless AI glasses can use short private speech and deliberate controls. AR glasses can show the same state with captions, quiet controls and detail on demand. These are design targets. A phone, local machine or authorized cloud service can supply compute. A compulsory trip to its screen counts as an unresolved dependency.

Keep projects, authority, quotas, receipts, evidence and stop semantics in one headless engine. Use replaceable hosts for hardware, pairing, recognition, private output and authentication. An utterance, gesture, gaze target or model output carries no grant. The [autonomy policy](074-autonomous-projects.md) can continue qualified work without the glasses. Wearing or removing them changes no permissions. [Provider](006-provider-policy.md) and [spending rules](007-autonomy.md) still apply.

## Alternatives

A virtual desktop in a lens retains the need to navigate windows and targets. Dictating into the existing composer leaves review, correction, stop and recovery dependent on desktop controls. A vendor-specific fork would duplicate project state and policy. Each can be an optional convenience. None alone meets the [acceptance scenarios](../47-monitorless-computing.md#qualification-matrix).

## Evidence and consequences

The [private worker](../../local/src/develop/goals.rs) can report goal selection without project text and return one field at a matching revision. The [offline check](../../scripts/check_monitorless.py) exercises this in disposable state. This establishes one interface boundary. There is no qualified wearable, pairing service, speech path or AR client.

Apply [F23](../05-functional-requirements.md) and [N13](../06-nonfunctional-requirements.md) at each phase. A desktop release can describe its actual scope. Qualify each wearable path with real hardware and record any dependency on another interface before claiming the end goal. Existing estimates exclude that qualification.

## Revisit when

Reconsider the proposed interaction or relay if a device cannot keep details private, authenticate the operator, deliver a stop reliably or recover without another display. Keep failed combinations out of the support matrix. Changing the foundational requirement itself needs a new owner decision.
