# 33 · Formation overnight report

**Nova · December 22–23, 2026 · Phase 2 native Linux preview**

This report covers the earlier scorecard and routing work. [Current status](../PROJECT_STATUS.md) records the subsequent engineering review, its limits and the [developer workspace](42-develop.md). The guided study has ended.

**Keep Balanced as the default.** You can now see which models have worked well for a project, inspect the evidence behind a proposed change and revisit the answers it missed. Quality and Speed are opt-in. On held-out simulations Quality found 109 more useful answers than Balanced in 1,664 selections but lost ground after a reversal. On the broad trial with two real local models, both rules declined to switch. There is no new evidence for a ranking of GPT, Claude or Gemini.

**Formation spending was $0.** No prompts, sign-in probes or quota checks went to subscription clients during the overnight trials. No API dispatch, credits, overages, paid extras, purchases or plan changes. Real inference used cached local weights. Subscription indicators in the screenshots use scripted data. This does not measure the coding session's own included usage or establish current balances on your accounts.

## Try it safely on Nova

Run this in a Wayland terminal. The existing output links are ready. The demo creates a disposable home, starts synthetic clients in a loopback-only network namespace and discards the database when closed.

```sh
cd /home/matthew/projects/Personal/alina-formation
./scripts/score_demo.sh
```

If rebuilding, run `nix build . --offline` and `nix build .#bench-tools --offline -o result-tools` first. The offline build requires locally cached dependencies. The demo needs Linux user namespaces, util-linux and iproute2.

1. In **Synthetic lab**, press **Ctrl+P**. Choose **By task**. Switch from usefulness to speed or integer checks. Choose a task, then **Details & trends** under a model. Use **Tab**, **Shift+Tab**, **Page Up**, **Page Down**, **Home** and **End**. Follow a recent attempt to inspect the original.
2. Return to Local chats. Press **Ctrl+L** and enter `Implement a Rust iterator that groups consecutive duplicates.` Choose **Auto route**. Compare the Balanced choice to the suggestions underneath. Try **Quality**, then **Check again**. Repeat with **Speed**. **Manual selection** returns to your chosen providers. No send is needed.
3. Open **Task priorities**. Try **Code → Quality** and **Research → Local only**. **Use profile** removes just one rule. In the demo these settings vanish when the window closes. **Local pairs** illustrates local-only model selection.
4. In **Changing leader**, press **Ctrl+P** and choose **Replay history**. Compare **All**, **Last 32** and **Last 16** on the same 40 later questions. Open the latest rating loss or slower response. Switching the window changes only this diagnostic.
5. For your own saved project, use `result/bin/formation-desktop --local` and **Ctrl+P**. This can migrate the ordinary plaintext database to schema 22. See [backup instructions](../README.md#back-up-and-restore-a-personal-database) first. Opening Performance does not contact a provider. Choose **Local only** before running Auto route to avoid subscription checks. Real remote work still needs appropriate eligibility and confirmation. No remote test is required to explore this build.

## Screenshots

[![Four model cards in the synthetic lab](previews/native-performance.png)](previews/native-performance.png)

All workflow images below use the packaged desktop on private Wayland displays. The separate [local trial captures](31-local-evaluation.md#integrity-and-recovery) show measured timings from two Qwen models.

| Workflow | What to inspect |
| --- | --- |
| [By task](previews/native-task-ratings.png) · [Trends](previews/native-score-details.png) · [Keyboard focus](previews/native-scores-focus-last.png) | Sample counts, uncertainty, response times and independent feedback |
| [Quality](previews/native-history-routing.png) · [Speed](previews/native-speed-routing.png) · [Local advice](previews/native-local-advice.png) | Different recommendations for one draft, remaining allowances and manual choices |
| [Task priorities](previews/native-rule-saved.png) · [Narrow editor](previews/native-rule-narrow.png) · [Check again](previews/native-rule-stop.png) | Per-task defaults and a local-to-subscription transition that pauses for a fresh check |
| [Confirmed choices](previews/native-route-log.png) · [Replay](previews/native-window-16.png) · [Narrow replay](previews/native-window-narrow.png) | The choice actually made, diagnostic comparisons and examples where advice lost |
| [Shared source](previews/native-paired-preview.png) · [One at a time](previews/native-serial-running.png) · [Read while streaming](previews/native-passages-anchor-1.png) | Same approved context, active and queued states, focus while a preceding answer grows |
| [Decision details](previews/native-detail-reopen.png) · [Report](previews/native-report-questions.png) · [Removal](previews/native-source-revoke.png) | What is preserved on reopen, separate inclusion choices and the impact of deletion |
| [Library](previews/native-library-page.png) · [Search](previews/native-library-search.png) · [Oldest decision](previews/native-library-decisions.png) | Keyboard focus and the end of a long project on a narrow display |
| [Isolated installation](previews/native-isolated.png) | 10,000 synthetic attempts, two different local versions with the same long name and 5,000 ratings |

## What changed

* **Project performance.** [One record per original attempt](adr/033-performance-scorecard.md) supports GPT through Codex, Claude Code, Gemini and installed Ollama versions. Filter by project, eight task categories and date. Review completion, stops, interruptions, cutoffs, retries, median and P90 active duration, queue wait, cited answers and recent attempts. Three 30-day periods show trends. Rates have Wilson 95% intervals. Median intervals use observed ranks from six timings onward. A copied branch or a private continuation cannot inflate the score.
* **What counts as evidence.** Useful and Missed are editable personal ratings. A citation shows a contribution, including possible dissent. The built-in objective check covers a deliberately narrow [integer grammar](29-model-performance.md#what-the-numbers-mean). Uncheckable text stays unscored. The separate letter study does not feed the product. The [feedback ordering migration](adr/043-rating-order.md) prevents later ratings from influencing earlier predictions.
* **Routing.** [The worker](adr/034-shadow-routing.md) first applies availability, reserve, cap, billing and model identity checks. It computes the existing recommendation and the two alternatives locally. Only comparable, distinct first attempts from that project can justify changing the choice. Quality needs a decisive paired advantage against each rival. Speed needs a consistent 20% margin. Both require reliable completion. General, mixed, conflicting or sparse evidence can prevent a switch. Manual selection, Balanced, Task first, Most allowance and Local only remain available. No extra judge or background review request runs.
* **Controls.** [Per-task settings](adr/050-task-priorities.md) persist separately from the database. A Local only profile suspends subscription priorities. A change that would start subscription checks after a local-only check pauses for explicit rechecking. The desktop explains the winning evidence or why it abstained. A recommendation cannot authorize a send. Claude is still manual because its current check cannot establish automatic eligibility. An eligible subscription selection pairs with the local model. A local winner runs alone. [Local advice](adr/037-local-advice.md) checks model digests and both column orders.
* **Historical review.** [Confirmed routes](adr/046-confirmed-routes.md) records the selected original turn, effective priority, baseline, task correction and evidence use with no separate copy of the prompt, quota or rejected options. [Pair replay](adr/040-comparison-replay.md) answers a different question about how earlier information would have performed on later questions. It supports [three history lengths](adr/052-replay-windows.md). Historical quotas and overwritten feedback cannot be reconstructed.
* **Comparison and decisions.** Two local lanes can use [the same approved excerpt](adr/038-shared-file-context.md), independently stop or continue and [run one at a time](adr/041-serial-local-comparisons.md). Serial timings do not train speed advice. [Decision details](adr/044-decision-details.md) add rationale, alternatives, open questions and acceptance evidence. [Reviewed exports](adr/039-reviewed-evidence-export.md) include questions or additional notes only by explicit choice. The [standalone verifier](../scripts/verify_review.py) checks source hashes, selections and original quotes.
* **Reliability.** [Persistent queue rotation](adr/035-subscription-queue.md) gave the first position to each synthetic client three times across nine changing sets. [Stream commits](adr/045-stream-commits.md) batch text already available to the worker. [Supervised clients](adr/049-supervised-clients.md) handle blocked input and cancellation. Cleanup previews, bounded diagnostic output, deletion and [archive checks](adr/051-archive-validation.md) cover feedback and evidence. A stop never proves remote shutdown or settlement. No uncertain request is automatically repeated.
* **Desktop and portability.** [F6 and F7](adr/047-answer-reading.md) support resizing and reading while answers grow. Select and copy exact text, extend over graphemes, follow focus across reflow and inspect active or queued lanes. Stable accessibility identities prevent stale headings on returning from replay. Both visual and spoken labels distinguish installed model versions. The shell handles presentation and draft preferences. The worker retains the typed, headless logic and replaceable provider adapters. No custom OS, gateway, cloud account or shared memory is required.
* **Large projects.** [Worker completion](adr/053-worker-replies.md) and availability of the first action now coincide. The [library](adr/054-library-pages.md), search results and decision list render 32 records per page. **Ctrl+Page Up** and **Ctrl+Page Down** change pages. **Ctrl+Home** and **Ctrl+End** jump to either end. Search remains project-wide.
* **Billing tests.** The [tariff trial](adr/042-synthetic-price-trial.md) and [Responses fixture](adr/048-responses-fixtures.md) check rate changes, interruption, refusal, usage and unsettled costs with invented data. The latter is a small test-only projection of the [OpenAI event reference](https://developers.openai.com/api/reference/resources/responses/streaming-events) accessed December 22. There is no funded API dispatch path.

## Before and after

### Offline policy and classification

The [320 unique requests](30-history-evaluation.md) cover engineering, code, research, writing, math, planning, general and mixed or ambiguous work. The original 48 development and 16 challenge questions are preserved. The new 128 development and 128 evaluation questions are disjoint. The rules were frozen before scoring the evaluation set. Both sets share an author, which limits independence. An external annotation study remains open.

| Held-out measure | Before | After | Interpretation |
| --- | ---: | ---: | --- |
| Same four broad labels | 89/128 | 120/128 | 69.5% → 93.8% |
| Exact eight labels | Earlier detector offered four | 102/128 | 79.7%. Engineering and math each scored 10/16 |
| Balanced matches the expected routing rule | 2,007/2,048 | 2,038/2,048 | 16 synthetic conditions per task. Many leave only one possible choice |
| Ineligible choices | 0 | 0 | Across the tested exclusions. No live eligibility claim |

The [shadow comparison](benchmarks/2026-12-22/routing.json) gave every policy the same generated histories and possible outcomes. The evaluation split had 1,664 scored selections plus 128 cases without local availability. The values below are **simulated**.

| Priority | Changed vs Balanced | Useful | Gained / lost | Mean wait | Interrupted |
| --- | ---: | ---: | ---: | ---: | ---: |
| Balanced | 0 | 902 | 0 / 0 | 1,420 ms | 43 |
| Quality | 241 | 1,011 | 127 / 18 | 1,448 ms | 42 |
| Speed | 495 | 834 | 103 / 171 | 1,131 ms | 32 |

Under reversal, Quality fell from 68 to 63 useful results out of 128. Speed cut mean simulated wait by 20.4% at a cost of 68 net useful results. Each question appears under several scenarios. Those counts cannot be treated as independent user judgments.

A [follow-up simulation](37-history-windows.md) compared 81,792 later questions per rule over 1,296 generated paths. Limiting history to 16 yielded a 28.36 point usefulness gain on sustained reversal, but increased waiting time by 14.72% and failures by 1.35 points for Speed under interruptions. The 32-question and veto variants also failed predefined limits. They are diagnostic only.

### Actual local runs

Private Ollama on Nova had cloud features disabled and only loopback networking. No personal project content was used. Observations cover Qwen3 0.6B and Qwen2.5 0.5B Instruct Q4_K_M with the packaged worker and its default limits. They cannot predict subscription model performance.

| Study | Findings |
| --- | --- |
| [Broad tasks](31-local-evaluation.md) · 512 starts | In the 128 held-out pairs, Qwen3 completed 100 and Qwen2.5 completed 92. Median times for completed replies were 21.055 and 13.450 s. In 78 paired completions Qwen2.5 averaged 5.950 s faster. Only Qwen3 finished 22, only Qwen2.5 finished 14 and neither finished 14. Frozen recommendations changed 0/128 selections from either starting model. |
| [Integer pilot](31-local-evaluation.md#separate-arithmetic-pilot) · 80 starts | Explicit formatting made replies checkable for one model. Repeated pilot questions were excluded from the evaluation. |
| [Scheduling](34-scheduling-experiment.md) · 256 starts | In 32 held-out concurrent comparisons, Speed starting from Qwen3 selected Qwen2.5 on all 32. Its selected lane was faster 30 times. Mean active latency fell from 2,066 to 622 ms. Both models still ran. Qwen2.5 matched 21/30 checkable replies and Qwen3 had no checkable replies. Quality abstained. Serial minus concurrent wall time averaged −94 ms with an interval from −578 to +338 ms. Keep concurrent as the default. |
| [Blinded letter keys](36-answer-keys.md) · 512 starts | All replies completed. On held-out questions Qwen3 returned 30 valid letters and 15 correct answers. Qwen2.5 returned 108 valid and 26 correct, with 101 answers of A. Always returning A scored 32/128. Neither frozen rule changed a choice. |
| [Position control](36-answer-keys.md#follow-up-on-letter-placement) · 192 starts | Eight word-copy tasks, four rotations and three instruction variants. Neither model got any one item right across all four rotations within an instruction. Do not use these configurations as unsupervised judges. |

The five studies contain **1,552 local starts**. Additional smoke, follow-up and teardown diagnostics are outside the study denominators. The measured studies used successive installed worker versions, with binary digests where recorded. The published summaries were reproduced without rerunning inference. Ordinary electricity and hardware usage were not metered.

### Desktop and recovery

The [desktop study](35-desktop-evaluation.md) used private Wayland outputs, scripted streams and synthetic profiles. Public provider names there refer to protocol fixtures.

| Check | Earlier | Later | Decision |
| --- | ---: | ---: | --- |
| SQLite appends in an 800-delta burst | 800 | 82.7 mean | Keep batching ready text. Retain commit before display |
| Paced text p95 | 199.9 ms | 142.2 ms | Repeat measured 99.8 → 99.3 ms. Inconclusive for general latency |
| Pointer p95 in the same series | 144.2 ms | 307.2 ms | Regression. Repeat also worsened, 95.9 → 122.0 ms |
| 24 vs 40 ms polling, median p95 during resize on repeat | 99.5 ms | 126.2 ms | Reject the 40 ms experiment. Retain 24 ms |
| Stop while a synthetic client blocks on input | About 6 seconds, one late complete request | p95 25.7 ms Codex, 22.6 ms Claude, 19.5 ms Gemini | Zero complete late requests in 90 trials after the fix |
| Missing route table in a SQLite-valid database | “Ready”, backup and restore published | Failed checks, no publication | Reject this and 16 other damaged fixtures. Keep the original |

The [matched library test](35-desktop-evaluation.md#matched-outcomes) alternated two builds four times each, with 100 visits per run. For a project with 2,500 conversations, limiting the displayed list to 32 rows reduced median return p95 from **169.2 to 37.4 ms**. Median memory growth between visits 30 and 100 fell from 2,274 to 48 KiB. Opening Performance also improved from 166.4 to 156.2 ms at that percentile, though its worst observation rose from 205.0 to 217.6 ms. In a separate 400-visit run, the last 370 visits added 36 KiB of anonymous memory, down from 12,052 KiB.

The [final package measurements](35-desktop-evaluation.md#final-package) cover two virtual 4K displays, startup and repeated use. At p95, launching through the first saved keystroke took 875 → 512 ms with reused caches and 1,980 → 917 ms with fresh desktop caches. After 100 dashboard visits the desktop used 189.1 MiB of proportional memory. It averaged 0.0067% of one core over five idle minutes. Text painted at 50.4 ms p95 without input and 54.9 ms during selection and resizing. Keyboard and pointer responses measured 55.6 and 61.2 ms p95 respectively. The pointer run had two unusually slow observations of newly committed text at about 381 ms. Physical input and sustained performance are still open.

A [combined visibility test](35-desktop-evaluation.md#concurrent-observations) then ran twelve ordinary trials. All 384 text markers painted within 111 ms and all 480 pointer responses within 99 ms. Four additional trials deliberately paused a measurement reader or blocked a writer. Only the latter delayed visible text. These controls do not establish the cause of the earlier 381 ms delay.

The packaged worker on 10,000 synthetic attempts returned parsed scorecards in 79.3–153.9 ms p95 and replayed the newest 512 of 2,500 four-model comparisons in 97.1–180.9 ms p95. Recovery through parsed history took 25.7–37.9 ms p95, and stopping under output backpressure took 11.1–11.9 ms p95. Each range covers three series of 30 trials. Other checks were running. In the final [blocked input repeat](35-desktop-evaluation.md#repeat-cancellation-check) each client stopped within 21 ms at p95. None of the 90 clients received a full late prompt.

## Verification record

The [package receipt](benchmarks/2026-12-23/verification.json) identifies both binaries, the individual test modules, numeric records and checksums. Counts below describe different kinds of checks.

| Check | Final outcome |
| --- | --- |
| Offline Rust tests | 77 passed across engine (5), worker (41) and GPUI (31). All three passed formatting and Clippy with warnings denied |
| Script checks | Ruff checks and formatting passed on 93 Python files. Bash syntax passed on all six shell scripts |
| Worker and workflow regression | All 38 scripts passed in the complete repeat, including approval, quotas, recovery, deletion, backup and restoration |
| Desktop | All 22 focused scripts, 11 more local workflow checks and a long-list keyboard and pointer test passed on private Wayland displays |
| Accessibility | Three successful Orca and AT-SPI sessions with offline speech output. No physical listening or Braille check |
| Packaging | Nix evaluated four cached check outputs and launched zero new check jobs. Separate forced offline rebuilds of the worker and desktop matched. The host Wayland smoke test and [isolated launch](27-foundation.md) passed outside the development shell on Nova |
| Evidence | All six saved analyses matched byte for byte. Four stream timing summaries, 20 burst trials, two series of 90 stop trials, all eight list comparisons, two 100-cycle and two 400-cycle records and 16 concurrent visibility trials checked |

[Build and test commands](../README.md#verify-the-preview) are in the README. To reproduce the six archived results, four timing summaries and burst and cancellation checks with the cached toolchain, use the following.

```sh
cd /home/matthew/projects/Personal/alina-formation
python3 -B scripts/check_evaluation.py
```

The command checks the recorded designs and uses existing measurements for the local trials. No inference, network service or display is required. The simulated routing and window experiments rerun in Rust. A mismatch is a reason to investigate. Preserve the original results for comparison.

### Problems encountered

* A local timing process received a termination signal at development pair 63. After verifying database and receipt order, the collector continued at 64. One interrupted start remains counted. Two wrappers returned 130 or 143 after writing complete results. The numeric rows and receipts were checked separately. The helper now separates the private service process group, preserves signal statuses and checks cleanup. Subsequent local runs exited normally. No private Ollama daemon from this work remained.
* A first pacing run missed a marker. Repeated trials exposed a long stall and pointer regressions. The 40 ms variation failed replication. The [rejected patch](benchmarks/2026-12-22/experimental-polling.patch) is retained for inspection only.
* One [100-cycle run](35-desktop-evaluation.md#closing-a-completed-request) failed after 90 successful returns. Pressing Escape on a visible scorecard during worker exit produced a spurious stop warning. An instrumented process reproduced this race and checked clean, failed and delayed exits after the fix. The subsequent 400-cycle test exposed memory growth in the library. [Rendering fewer rows](35-desktop-evaluation.md#large-projects) addressed it. Diagnostic profiler runs had separate harness issues and are excluded from performance figures.
* A repeated stop test failed when the synthetic Claude client tried to resize a pipe already holding the prompt. Delaying the test reader reproduced the busy-pipe error. The fixture now synchronizes its two mock status checks with pipe creation. The production client was unchanged.
* An earlier screen-reader run reported a defunct title after Replay. Focus was correct on a fresh query, but Orca missed the task-table announcement. The title now follows the lifetime of the dashboard focus handle. The check requires fresh speech on repeated transitions. Private portal and Braille-service warnings remain. No physical speech or Braille assertion follows.
* Some early walkthroughs used stale control positions, exact anti-aliased text colors or an incomplete region of the replay table. Those tests were corrected and repeated. An outer test shell returned 143 before its child finished. A fresh complete run returned zero. The first isolated package test used bare chat rows and correctly got an empty scorecard. It now uses original attempts with metrics. The five-card screenshot also exposed a 12-pixel alignment error. The new visual check detects it.
* The owner pilot, independent labeling, live cloud inference, live quota and billing enforcement, third-party installation, physical displays and input, actual power loss, macOS and Windows are unverified. No paid or remote fallback was tried. The native Linux build is the target of this report. The Electron and Tauri reference hosts were outside this run.

## Phase 2 assessment

**Preview, with release gates open.** Completion is assessed against [B09–B13](20-implementation-backlog.md) and [F07–F09](05-functional-requirements.md). A percentage would imply precision the remaining external checks do not support.

| Ticket | Implemented and exercised | Outstanding |
| --- | --- | --- |
| B09 · Provider qualification | Admission and cap checks, denial fixtures, subscription visibility, synthetic tariffs, text and usage fixtures | Real included-only guarantees, changing entitlements, revocation and GPT account qualification. Funded API work needs separate authority |
| B10 · Coordination | Persistent fair starts, independent lanes, common local sources, cancellation, serial option, partial recovery and private follow-ups | Validate varying provider limits and correlated failures under attended use |
| B11 · Desktop | Comparison, selection, keyboard, screen reader simulation, scorecards, explanations and historical review | Physical N02 and accessibility work, mixed-monitor movement, IME and any real metered settlement |
| B12 · Decisions | Exact references, revisions, dissent, rationale, reviewed Markdown and JSON, independent verifier | Owner judgment of fidelity and unwanted disclosures on real reviews |
| B13 · Operational readiness | Scoped removal, diagnostic summary, archive validation, installed app checks, 10 scripted reviews with 20 source selections, 20 answer excerpts and 20 exports | Ten actual paired reviews and retrieval at least 24 hours later, independent machine, release notices and final acceptance |

## Recommended next work

1. Run the [ten-review owner pilot](32-local-reviews.md#run-the-ten-review-pilot) with a baseline workflow, matched material and timed next-day retrieval. Prefer local execution until a subscription's included-only behavior can be verified. The synthetic rehearsal cannot decide whether these tools save you time.
2. Collect a fresh, independently labeled set of engineering, math and multi-intent tasks. Freeze the labels and approval criteria before tuning. Evaluate prospective paired outcomes, counterbalance positions, and report overrides, withheld recommendations, losses and coverage. Keep the current default until that evidence supports a change.
3. Finish the physical accessibility and input-latency checks. Investigate long commit and paint delays under load. Reproduce on a second installation and reconcile the remaining native notices before any release.
4. Qualify remote adapters one at a time under supervision, including revocation and exhausted allowance. Preserve manual-only or blocked status when evidence is insufficient. Defer any API qualification that needs a key, credit or spend until it has separate authorization.
