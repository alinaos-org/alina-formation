# 24 · Writing an operating system specifically for Formation

**Operator requirement · 2026-12-24.** Keep job state, stop and recovery available independently of a framebuffer, keyboard driver or model. Place [AI and AR glasses](adr/075-monitorless-computing.md) protocols, recognition and presentation in replaceable user space. Test the job contract without a graphical console in both the Linux control and the kernel experiment. A serial test alone cannot qualify pairing, private output or recovery on hardware.

**Research proposal · 2026-12-16.** This is the independent-kernel option. Formation would own the kernel, system calls, initial userspace, job supervisor and operator environment. It could boot directly on hardware using standard firmware and an existing bootloader. The first useful target is an isolated execution system for Formation jobs. A general engineering desktop would be a much larger follow-on. No kernel implementation, performance claim or hardware support exists yet.

## What would make the kernel worth writing?

A Formation job can create many agents and tools. The operator should be able to stop the entire job, bound the resources its descendants use and identify exactly which capabilities were delegated. The kernel experiment should answer one question. **Can a small job-oriented kernel revoke a whole running group and enforce resource limits more simply or reliably than an equivalent Linux supervisor?**

Most Formation behavior can already live in user space. [Linux cgroup v2](https://docs.kernel.org/admin-guide/cgroup-v2.html) organizes processes hierarchically and controls resource distribution. [Landlock](https://docs.kernel.org/userspace-api/landlock.html) restricts supported filesystem and network operations according to available ABI features. Combine those with isolated workers, restricted networking and an external supervisor for the baseline. Missing controls require a different execution environment or a disabled feature.

| Requirement | Proposed enforcement point | Why |
|---|---|---|
| Stop every local descendant and revoke future IPC | Job ownership, scheduler and kernel handle checks | An uncooperative process must not need to acknowledge revocation. |
| Bound CPU time, address spaces, memory and handle counts | Kernel resource accounting by job tree | Children cannot obtain fresh allowances by spawning. |
| Enforce paid usage and provider choice | Trusted user-space gateway with durable reservations | The kernel cannot know model pricing, subscription terms or whether a remote call already ran. |
| Control Git merges, content release and tests | User-space broker with versioned evidence | These decisions require application semantics and policy revision checks. |
| Keep the desktop usable during local inference | Scheduler plus device driver support and inference service policy | CPU quotas alone do not guarantee GPU preemption or memory isolation. |

## Architecture alternatives

| Approach | Evidence and design tradeoff |
|---|---|
| **Original Rust microkernel** | Own a small privileged core and implement device, filesystem and networking services outside it where practical. [Redox](https://github.com/redox-os/redox) is a Rust microkernel precedent. More IPC, careful buffer ownership and service recovery are required. This is the proposed clean-sheet experiment. |
| Original monolithic or hybrid kernel | Fewer cross-service transitions, larger privileged surface. [Asterinas](https://github.com/asterinas/asterinas) explores isolating unsafe Rust in a small framework. [SerenityOS](https://github.com/SerenityOS/serenity) illustrates the breadth of a complete graphical system. Reconsider if measured IPC and driver costs dominate. |
| Formation userspace on seL4 | [seL4](https://docs.sel4.systems/projects/sel4/) and its [capability tutorial](https://docs.sel4.systems/Tutorials/capabilities.html) offer a reference for authority-bearing handles. Strong alternative if the goal is a small trusted base. Any assurance depends on the exact platform and configuration and does not automatically cover Formation services. |
| Own userspace on Linux | Retains existing driver and application interfaces. The [distribution study](23-formation-os.md) gives the practical path to a bootable workstation and the control for this experiment. |

External links in this study accessed 2026-12-16. These projects are references. No project is assumed compatible or selected as a dependency.

## A concrete first design

```mermaid
flowchart TB
  Operator[Trusted operator console] --> Init[Initial supervisor]
  Init --> Gateway[Policy and accounting service]
  Init --> A[Job A]
  Init --> B[Job B]
  A --> Child[Child task]
  A --> IPC[Capability checked IPC]
  B --> IPC
  Child --> IPC
  IPC --> Gateway
  Gateway --> Sim[Simulated provider]
  subgraph Kernel[Formation experimental kernel]
    IPC
    Map[Address spaces and memory grants]
    Time[Timer and resource accounting]
    Tree[Job tree and revocation epochs]
  end
  Init --> Tree
  Tree --> Map
  Tree --> Time
  Tree --> IPC
```

* **Boot.** Target x86-64 UEFI in [QEMU](https://www.qemu.org/docs/master/system/introduction.html) first. Use an existing loader such as the [experimental Rust bootloader](https://github.com/rust-osdev/bootloader) after checking its interface. Start with [freestanding Rust](https://docs.rust-embedded.org/book/intro/no-std.html), serial output, physical memory allocation, page tables, a timer, exception handling and a controlled panic path. Keep unsafe operations confined and reviewed.
* **Kernel objects.** Jobs own address spaces, threads, memory objects, IPC endpoints and resource accounts. A task references an object through a kernel-managed handle with rights and generation. The console retains a stop capability outside job control. Children inherit only explicitly delegated subsets. Deny raw device access and arbitrary network access by default.
* **Minimal system calls.** Create a child job with smaller limits, map granted memory, start a task, send and receive bounded messages, wait on a timer, drop a handle and revoke a job tree. Validate caller, bounds, ownership and generation on each transfer. Avoid embedding prompts, model routing, JSON parsing or a package manager in the kernel.
* **First userspace.** Launch a supervisor, console, synthetic service and two independent workers from a read-only initial filesystem. Start with static binaries and fixed-size messages. Run one worker that spawns a busy child and another that emits heartbeats. Revoke the first and verify that its child and queued operations stop while the second continues.
* **Revocation semantics.** Mark the job subtree inactive, prevent new scheduling and handle use, invalidate queued requests before service dispatch, wake blocked waiters with a cancellation result and wait for execution quiescence before reclaiming memory. Audit the stop sequence separately from device and remote settlement. A message already committed to an outside service may still take effect. A sleeping worker or stale handle must never regain rights after an ID is reused.

### Example test using synthetic charges

The controller allocates 100 test units. Job A reserves 60, then its child asks for 50. The gateway refuses the child request. B can reserve 40. Stop A after its provider request leaves the gateway. B continues, A's 60 remain outstanding and a late receipt settles A exactly once. Repeat across a supervisor restart with an external test ledger. Passing this test requires consistent kernel and user-space behavior. It proves nothing about real provider billing.

## Getting from a kernel to a workstation

1. **Minimal worker.** Keep storage, internet access and inference outside the experimental guest at first. Exchange typed messages with a trusted host-side simulator. A guest service running a toy task is a kernel experiment, not a complete Formation port.
2. **Independent appliance.** Add a robust persistent filesystem or storage service, power-loss recovery, time, entropy, authenticated transport, a driver model, networking, signed updates and recovery. Qualify one reference board before expanding. Use a remote inference server initially. Preserve a physical console that can boot without an account.
3. **Application compatibility.** Choose between porting Rust standard library and async I/O, SQLite and the required native dependencies, supporting a tested Linux ABI subset, or hosting Linux in a VM. A Linux guest requires virtualization support and a confined device and data interface. Porting the core, writing a native UI and using remote workers may be more tractable than compatibility with every third-party binary.
4. **Full desktop.** Firmware and interrupts, multiprocessor scheduling, NVMe, USB, PCI, IOMMU, graphics, input, Wi-Fi, audio, hotplug, sleep, accessibility and power management each need owners and tests. [Tauri's Linux prerequisites](https://v2.tauri.app/start/prerequisites/) include WebKitGTK. [NVIDIA's Linux kernel modules](https://github.com/NVIDIA/open-gpu-kernel-modules) are tied to matching firmware and user-space components. A Rust engine does not confer compatibility with these stacks. A framebuffer demo cannot establish accelerated multi-monitor rendering or local model support.

## Independent experiment plan

| Stage | Output and exit test | Planning allowance |
|---|---|---|
| K0 | Specify a portable job contract and Linux control. Run identical synthetic workloads and capture baseline traces for scheduling, stop and resource reclamation. | 1–2 engineer-weeks |
| K1 | Boot a freestanding kernel in an emulator. Capture deterministic serial output, memory tests, timer ticks and recovery from a controlled userspace fault. | 2–4 |
| K2 | Run two isolated user tasks with preemption, bounded IPC, child jobs and revocable handles. Verify denied access and stale-handle rejection. | 4–8 |
| K3 | Run the synthetic budget and stop experiment, repeated cancellation under load, and differential tests against K0. Record failure modes and reproducible measurements. | 3–6 |

**Estimate and stop rule.** 10–20 engineer-weeks for a single-core research prototype assuming an experienced kernel developer, existing loader and emulated devices. This excludes native desktop, real provider access, persistent storage implementation, production hardening and physical hardware qualification. A complete independent OS is a multi-year maintenance commitment with no defensible delivery date yet.

Predeclare identical task counts, workload, host allocation and timer settings. Compare both systems under the same virtualization mode. Measure p50 and p99 stop-to-quiescence, post-revocation actions, memory reclamation, unrelated-job heartbeat delay, IPC throughput and maintenance surface. Require zero accepted actions after revocation for the defined local boundary. Validate with at least 1,000 randomized trials plus deterministic race cases. Zero observed failures is insufficient to prove correctness.

Proceed to hardware only if a reproducible advantage or essential capability survives the Linux comparison and the next driver and recovery milestones are funded. If Linux meets the same requirements, keep the kernel experimental and transfer the job contract and regression suite to Formation OS.
