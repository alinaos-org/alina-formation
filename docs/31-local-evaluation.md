# 31 · Local timing and completion on the routing tasks

**2026-12-22 · Evaluation protocol, Nova Linux** · [Task splits](30-history-evaluation.md) · [Local advice](adr/037-local-advice.md)

## Before running the trial

Use the installed Qwen3 0.6B and Qwen2.5 0.5B Instruct Q4_K_M weights in a private, cloud-disabled Ollama instance with loopback as its only network interface. Use the default packaged worker, full 512 token output limit, an empty temporary profile and the original task strings. Neither model receives the reference label, the other model's answer or a follow-up. No online research, execution of generated code, credentials or operator ratings.

Run the two models side by side on every new task from the [frozen routing benchmark](30-history-evaluation.md). Shuffle the 128 development tasks and the 128 held-out tasks separately with seeds 31927 and 31928. Give each model the first column eight times in each of the eight reference classes per split. Keep cold starts, length cutoffs and interruptions. Preserve only numeric timings, outcome labels, model identities, source hashes and run order. Check the saved dashboard totals against the per-attempt records. On a lost result stop and investigate without automatically repeating it.

Before starting the held-out tasks, store the local shadow recommendations from development for each detected task. Do not tune the rules or add any test observations to that snapshot. Use the detected class of each held-out question to look up the frozen recommendation. Where no recommendation exists, keep the selected model. Compare the proposed speed policy against **both** fixed starting choices, listing coverage and disagreements. Evaluate Quality only if matched personal or deterministic reference evidence exists. Never infer quality from completion or speed.

Report completion as complete runs divided by all starts. Report medians and P90s from completed runs. For paired speed effects, compare only prompts for which both policies produced a completed response. Include a paired resampling interval for the mean time difference and both directions of completion changes. Count time to a length cutoff separately from successful answers. Check the two column orders and the per-task breakdown. This is one shared-machine run. Both models run even when one would be selected. A faster observed lane may depend on resource contention, shorter or incorrect output or an early stop. The comparison cannot establish standalone latency, response quality or performance of any subscription model.

## Observations from the fixed run

**No held-out selections changed.** [The saved recommendations](benchmarks/2026-12-22/frozen.json) were frozen after development and before the first held-out prompt. Speed found too little consistent paired evidence within each detected class. Quality had no paired personal judgments or scorable integer responses. From either starting model both policies kept the starting model 128 times. There was zero measured gain from applying these suggestions. The cross-model timing difference below is descriptive.

| Split and model | Finished / started | Hit limit | Interrupted | Median / P90 when complete | Median time to cutoff | Median tokens when complete |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Development · Qwen3 | 101 / 128 | 26 | 1 | 21.471 / 36.780 s | 46.471 s | 242 |
| Development · Qwen2.5 | 96 / 128 | 32 | 0 | 12.648 / 25.087 s | 30.426 s | 242 |
| Held out · Qwen3 | 100 / 128 | 28 | 0 | 21.055 / 38.965 s | 43.892 s | 227 |
| Held out · Qwen2.5 | 92 / 128 | 36 | 0 | 13.450 / 25.370 s | 28.642 s | 268 |

On 78 held-out questions with two completions, Qwen2.5 averaged **5.950 seconds faster** (30.92% less than Qwen3's 19.243 seconds). The illustrative paired bootstrap interval for Qwen2.5 minus Qwen3 was −7.608 to −4.318 seconds (95%, 10,000 resamples, seed 53107). Qwen2.5 was faster on 63 pairs and slower on 15. With a 20% margin it won 51 and lost 7. Only Qwen3 finished on **22** questions, only Qwen2.5 on **14** and neither on **14**. An analysis restricted to paired times misses those 50 cases.

With Qwen3 in the first column, 33 of 64 questions finished on both models and the observed difference averaged −5.814 seconds. In the other order, 45 of 64 did and the difference averaged −6.050 seconds. Order was balanced within each reference class. Subject matter and competing system activity still varied.

| Reference task · 16 each | Qwen3 finished | Qwen2.5 finished | Both | Mean difference on both, seconds |
| --- | ---: | ---: | ---: | ---: |
| Code | 11 | 8 | 5 | −3.111 |
| Engineering | 10 | 9 | 6 | −10.192 |
| General | 16 | 14 | 14 | −4.645 |
| Math | 15 | 13 | 13 | −8.138 |
| Mixed | 12 | 12 | 11 | −6.677 |
| Planning | 8 | 8 | 5 | −6.776 |
| Research | 12 | 15 | 11 | −9.256 |
| Writing | 16 | 13 | 13 | −0.572 |

The task table uses reference labels. Formation sees only the prompt and groups the dashboard by **detected** task. Across both splits Qwen3 finished 201/256 (95% Wilson interval displayed as 73–84%) and Qwen2.5 188/256 (67–79%). The tiny samples in some rows, unverified content and high cutoff rates argue against promoting a global favorite.

### Integrity and recovery

One development process ended with status 143 at pair 63. A read-only comparison against saved turns, model digests, worker binary, frozen tasks and progress confirmed the interruption. Pair 63 remains one interruption and one completion. Collection resumed at 64 without resending any earlier question. Elapsed wall time for all 256 pairs was 7,208.493 seconds including downtime. The resumed wrapper exited 130 after final output. No private runner remained. These exit statuses are operational failures. All requested rows, receipts and persisted states were separately verified before analysis.

The [development file](benchmarks/2026-12-22/frozen.json) SHA-256 was `189489e7d52db486465e98eab3d4260cfe4d157f4a24a2db3e46b13e4b97ef72`. The [measurements](benchmarks/2026-12-22/timings.json) and [paired analysis](benchmarks/2026-12-22/local-effects.json) contain no response bodies. A SQLite backup of the disposable trial profile migrated from schema 17 to 21. All 512 outcomes, 256 receipts, integrity checks and original aggregates matched. The disposable profile was removed after verification.

A [retrospective replay on the migrated copy](benchmarks/2026-12-22/migrated.json) updates evidence after each previous question. It had 128 opportunities in six specific detected classes after the eight-question warmup. Speed suggested Qwen2.5 on three research questions. It finished two, including the only pair with two comparable times, which it won. In one case only Qwen3 finished. By the end of the trial Qwen2.5 was at least 20% faster on 15 of 20 timed research pairs. This later replay uses additional observations unavailable at the development cutoff. Keep the frozen result separate.

[Packaged scorecards](previews/native-qwen-results.png) · [Completion](previews/native-qwen-completion.png) · [Timing intervals](previews/native-qwen-time.png) · [Retrospective replay](previews/native-qwen-replay.png)

### Separate arithmetic pilot

An [exploratory prompt-format test](benchmarks/2026-12-22/arithmetic.json) used 80 local starts, including a pilot and two runs of the same small set. In the last run, plain prompts yielded no scorable references. Qwen2.5 finished 7/8 and Qwen3 finished 8/8. With “Reply with only the integer.” both completed 8/8. Qwen2.5 returned eight checkable answers with six matches (95% Wilson interval 40–93%) and 408 ms median time. Qwen3 had no checkable replies and a 1,505 ms median. Speed observed eight material wins for Qwen2.5. Quality abstained. Repeated pilot examples do not enter held-out evaluation. See the [separate scheduling study](34-scheduling-experiment.md) for fresh questions.

### Reproduce the analysis

From the repository root, this command needs only the saved measurements and Python. The two frozen hashes in the output also identify the analyzed files.

```sh
python3 -B scripts/analyze_local.py docs/benchmarks/2026-12-22
```

For a new measurement with the two preinstalled weights, use `scripts/local_session.sh --benchmark --compare`. This creates a separate trial under `target/`. The time and generated outputs can vary. A new run does not overwrite this evidence.
