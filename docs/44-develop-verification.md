# 44 · Developer preview verification

**December 23, 2026 · Rust and GPUI · x86-64 Linux · local preview**

The [developer workspace](42-develop.md) is ready for supervised text work on the tested machine. It can compare selected answers, carry evidence between tools and export a proposed change. Execution of project code and changes to the working tree stay outside this preview.

![The feature team with six roles in one project](previews/native-develop-roles.png)

## What was tested

The [first engineering decision](41-engineering-review.md) has one live input pair. The owner used Claude Code and Gemini in the earlier version. ALINA saved a recommendation with two verified quotations after the owner delegated the review. That record has no owner rating or approval. The nine other engineering decisions rely on repository evidence. The ten-case human comparison ended without matched timing, usefulness or delayed retrieval measures.

The new workspace tests used synthetic accounts and disposable projects. The [recovery case](42-develop.md#example-recovery-for-an-interrupted-request) exercised one feature team, one reviewed file range, two scripted subscription clients, two external replies, four citations, dissent, a final review and a one-line patch. Independent Git reproduced the expected result on a disposable copy. The original file stayed intact. A restored profile reopened the decision and all five replies without dispatch. A separate check read a 48-line selection from Formation's own task module. Git reproduced a one-line documentation change in a copy while the source and original index stayed unchanged.

The [role recommendation regression](43-role-advice.md) matched all 73,728 static reference choices with no ineligible selection. The 11 controlled histories left Balanced unchanged in shadow mode. The nine earlier history experiments retained their outcomes. This establishes policy consistency under the simulated inputs. There is no new live accuracy ranking.

## Packaged checks

The Nix desktop output was `hdj5fgyafnvxi1sqs62z6wza2il1379l-formation-desktop-0.1.0`. Its worker was `3v05amga20n5v6d1gc8rj7jrwkvyhgsn-formation-local-0.1.0`. The installed launcher, the checkout package and the isolated test copy resolved to the same desktop. All five menu actions opened the expected screen on a private Wayland seat with zero sends.

| Check | Result | Coverage |
|---|---:|---|
| Rust | 100 passed | 5 engine, 52 worker and 43 GPUI |
| Worker group | 53 passed | Includes the complete recovery case, denial, cancellation, restart, replays, withdrawals and damaged archives |
| Desktop group | 35 passed | Private Wayland seats, synthetic clients and clipboard |
| Accessibility group | 5 passed | Keyboard operation, AT-SPI and captured Orca output |
| Package group | 5 passed | Notice inventory, temporary root, assistants, simulated Mac lab and its interface |
| Replay group | 1 passed | Retained benchmark samples, frozen protocols, routing and historical outcomes |

The [verification record](benchmarks/2026-12-23/develop-verification.json) lists each successful script with elapsed seconds and the SHA-256 of its entry file. It also identifies the guest exercises and screenshots. These times include test setup. They do not measure model performance.

The five groups are **99 separate scripts**. A script can cover multiple scenarios. The Rust total is separate. The groups ran in batches, with the desktop, accessibility and package groups in a clean copy. Changes after that copy added two worker cases, timing records and guest checks. The production sources and all 45 tests in those three groups were byte-identical. The worker group ran again and the final replay ran after saving the timing records.

[Build and verification commands](reference.md#verify-the-preview) include the following independent checks.

```sh
nix build . --offline
nix flake check . --offline
python3 -B scripts/verify_phase_two.py
python3 -B scripts/check_fresh_vm.py
```

Build the three test tool outputs as described in the README first. The last command needs KVM and the [fresh guest prerequisites](17-testing-and-evaluation.md#fresh-linux-guest). The flake evaluated four x86-64 Linux checks and reported zero additional checks to run. Rust formatting, Clippy with warnings denied and Ruff checks of 136 Python files passed separately.

The final diskless guest passed **13 checks** on Linux 6.18.68. Its image used 305 immutable store paths, a new user, no network adapter and no shared filesystem with the host. It ran the complete recovery case and twelve interface checks including source review, two-client comparison, patch export, manual replies, saved work, suggestions, reply passages and team selection.

The local [source bundle procedure](27-foundation.md#source-and-license-review) used an inspected source-only snapshot that included new project files and excluded private profiles, test output and local agent instructions. Its desktop and worker matched the installed ones. The comparison covers 662 project files, 620 GPUI and 48 worker dependency directories, three patch inputs and the installed notice inventory.

## Recovery and responsiveness

* [Migration and rollback](17-testing-and-evaluation.md) exercised all 29 SQL catalogs and three older version 22 worker builds. A failed migration preserved the initial schema and data. A successful one kept a cited pair and an earlier three-way comparison. The older workers refused version 29. An old backup needs the matching old worker and a separate private profile for rollback.
* [All 180 measured launches](35-desktop-evaluation.md#upgrade-to-develop) preserved 500 synthetic conversations, 10,000 turns and the first saved edit. With fresh desktop caches the first edit p95 rose from 1,118.4 ms to 1,180.1 ms during upgrade and 1,150.1 ms afterward. With reused caches it rose from 611.5 ms to 646.0 ms and 614.0 ms. The slower tail warrants monitoring.
* [Two runs of 200 template previews](35-desktop-evaluation.md#repeated-team-selection) left no saved tasks, teams, requests or turns. The final proportional memory readings were 147.01 and 145.51 MiB. Neither run establishes a long-term memory bound.

## Corrections and limits

An earlier candidate passed 43 of 44 desktop, package and accessibility scripts. Orca skipped the comparison after F10 even though the selected panel had focus. Keeping a stable application identity and announcing the panel corrected the observed failure. The final checks covered F10 and the gallery. Earlier fixtures also exposed a missing index in restored profiles and an incorrect assumption about the destination folder in the independent patch checker. The catalog check now refuses altered schemas and the patch checker covers nested folders. Interrupted builds were rerun before qualification.

A later guest run ended with SIGTERM before completing the final screens and left a temporary image. That artifact was identified and removed. On a fresh test run, intentionally terminating the corrected controller stopped its own guest and removed the image. The partial run is excluded.

A private display cannot establish physical keyboard, pointer or audible speech behavior. A guest on the same host cannot establish an independent machine installation. macOS, Windows, unattended agents, funded routes, payment settlement and a real Mac simulator remain unverified here. An [upstream notice](40-native-notices.md) and distribution review remain open. The developer tests used no live model inference, credits, paid API, paid extras or cloud VM. The earlier attended comparison used the two selected subscription clients. No provider invoice was independently reconciled.

## An isolated test before any execution feature

The [fixed patch exercise](adr/072-fixed-patch-test.md) passed ten times on the host. The check reproduced the unsafe behavior first. Git then applied the exported change to an isolated copy, all three policy checks passed and an altered base refused the same patch. The test could reach its own loopback listener outside the sandbox and could not reach it inside. Forced cancellation ended all four observed processes including a detached child. The original and exported patch stayed unchanged.

The next step is to bind one fixed check to reviewed inputs, a specific command and whole-process-tree limits. Recovery must preserve the result without repeating work. The experiment gives the installed app no new execution authority.
