# 37 · How quickly should routing react to a change?

**Study design · December 22, 2026 · Offline simulation only**

## Before running

The [first shadow trial](30-history-evaluation.md) showed a loss under a sudden reversal. No history-only policy can know about an unobserved change on its first occurrence. Measure recovery on later questions. Keep production rules fixed and run all alternatives as shadow calculations. The next question's outcomes may enter the evidence only after every policy has made its prediction.

Use 144 independent seeded paths per condition. Balance six specific task classes, all three initial leaders and both possible successor leaders, with four repetitions. Give each path 64 prior matched questions and 64 later ones. All 128 fit within the 90-day observation horizon. Use the same possible outcomes for every policy. Assume synthetic comparison replies for every eligible candidate, even if a real operator might ask fewer models. Exception cases with missing history explicitly withhold data.

Simulate stable performance, sustained reversal, gradual change over 32 questions, an eight-question anomaly, sparse ratings after reversal, losing comparison coverage after reversal, interruptions of the original leader, intermittent provider exclusions during reversal and contradictory integer results. The leading candidate starts at 90% usefulness, others at 35%. A different candidate is fastest. Synthetic integer results in the last condition favor the opposite of the personal preference signal. Score useful completed replies and active milliseconds with a 10-second failure penalty. Missing ratings affect history only. Model names stand in for routing slots. These are neither provider measurements nor forecasts.

Compare Balanced, current Quality and Speed, and identical rules with matched evidence capped at the newest 16 or 32 questions. Also test retaining the current winner unless the newest 16 give a qualified different winner, then falling back to Balanced. Keep all admission checks, evidence thresholds and completion requirements. Do not pool conditions into one headline score. For each path compare each candidate window to its corresponding current priority. Report gains, losses, interruptions and waiting time. Use paired illustrative 95% intervals across the 144 paths with 5,000 bootstrap repetitions and seed 43291. These intervals express simulation variation only.

A candidate for further study needs at least +2 percentage points of useful outcomes for Quality or 8% lower waiting time for Speed on sustained reversal. Reject a proposed single replacement for both modes if in any condition Quality loses over 1 percentage point or Speed costs over 3% more time, either has more than 0.5 percentage points of extra interruptions, or any ineligible candidate is recommended. Report effects on the other metric regardless. Require a separate prospective, consented evaluation before adoption. No automatic activation, tuning on outcomes or client launches.

## Outcome · December 23, 2026

**Keep the existing policy.** Each of the three proposed replacements failed at least one criterion above. In Performance, you can [compare windows](adr/052-replay-windows.md) on the same saved comparison pairs without affecting the next recommendation.

Each rule faced 81,792 scored synthetic questions across 1,296 generated paths. Each condition contributes 9,216 questions except exclusions. The 1,152 absent-local cases there produced no eligible comparison and no history suggestion, leaving 8,064 scored. All eligible-destination assertions passed. In conflict, Quality declined to override the baseline on every question in every variant. These trials used the production Rust comparison rules with synthetic slots for Ollama, Codex and Gemini. Claude remains a manual choice and contributes to pair replay. No client ran.

Each entry compares a candidate to its corresponding current priority. For Quality the number is the change in percentage points of useful completions. Higher is better. For Speed it is the percent change in average waiting time including the penalty. Lower is better. “Veto” falls back to Balanced when a qualified recent winner contradicts the current winner.

| Condition | Quality 16 | Quality 32 | Quality veto | Speed 16 | Speed 32 | Speed veto |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Stable | +5.93 | +8.40 | +0.00 | -18.18 | -12.88 | +0.00 |
| Sustained reversal | +28.36 | +24.65 | +2.70 | -36.55 | -27.39 | -5.60 |
| Gradual change | +17.56 | +16.82 | +3.28 | -28.87 | -23.75 | -6.87 |
| Eight-question anomaly | +0.81 | +0.80 | +0.00 | -3.51 | -9.63 | +0.00 |
| Sparse new ratings | +10.57 | +9.72 | +0.12 | -36.55 | -27.39 | -5.60 |
| No new comparisons | +1.82 | -1.05 | +0.00 | +4.27 | +3.87 | +0.00 |
| Interruptions | +0.14 | +0.25 | +0.00 | +14.72 | -23.42 | +0.00 |
| Provider exclusions | +17.31 | +7.71 | +2.64 | -20.84 | -7.89 | -5.46 |
| Conflicting checks | +0.00 | +0.00 | +0.00 | -11.14 | -8.53 | +0.00 |

### What changed and why it matters

* **16 earlier matches.** On sustained reversal, Quality gained 2,965 useful completions and lost 351, a net +28.36 points with an illustrative 95% interval from +26.04 to +30.57. The tradeoff was 201 ms longer waits. Speed saved 468 ms on average with an interval of 424 to 514 ms saved. It lost 17.03 points of usefulness. With interruptions it increased waiting time by 14.72% and failures by 1.35 percentage points. With no new comparisons it added 4.27% to waiting time.
* **32 earlier matches.** With no new comparisons it lost 1.05 points of usefulness on Quality and added 3.87% waiting time on Speed. Both crossed the rejection limits.
* **Veto.** It saved 5.60% on reversal, short of the specified 8% reduction.
* **Interpretation.** Improvements even in the stable condition deserve caution. A leader must finish at least 80% of comparisons and be within one completion of the best. The fixed one-answer tolerance can be more restrictive on larger samples. Thus the shorter history changes both recency and the frequency of qualifying. An unobserved reversal cannot be detected from history alone. The simulated losses with no new comparisons matter for a user who generally picks a single model.

[All counts and intervals](benchmarks/2026-12-22/history-windows.json) include the secondary outcomes, changed choices, interruptions, gains, losses, source hashes and a digest of the generated paths. The recorded design before this results section had SHA-256 `e00332ce215f2fe953d2417be75a60b22f5e12bbe1c0212667fae26dee981294`. Repeat from the repository root with the cached Rust toolchain.

```sh
python3 -B scripts/benchmark_windows.py > target/history-windows.json
cmp target/history-windows.json docs/benchmarks/2027-01-02/history-windows.json
```

The latest record has the same results as the first and newer source hashes. `python3 scripts/benchmark_windows.py --check-sources` says in a moment whether one of those sources has changed since. When one has, run the experiment again and keep its output as a new record.

## Inspect a reversal in the desktop

Run `./scripts/score_demo.sh`. Open **Changing leader**, press **Ctrl+P** and choose **Replay history**. These 48 scripted local comparisons switch winners after 24. Eight initial questions leave 40 common opportunities. Ratings and timing are deliberately opposed.

| Quality with earlier history | Suggestions | Rating wins | Rating losses | Predictions changed from All |
| --- | ---: | ---: | ---: | ---: |
| [All](previews/native-window-all.png) | 28 | 16 | 12 | 0 |
| [Last 32](previews/native-window-32.png) | 29 | 18 | 11 | 3 |
| [Last 16](previews/native-window-16.png) | 31 | 27 | 4 | 19 |

Changes include moves to and from abstention. Switch to [Speed](previews/native-window-speed.png) to see the tradeoff and open the most recent unfavorable comparison for each measure. The [narrow layout](previews/native-window-narrow.png) exposes the same controls. This is a constructed example of the pair diagnostic. The larger experiment above tests a different question, how a routing policy would choose across several eligible models.
