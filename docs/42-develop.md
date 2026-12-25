# 42 · Develop with a team

**Linux preview · 2026-12-23.** A project holds your conversations, role definitions, answers and decisions. Open **Develop** to assign a task, choose the exact evidence, compare independent replies or prepare a patch. Nothing runs when you open the workspace. The screenshots below use disposable projects and synthetic clients. See the [verification record and limits](44-develop-verification.md).

## Start

Choose **Formation by Alina → Develop with a team** in a launcher with desktop actions. From a saved project, choose **Develop** or press **Ctrl+6**. From the [built checkout](../README.md#verify-the-preview), run `./result/bin/formation-desktop --develop`. Click **Use example** to fill an empty brief without contacting a model.

The default team has a planner, developer and reviewer. Each role has a tool, instructions and expected output. Use **Team** to change these, add up to eight roles, save versions or duplicate a team. Imported `formation.team/1` JSON opens as an editable copy. Saving a team cannot start a client or grant access to files. The latest saved team loads when you reopen the project. An unsaved change to a role applies to your next handoff without modifying its saved revision.

## Set a project goal

Open **Goals** in Local chats or press **F7** while writing a task. Describe the outcome, how to verify it and any feedback. **Save & use** selects that goal for the project. On an empty brief, **Start from goal** prepares the next assignment. You can edit the brief freely. Its preview includes the active goal and only the selected evidence. A revision invalidates older unsent reviews. **Pause active goal** keeps saved goals and excludes them from future previews.

The [controls and screenshots](45-persistent-projects.md#what-works-in-the-native-preview) show how to change the target and choose [Rattle](46-rattle.md). The separate [temporary demo](../README.md#try-project-goals-offline) keeps your library untouched.

## Start with a team template

Open **Team templates** from the side panel, choose **Templates** in team settings or press **Ctrl+I** in a brief. The [gallery](adr/071-team-templates.md) works offline. Each entry shows the actual role names, assigned tools, instructions and expected output. You can read and change any role before using it.

![Four roles for reproducing a regression and reviewing a proposed fix](previews/native-develop-templates.png)

| Shortcut in the gallery | Team | Initial assignments |
|---|---|---|
| **Ctrl+1** | [Debug a regression](../desktop/gpui/src/develop/teams/debug.json) | Claude Code investigates and reviews. Gemini designs a test and proposes a change. |
| **Ctrl+2** | [Build a feature](../desktop/gpui/src/develop/teams/feature.json) | Claude Code plans and reviews, Gemini designs the interface and Codex proposes code if eligible. Unharnessed and GitHub Copilot use manual copy. |
| **Ctrl+3** | [SwiftUI prototype](../desktop/gpui/src/develop/teams/swiftui.json) | Gemini designs, Grok Build contributes text by manual copy and Claude Code reviews. This [narrow preview](previews/native-develop-swiftui.png) cannot start a Mac. |
| **Ctrl+4** | [On-device review](../desktop/gpui/src/develop/teams/local.json) | Each role starts with Ollama. Select the exact installed model for the current role before preview. |
| **Ctrl+5** | Engineering | The original planner, developer and reviewer using Claude Code and Gemini. |
| **Ctrl+6** | [Optimize a kernel](../desktop/gpui/src/develop/teams/optimize.json) | Claude Code and Gemini split specification, counterexamples, optimization, proof, timing and review. A suitable active goal highlights this template. |

**Ctrl+Enter** loads an editable copy. If the current team has unsaved work, **Escape** lets you go back to save it. **Ctrl+E** explicitly allows replacement. Switching to a different template clears that confirmation. **Ctrl+S** in team settings saves a new version. Give the copy a distinct name if one already exists.

Loading keeps the written brief and attachments and clears additional recipients and local model selection. **Ctrl+Page Down** and **Ctrl+Page Up** move through every role, including the [last reviewer on a six-role team](previews/native-develop-roles.png). A role can be changed with **Ctrl+K**. The team is a list of assignments. Each handoff still needs its own review. The presence of a tool here says nothing about eligibility, billing or independent model judgments.

## Save and resume a task

Use **Save task** or **Ctrl+S** in the brief. An objective is enough to start. You can finish the constraints and acceptance criteria later. The local task stores your written fields, the current role and its tool choices. Anything you type into a saved field is retained. Keep secrets out of these fields.

**Saved tasks** or **Ctrl+B** opens the current project's searchable list. Search the brief, role or tool name with **Ctrl+Enter**. Inspect a task before choosing **Resume task**. The task opens for editing with a fresh review required. Select files, patches, prior answer passages and an exact local model again as needed. No approval, tool process or message submission resumes. An unsaved clipboard return remains in the same window only.

![A saved development brief with two earlier simulated replies](previews/native-develop-activity.png)

**Update task** replaces the saved fields. **Save copy** creates a new task without earlier runs. **Detach** keeps the current written fields in the window and stops grouping new work under the old task. When two windows edit an earlier revision, the second save is blocked. Inspect the latest task or save an independent copy.

**View replies** shows recent linked work, including replies from earlier versions of the task. Choose individual replies to read or [compare them locally](#bring-independent-work-together). Removing a saved task removes its links and keeps conversations and decisions. Clearing chat history leaves saved goals, tasks and teams intact. Delete these separately before deleting an empty project.

## Reuse a saved decision

In a saved decision, **Use in Develop** or **F9** opens a local selection. From a brief, choose **+ Saved decision** or **Ctrl+D**. Search the active project's titles, conclusions and dissent. Open a match to inspect it. The current task stays in place.

![Selecting a conclusion and a dissenting view from an earlier decision](previews/native-develop-context.png)

Keep one continuous passage from either or both fields. Clear a field to leave it out. **Restore text** resets the selection. Formation labels partial passages, [omitted dissent](previews/native-develop-context-narrow.png) and direct citations to unverified replies. **Attach to brief** adds the selection locally. The record is a reference and grants no authority.

Review the exact outgoing message. Formation omits the local title, citations, IDs, other fields and underlying conversations. Review your selected text for private material. An edit or removal of the original record invalidates a pending handoff. Earlier messages retain their historical passages. To remove those copies, remove the affected conversations as well. Source cleanup follows tracked files through a decision to downstream handoffs.

A saved task excludes attached decisions, just as it excludes file and answer excerpts. An explicit **Remove decision** clears the attachment. Typed notes remain separate. Starting a handoff from a different answer or attaching a proposed patch clears the selection.

## Choose the tool

![The tool picker with simulated command availability and manual transfer choices](previews/native-develop-tools.png)

**Tools** filters by name, command or access type. **Command found** means a matching executable name was visible on the application's search path. A desktop launcher's search path can differ from your terminal's. Discovery does not run the client or verify its identity, plan, allowance or access. A model server can be running even when its command is absent.

| Recipient | What Formation can do here |
|---|---|
| Claude Code | One native text request using the dedicated profile. Check its own `/usage` screen first. |
| Gemini | One Medium text request through the selected Antigravity profile. |
| Codex | One native text request if eligible. Available credits can block the route. |
| Ollama | Choose an exact installed model and digest. Use an approved local server. No automatic pull. |
| Grok Build | Copy and return a reply. [Mac lab](39-mac-lab.md) has separate controls. This page never starts a Mac. |
| Unharnessed | Copy text. Paste plain text or a completed `alina-task` result. Formation keeps only the answer. |
| Cursor, GitHub Copilot, OpenCode, Claude Desktop, ChatGPT, Gemini CLI and Other tool | Copy and paste only. External execution, permissions, identity, cost and completion are unverified. |

For subscription requests, [check the limits](../README.md#set-subscription-limits). Verify included usage remains available and all paid fallback is disabled. Quota checks may contact the selected clients. Confirm only what you can verify. There is no direct paid API fallback in this build. For a clipboard handoff, another application controls any operations after paste. Never send a brief to a tool with uncertain billing or permissions. Clipboard managers and exports can retain independent copies.

## Suggest a tool

With an objective in the brief, **Suggest tool** or **Ctrl+U** opens a local choice. The team sets the initial subscriptions. Add or remove candidates before checking. Correct the task if needed. The starting priority follows your saved preferences in Chats. Changes here apply to this selection only.

![A synthetic history suggests Gemini and shows why Claude needs a manual check](previews/native-develop-advice.png)

**Check availability** reads selected subscription status without sending the brief. Leave local models out for a subscription-only check. Choosing a local model adds that exact model as a reference. An unavailable reference stops the check. **Local only** skips every subscription. An unreadable preference file also forces local checks. **Claude Code** remains a manual choice because checking its credentials alone cannot establish whether paid credits are off.

**Balanced** combines remaining allowance with a small task preference. **Task first** and **Most allowance** choose different priorities. **Quality** can use paired ratings or exact integer checks. **Speed** can use measured response times and may pick a less useful answer. Personal ratings express preference. Insufficient evidence leaves the Balanced choice in place. [Read the offline comparison](43-role-advice.md) for the test results.

**Use** puts one candidate on the current draft, replacing any additional recipients. The suggestion expires after one minute. Send only after reviewing the exact packet, checking current usage and confirming the relevant permissions. Only a matching submitted request can add a selection to the project scorecard. Editing the brief keeps the selected tool as a manual choice. Approvals never follow a saved task.

## Compare, decide and continue

![One brief for two simulated clients](previews/native-develop-brief.png)

Describe the objective, constraints and acceptance criteria. Optionally add a prior decision, a question, one answer excerpt, [a group of reply passages](#review-several-replies-in-one-brief) or a file range. Selecting **Also ask** adds a second or third eligible subscription client to the same role. **Review comparison** shows the exact common text. Each selected recipient gets a fresh session. No other recipient's answer goes into the comparison. Native clients may add their own framing.

Review all 6,144 bytes or less before sharing. Confirm selected evidence separately. **Check usage** leaves the send pending. One explicit send stages the selected requests under one receipt. An interrupted request can have an uncertain outcome even if no reply is visible. Reopen Recent work and check the provider before any new attempt.

![Independent answers in the native reader](previews/native-develop-answers.png)

In a comparison, select contributions and **Write decision**. Keep disagreement alongside the conclusion. Use **Hand off** on a completed answer to prepare an editable brief for the next role. A long reply starts with a bounded passage. Trim it to one continuous quote. An individual role has **Next handoff** and **Open chat**. Existing personal follow-ups stay separate. Role runs require a fresh reviewed handoff for a further send. No answer automatically starts another stage.

For an external tool, **Copy and bring back reply** opens a temporary transfer. **Paste reply** previews up to 64 KiB locally. Check the result, then choose **Save pasted reply**. Saved exchanges are searchable and citable. Pasted answers carry an unverified label into the next handoff. They create no provider request, billing record or performance observation. An unsaved transfer stays in the window and can be resumed from the brief. Discarding it cannot recall text already copied elsewhere.

## Bring independent work together

In Develop, select **Compare** beside Recent work or press **Ctrl+H**. Pick two to four completed replies, including a response pasted from an external tool. The letters show the column order. The list shows the latest 30 original role replies in this project. Private follow-ups and earlier comparisons stay out of the list.

![Picking saved replies from different tools](previews/native-develop-pick.png)

**Review inputs** shows the original roles and objectives. **Show exact inputs** reveals all instructions and selected evidence. Formation flags repeated tools and any difference in the messages, even when only a recipient changed. Confirm you want to compare different inputs before saving. This is useful for combining a plan, implementation and critique. It cannot establish which model would perform better on an identical task.

![A local comparison of three previously saved replies](previews/native-develop-saved.png)

**Save comparison** makes a separate chat with local copies and no new model calls. Reopen it from Saved chats. Select the contributions to cite, write a decision or hand off an excerpt. A pasted reply stays unverified. A copy has no retry, follow-up, second rating or new performance sample. Citations count toward surviving original samples. If you delete the original chat, a comparison retains its copies. To withdraw a file, use cleanup by source and check the affected conversations before confirming. Exported files and clipboard copies remain outside Formation.

## Review several replies in one brief

For example, take the plan from one tool, the proposed edit from another and a test case from a third. Ask a reviewer which constraints the edit misses and how to reproduce the problem. No one has to copy the full conversations.

* **From a comparison** · Choose **Use passages** or **F10**. Formation loads the original answers in the displayed order. This works for completed Develop comparisons, saved groups with matching originals and ordinary first-attempt subscription comparisons with identical questions and no attached files. It ignores private follow-ups.
* **From Recent work** · Press **Ctrl+H**, select two to four completed role replies and press **Ctrl+Enter**. There is no need to save a comparison first.
* **Review inputs** · Read the originals, check any repeated tool or pasted reply and use **Ctrl+E** to acknowledge different inputs. Choose **Use passages** with **Ctrl+J**.

![Four replies selected for one review with a shortened passage from Unharnessed](previews/native-develop-passages.png)

Use **Ctrl+1–4** to choose a reply. Keep an entire short answer or trim it to one exact, continuous passage. Use **Ctrl+Page Up** or **Ctrl+Page Down** to replace the current passage with another [section of a long reply](previews/native-develop-passages-narrow.png). **Ctrl+R** restores that section. A paraphrase cannot be attached as a quote. Move your own comments to the brief.

**Attach to brief** with **Ctrl+Enter** keeps the written instructions and replaces earlier evidence and extra recipients. Formation selects the team's Reviewer when present, or keeps the current role. An empty objective gets a suggested review question. Check the recipient and instructions. In the brief, **Ctrl+J** edits this set and **Ctrl+Shift+J** removes it. **Escape** cancels edits. Saving a task leaves the passages out.

The [review message](adr/070-reply-passages.md) labels quotes A through D and flags omissions, pasted answers, repeated tools and different inputs. Original questions and source tool names stay local unless included in your text. Read the complete outgoing message before sharing. The 6,144-byte limit includes instructions and formatting. Delivery still requires fresh review and the applicable confirmations. Removing an original before delivery blocks a pending handoff. Deleting an original later leaves quoted text in any delivered chats.

## Inspect a file or change

![Selecting the removed and added lines of a Git change](previews/native-develop-diff.png)

**Browse project** accepts an explicit local folder. Open one directory at a time, filter by name, or select **Git changes** in an ordinary checkout. Switch between the current file and its combined change from HEAD. Select line numbers or enter an inclusive range such as `15-22`. Always inspect what the range contains. Git change line numbers refer to the displayed diff. **Use lines** attaches the range locally. The generated message omits file names and absolute paths, but the selected code can itself contain secrets or identifying details.

The browser reads regular text up to 1 MiB, up to 40 entries or 48 lines per page. It skips hidden and sensitive names, links and oversized files. A Git view can omit deleted files and unsupported repository layouts. It is unsuitable for a complete repository audit. The file chooser works without Git. Reopening a project requires selecting its directory again.

## Review a proposed patch

![Native patch check with a removed line and a suggested replacement](previews/native-develop-patch.png)

Choose a visible range in the current file. **Edit a copy** opens a scratch editor. Type or paste replacement lines, or use **Use reply code** when an answer supplies a single complete fenced code block. Formation chooses the file from the local selection. A model cannot supply a path or shell command to this operation.

**Check patch** generates one hunk and asks isolated Git whether it applies to a frozen copy. That establishes applicability only. It does not run project tests or change the working file. Review the added, removed and neighboring lines. **Save to Downloads** writes a new private `.patch` file. Copy and save include the relative file name. **Attach change** replaces previous excerpts with diff lines and clears extra recipients. Review again before sharing. Editing the patch detaches the earlier proposal.

A checkout change or an expired five-minute review can require reopening the file and checking again. Scratch edits are window-local. Files and clipboard copies leave the control of the app. Within Formation, withdrawing a source can remove linked downstream handoffs. Deleting just one chat can leave a quoted passage in later work.

## Example recovery for an interrupted request

A job started before a crash. Its response never arrived. The queue currently retries on restart, so it can deliver the same job twice. The [packaged regression](../scripts/check_developer_case.py) takes this [engineering decision](41-engineering-review.md) through the **Build a feature** team. All four tool replies in the exercise are synthetic.

1. A saved brief calls for changing only the recovery rule for started jobs. The architect shares the three selected policy lines with the Claude Code and Gemini fixtures. Reopening the same request retrieves both completion states without another send.
2. The Unharnessed role receives the selected lines and two exact answer passages. A private note stays out. A pasted one-line proposal goes to the Copilot role for a control case. Both pasted responses retain the unverified label.
3. Reviewers see that the inputs differed. The saved decision cites four replies, requires reconciliation and retains a caveat about services that support idempotent retries.
4. The reviewer receives the proposed change plus selected decision text. The test checks the exported patch with Git on a disposable copy. The started job now waits for reconciliation. Queued jobs keep waiting and completed jobs keep their results. The source file stays unchanged.
5. Restoring the backup recovers the task, five replies including the final review, and the cited decision without contacting a client.

## Keyboard reference

| Where | Action |
|---|---|
| Projects | **Ctrl+6** opens Develop. **Ctrl+4** returns to saved chats. |
| Goals | **F7** opens goals from a brief. **Ctrl+S** saves and selects one. **Ctrl+0** pauses the active goal. |
| Team templates | **Ctrl+I** from task or team. **Ctrl+1–6** previews a team. **Ctrl+E** allows replacement when needed. **Ctrl+Enter** loads an editable copy. |
| Role selection | **Ctrl+Page Up/Down** cycles through all roles in the brief and team settings. |
| Task | **Ctrl+L** focuses the objective. **Ctrl+E** inserts an example into an empty brief. **Ctrl+1–3** selects a role. **Ctrl+M** adds or removes the suggested second subscription. |
| Suggestions | **Ctrl+U** opens the picker in a brief. **Ctrl+T** changes the task and **Ctrl+R** returns to detection. **Ctrl+P** changes priority. **Ctrl+1–3** toggles the clients. |
| Suggestion checks | **Ctrl+L** lists local models, **Ctrl+4–9** selects one and **Ctrl+0** removes it. **Ctrl+Enter** checks availability. **Ctrl+S** uses one current suggestion. **Esc** returns. |
| Decision reader | **F9** opens a saved decision in Develop. |
| Brief | **Ctrl+D** finds decisions. **Ctrl+Shift+D** removes the attachment. |
| Decision list | **Ctrl+Enter** searches. **Ctrl+1–9** opens a match. **Ctrl+Left/Right** changes pages. |
| Decision passages | **Ctrl+1** focuses conclusion and **Ctrl+2** focuses dissent. **Ctrl+R** restores the original text. **Ctrl+Enter** attaches the selection. |
| Team and tools | **Ctrl+T** edits the team. **Ctrl+S** saves a version. **Ctrl+K** opens or refreshes Tools. Type to filter, then **Ctrl+Enter** selects the first entry. |
| Browser | **Ctrl+O** opens files. **Ctrl+Enter** lists or attaches. **Ctrl+1–9** opens an entry. **Ctrl+G** toggles changes. **Ctrl+I** switches file and diff. **Ctrl+F** then **Ctrl+J** finds text. **Ctrl+L** edits the range. |
| Review | **Ctrl+Enter** previews. **Ctrl+U** checks usage. **Ctrl+Y** confirms coverage. **Ctrl+E** confirms evidence. **Ctrl+Shift+Enter** requests delivery. **Ctrl+B** copies a reviewed packet. |
| Task brief | **Ctrl+S** saves or updates. **Ctrl+Shift+S** saves a copy. **Ctrl+B** opens saved tasks. |
| Saved tasks | **Ctrl+Enter** searches. **Ctrl+1–9** inspects a result. **Ctrl+Left/Right** changes pages. In a task, **Ctrl+Enter** resumes, **Ctrl+H** shows replies and **Ctrl+Delete** opens a deletion review. |
| External reply | **Ctrl+V** previews a paste. **Ctrl+S** saves locally. **Ctrl+R** from the brief resumes an unsaved transfer. |
| Answers | **F7** moves between original answers. **F8** prepares a handoff from the focused answer. **Ctrl+J** continues a single role reply. **Ctrl+H** lists recent work in Develop. |
| Saved replies | **Ctrl+1–9** toggles a reply. **Ctrl+Left/Right** changes pages. **Ctrl+Enter** reviews. **Ctrl+I** shows inputs. **Ctrl+E** accepts differences. **Ctrl+S** saves the comparison. |
| Review inputs | **F10** opens original answers from an eligible comparison. **Ctrl+J** opens the passage picker after input review. |
| Reply passages | **Ctrl+1–4** focuses a quote. **Ctrl+Page Up/Down** changes its section. **Ctrl+R** restores. **Ctrl+Enter** attaches the group. |
| Brief with passages | **Ctrl+J** edits the selection. **Ctrl+Shift+J** removes it. |
| Scratch edit | **Ctrl+P** opens the edit. **Ctrl+U** inserts offered code. **Ctrl+Enter** checks. **Ctrl+L** returns to editing. **Ctrl+B** copies. **Ctrl+S** exports. **Ctrl+J** attaches the change. |
| Develop | **F6** focuses the reading group. **Escape** goes back or requests stop during an active operation. |

See the [handoff contract](adr/061-supervised-roles.md), [local file policy](adr/062-local-source-browser.md), [patch boundary](adr/063-checked-patches.md), [manual tool contract](adr/064-manual-developer-tools.md), [saved comparisons](adr/065-saved-role-comparisons.md), [task storage](adr/066-project-tasks.md), [decision selection](adr/067-decision-handoff.md) and [qualification procedure](17-testing-and-evaluation.md).
