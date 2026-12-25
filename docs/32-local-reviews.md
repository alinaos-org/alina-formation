# 32 · Run a local review and check it later

**2026-12-23 · Native Linux preview** · [Scorecard](29-model-performance.md) · [Paired sources](adr/038-shared-file-context.md) · [Reviewed exports](adr/039-reviewed-evidence-export.md)

## Compare two local models

Start a local-only Ollama daemon with at least two distinct installed text models and cloud access disabled. The app verifies model identity and an 8,192-token minimum context window. From the repository root run `result/bin/formation-desktop --local`. The [offline demo](../README.md) lets you try the controls with invented answers. Keep personal data outside that demo.

1. Select your project, choose **Compare two** in the local model picker, then choose models A and B. Each receives its own completed history. **Both** sends one shared question. **A only** and **B only** are private follow-ups within the chat. They stay out of the other model's history and out of performance ratings.
2. For limited memory, choose **One at a time** or press **Ctrl+E**. The send button changes to **Send A then B**. This window remembers the setting until you change it or close the app. B waits for the first client to return, then Formation verifies B again. Use **Cancel queued B** to prevent an unsent B from starting. Stopping A requests cancellation and keeps B eligible. The worker cannot guarantee a stopped model has unloaded. See [scheduling](adr/041-serial-local-comparisons.md).
3. Enter a non-sensitive question. For example, ask how to recover a request after an interruption. Press **Ctrl+U**. Enter absolute file paths, one per line. Use **Shift+Enter** for a newline and **Enter** to preview. Add `#L2-5` to select lines 2 through 5 inclusive, or `#L3` for line 3. Omit the suffix for the entire file. Leave the field blank to review the requests without adding text.
4. Review the [two requests](previews/native-paired-preview.png). Check the exact user message and history, model names and digests, selected lines and omitted bytes. **Escape** cancels. **Ctrl+Enter** confirms both local requests. An edited file, model, ordering or conversation requires a fresh preview. A failed preflight prevents the pair from starting. Once started, each attempt can end differently.
5. Check the response labels. A queued request can still be cancelled. A confirmed start without a final response remains uncertain. [Serial timing](previews/native-serial-running.png) separates waiting from active response time. Timing advice excludes serial pairs to avoid mixing modes.
6. Choose **Use in decision** on the completed answers. Open **Decision** with **Ctrl+D**, edit the conclusion and dissent, and trim each selection to an exact continuous quote. Review each original. Save with **Ctrl+S**. Reopen saved decisions with **Ctrl+H**. A citation records a contribution even when the answer was wrong. Mark personal usefulness separately.

The picker accepts at most four standalone UTF-8 files of up to 1 MiB each. The combined limit per local context is 6,144 bytes with a history allowance. Avoid credentials and private client directories. There is no remote file picker. Selected text becomes saved conversation content. Later turns may include it in history. A retry uses retained text. No generated command or link is executed by this workflow.

## Read answers as they arrive

In a two-column local comparison, drag the divider or use **F6** and the arrow keys. **Home** resets the divider. Narrow displays stack the answers. Press **F7** or **Shift+F7** to focus the latest local reply in either direction. On that reply, **Ctrl+A** selects the text generated so far, including Markdown. Further output stays outside that selection. Press **Ctrl+C** to copy. The same shortcuts in an editor operate on its draft.

Drag to select part of one visible paragraph, heading or code block. Use **Shift+Left** and **Shift+Right** to move the end of the selection, including across a combining character or joined emoji. Keyboard extension follows the original text, which may include Markdown separators. **Tab** clears the selection. **Escape** can still request a stop while answers are streaming.

[Excerpt selection](previews/native-passages-drag.png) · [Stacked reader](previews/native-passages-reader-b.png) · [Focus during streaming](previews/native-passages-anchor-1.png) · [Two active lanes](previews/native-dual-load-last-interactive.png)

## Save and verify a decision

Expand **Decision details** below Disagreement. You can record your rationale, alternatives, open questions and acceptance evidence. Each field accepts up to 2,000 characters. Hide the fields to collapse the form. They still save with **Ctrl+S**. To remove saved details, clear all four and save again. For a proposed replacement, check the carried-over details before approval. [ADR 044](adr/044-decision-details.md) describes preservation and deletion.

These notes stay out of the brief export. In a detailed preview choose **Include decision details** to add them. This is independent of the question switch. Review the entire resulting text. Notes do not affect the scorecard or grant authority.

Use **Preview detailed export** in the saved decision. Choose JSON for checking or Markdown for reading. Version 1 brief export remains available. Version 2 indexes the selected answers, byte ranges, timing, reported usage, direct file ranges and content hashes when known. It does not contain full original files or answers beyond your selected quotations. Excerpts and your own text can still contain sensitive information.

**Include local questions** adds a question only when Formation can identify its boundary in a directly staged local request. Subscription, imported, ambiguous and private-lane questions remain omitted. Check the [actual preview](previews/native-report-questions.png) for inclusions and omissions. Save the displayed SHA-256 separately if you want to confirm the exact reviewed bytes later. The preview expires in five minutes. Enter a new filename without an extension using 1–96 ASCII letters, digits, dashes or underscores. Choose **Save exact copy**. The file goes to a regular Downloads directory. Existing names and symlinks are refused.

This example assumes two cited turns numbered 17 and 18. Supply the original text of each answer with its exact bytes, including newline conventions. Replace the paths, turn numbers and digest with those from your own review. Run from the checkout.

```sh
python3 -B scripts/verify_review.py "$HOME/Downloads/recovery.json" \
  --source "$HOME/reviews/first.md" --source "$HOME/reviews/second.md" \
  --answer 17 "$HOME/reviews/answer-17.txt" \
  --answer 18 "$HOME/reviews/answer-18.txt" \
  --expected-sha256 "$PREVIEW_SHA256" --require-all
```

Without the optional expected digest, the verifier cannot confirm the document is the same one you approved. Without supplied originals, ranges and hashes alone cannot establish the quote or source. **--require-all** makes missing referenced originals an error. Source hashes cover whole files. Changing a line outside a selected range also changes the hash. Quote offsets are UTF-8 bytes, starting at zero and excluding the end. The verifier reads only the files you explicitly name. It does not authenticate the author, reconstruct inherited context, verify provider charges or judge whether an answer is correct.

## Remove a file version from retained history

Open the local chat and find **Linked file versions**. Choose **Review removal** beside a whole-file hash. Check the [affected chats and decisions](previews/native-source-revoke.png) before typing the confirmation. Removal includes **whole linked conversations** in the current project, even if the same file was renamed or different ranges were used. Links can be inherited by branches and saved comparisons. Inheritance is deliberately conservative. A derivative can appear even if the selected text never reached a particular answer.

**Escape** before confirmation leaves the data in place. The separate delete action removes the chats, ratings and decisions and invalidates earlier file previews. The source file stays on disk. Copies manually pasted, disconnected before tracking began, held in other projects, exported, backed up or stored by providers remain outside this removal. Restoring a backup can bring back old content. See [backup instructions](../README.md#back-up-and-restore-a-personal-database). A fresh selection is possible after removal. There is no permanent ban on that file.

## Run the ten-review pilot

**Optional human study.** The owner ended the guided session on December 23. [Ten engineering decisions](41-engineering-review.md) now inform the next development work. Keep that review separate from human observations. Do not ask the owner to finish this study as a condition of using the app.

Prepare a blank worksheet in a new private folder outside this checkout. This step sends no requests.

```sh
python3 -B scripts/review_pilot.py "$HOME/formation-personal-pilot"
```

The folder contains `worksheet.md`, `cases.json` with the source locations and hashes, and `observations.csv`. Record the baseline workflow before starting. Follow the indicated order. Use matching prompts, sources and models in fresh chats. One workflow starts first for five cases and the other for five. Keep the evidence and measurements for each separate. Do not enable paid access for the pilot.

Record elapsed minutes, missing constraints, corrections, usefulness from 1 to 5, incremental dollars, unauthorized transfers and an ISO 8601 save time including the UTC offset. Leave unknowns blank. At least **24 hours later**, attempt to recover the original evidence for each decision. Record the check time with offset and 1 for complete recovery or 0 for failure. Keep originals outside the repository. To summarize the worksheet, run the following.

```sh
python3 -B scripts/review_pilot.py "$HOME/formation-personal-pilot" --summary
```

Only completed pairs contribute to paired differences. Positive time means Formation took longer. Missing or unfinished rows cannot pass the pilot. Spending or transfers are flagged even in unfinished rows. The proposed release criterion is at least eight of ten decisions with recoverable evidence, no unauthorized transfers and a recorded comparison against current practice. The [automated rehearsal](../scripts/check_pilot.py) tests the mechanics with fixtures. Its invented answers and timestamps provide no evidence of human usefulness or next-day recall.

The summary distinguishes a recorded save from a completed observation. For a partially entered row it lists the fields still missing. Entering an offset-aware save time gives the earliest permitted evidence check. The check is due after 24 elapsed hours, including across changes of local time. The worksheet does not schedule or perform the check. Leave a cost blank if it remains uncertain.

### Record one observed pass

After saving a real decision, use the matching command below. Record the second workflow separately when you finish it. The prompt asks for measurements only. Keep your answer and any notes with the original decision.

```sh
pilot="$HOME/formation-personal-pilot"
python3 -B scripts/review_pilot.py "$pilot" --record 1 formation
python3 -B scripts/review_pilot.py "$pilot" --record 1 baseline
```

Press Enter to skip an unknown value. Review your entries and type `save` to fill those empty cells. Use ISO 8601 times with the offset at the event, for example `2026-12-23T14:35:00-08:00`. Do not use the example as an observation. The recorder skips recorded fields and checks for intervening edits before replacing the private CSV. Keep other editors closed when recording. To correct an existing entry, review the original evidence and edit the private worksheet directly.

Return to the same command after the 24-hour interval. Attempt retrieval before consulting the original evidence. Record a failed retrieval as `0`. A blank field means the outcome is unknown. Neither a stored quote nor an automated replay counts as a person's evidence check.

### Use two subscriptions for a review

**Decision 1.** After a crash, how should the app handle a local request marked started with no final reply? Include replay and charge uncertainty.

Start in Formation for this case. The second pass is the operator's usual method using the same models in separate fresh conversations. The two methods alternate order across the ten cases. For a prepared case, skip preparation and inspect its current status first. The images here show a rehearsal with simulated replies.

Use this alternative when both runs should use Claude Code and Gemini 4 Hydrogen Medium without a local answer. First prepare the blank worksheet once, open the desired personal project in the desktop and record the usual comparison method. The example assumes the active project is named **Formation Pilot**.

```sh
pilot="$HOME/formation-personal-pilot"
python3 -B scripts/review_pilot.py "$pilot" --subscription-draft 1 --project "Formation Pilot"
./result/bin/formation-desktop --subscription-draft < "$pilot/01-draft.json"
```

Preparation verifies the selected project and the two document versions against the case manifest. It writes a private numbered plain text file for the baseline and a matching draft for Formation. Existing files are refused. For a prepared case use the launch line only. If you already submitted a case, open its saved comparison and check the earlier attempt before considering another send.

1. Follow the worksheet order. For case 1 start in Formation. Begin timing when you start the review. Check the [unsent composer](previews/native-pilot-subscriptions.png) against the approved text. Both excerpts are inline. **Ctrl+U** applies to local reviews only.
2. Select **Check usage**. From the checkout run `./scripts/claude_profile.sh open` and enter `/usage` in the [dedicated Claude Code profile](../README.md#compare-a-claude-code-session). Check that allowance remains and that **Usage credits are off**. Require the disabled Gemini credit fallback. Follow the [provider safeguards](adr/029-subscription-qualification.md). If coverage is unclear, pause. Otherwise confirm included usage and paid extras off, then choose **Ask 2 models** once in Formation.
3. Read the answers against **Show full question**. Distinguish required behavior, recommendations and unsupported assumptions. When both are complete and selected, use **Ctrl+D** to record your conclusion, disagreement, open issues and one exact quote per answer. Put source references in **Decision details**. Save with **Ctrl+S** and stop timing.
4. For the baseline use `01-question.txt` in two separate fresh chats with the same models. Write your own conclusion separately. Check actual model IDs because client defaults can change. Record mismatches and interruptions separately from comparable runs.
5. Keep the source manifest for independent checking. Inline text has no automatic file links. Record both sets of observations, leaving unknowns blank, and check retrieval at least 24 hours after each save.

#### Read the comparison and save your decision

* On the [two-answer screen](previews/native-pilot-pair.png) check that both answers say **Complete**. Use **Show full question** for the original source text. Read each answer independently. Identify its proposed action, its reason and anything it assumes about the other process. Check each against ADR 003 line 5 and ADR 026 lines 9–18. A confident recommendation still needs support.
* **2 of 2 selected** counts the answers selected for the decision. The earlier preview called this **2 of 2 included**. This count gives no information about billing. If necessary, choose **Use in decision** on a completed answer. If either answer is interrupted, keep the partial result and inspect the earlier attempt before deciding what to do.
* In the [decision editor](previews/native-pilot-decision.png), give the decision a searchable title and explain what you chose and why. Record any material disagreement. Under **Decision details**, add the source locations and any open questions. Scroll to **Evidence**. Keep one continuous, verbatim passage from each answer. Save with **Ctrl+S**. Stop timing at the save. Keep a separate conclusion and save time for the baseline.
* Later, try **Ctrl+H** for saved decisions or **Ctrl+K** for search. Recover both originals and the reasoning without looking at the answer key. Record the real check time and whether retrieval succeeded.

#### Run the separate chats

Start a new timer as you begin the second method for case 1. Put the first decision aside. Open a fresh native chat with each of the same models. Use the whole contents of the private `01-question.txt`, including both excerpts. Keep the other answer, your first decision and all other context out of the chats.

The optional [terminal helper](../scripts/pilot_chat.py) opens one empty client per command. Run one command at a time in a private terminal from this checkout. First finish and close Claude, then open Gemini.

```sh
python3 -B scripts/pilot_chat.py claude
python3 -B scripts/pilot_chat.py gemini
```

The helper checks the selected subscription, accepts no prompt and declines to open a separate client when an active Formation pause, daily cap or reserve cannot be enforced. Claude uses the dedicated [profile](../scripts/claude_profile.sh). Check `/usage`, including the credits switch, and the actual model. Gemini requests Medium, an empty workspace, no tools and credit fallback off for this session. Verify the sign-in, model and coverage before pasting. Stop on a discrepancy, a tool request or any proposed paid option. Keep the account settings unchanged.

Each chat stays under your control. Formation cannot enforce later native actions or count them in its own starts. Keep the original replies privately so you can retrieve them later. Write your own separate conclusion and stop the timer when you save it. Record the measurements for `baseline` and the time of that save. Mark any method change or model mismatch separately.

#### Check a prepared case without contacting providers

With the named project selected, run the following from the checkout.

```sh
python3 -B scripts/review_pilot.py "$HOME/formation-personal-pilot" \
  --inspect-subscription 1 --project "Formation Pilot"
```

This opens a read-only transaction, checks the two input files against the fixed case, finds the v2 receipt and verifies stored answer and citation ranges. The result contains no prompt, answers, personal identifiers or decision text. The inspector does not approve, call clients, write observations or grade the decision.

| Status | What to do |
|---|---|
| `no_matching_record` | No exact receipt or retained prompt was found in this profile. Confirm this is the right case and there is no in-flight attempt before using the prepared draft. Absence alone cannot authorize a repeat. |
| `waiting_or_interrupted`, `incomplete_answers` | Inspect the open comparison. Preserve the existing attempt and check the affected client's status. |
| `ready_for_decision` | Review the replies, then press **Ctrl+D**. |
| `review_citations` | Reopen the decision and check the exact excerpts. |
| `decision_with_both_citations` | The saved comparison has two valid ranges. The author still needs to judge relevance and record the two workflows separately. |
| `deleted_comparison`, `multiple_attempts`, `different_or_missing_receipt`, `changed_pair_or_additional_turns` | Inspect the discrepancy manually. Do not silently replace, count or repeat a trial. |

The desktop reads a single object from standard input. For example, project 1 might use the following draft.

```json
{"project":1,"prompt":"Review this recovery rule.","codex":false,"claude":true,"gemini":true}
```

The [draft format](adr/055-subscription-pairs.md) has no confirmation or send field. Treat a prepared file as untrusted and inspect its text and destinations before use.
