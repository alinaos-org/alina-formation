# 36 · Does faster routing also return the right option?

**Nova · Linux · Local inference · December 22, 2026**

## Protocol fixed before the first local call

Reuse the two cached model digests from the [earlier local trial](31-local-evaluation.md) on a private loopback network with cloud access disabled. Run two concurrent local answers per prompt. Use the packaged Formation worker and its standard settings. Do no tuning or retries. Use new, isolated profiles. No subscription clients, real user data, additional downloads or charges. Destroy generated answers after grading.

The [development](benchmarks/2026-12-22/choices-development.tsv) and [evaluation](benchmarks/2026-12-22/choices-evaluation.tsv) files contain 128 distinct questions each. Each split has 16 in each of eight domains. For every domain each key A through D appears four times, twice with each model in the first column. The [reader](../scripts/benchmark_choices.py) checks fixed hashes, order and uniqueness. One author supplied both sets and their keys. Problem forms can be related across splits. The evaluation measures selecting an answer under a format constraint. It cannot establish general writing, research, source verification or engineering quality.

Ask each question in a new conversation with four shuffled options and the same explicit request for one uppercase letter. Never supply the reference task, correct key, model identity, past outcomes or other reply. Record the actual detected task. The primary measure is a complete response containing just the correct uppercase letter after trimming surrounding whitespace. Count strict valid letters per start and correct letters per valid letter separately. Incomplete or nonconforming replies do not meet the task, but their factual correctness remains unknown. A secondary sensitivity check additionally accepts exactly `A.`, `A)`, `(A)`, `**A**` or `Answer: A` with the corresponding letter. No substring extraction, execution or judging model. Retain only the normalized letter or null, timings, counts, labels and provenance.

After development and **before** evaluation, freeze the worker's Quality and Speed recommendations by detected task. Apply each to the next 128 tasks from each fixed starting model. With no recommendation retain the baseline. Use only the detected task and the frozen table. Quality should abstain because these labels are external to the desktop. Never insert benchmark grades into rating or arithmetic fields. Compare primary successes, gained and lost successes, number of changes and mean matched timing. Show an illustrative paired 95% bootstrap interval over test questions with 10,000 resamples and seed 53107 for the primary difference and mean active time. Timings are from paired concurrent runs, so they do not predict a single model's wall time.

For a separate, offline comparison, ask what evidence these answer keys alone could support. Use at least eight development pairs on the detected task. Exclude General and Mixed, require at least 80% completion and within one completion of the best, then at least six differing primary outcomes on jointly completed questions and a lower 95% Wilson bound above 50%, rounded down to whole percent. A net deficit on jointly valid letters blocks a promotion. Also evaluate a veto on Speed if the proposed winner had fewer primary successes in development than the alternative. Apply both exploratory checks without changing the packaged policy. Report abstentions and regressions, even if every change is vetoed. Do not enable a policy from this study.

## What happened on Nova

The protocol above, including its heading and final newline, was fixed before inference (SHA-256 `dfec371675494178326297a25d28af4d4e17fc2404854a69a8d6d87be3fc488f`). The [development snapshot](benchmarks/2026-12-22/choices-freeze.json) was written before the first held-out pair (SHA-256 `c82532c3b977b9062d67bb24474338a4482b3e16ee83e57a09d53d87b8963a38`). All 512 starts ended with completed responses. Both model digests matched the earlier trial. All three subscription counters stayed at zero. [Measurements](benchmarks/2026-12-22/choices.json) · [Reanalysis](benchmarks/2026-12-22/choices-effects.json)

| Split and model | Valid / 128 | Correct / 128 | Correct among valid | Letters A, B, C, D | Median active |
| --- | ---: | ---: | ---: | --- | ---: |
| Development · Qwen3 | 34 | 16 | 47.1% | 24, 6, 2, 2 | 1,035 ms |
| Development · Qwen2.5 | 111 | 31 | 27.9% | 106, 1, 1, 3 | 894 ms |
| Held out · Qwen3 | 30 | 15 | 50.0% | 22, 4, 2, 2 | 1,207 ms |
| Held out · Qwen2.5 | 108 | 26 | 24.1% | 101, 1, 5, 1 | 1,003 ms |

**Every frozen rule abstained on all 128 held-out questions.** Neither policy changed an answer or time from either starting model. The external checks also changed nothing. Development had 72 General and one Mixed classification out of 128. Engineering and Writing had only four and three observations. No other task had a qualifying leader. The short questions and answer choices have different wording from the [routing prompts](30-history-evaluation.md). A very common default classification limits the evidence usable for this kind of request.

Choosing Qwen2.5 on every question instead of Qwen3 gained 17 primary successes and lost six. The difference was +8.59 percentage points, with an illustrative 95% interval of +1.56 to +15.62. Matched active time changed by −1,192.9 ms on average (−1,597.3 to −829.2). Qwen2.5 finished first on 84 questions and second on 44. **Always returning A would score 32/128**, more than either fixed model. Allowing the extra decorations raised Qwen3 to 16/128 and Qwen2.5 to 29/128. Conditional scores cover different subsets, so a higher fraction on valid answers does not establish a better model. None of these grades were imported into the product.

## Follow-up on letter placement

This exploratory diagnostic was designed after seeing the above results. An isolated metadata check found the expected qwen3 and qwen2 model families, separate chat templates, BF16 and Q4_K_M respectively. The [placement test](../scripts/benchmark_positions.py) uses eight new word-copy questions. It moves each correct word through all four positions. Each of the 32 layouts is asked with three endings, interleaved in a fixed shuffle. Instructions list letters in ascending or descending order, or simply request a single uppercase letter. The question, answer choices and expected position within each layout stay identical. The hash of the full stimulus list was `ca8cdb2c8d8b71154e635bfada86554aa2038f4bb1741bb5088bc950a993019f`. These 96 local pairs are additional diagnostics on the same worker. They involve eight underlying questions.

| Model | Instruction order | Valid / 32 | Letters A, B, C, D | Correct / 32 |
| --- | --- | ---: | --- | ---: |
| Qwen3 | A to D | 1 | 0, 1, 0, 0 | 1 |
| Qwen3 | D to A | 20 | 0, 0, 0, 20 | 6 |
| Qwen3 | No list | 1 | 0, 1, 0, 0 | 1 |
| Qwen2.5 | A to D | 32 | 32, 0, 0, 0 | 8 |
| Qwen2.5 | D to A | 32 | 29, 0, 0, 3 | 8 |
| Qwen2.5 | No list | 25 | 11, 8, 6, 0 | 8 |

[All 192 starts](benchmarks/2026-12-22/positions.json) completed. [No model](benchmarks/2026-12-22/position-effects.json) returned the correct letter for all four rotations of any item under a single instruction. Changing the wording affected format and position concentration. The experiment cannot isolate training, inference runtime, template or sampling effects. These models and settings are poor candidates for automatic blind multiple-choice review. Retain human review, counterbalance answer positions and measure both compliance and correctness. This finding does not apply to the remote providers.

## Reproduce

Recompute from retained measurements without any model or account.

```sh
d=docs/benchmarks/2026-12-22
mkdir -p target
python3 -B scripts/analyze_choices.py "$d" > target/choice-results.json
cmp target/choice-results.json "$d/choices-effects.json"
python3 -B scripts/benchmark_positions.py "$d/positions.json" > target/position-results.json
cmp target/position-results.json "$d/position-effects.json"
```

For fresh inference, first meet the [local model prerequisites](31-local-evaluation.md#reproduce-the-analysis). Run `./scripts/local_session.sh --choices --compare` and `./scripts/local_session.sh --positions --compare` separately. Use the new directories printed under `target/`. No download, prompt logging or provider client is required. Sampling and concurrent machine activity can change results. During these two runs CPU affinity was limited to logical processors 0–11. Other tests and a package build used the machine concurrently, so the timings are contextual. Both isolated services exited normally and their private directories were removed.
