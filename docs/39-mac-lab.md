# 39 · Mac lab with Grok Build

**Attended Linux preview · 2026-12-23** · [Architecture](adr/058-managed-mac.md) · [Assistant directory](38-assistants.md) · [Pocket Check source](../local/iphone/)

Mac lab manages one iPhone trial from the native desktop. Formation keeps the plan, checks the subscription, prepares the exact sample, tracks the selected agent and checks returned evidence. You start and stop the Mac inside Grok Build. The trial never joins a model comparison or runs in the background.

**Qualification so far.** The native adapter detected sign-out and later read a real signed-in weekly subscription. The CLI reported unlimited pay-as-you-go, with no balance or Auto Top-up field. Formation blocked release. No model call, cloud session or Apple test followed. Every screenshot below comes from a disposable desktop with a simulated provider. The allowance, trial identifiers and results in the examples are synthetic.

## Open the trial

Select **Assistants → Grok Build → Mac lab**. **Ctrl+5** opens Assistants, **Tab** moves between controls, **F6** switches between the heading and the current step, and **Escape** closes a review or returns to the assistant list.

```sh
nix build .
./result/bin/formation-desktop --mac-lab
```

[Start screen](previews/native-mac-lab.png) · [Signed-out block](previews/native-mac-blocked.png) · [Unconfirmed payment settings](previews/native-mac-unlimited.png) · [Narrow billing block](previews/native-mac-block-compact.png) · [Narrow review](previews/native-mac-compact.png)

**Prepare trial** creates one private local record. **Inspect files** lists the six fixed source files and their combined digest. **Show folder** opens the installed project folder. No dashboard, editor, terminal, model or VM starts when you open the page.

## Check coverage before either handoff

1. Use **Check subscription**. For a terminal-only read without creating a trial, run `./result/bin/formation-local --grok-status`. It prints a redacted result. It never opens the conversation store. If signed out, run `grok login --device-auth` in a private terminal, sign into the same personal account as the editor, then recheck. Keep codes private. Skip any offer to upgrade, buy credit or change the plan.
2. Open [Usage](https://grok.com/dashboard) and [Billing](https://grok.com/dashboard/billing) for that same account. Verify that the weekly pool has enough headroom, additional credit including bonus credit is zero, and Auto Top-up and any paid fallback are off. Check that no API key is selected. Missing data, a spend limit alone or a paid balance means stop.
3. In Grok Build, verify **Start from scratch → Cloud → macOS**, one machine, no repositories, secrets, connectors or additional tools. Verify the beta is included and pin **Grok 4.7**, **256k**, **medium**, **Fast off**. Decline Auto, routing, other models and paid options. These settings narrow the trial to one repeatable configuration.
4. Only when all observations match, confirm the five conditions in Formation. **Review setup brief** shows the entire instruction before **Recheck & copy brief**. This can write to the clipboard once. Other applications may retain clipboard contents. A copied instruction cannot enforce billing.

[Simulated setup review](previews/native-mac-review.png) · [Simulated second review](previews/native-mac-consent.png)

The [native reader](../local/src/cloud/grok.rs) accepts the qualified CLI version and a narrow, provisional response format. It compares the personal account around each usage read. Only a current weekly Premium, Super or Ultra response with remaining allowance, a future reset, explicit disabled pay-as-you-go and no conflicting signals can reach **Review required**. Even then, owner review is mandatory. A check expires after three minutes or at the reset. Each release rechecks the account, plan, reset and displayed allowance. A changed or incomplete result blocks copying. Recheck immediately before using anything already copied. Leave the trial blocked if the provider offers no way to establish included use.

**If pay-as-you-go reads unlimited**, this is the CLI’s mode field. The [prepaid balance guide](https://docs.grok.com/x-subscription/prepaid-balance) distinguishes a monthly limit, existing credit and Auto Top-up. An unset monthly limit does not tell you the balance or establish that automatic purchases are enabled. Zero paid use so far cannot establish future coverage. The documentation does not map the CLI mode to all three controls. Formation leaves unknown settings visible, blocks the handoff and never edits the account.

On NixOS, the native CLI can sign in successfully while its helper exits with status 127. The Nix package provides the bundled Node executable’s Linux loader, C++ runtime, zlib and a private socket in a temporary Bubblewrap environment. Only Grok’s own client accesses its mounted profile. Workflows are disabled, and the helper has no project mount, desktop bus or inherited API key. Network access is required for a current allowance reading. The client can maintain its usual local logs and runtime files. The worker does not read them. Systems without the required namespace support must leave release blocked.

## Start and test one Mac

1. With coverage still established, paste the setup brief once in the verified macOS Agents Window and submit it there. It requests a ready terminal only. If anything is uncertain, inspect Grok activity before taking another action. If you did not start an agent, verify that first and use **Didn’t start…**.
2. Bring back only the new agent ID in `bc-<uuid>` form. Use **Read & link agent**. **Read agent** refreshes its metadata on request. Formation never lists other agents or reads a conversation. A durable active agent record cannot prove the VM is running. If the status cannot be read or conflicts with the planned environment, stop in Grok and reconcile the record.
3. Verify the actual empty Mac, account and available allowance again. Recheck all five conditions, choose **Review test transfer** and review the installed files. **Recheck & copy test** releases a bounded Python command once. Paste only into that Mac’s shared terminal. Do not send it as a model prompt. Inspect it before executing. If the paste, command or connection is interrupted, inspect that same terminal and working directory. Do not start a replacement.
4. The command verifies the six files against the trial manifest and creates a private directory for this request. A second paste in the same temporary directory refuses an existing trial. The [runner](../local/iphone/verify_mac.py) checks Xcode and the installed runtimes, creates a new simulator, runs one unsigned test and attempts to remove only that simulator. It makes no package install, account change, repository operation, signing request or publication. The Mac remains the operator’s responsibility.
5. Save `receipt.json`, `summary.json` and `screen.png` from the printed evidence directory when available. Paste the receipt into Formation and choose **Record receipt**. **Check local files…** compares the saved receipt, the two SHA-256 digests, the PNG envelope and exactly one passed test. The worker never runs returned code, extracts an archive or opens an image viewer. A match establishes file consistency only. Inspect the actual screenshot, test log and Xcode result on the Mac separately. A failed test, missing receipt, nonzero exit or `cleaned: false` needs investigation.
6. Stop the work in Grok Build. **Stop requested…** only records your request. Use **Confirm shutdown…** when the agent and machine have actually stopped. Use **Review final billing** only after checking settled usage and any charges. Leave the trial open if anything remains uncertain. A completed test and a stopped machine provide separate evidence.

[Consistent synthetic files](previews/native-mac-files.png) · [Changed synthetic screenshot](previews/native-mac-mismatch.png)

## Recovery and data

`mac-lab.sqlite3` lives in Formation’s private data directory. It stores the trial ID, source digest, revision history, per-trial account match tag, redacted readings, chosen agent ID, recorded observations and receipt. It stores no native login, raw provider output, prompt history, clipboard payload, artifact path or screenshot. Conversation archives cover a separate database. The current trial and five recent trials appear in the lab. **Reload record** recovers a changed window. A lost reply can mean a copy was issued. Reopening never sends, repeats the copy, polls a provider or proves the previous action failed.

Before release, **Cancel trial…** closes a local plan. Only closed trials can be deleted. Deletion removes that trial’s local events and receipt. It leaves external records, copied data, backups and downloaded files unchanged. A source update blocks further releases for an older trial. Reconcile any external activity first.

## Verify Pocket Check

The [SwiftUI app](../local/iphone/PocketCheck/PocketCheckApp.swift) keeps a checklist locally. Its [UI test](../local/iphone/PocketCheckUITests/ChecklistUITests.swift) enters a task, completes it, relaunches, captures the saved state, deletes the task and relaunches again. The test uses a unique data file. The project targets the iPhone Simulator on iOS 17 or newer.

```sh
nix build .#pocket-check -o result-pocket
cat result-pocket
```

This Linux check runs the real [Swift model](../local/iphone/PocketCheck/Checklist.swift) across fresh processes, parses SwiftUI and XCTest syntax, parses the Xcode project and exercises simulated Mac runner outcomes. It cannot type-check Apple frameworks or boot an Apple simulator. A developer on a separate Mac with the approved Xcode and installed iOS runtime can copy the six files into a writable directory and run `python3 -I -B verify_mac.py` there for an independent local test. An independent run has its own ID and cannot satisfy a Formation trial. [Apple’s testing guide](https://developer.apple.com/documentation/xcode/running-tests-and-interpreting-results) explains the Xcode results.

## Provider evidence

Public sources and the installed command help were checked on **2026-12-23**.

* [macOS Cloud Agents](https://docs.grok.com/build/agents-window/cloud-agent/macos) describes the repository-free macOS start, shared terminal, Xcode 27.2 and 26.6, and no additional Mac charge for eligible plans during beta. Capacity and fair-use limits apply. Other cloud targets can create a repository when starting from scratch.
* [Models and pricing](https://docs.grok.com/build/agents-window/models-and-pricing) and [usage limits](https://grok.com/help/models-and-usage/usage-limits) distinguish weekly plan coverage, legacy monthly plans and third-party models. Plus lacks Cloud Agents. The pool is shared with other Grok products. An available Mac does not establish remaining allowance.
* [Usage-based charges](https://grok.com/help/account-and-billing/overages) describes credit use, top-ups and third-party charges. [Spend limits](https://grok.com/help/account-and-billing/spend-limits) can lag actual use. Formation neither modifies these settings nor treats a cap as proof.
* The [CLI](https://docs.grok.com/build/cli/reference) and [Cloud Agents API](https://docs.grok.com/build/agents-window/cloud-agent/api/endpoints) expose different controls. On the installed 2.0.15 client, `cloud send --help` describes a repository path that can push local changes. It offers no verified macOS selector. The API calls require a user or service key. Both creation paths stay disabled. A [public CLI fixture](https://github.com/tddworks/ClaudeBar/blob/57b50faea7d9c2f76f4035ed463b9bb4b85caa18/Modules/Providers/Tests/GrokCursorLoginTests.swift) informed the usage field names. Live read-only commands confirmed the nested sign-in identity, weekly allowance, reset time and unlimited mode. Disabled billing responses and single-agent metadata remain simulated.
