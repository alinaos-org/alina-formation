# 46 · When Rattle helps

**Evidence and recommendation · December 23, 2026 · Pacific time.** The language is an option per project. The desktop selects a development method and prepares instructions. The fixed examples below ran on the local machine. Automatic compilation of arbitrary model output, production adoption and release remain off. External sources in this chapter were read on December 23.

## Use the proof to widen the search

For an expensive function with precise semantics, hold the meaning fixed and let models change the algorithm, representation and instructions as aggressively as they can justify. Make the contract independently understandable and executable through examples. A human does not need to read every optimized line to compare evidence. This is particularly useful for parsers, codecs, indexing and other computations with crisp failure rules.

Rattle is a Rust-like research language. Its [compiler and project description](https://github.com/anthropics/rattle) describe verification from the compiler's intermediate representation through code generation. [AnTT](https://github.com/anthropics/rattle/blob/main/antt/README.md) checks specifications and proofs. The [backend refinement argument](https://github.com/anthropics/rattle/blob/main/rattle/compiler/backend/refinement/README.md) states the connection between executions. This gives a stronger basis for changing the implementation than running a few known inputs. The contract still has to express the right behavior.

Upstream [lists fast debug and incremental builds as goals](https://github.com/anthropics/rattle). The proposed worker should reuse a trusted development environment within one project and toolchain, check the functions touched by each edit and reserve full builds for serious candidates. In these experiments the development checker reported open obligations during iteration. Only successful full builds supplied evidence. No edit-to-binary latency advantage over Rust was measured. Clean verification can itself cost minutes, so record time to a verified result along with runtime gains.

**Current boundary.** Anthropic labels the project an unmaintained research preview and warns against deployment or verifying untrusted code. See the [upstream warning](https://github.com/anthropics/rattle). A generated pull request, arbitrary Bazel project or downloaded proof is untrusted. Formation's experiments use only fixed, reviewed sources and a clean SDK template. Neither a green model review nor an isolated build lifts that deployment restriction. No compiler or arbitrary build command is exposed by the desktop.

The [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md) assumes a modeled x86-64-v3 processor and Linux 6.18 behavior. It trusts source lowering, theorem statements, AnTT, toolchain bootstrap, driver, caches and machine models. Proofs are about the modeled program and stated contracts. They cannot certify wall time, memory consumption, the external effects of I/O, absence of resource exhaustion or the suitability of a specification. The Linux selection in the editor is a target family. Check the exact CPU and runtime separately. There is no native iOS, Mac, Windows or GPU qualification here.

## How Formation should apply the advantages

| Advantage | What the project should demand |
|---|---|
| The same claim across versions | Specify observable output, errors, ordering, bounds and permitted changes once. Give the reference and the fast path the same domain and postcondition. A candidate that adds a precondition or drops an error is a change of requirements. |
| Composable proof | Use total pure functions, bounds, decreasing measures, loop invariants, exact integer behavior and small reusable lemmas. Reuse proved primitives instead of proving every vector operation again. Keep external effects at a narrow boundary. |
| Freedom to optimize | Compare algorithms and data layout before micro-tuning. Then test allocations, branches, vector primitives, parallelism and finally low-level code. Let a heuristic propose a choice, check the result with a small exact predicate and retain a correct fallback. |
| Fast iteration and final evidence | Incremental `.dev` checks help locate obligations. Require a successful regular Bazel build of the exact binaries. Never use an incremental result, a skipped proof or an old executable after a failed build as a pass. Bind source, contract, dependency and executable identities. |
| Stronger rejection tests | Plant defects that pass ordinary smoke tests. Confirm the intended proof obligation fails, restore the original and require a fresh successful build. Independently test the compiled program, including negative cases and target resource limits. |
| Optimized verified output | Build the ordinary and whole-program O3 variants, inspect the generated code and measure the exact optimized artifact. Compare with the strongest applicable incumbent under equivalent conditions. A verified program may still be slower. |

These choices follow the [Rattle guide](https://github.com/anthropics/rattle/blob/main/rattle/docs/GUIDE.md), [reference](https://github.com/anthropics/rattle/blob/main/rattle/docs/REFERENCE.md) and [large-program guidance](https://github.com/anthropics/rattle/blob/main/skills/rattle/references/large.md). The upstream [zlib example](https://github.com/anthropics/rattle/blob/main/rattle/examples/zlib/README.md) illustrates verified optimized implementations. The [ray tracer](https://github.com/anthropics/rattle/blob/main/rattle/examples/ray_tracer/README.md) illustrates numerical error specifications. For numerical work, pin an explicit tolerance or bit-level requirement before tuning.

## What is integrated

[Project goals](45-persistent-projects.md) carry the target, workload and language setting through every new Develop preview. [The selector](../local/goals.rs) uses deterministic rules. It does not profile the target machine. Use the **Work** override to identify a compute kernel or application when the English cues miss it.

* **Auto** proposes an experiment for an explicit Linux x86-64 computational workload. It uses the existing stack for another platform or an application. Unclear cases ask for a target and a measurable kernel first.
* **Required** retains the requirement and reports a target conflict or missing support instead of quietly changing languages. It grants no authority to execute code or deploy.
* **Off** keeps the existing stack. The [optimization team](../desktop/gpui/src/develop/teams/optimize.json) can still challenge assumptions, compare algorithms and measure results in that language.

The model receives a proof and measurement brief. It cannot attest that verification ran by writing “proved.” The following experiments are separate, reproducible exercises of the methods with real local compilers and synthetic data. They do not measure an AI model, a production log parser or the overall desktop.

## Experiment 1 · A check on a performance claim

[The specification](../scripts/rattle-goal/specs/Lib.antt) works in mathematical natural numbers. It admits a candidate exactly when it is strictly better than the baseline, the candidate plus the minimum required gain fits within the baseline, and its resource value stays at or below the cap. Zero required gain still rejects a tie. [Three implementations](../scripts/rattle-goal/src/main.rt) use wider arithmetic, early exits or saturating subtraction. All three have the same postcondition over all unsigned 64-bit inputs. The pure functions have totality obligations. The CLI itself only provides an input and status interface.

The [fixture runner](../scripts/check_rattle_goal.py) rejected three faulty versions at their return obligations. One silently bypassed the resource cap only when it was 31, outside the five smoke cases. For example, baseline 2, candidate 1, minimum gain 0 and usage 32 must fail at cap 31. The others excluded exact minimum gains or allowed a tie. Both builds passed 250 independent arithmetic comparisons apiece and rejected six malformed commands each.

Each timed process checks 20 million generated inputs. Caps change the probability of taking a branch. These are batch medians in milliseconds from the [raw observations](benchmarks/2026-12-23/rattle-examples.json).

| Cap | Wider arithmetic | Early return | Saturating subtraction |
|---|---:|---:|---:|
| 15 | 46.848 | 46.823 | 50.421 |
| 127 | 38.547 | 40.322 | 42.438 |
| 255 | 39.625 | 40.574 | 43.935 |
| 191, confirmation in this run | 36.951 | 37.652 | 40.761 |

**Keep the original.** Neither alternative reliably improved by at least 5% across development conditions. The cap-191 case also appeared in earlier trial runs, so it is a repeat check. The runner actually calls the proved predicate to evaluate timing and file-size thresholds, then checks its answer against independent arithmetic. The predicate does not establish the trustworthiness of measurements supplied to it.

## Experiment 2 · Find the first delimiter

The [scalar loop, wide search and hybrid](../scripts/rattle-goal/scan/src/main.rt) share the upstream [first-position specification](https://raw.githubusercontent.com/anthropics/rattle/main/rattle/library/core/specs/Text/Bytes.antt). A match must be present at the returned index and absent before it. A missing result requires absence across the slice. The [loop invariant](../scripts/rattle-goal/scan/proofs/Invariants.antt) tracks the searched prefix and the number of bytes remaining. The [library search](https://raw.githubusercontent.com/anthropics/rattle/main/rattle/library/core/src/slice/words.rt) tests long runs in vector blocks. Disassembly of the optimized test binary contains vector byte comparisons and mask extraction. The hybrid uses the scalar loop for short slices and checks the first byte before the vector search on long ones.

A faulty loop that returned zero for every match failed its first-position obligation. The concrete string `x|` requires offset one. Both builds matched Python byte search on 265 cases apiece, including empty and repeated input, vector boundaries, Unicode byte offsets and 65,536-byte strings. A deliberately wrong expected position failed and nine malformed commands were rejected per build. Command-line examples cannot include a NUL input byte.

The [plan](benchmarks/2026-12-23/rattle-scan-plan.json) was fixed before timing. Only the long-scan development cases select a candidate. Both alternatives qualified. Wide had the lower sum of median paired ratios. The runner froze that choice and compared only it with scalar on the separate interior-match case. The very small gap between wide and hybrid on long runs does not establish a meaningful difference between them.

| Pattern | Searches per batch | Scalar ms | Wide ms | Hybrid ms | Paired wide time relative to scalar |
|---|---:|---:|---:|---:|---:|
| 8 B, first byte | 2,000,000 | 4.605 | 7.226 | 4.656 | 155.77% |
| 24 B, absent | 1,000,000 | 8.419 | 5.675 | 8.297 | 67.95% |
| 4 KiB, first byte | 2,000,000 | 4.959 | 7.895 | 4.971 | 157.90% |
| 1 KiB, last byte | 100,000 | 17.066 | 2.864 | 2.874 | 16.64% |
| 4 KiB, absent | 24,000 | 15.537 | 2.415 | 2.407 | 15.42% |
| 64 KiB, absent | 1,500 | 15.320 | 2.632 | 2.618 | 17.14% |
| 8 KiB, first match at byte 7,011 | 13,000 | 14.553 | 2.415 | — | 16.39% |

**Choose wide only for known long scans.** The confirmation batch took about one sixth of the scalar time. The upper endpoint of the paired ratio was 16.59%. The first-byte cases were 55.77% and 57.90% slower by median paired ratio. The hybrid removed most of that penalty but lost the short-absent benefit. Different rows use different batch counts. Compare within a row. Ratios use paired samples, so they can differ from the quotient of the two printed medians. These are comparisons inside Rattle.

## Experiment 3 · Compare with optimized Rust

A faster Rattle version of a scalar loop gives no answer about switching languages. The [separate plan](benchmarks/2026-12-23/rattle-rust-plan.json) compares an optimized Rust incumbent with a Rattle challenger. The [Rust baseline](../scripts/rattle-goal/mix/baseline.rs) uses the same `memchr` 2.8.4 dependency pinned by the worker. The [library](https://github.com/BurntSushi/memchr) supports optimized x86 search. The [first-match interface](https://docs.rs/memchr/latest/memchr/fn.memchr.html) matches the intended operation. Both programs can choose a direct search or a first-byte check followed by search. Both execute the very same [batch driver](../scripts/rattle-goal/mix/src/driver.rs). Each result must equal a byte offset generated independently by Python.

The [Rattle candidate](../scripts/rattle-goal/mix/src/main.rt) proves the same first-position claim for either strategy. Changing the first-byte fast path to report absence failed the expected obligation. The clean ordinary and O3 builds passed the test inputs. [The runner](../scripts/check_rattle_compare.py) builds Rust with `rustc` 1.99.1, x86-64-v3, O3, one codegen unit, full link-time optimization and panic abort. See the [compiler options](https://doc.rust-lang.org/rustc/codegen-options/index.html). Both optimized programs contain vector byte comparisons and masks. This does not establish which instructions were executed for each input.

For each distribution the faster strategy within each language was selected by its median development time. The choices were frozen before any confirmation timings. Each confirmation uses newly generated strings, including repeated delimiters. Both builds must fit 512 KiB. The upper endpoint of the paired Rattle to Rust time ratio must be at most 95% to recommend further Rattle work. Retaining Rust means the evidence did not meet that threshold. It does not prove that Rust is faster on all inputs.

| Confirmation profile | Rust strategy and median ms | Rattle strategy and median ms | Paired ratio | Upper ratio | Rust and Rattle PSS in KiB |
|---|---:|---:|---:|---:|---:|
| Early matches | Lead · 9.573 | Wide · 14.020 | 146.69% | 149.56% | 329 / 352 |
| Short records | Wide · 17.644 | Wide · 18.794 | 107.59% | 118.43% | 249 / 196 |
| Mixed lengths | Lead · 11.494 | Wide · 16.040 | 140.39% | 141.49% | 484 / 560 |
| Long scans | Wide · 10.349 | Lead · 15.281 | 150.07% | 151.60% | 736 / 704 |

**Keep Rust for all four workloads.** The paired median Rattle time was 7.59% to 50.07% longer than the optimized Rust comparator. The Rattle executable took 121,744 bytes and Rust 383,688 bytes. Both met the artifact limit. Memory results varied by workload. A smaller executable was insufficient grounds to switch. The CPU result compares the two delivered programs including their individual startup and driver costs. It cannot isolate a language effect or predict a result for a different application.

The [independent replay](../scripts/check_rattle_evidence.py) checks the pinned sources, plan and records, reconstructs the interleaving and paired uncertainty calculation and verifies the recommendation. The disposable project passes the real medians, upper ratio, minimum gain, sample count and report digest as a synthetic trial independent of written feedback. In Auto the worker keeps Rust below 21 pairs or above the allowed upper time ratio. A pass can justify another experiment. It cannot grant deployment. A digest binds the record to the exact goal and target. It is not proof of who performed a measurement.

![Recorded synthetic search results in the Linux Goals panel](previews/native-goals-measured.png)

The [raw batches](benchmarks/2026-12-23/rattle-rust.json) record all interleaved launch times, chosen strategies, input digests, executable digests and sampled memory. The Rattle binary is static PIE and the Rust binary dynamically linked. File sizes exclude shared dependencies. Memory values are maximum observed proportional set sizes for **separate longer child processes**, sampled about every 3 ms via [Linux smaps rollup](https://docs.kernel.org/filesystems/proc.html). Sampling can miss peaks and includes runtime, arguments and driver allocations. It is descriptive and cannot establish a memory ceiling. These comparisons include startup, parsing arguments, output checks and repeated searches over the same synthetic rows. They are not a general comparison of languages.

## Experiment 4 · When to stop

The [round example](../scripts/rattle-goal/round/src/main.rt) separates two pure questions. Is another attempt allowed? Does an observation reset the count of consecutive misses? The [AnTT specification](../scripts/rattle-goal/round/specs/Lib.antt) fixes the answers using mathematical natural numbers. The slot is zero for a denial. A positive slot is greater than the previous attempt count and at most eight. An unknown or changed goal, any blocker, 1,800 seconds already spent, impossible counts, eight attempts or three misses deny a slot. At three misses the project stays asleep. Before that, a result resets the streak only with checks passed, at least 21 pairs and an upper time ratio above zero and at most 95%.

The [runner](../scripts/check_rattle_round.py) rejected two seeded defects, one allowing a stale goal and the other accepting 95.01%. Each ordinary and O3 binary agreed with a separate oracle on 263 slot and 308 streak inputs and rejected six malformed commands. A temporary SQLite journal closed and reopened between steps. An unresolved attempt blocked a second reservation even after a goal change. Its delayed result was retired. Duplicate messages had no effect. Three misses stopped the second revision. Eight gains stopped the third. The fourth stayed blocked when its clock moved backwards after the time limit.

These policies are examples of testable limits. Only the two pure functions have proofs. The caller owns durable tickets, clocks, input quality, in-flight work, spending, stopping the worker and authenticating events. Reopening SQLite between steps exercises persistence. Killing live workers or testing a distributed scheduler requires a separate trial.

## Experiment 5 · Feedback changes the decision

A speed-only search had chosen wide for long scans. The amended goal keeps that objective and protects each early or short case individually. The [frozen follow-up plan](benchmarks/2026-12-23/rattle-feedback-plan.json) allows at most 5% regression on any control while still requiring at least 5% improvement on every long shape. The old timings now count as development data. The previous wide choice exceeded 160% of scalar time at the upper endpoint on both first-byte cases. Hybrid passed the development screen and was frozen before any new timing. Scalar remained the fallback.

The [feedback runner](../scripts/check_rattle_feedback.py) requires byte-identical ordinary and O3 artifacts from the earlier experiment and checks their outputs again. A different toolchain or build producing different bytes requires a new baseline. It uses the proved round functions to reject the older revision, admit one confirmation and decide whether the new evidence counts as a gain. The experiment has one confirmation allowance. The caller sets a blocker when it is exhausted. This models an event and a limit without running a service.

| New workload | Scalar ms | Hybrid ms | Median time ratio | Upper time ratio | Limit | Result |
|---|---:|---:|---:|---:|---:|---|
| 2 KiB, last byte | 31.503 | 5.420 | 13.55% | 14.95% | 95% | Pass |
| 16 KiB, byte 12,487 | 27.021 | 3.327 | 12.18% | 12.39% | 95% | Pass |
| 32 KiB, absent | 27.862 | 3.262 | 12.17% | 12.37% | 95% | Pass |
| 12 B, first byte | 14.610 | 20.583 | 106.57% | 130.29% | 105% | Miss |
| 22 B, absent | 34.376 | 33.101 | 99.08% | 100.29% | 105% | Pass |
| 3 KiB, first byte | 15.798 | 17.499 | 102.83% | 109.57% | 105% | Miss |

**Keep scalar under the revised goal.** Hybrid cleared the three long thresholds and the short-absent check. On the two first-byte controls the median paired times were 6.57% and 2.83% longer than scalar. Their upper limits were 30.29% and 9.57% longer. There is too much uncertainty to claim that both slowdowns exceed 5%. The evidence still failed to establish compliance. The fast long cases cannot offset those two misses. No further candidate was run against these six inputs.

These results concern the three Rattle strategies in an existing Rattle project. They leave the optimized Rust decision in experiment 3 unchanged. The plan specifies how to reuse the old data. The [raw record](benchmarks/2026-12-23/rattle-feedback.json) includes the proof checks, journal outcomes and all 126 timed pairs. Neither the host load nor the cache state was controlled across experiments. Compare the two columns within each row. The ratios are medians of pairs, which can diverge from the ratios of the two printed medians when the host is busy.

In the [feedback demo](../README.md#try-project-goals-offline), the worker saves the goal, applies the amendment as a second revision and attaches the observed result as a review task. It reserves no model usage. All six role previews carry the revised instructions in the host check. The offline runner is responsible for timing and selection. The desktop replays the study.

![Saved assessment for the revised goal, with the two control misses](previews/native-goals-feedback.png)

## How to reproduce or inspect the work

Results were recorded on an Intel Core Ultra 7 155H, Linux 6.18.68, NixOS x86-64, with the local Rattle SDK snapshot `0-unstable-2026-12-17`. The timed process and its children were pinned to logical CPU 0. Other desktop and verification work could run on this host. Caches, unattended thermal changes, argument layouts and CPU contention limit transfer. These are single-host measurements.

Each shape used two warm-up blocks and 21 measured blocks. The order within a block was randomized, as motivated by [Google Benchmark's interleaving guidance](https://google.github.io/benchmark/user_guide.html). For a candidate, divide its elapsed time by the reference time in the same block. Round up in basis points. Resample those 21 ratios with replacement 4,000 times and take the 3,900th ordered median as a descriptive 97.5th percentile upper endpoint. A smaller ratio is faster. This procedure cannot correct for all selection effects, time dependence or shifts in workload. Check the absolute goal and its hard constraints independently.

The ordinary and O3 builds in the first two experiments came from a fresh SDK directory and matched the earlier development binaries byte for byte. The runner checks full build exit status, executable and verdict equality, absence of reported axioms, required negative-control diagnostics and an independent runtime oracle. It restores good source and repeats the full build before execution. It accepts only pinned examples. Self-consistency of these local records is not a signed attestation.

From the repository root on Linux, replay stored evidence without a compiler, subscription or network. With the [native package](../README.md#verify-the-preview), open the measurements in an isolated example project.

```sh
python3 -IB scripts/check_rattle_evidence.py
python3 -IB scripts/check_rattle_feedback.py
python3 -IB scripts/preview_goals.py ./result --measured
python3 -IB scripts/preview_goals.py ./result --feedback
```

With a matching local Rattle SDK, `rattle-sdk-init`, Bazel, Rust, Python, util-linux, iproute2, user namespaces and the Nix `result-tools` sources, run the real proofs and timings. The commands below write new records under `target` and leave the originals unchanged.

```sh
mkdir -p target
python3 -IB scripts/check_rattle_goal.py --measure >target/rattle-examples.json
python3 -IB scripts/check_rattle_compare.py --measure >target/rattle-rust.json
python3 -IB scripts/check_rattle_feedback.py --measure >target/rattle-feedback.json
```

The tools use a temporary home and a network namespace with only loopback. Bazel repository downloads are disabled. The SDK and external build tools themselves are trusted. A network namespace does not protect a host from untrusted source. Omitting `--measure` in the first two build commands still checks the builds and expected rejections. The feedback command without that flag replays the recorded result. For the two stopping functions alone, run `python3 -IB scripts/check_rattle_round.py`. The preview reads the recorded fixtures, never a user-supplied program. No live model or hosted compute is required.

## Before generalizing

Collect representative project inputs and test the full parser, including malformed records, duplicate-key behavior and true p95 latency. Measure peak memory and energy on the actual target. Include proof, build, transfer and cold start costs in end-to-end comparisons. Verify that the speedup outweighs those costs over the expected lifetime. Require a qualified isolated verifier and a supported deployment target before considering real model-authored code. If these are unavailable, keep the project's existing implementation.
