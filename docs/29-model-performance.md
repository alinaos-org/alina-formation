# 29 · Performance and historical routing

**2026-12-22 · Native Linux preview** · [Scorecard decision](adr/033-performance-scorecard.md) · [Routing decision](adr/034-shadow-routing.md) · [Evaluation](30-history-evaluation.md)

## Explore a project

Open **Local chats** with **Ctrl+4** and press **Ctrl+P** or choose **Performance**. Pick a task and a time window. Each card shows the fraction of completed attempts, the median active time for completed responses, personal ratings, arithmetic reference checks, cited answers and retries. Subscription start counts and limits apply to the entire personal profile for the current UTC day. They do not estimate the provider's remaining allowance. Opening the dashboard reads the local database only.

Use **Page Down** and **Page Up** on long scorecards and recommendation screens. In the scorecard, use **Home** or **End** to jump to the start or end of the results. These shortcuts keep the current filters.

From **All tasks**, choose **By task**. Compare usefulness, completion, active time, integer checks, cited answers or retries for each model. Change the time window or choose a task row to open the corresponding cards. Percentages show their samples and intervals. Unrated and unscored answers stay outside those denominators. Models may have answered different sets of questions. Only the paired evidence below can change a recommendation.

Choose **Details & trends** to see intervals, interruptions, cutoff responses, explicit stops, the 90th percentile time and three rolling 30-day windows. **30 days** shows just the most recent period. The six most recent matching attempts link back to their conversations. **Escape** returns to all models, then to the previous chat. **Refresh** reads saved history again. Task filtering and refresh keep the same model selected when present.

In an original answer choose **Useful** or **Missed** to record your opinion. Choose it again to clear it. A rating stays with that answer in the local database, never in the prompt. Another open view with an old rating revision must reload before editing. Deleting the chat removes the observations. A restored backup reflects the ratings it contained when created.

## What the numbers mean

| Measure | How Formation counts it | Interpretation |
| --- | --- | --- |
| Completed | Complete ÷ started, excluding requests explicitly stopped by the user. Keep interruptions and length cutoffs in the denominator. | A successful completion says nothing about correctness. |
| Rated useful | Useful ÷ (Useful + Missed) on completed originals | A personal preference. Unrated answers contribute neither positive nor negative evidence. |
| Integer checks | Exact integer matches ÷ eligible question and response pairs | Narrow reference check. Unscored prose, unsupported expressions and missing results are outside its denominator. |
| Cited answers | Number of originals cited by one or more retained decisions | Includes supporting and dissenting evidence. Editing or deleting a citation changes the count. |
| Timing | Elapsed worker time for a completed lane from active work to final result | Includes setup and checks inside that lane. Excludes waiting for a scheduler slot. The median and nearest-rank P90 use the same samples. |
| Retries | Original retried dispatches for the model | A retry can have many causes. It carries no penalty by itself. |
| Rate intervals | Wilson 95% intervals rounded out to integer percentages | A high percentage on very few observations carries substantial uncertainty. |
| Median interval | A central range of observed times using the binomial ranks for 95% coverage. Hidden below six timings. | Uncertainty about the median. A new answer can still take longer. Repeated prompts, selective ratings, shared load or model changes can reduce the usefulness of all intervals. |

The integer checker accepts two signed decimal integers separated by a space-delimited operator and a single integer response. Supported operators are `+`, `-`, `*`, `×` and exact `/`. The prompt can start with `What is` or `Calculate` and end with a question mark. The optional suffix ` Reply with only the integer.` is recognized. For example, `What is 12 * 7?` paired with `84` passes. `It is 84.` remains unscored. Overflow and division by zero are unscored. No generated code runs. Entire topics like research quality remain unverified.

The worker groups by project, origin, recorded model name and digest. For installed models, the cards and spoken control labels include eight characters of the digest, omitting the optional `sha256:` prefix for display. Two versions with the same tag can appear separately. Details show a longer prefix. Short labels alone cannot establish identity. Model labels from a remote client can be aliases. Older original live comparisons with a settled response can contribute. Earlier provider durations are shown separately and never enter speed comparisons. Local turns without dispatch receipts, imports, branch copies, snapshots, private follow-ups, review requests and unsent lanes do not count as new answers. A copied citation can still point to the original observation. Unknown dispatches are shown separately. Each original turn’s creation time determines the reporting window. Old untagged prompts are classified locally using current rules, so their category can change across versions.

## Ask once

1. In Local chats press **Ctrl+L**. Choose the local model, eligible subscriptions and Gemini effort. Manual comparison uses these choices directly.
2. Enter a question. Choose **Auto route** for a read-only check. The local classifier sees up to 4,096 characters and 384 words. Only the task label, project, candidate selections, routing mode and model identities reach the worker for this step. No draft is sent to a provider.
3. Review the task and adjust it if needed. The available classes are General, Code, Writing, Research, Engineering, Math, Planning and Mixed. A mixed or unfamiliar request has no historical preference. Choosing a task checks eligibility again.
4. Select a priority. After changing priorities, choose **Check again**. This preserves an explicit task choice. Use **Detect task** to classify the edited question again. The mode is profile-wide. A damaged preference file defaults to Local only with a warning. **Manual selection** returns to the original provider controls.
5. Read each candidate's status, the selected models and the historical comparison. Check the included-usage and paid-extra conditions yourself before confirming a remote request. Confirmation and sending are separate actions. Edits invalidate the check even after undo. Checks expire after 60 seconds. A failed send never silently switches clients.

| Priority | Behavior |
| --- | --- |
| Balanced, default | Eligible remaining percentage with a bounded 15-point task preference for Codex on Code and Gemini on Research. |
| Task first | Prefer the eligible task match even with little allowance remaining above the reserve. |
| Most allowance | Choose the highest remaining percentage using the tightest reported window. |
| Local only | Skip all subscription checks and confirm just the chosen Ollama model. |
| Quality, opt-in | Use clear paired personal preferences or integer-reference wins. Fall back to Balanced on sparse, conflicting or unreliable evidence. |
| Speed, opt-in | Prefer consistent time savings of at least 20% subject to coverage, completion and checked-answer safeguards. Personal usefulness can fall. Otherwise use Balanced. |

The rules never grant access to a disabled, capped, unknown, credit-backed or blocked subscription. A local model is required. With no eligible subscription, use Local only explicitly. Claude requires manual verification because its current account probe cannot establish eligibility. Historical modes compare only eligible subscription clients plus the selected Ollama baseline. A local winner results in one local answer. A subscription winner results in a two-lane comparison with the selected local model. Local only is the way to avoid even read-only subscription probes.

## Choose a priority by task

[Saved task priorities](previews/native-rule-saved.png) · [Narrow layout](previews/native-rule-narrow.png) · [Draft using Code](previews/native-rule-code.png) · [Recheck after a task change](previews/native-rule-stop.png)

In **Ctrl+L**, open **Task priorities**. Try **Code → Quality** and **Research → Local only**. The profile's other tasks keep their existing default. Choose **Use profile** in Code to remove only that setting. Press Escape to return. Opening the page invalidates an earlier check and confirmation. No client runs while setting these preferences.

* Task settings persist across the personal profile. A Local only profile pauses all subscription priorities. Open drafts keep their loaded settings. Reopen to see changes made in another window.
* A priority chosen directly on the question changes the profile default and overrides saved task choices for this draft. It preserves those choices for new drafts. Saving a task choice returns to task-based selection. Manual comparisons continue to use the separate provider controls.
* Check the detected task, selected priority and providers before routing. Changing the task can change the priority. If a local check would switch to subscription checks, choose **Check again** to allow a fresh check. Nothing is sent by the recommendation. **Check usage** and manual comparisons are separate actions.
* A malformed preference file prompts a warning and Local only selection. The files are `route-mode-v1.json` and `route-tasks-v1.json` under the Formation data directory. [ADR 050](adr/050-task-priorities.md) covers precedence, invalidation and concurrent edits.

## How history is used

Existing modes preserve their original choice. **Shadow recommendations** show what Quality and Speed would do without changing the destination. The two opt-in modes show the ordinary Balanced choice alongside the evidence. A ranking is a recommendation only. It never activates paid access or supplies consent.

* Use up to 512 recent candidate groups from 90 days of one project and one specific task. Require the chosen local model name and digest and the exact Gemini variant. Codex's recent reported model is a proxy for its default. If matched history mixes Codex models, abstain. A later default may change.
* Require original, started first attempts on the same question in the same comparison for every candidate. Ignore explicit stops, retry copies and duplicated prompt text. Keep the newest matched occurrence of a repeated question. Require at least eight distinct questions.
* For Quality, compare the two ratings or two checked outcomes on each matched completion. Count a win only on a disagreement. Require at least six decisive samples and a lower 95% Wilson bound above 50% against **every** rival on one measure. A net disadvantage on the other measure blocks the preference. Decision citations never vote.
* For Speed, require eight pairs with positive active times against every rival. Count the share where the candidate takes at most 80% of its rival's time, including near ties in the denominator. Require the same lower bound above 50%. A net deficit in matched integer checks blocks the faster candidate.
* The leader must complete at least 80% of all matched questions and be within one completion of the best candidate. A subscription leader must have more than five percentage points above the configured reserve to change a choice. These extra guards apply to historical promotion. Ordinary Balanced selection still uses the user's actual reserve.

**No change** can mean several things. With enough matched questions, the explanation reports the fewest usable comparisons between any two candidates for each measure. These minima may come from different pairs. A zero for ratings can mean both answers received the same rating, one lacked a rating, or one was incomplete. On a close local result, the speed explanation shows the count of substantial wins in each direction. The two counts can sum to less than the total when neither answer was 20% faster.

## Choosing between local models

With **Local only**, an installed alternative and a specific task, the [local comparison panel](adr/037-local-advice.md) shows paired suggestions. Only distinct first questions with the same dispatch receipt and exact current model versions count. A speed advantage also requires at least two timed pairs with each column order. These are measurements on shared hardware. **One at a time** keeps the other local request queued until the first client returns. Serial starts and queue delays are visible in the details. Timing advice and replay ignore these timings. Ordinary local single-model conversations and requests to **Both** count as observations. A private send to a single lane of a pair stays outside ratings and scores. See [the local guide](32-local-reviews.md). Changing the selected model requires **Select and recheck** followed by fresh confirmation. No subscription client runs in this mode.

## Test earlier suggestions on later questions

Choose **Replay history** in the Performance overview. Select **Quality** or **Speed** and a task. The [replay view](previews/native-replay.png) shows pairs in the current project, using up to 512 recent comparison chats within 90 days. This fixed window is independent of the scorecard period filter. The first eight distinct questions for each task and model pair supply history. The next unseen question tests a suggestion computed only from prior questions. Repeats can refresh later history. Pairs with fewer than nine distinct questions have no test outcome. A lack of decisive evidence can also leave a qualified pair without a suggestion.

For each card, compare the number of suggestions for each model, how often the suggested model completed and how often only the alternative finished. Each measurement uses its own coverage. Wins, losses and ties describe the suggested answer versus its partner. Near ties in active response time count as ties in this outcome display. Unmeasured results include pairs missing either outcome, feedback or a usable time. The latest unfavorable example for each measure links to its original chat. The selected priority comes first. **Escape** returns to the overview.

When a pair has enough history, change **Earlier questions** from **All** to **Last 32** or **Last 16**. The opportunities stay fixed. The number of earlier questions that can influence each prediction changes. A change includes a suggestion becoming an abstention or the reverse. These controls do not set a routing preference. See [the example with a change of leader](37-history-windows.md#inspect-a-reversal-in-the-desktop).

Predictions use only retained ratings known before that chat. A later correction cannot help an earlier prediction. **Later feedback excluded** counts test questions for which a decisive pair was unavailable at that time. Pre-upgrade ratings can inform new questions after the upgrade. The current ratings still score the outcome. See [rating order](adr/043-rating-order.md).

This is retrospective. Later edits and deletions can change the result. Four answers can yield six correlated pairs. Comparisons include manual choices, including Claude, without testing previous quotas or whether Auto route would have selected them. The replay makes no request, grants no access and changes no preference. See [ADR 040](adr/040-comparison-replay.md).

## Inspect confirmed routes

From **Ctrl+P**, choose **Confirmed routes** when your project and filter have any. This is a [record of actual choices](adr/046-confirmed-routes.md). Previewing a suggestion, running a manual comparison or reopening an old chat adds no record. A selection exists once Formation records the new question with its confirmed route. A later denial, stop or interruption can still prevent a completed answer.

* **By priority** shows selections, starts, explicit stops, unsent and uncertain starts. Check the samples before comparing completion, personal ratings or integer matches. The local comparison partner gets its ordinary model score and contributes no second selection.
* **Recent selections** shows the latest 24 within the filter, six at a time. Read the task, any manual correction, and whether Quality or Speed used prior comparisons. An unchanged choice can reflect the evidence agreeing with Balanced or a lack of usable evidence. Follow **Open chat** to inspect the actual answer. Deleting that chat removes the record.
* A later rating edit or decision changes the observed result. The chosen priority stays fixed. These observations do not train the router. Averages across different selections do not show what would have happened if you had chosen differently.

[Priority summaries](previews/native-route-log.png) · [Recent choices](previews/native-route-log-end.png)

## Manage history

From **Performance**, choose **Manage history** for a preview. Choose **Ratings only** to clear personal feedback while keeping chats and reference checks. Age-based removal keeps linked, imported, interrupted, rated and reviewed conversations. **All history** covers the selected project’s chat history and saved decisions. Check the project, counts and example titles before entering the phrase and pressing the separate removal button. The preview expires after five minutes. Select the scope again if any affected data changes. See [the recovery and deletion limits](adr/036-cleanup-and-diagnostics.md).

## Disposable demonstration

From the repository root on Linux, run these commands in a Wayland session.

```sh
nix build .
nix build .#bench-tools -o result-tools
./scripts/score_demo.sh
```

This opens **Synthetic lab** with 48 invented comparison chats, fake clients, a disposable profile and loopback networking only. Close the window to discard the lab. Press **Ctrl+P**. Try the Code filter and a model detail. Return to Local chats and press **Ctrl+L**. Enter `Implement a Rust iterator that groups consecutive duplicates.` and choose **Auto route**. The scripted comparison illustrates a different winner for each priority. Under **Local pairs**, try the same question with **Local only** to compare the two local fixtures. In **Changing leader**, the preferred answer changes halfway through 48 paired questions. Use Replay history to compare the early and recent evidence on the same test questions. Scores, quotes, timings, client names and allowances in this demonstration are invented.

For a separate real local test, see the [local test instructions](31-local-evaluation.md). The local test uses two existing model files, a private Ollama daemon and a new profile. It loads no personal conversations.
