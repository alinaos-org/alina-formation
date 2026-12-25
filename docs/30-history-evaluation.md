# 30 · Routing evaluation after the scorecard

**2026-12-22 · Linux · Offline, deterministic** · [Decision](adr/034-shadow-routing.md) · [How to read the scorecard](29-model-performance.md) · [Raw results](benchmarks/2026-12-22/routing.json)

## What changed

**Use Balanced by default.** The eight-label classifier recognized 102 of 128 held-out requests. The Quality experiment picked more useful synthetic outcomes in aggregate, with a small increase in simulated waiting time. Speed reduced waiting time with lower usefulness. Neither result establishes that any provider is better on real questions.

The first runs computed historical choices in shadow mode, with no effect on destinations. [Worker checks](../scripts/check_learning.py) exercised a matched project, missing data, mixed identities, conflicts, budget exclusions and a different project. The [simulator](../local/src/history_trials.rs) checked that static choices remained unchanged. After enabling opt-in choices, the same benchmark produced byte-identical results. The packaged [Wayland walkthrough](../scripts/check_history_ui.py) separately exercised confirmation, restart, local selection and an eligible fake Gemini client. No remote inference was used.

## Task classification and eligibility

The corpus has 320 unique requests. It retains the [48 development examples and 16 challenge cases](28-routing-benchmark.md). The new [128 development](../local/src/routing_development.tsv) and [128 held-out](../local/src/routing_holdout.tsv) questions were written separately before tuning. Each contains 16 questions per class. The [test](../local/src/routing_trials.rs) checks source digests and rejects duplicates. The [previous classifier](../local/src/previous_detector.rs) is frozen. The [current rules](../local/task.rs) were frozen before scoring the new holdout. These prompts and labels share one author. They are neither independently annotated nor a sample of user traffic. No rule changes used the held-out errors.

**Coarse comparison** groups engineering, math, planning and mixed requests back into General for both versions. Exact classification uses all eight options. The previous detector could only emit four. Its raw counts against eight labels, 37 on development and 33 on holdout, are available for audit. Use the coarse columns to compare like for like.

| Prompt split | Prior coarse | Current coarse | Current exact | Prior Balanced choices | Current Balanced choices |
| --- | ---: | ---: | ---: | ---: | ---: |
| Prior development, 48 | 48 | 48 | Four classes | 576 / 576 | 576 / 576 |
| Prior challenge, 16 | 13 | 16 | Four classes | 189 / 192 | 192 / 192 |
| New development, 128 | 92 | 128 | 128 | 2,014 / 2,048 | 2,048 / 2,048 |
| New held-out, 128 | 89 | 120 | 102 | 2,007 / 2,048 | 2,038 / 2,048 |

The original challenge examples are now known. Their improvement is a regression check. The new held-out evaluation is the primary estimate of behavior on unfamiliar questions. Its coarse accuracy rose from 69.5% to 93.8%. Routing agreement rose from 98.0% to 99.5%. In many scenarios only one choice is available, including refusal, so agreement can overstate classification skill.

| Held-out class | Correct out of 16 | Where the misses went |
| --- | ---: | --- |
| General | 16 | None |
| Code | 15 | 1 General |
| Writing | 15 | 1 General |
| Research | 13 | 3 General |
| Engineering | 10 | 5 General, 1 Math |
| Math | 10 | 6 General |
| Planning | 12 | 3 General, 1 Engineering |
| Mixed or ambiguous | 11 | 2 General, 1 each Code, Writing and Research |

Each new split crosses 16 fixed conditions. These include near ties, large quota gaps, reserves, exhaustion, known and unknown credit availability, absent coverage, missing quota, a daily cap, a warning latch, manual exclusion, client outage and unavailable local compute. Claude stays ineligible for automatic use. Reference expectations are specified separately from the ranker and verified again with perfect labels. Each version withheld 640 out of 2,048 decisions per split, with **zero ineligible selections**. Local only was checked separately for each case. Original snapshots retain their twelve conditions. No billing configuration or quota is read from a real account.

## Historical alternatives

The [trial generator](../local/src/history_trials.rs) pairs the same hypothetical next result across three policies. Each split uses 14 conditions and 128 questions, including 128 cases without local availability, leaving 1,664 selections. Up to 32 past questions per case use the locally detected class. The synthetic subsequent outcome uses the reference class only after the recommendation. Simulated histories and outcomes have deterministic seeds, 721 and 1,381. The synthetic strong lane rotates by category. Simulated usefulness has 93% probability on that lane and 37% on others, or 55% on all lanes under noise. Another lane is made fastest. This intentionally creates disagreements between priorities.

Additional conditions include five observations, zero observations, conflicting feedback and reference results, an interruption-prone favorite, rate limits, billing exclusions, a missing client and a reversal of past strengths. Simulated wait measures the selected lane, with 10 seconds assigned to an interruption. It excludes other lanes and all desktop work. It is a modeling assumption. All timings in the table are synthetic.

| Split | Priority | Changed | Useful | Gained / lost vs Balanced | Mean wait | Interruptions | Local alone |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Development | Balanced | 0 | 908 (54.6%) | 0 / 0 | 1,442 ms | 47 | 0 |
| Development | Quality | 307 | 1,039 (62.4%) | 159 / 28 | 1,510 ms | 51 | 235 |
| Development | Speed | 562 | 832 (50.0%) | 114 / 190 | 1,069 ms | 32 | 306 |
| Held-out | Balanced | 0 | 902 (54.2%) | 0 / 0 | 1,420 ms | 43 | 0 |
| Held-out | Quality | 241 | 1,011 (60.8%) | 127 / 18 | 1,448 ms | 42 | 186 |
| Held-out | Speed | 495 | 834 (50.1%) | 103 / 171 | 1,131 ms | 32 | 262 |

Quality gained 109 net useful outcomes in the held-out simulation but lost 18 cases that Balanced got right. Under the deliberate reversal of past strengths it dropped from 68 to 63 useful answers out of 128. Speed lowered simulated mean wait by 20.4% while losing 68 net useful answers. The results depend on hand-chosen rates, count repeated scenarios for each prompt, and cannot be treated as independent observations about models. The eligibility and abstention checks are hard test conditions. Synthetic usefulness improvements are observations, never release gates for automatic spending.

## Reproduce

With the local Rust toolchain and dependencies available, run the following from the repository root.

```sh
mkdir -p target
python3 -B scripts/benchmark_routing.py > target/routing.json
cmp target/routing.json docs/benchmarks/2026-12-22/routing.json
```

The command uses Cargo offline, prints no independent conversations and launches no model clients. The JSON includes both splits, error row numbers, confusion matrices, before and after counts, simulated scenarios, frozen inputs and source digests. A prospective user pilot with independently evaluated answers, different model versions and a new holdout is still needed.
