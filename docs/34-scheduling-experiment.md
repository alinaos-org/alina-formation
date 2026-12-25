# 34 · When two local models share a machine

**2026-12-22 · Separate local experiment on Nova** · [One at a time](adr/041-serial-local-comparisons.md) · [Broader local trial](31-local-evaluation.md)

## Design fixed before collection

Compare the default concurrent schedule with one local model at a time on the **same** questions. Use two separate disposable profiles, the packaged worker, cloud-disabled loopback-only Ollama and the same two installed weights as the broad trial. Use the [fixed schedule](benchmarks/2026-12-22/schedule.tsv) with 32 development and 32 held-out questions. These short integer problems are deliberately suitable for independent verification. They are separate from the earlier eight-problem pilot and from the 320 routing prompts. They have no bearing on cloud quality, research, engineering skill or general usefulness.

Ask `Calculate <expression>? Reply with only the integer.` once on each schedule. Use no context, tools or retries. Keep the default 512 output-token limit, cold starts and cutoffs. Model 0 is Qwen3 0.6B and model 1 is Qwen2.5 0.5B Instruct Q4_K_M. Hold column order constant within each question. Each split contains eight examples of each operation. The four combinations of first column and first schedule each occur twice per operation, in a shuffled order. Running the other schedule second can benefit from warm caches. Preserve recorded order. Neither model sees the target.

After development freeze the per-profile local-only recommendation for Math. Keep all thresholds and the serial timing exclusion. On the remaining 32 questions report both starting choices and the outcomes of keeping or applying each frozen suggestion. The study measures shadow choices. Both models still run. Only paired completed outputs in the supported signed-integer format can train Quality. Independently count answers matching the requested format and reference per **all starts**, plus conditional correctness per checkable answer and the unscored count. Do not convert prose into wrong arithmetic, rate answers on behalf of the owner or add a judge.

Measure elapsed time from worker invocation through receipt of the response, including local setup. The primary scheduling contrast is mean serial minus concurrent wall time among questions with **both answers complete on both schedules** on the held-out split. Report sample size, both directions of completion changes, median wall times, per-model active and queue time, simultaneous-order breakdown and an illustrative 95% paired bootstrap interval using 10,000 resamples with seed 53107. Include all starts for completion and an additional all-request wall time summary. Timings vary with load, output length and caching. A faster run can have worse answers. No automatic scheduling change follows this experiment.

Preserve numeric measurements only. Validate task labels, order, saved metrics, exact scoring and account start counters. Stop on a lost receipt and investigate before continuing. Look only at the frozen workload during development. No tuning on outcomes.

## Results on Nova

All 256 local attempts completed. In development, concurrent mean wall time was 1,853.6 ms and serial mean wall time was 2,109.2 ms. The [development snapshot](benchmarks/2026-12-22/schedule-freeze.json) was fixed before the first held-out result with SHA-256 `8bcd1251a0566e037506bd94e7e51ebe0128bb6d88031108bb673eb4b16279ef`.

**Keep concurrent execution as the default.** On 32 held-out questions, serial minus concurrent averaged −94.2 ms (−4.43%). The 95% bootstrap interval ran from −577.5 to +337.9 ms. Serial was faster on 17 and slower on 15. Both completed both answers every time, so the all-request summary and matched summary coincide. The median favored concurrent execution. The average effect changed direction between development and evaluation.

| Held-out measure | Concurrent | One at a time |
| --- | ---: | ---: |
| Mean wall time | 2,127.9 ms | 2,033.7 ms |
| Median wall time | 1,765 ms | 1,845 ms |
| Qwen3 median active time | 1,644 ms | 1,337 ms |
| Qwen2.5 median active time | 441 ms | 343 ms |
| Qwen3 median wait when second | No queue | 367 ms |
| Qwen2.5 median wait when second | No queue | 1,432 ms |
| Qwen3 integer matches / all starts | 0 / 32 | 0 / 32 |
| Qwen3 checkable | 0 / 32 | 0 / 32 |
| Qwen2.5 integer matches / all starts | 21 / 32 | 19 / 32 |
| Qwen2.5 matches / checkable | 21 / 30 | 19 / 29 |
| Qwen2.5 unscored | 2 | 3 |

Qwen3 had 32 unscored responses on each schedule. Its conditional accuracy is unknown. In development Qwen2.5 matched 17/30 checkable concurrent results and 19/32 serial results. Holding the question fixed does not force identical generated answers.

When concurrent ran first, serial averaged 423.2 ms faster. When serial ran first, it averaged 234.8 ms slower. With Qwen3 in column one, serial averaged 109.0 ms faster. With Qwen2.5 there, it averaged 79.4 ms faster. Each breakdown contains 16 questions per group. Warm caches and varying load can dominate a small scheduling effect.

### What the frozen suggestions changed

* **Speed, concurrent.** Starting with Qwen3, the suggestion chose Qwen2.5 on 32/32 held-out questions. Mean active time went from 2,065.7 to 622.2 ms (−1,443.5 ms or −69.88%). The suggested answer was faster 30 times and slower twice. Completions stayed at 32. Checkable results went from 0 to 30 and exact matches from 0 to 21. Starting with Qwen2.5, there were zero changes and zero gain. Both models ran regardless of the suggestion. The savings describe the selected lane.
* **Speed, serial.** The queue changes the conditions. The policy ignores serial timing for recommendations and made no changes starting from either model.
* **Quality.** Neither schedule supplied paired scorable references or ratings. No changes from either starting choice. A format difference alone cannot establish general answer quality.

### Evidence and caveats

[Numeric records](benchmarks/2026-12-22/schedule.json) · [Analysis including order effects](benchmarks/2026-12-22/schedule-effects.json) · [Fixed questions](benchmarks/2026-12-22/schedule.tsv)

The worker completed the last observation and the isolated wrapper terminated with status 143 during teardown. The outputs, development hash, schedule and zero subscription counters were independently checked. No private model daemon remained. Recomputing the analysis on the retained numeric records reproduced the saved result byte for byte.

```sh
python3 -B scripts/analyze_schedule.py docs/benchmarks/2026-12-22
```

A fresh `scripts/local_session.sh --schedule --compare` requires the two existing local weights. New measurements use an independent output directory. There is no subscription inference in this protocol.
