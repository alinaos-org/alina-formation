# ADR 008 · Explore an installable OS and an independent kernel

**Exploration requested 2026-12-16. No production OS base selected.**

Matt wants to investigate installing Formation directly onto hardware and writing an operating system specifically for it. Keep the desktop release independently usable. Share the headless engine contract, job semantics and acceptance fixtures across experiments.

**Proposed sequence.** Use [Formation OS on NixOS](../23-formation-os.md) to test the installation, desktop and recovery experience. Compare Fedora bootc, Arch and a custom Linux userspace. Separately investigate an [original Rust kernel](../24-custom-kernel.md) against a Linux implementation of the same job contract. Consider seL4 if an existing capability kernel meets the goal.

The distribution can deliver a usable machine sooner. A custom kernel gives us direct control of resource delegation and revocation at the cost of firmware, drivers, toolchains, application compatibility and sustained security maintenance. API charges remain an engine responsibility in either design.

**Reconsider** if the Linux control fails an essential requirement, the kernel demonstrates a meaningful measured benefit, or operational costs favor another base. Do not couple the desktop MVP to either experiment. No physical installation, disk modification, kernel development or public release is authorized by this research decision.
