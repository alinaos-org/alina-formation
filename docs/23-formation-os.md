# 23 · Formation OS on physical hardware

**Foundational requirement · 2026-12-24.** A [monitorless](adr/075-monitorless-computing.md) system needs a trusted console through the glasses before desktop launch, including pairing or replacement, unlock, network setup, exact disk identification, explicit destructive confirmation, offline recovery and rollback. Provide a local means to stop work even if the model or display fails. Test loss of the device or network during setup on disposable targets. Fail safely if scope or identity cannot be established. Record any firmware step requiring another screen or keyboard as a gap on that machine. The original desktop trial and estimates below exclude this additional qualification.

**Feasibility study · 2026-12-16.** Matt requested two investigations. Can Formation be the system installed directly on a machine? What if we write the operating system specifically for Formation, including its kernel? This chapter evaluates the first and [the kernel study](24-custom-kernel.md) develops the second. Both remain design options. No image, kernel or installer has been built or booted.

## What the operator would experience

Boot a USB drive on a blank computer. Choose **Try Formation**, **Install** or **Recover**. A live session can inspect the display, keyboard, audio, network, storage and GPU without modifying internal disks. Installation creates a persistent system that boots independently after USB removal. Login opens Formation as the primary workspace. A project can have its own windows, terminal, tools, local inference and isolated workers. A system panel handles network, display, power, accounts, updates, jobs and recovery.

The useful difference from autostarting an app is control over the complete lifecycle. A project can request a reproducible development environment, an isolated worker with enforced resource limits and local inference without manually connecting host services. An independent system supervisor can stop work if the UI hangs. A recovery session must work when the engine, inference service or network fails. The ordinary desktop edition continues to run on existing operating systems.

## Base-system choices

All external sources accessed 2026-12-16. Capabilities in the evidence column come from upstream. Fit and cost are engineering judgments.

| Path | Upstream evidence | Fit and remaining work |
|---|---|---|
| **Formation distribution built with NixOS** | [Bootable ISO tutorial](https://nix.dev/tutorials/nixos/building-bootable-iso-image.html), [installation manual](https://nixos.org/manual/nixos/stable/), [generations](https://wiki.nixos.org/wiki/NixOS) and [VM tests](https://nix.dev/tutorials/nixos/integration-testing-using-virtual-machines.html) | Best first trial for the existing Nix and Hyprland target. Share one pinned package and system module between live media, installed system and CI. We still own install UX, offline closure, recovery, hardware testing and updates. |
| Fedora-based bootc image | [bootc](https://github.com/bootc-dev/bootc) delivers transactional host updates through OCI images. [Image Builder](https://github.com/osbuild/image-builder) and [Bluefin](https://github.com/ublue-os/bluefin) are relevant tooling and desktop precedents. | Strong alternative for centrally distributed signed images and managed fleets. Requires an image registry or equivalent delivery, compatibility tests and a plan for mutable state. Compare if Nix build or update operations become burdensome. |
| Arch-based distribution | [mkarchiso](https://man.archlinux.org/man/extra/archiso/mkarchiso.1.en), [archinstall](https://github.com/archlinux/archinstall) and [rolling releases](https://archlinux.org/about/) | Flexible installation and current packages. Own coherent package snapshots, tested upgrades and a reliable recovery strategy. Useful onboarding precedent. |
| Own Linux userspace and image | [Buildroot](https://buildroot.org/downloads/manual/manual.html) can generate a toolchain, root filesystem, kernel and bootloader for embedded targets. | Attractive for a dedicated headless worker appliance. A general workstation adds desktop packaging, hardware discovery, browser updates and a full development toolchain. |
| Original kernel and userspace | [Kernel design and alternatives](24-custom-kernel.md) | Maximum control over isolation and accounting primitives. Device support, compatibility and a usable desktop become core engineering responsibilities. Start with a narrow experiment. |

**Recommendation.** Prototype a Formation-branded NixOS system with its own installer, desktop session, policy services, update channel and recovery tools. Keep the application, OS modules and experimental kernel independently buildable. No dependency on AlinaOS, an external gateway, a hosted login or a working network for boot and recovery. For a familiar workstation offer Hyprland, Kitty, Zsh and Neovim. Make any Home Manager profile optional and avoid importing the operator's personal dotfiles into a public image.

## System design

```mermaid
flowchart TD
  Firmware[UEFI] --> Boot[Boot menu]
  Boot --> Base[Current or previous system generation]
  Boot --> Rescue[Independent recovery console]
  Base --> Session[Wayland session and Formation desktop]
  Base --> Admin[System services and update manager]
  Session --> Engine[User engine and durable journal]
  Engine --> Meter[Policy and spending ledger]
  Meter --> Local[Local inference service]
  Meter --> Remote[Approved remote connections]
  Meter --> Supervisor[Restricted worker supervisor]
  Supervisor --> Jobs[Isolated workspaces]
  Rescue --> Stop[Stop workers and disable paid dispatch]
```

* **Stable foundation.** Pin a release manifest with a system revision, packages, kernel, device profile, application version and compatible database range. Qualify at least one reference system. Separate boot-critical services from the graphical client. A failed agent cannot prevent login.
* **Authority.** Run model and UI code unprivileged. A narrow supervisor provisions workers and enforces CPU, memory and storage limits. Keep installer, signing keys, boot settings and update channels outside ordinary agent access. Full autonomy can act within a configured mandate without general root access. Expose a local stop path independent of the model and desktop.
* **Identity.** A public image contains no account state, project data, personal preferences or secrets. Generate per-machine state after installation. Use the operating user's key store. An unattended service must have an explicit scoped credential strategy. If a reboot leaves a key store locked, pause affected work.
* **Durable state.** Keep user projects, databases, evidence, grants and accounting separate from replaceable system artifacts. A boot rollback cannot undo a paid call or restore an old spending allowance. Before upgrades quiesce dispatch, checkpoint the ledger and verify schema compatibility. If an older build cannot read newer state, enter recovery with spending disabled. Never erase an unknown charge during restore.
* **Release ownership.** Publish the Formation-controlled source and build definitions under [AGPL-3.0-only](adr/005-license.md). Maintain a package-level license and notices manifest. [Linux has its own GPLv2 licensing rules](https://docs.kernel.org/process/license-rules.html). Audit firmware, codecs, drivers, runtimes and model weights before redistribution. Keep account-bound vendor software and models out of the base image unless redistribution is verified.

## Installer and recovery design

1. **Boot and inspect.** Start with x86-64 UEFI and one known graphics configuration. Test live media with no internal disk, two disks, missing network and unsupported graphics. Expose a safe graphics mode and troubleshooting shell.
2. **Configure.** Choose language, time zone and controls. Offer keyboard and monitor configuration when present. Offer Ethernet or Wi-Fi. Offline setup and local operation remain available. Before online sign-in, check connectivity and clock synchronization in the same guided flow. Preserve progress if authentication is skipped or interrupted.
3. **Install.** Start with a dedicated blank target only. Show model, capacity and device identity, exclude the live medium, and require explicit destructive confirmation at the console. Recheck identity before writes. Evaluate [disko](https://github.com/nix-community/disko) for declarative storage. Prefer an EFI partition and encrypted system and data storage with a tested recovery key. Defer dual boot, partition resizing and unattended disk erasure.
4. **First boot.** Verify boot with the USB removed. Create a user, unlock protected storage and configure optional provider accounts on the installed system. Show local inference availability and model download size. Never auto-enable paid work. Provide a local walkthrough without a model.
5. **Update and recover.** Verify a signed release, retain the prior working generation and stage updates around active jobs. Validate boot, login, storage and ledger before enabling dispatch. Provide a previous-generation selection and independent repair path. Evaluate [Lanzaboote](https://github.com/nix-community/lanzaboote) for Secure Boot with separate key-enrollment and recovery tests. Never assume arbitrary firmware accepts our signing chain.

## Optional workstream and exit criteria

Estimates are initial engineer-week ranges for one architecture and a restricted reference machine. These are incremental to the desktop plan, with no public support commitment.

| Stage | Dependency and effort | Deliverable and required evidence |
|---|---|---|
| OS1 | P1 package, 1–2 weeks | Reproducible VM and live ISO. Automated boot reaches an unprivileged desktop offline. A broken UI still permits recovery. Prove the try path does not change a test disk. |
| OS2 | OS1, 2–4 weeks | Install to a disposable virtual disk, reboot without media, verify encryption, persistence and offline startup. Inject device reordering, cancellation and an interrupted install. Preserve the other virtual disk byte-for-byte. |
| OS3 | OS2, 2–4 weeks | Signed update trial and rollback with incompatible database, pending charges, low space and power loss. Prove no repeated dispatch, credential leakage or stale budget restoration. |
| OS4 | OS3 and designated test hardware, 2–5 weeks | Qualify an explicitly chosen spare system. Check cold boot, recovery, [monitorless operation](47-monitorless-computing.md#qualification-matrix), optional multiple 4K displays, audio, networking, suspend, GPU inference, thermals, power loss and external stop. Publish a hardware matrix with unsupported combinations. |

**Decision gate.** An estimated 7–15 additional engineer-weeks buys a constrained prototype and hardware trial. Broad laptop, GPU and firmware coverage, long-term maintenance and secure public distribution require independent estimates. A VM pass alone cannot qualify hardware. Stop at the desktop edition if the OS adds no measurable improvement in provisioning, isolation or recovery. A research request does not authorize touching a physical disk.
