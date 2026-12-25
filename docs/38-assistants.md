# 38 · Personal assistants and Grok Build

**Native Linux preview · 2026-12-23** · [Handoff decision](adr/056-assistant-handoffs.md) · [Subscription comparisons](adr/055-subscription-pairs.md)

Press **Ctrl+5** or choose **Assistants**. You can open the page directly from this checkout after `nix build .`.

```sh
./result/bin/formation-desktop --assistants
./result/bin/formation-desktop --grok-build
```

The second command selects the iPhone workflow. Both commands open Formation. They make no model request and start no external application.

[Directory](previews/native-assistants.png) · [iPhone setup](previews/native-grok-build.png) · [Brief review](previews/native-grok-brief.png). These screenshots use example tasks and simulated launchers.

The directory and selected assistant show Hatch, Claude Duet, Iggy, Grok Bot and the Gemini sparkle. [Artwork and fallbacks](../desktop/gpui/ARTWORK.md) load locally. The icons identify destinations without indicating sign-in or permission.

## Prepare a task

1. Select the destination. Enter a task or choose **Use example**. Each entry has a separate in-memory draft. **Other assistant** works without a web address. Give the draft only the information you are willing to share.
2. Choose **Review brief** or press **Ctrl+Enter**. Check the full text, including the spending and permission instructions. **Edit brief** or **Escape** returns to the draft. **Copy brief** writes that text to the system clipboard. Other applications and clipboard managers may read it.
3. Check the actual account, workspace, connected apps, allowance and billing controls before pasting anything. Pause if any paid fallback is possible. Web shortcuts open fixed destinations without the brief. The provider can still use its own saved context. A written instruction cannot enforce external permissions or charges.
4. Return with **Back** or **Escape**. Revisiting a live question requires fresh confirmation. Drafts last for the window lifetime. Clear sensitive drafts before sharing your screen. The directory does not read conversations, import replies, schedule work, or assign provider scores.

Use **Tab** to choose a destination. **F6** moves to the task summary and back to the directory. **Page Up** and **Page Down** scroll a small window. Keyboard focus moves to the review text or the launch warning before its buttons.

### Personal assistants

Capabilities below come from the linked vendors, accessed 2026-12-23. Check eligibility on the account you plan to use.

| Entry | Useful for | Boundary to check |
|---|---|---|
| [Meta Muse](https://www.meta.com/help/superintelligence/1331373868832401/) | Personal planning and reminders | Opens the [Muse website](https://muse.ai/). A local program named `muse` may be Muse Code. |
| [Claude Duet](https://support.claude.com/en/articles/17631495-get-started-with-claude-duet) | Daily briefs and follow-up drafts | Check the Claude memory and connectors used by its cloud computer. The shortcut opens the [Duet overview](https://claude.com/product/claude-duet). |
| [ChatGPT Dots](https://help.openai.com/en/articles/20001530-getting-started-with-your-dot) | Ongoing goals and updates | Check which workspace and dot are active in [ChatGPT](https://chatgpt.com/dots). |
| [Grok Bot](https://docs.grok.com/grok-bot/overview) | Coordinating recurring tasks | Bots can share a cloud machine. Check existing logins and files before sharing. The [setup guide](https://docs.grok.com/grok-bot/get-started) covers the desktop client. |
| [Gemini agent](https://support.google.com/gemini/answer/19051148?hl=en) | Working across Google apps | Pick the intended personal account and ongoing chat in [Gemini](https://gemini.google.com/). |

## Prepare an iPhone build

For a reproducible sample, select **Grok Build → Mac lab** or run `./result/bin/formation-desktop --mac-lab`. The [attended trial](39-mac-lab.md) manages a fixed project, checks the native subscription, records a Mac agent ID and verifies a returned receipt against local files. The editable brief below remains available separately.

Choose [Grok Build](https://grok.com/product/build) and **iPhone Simulator**. **Code review** has a separate draft for reviewing supplied text. For a new app, describe the smallest useful behavior and how to check it. The iPhone brief requests a fresh macOS environment, synthetic data, the Xcode version, simulator and OS, build and test commands, failures and a screenshot. It excludes repository access, credentials, signing, pushes and publication. A simulator result cannot establish physical device behavior.

**Default** keeps the environment's Xcode choice. **26.6** requests that version. **Copy JSON** copies just the displayed optional settings for a future approved repository. The standalone brief needs no repository. Formation never writes `.cursor/environment.json`, uploads a working tree or configures a remote environment. Changing an environment can also affect other agents that use it. See [macOS Cloud Agents](https://docs.grok.com/build/agents-window/cloud-agent/macos).

On a NixOS installation with the relevant launchers, **Open Grok Build…** and **Open Grok Bot…** show a second confirmation. The editor request uses a new window with installed extensions disabled. The [bot](https://grok.com/product/bot) receives no arguments. No project path or task is passed. These applications retain their own settings and may connect to their services. The system launcher check establishes file availability only.

## Evidence and limits

Public documentation was checked on 2026-12-23.

* Grok's [announcement](https://grok.com/news/grok-build-adds-mac-vms) and [mobile development instructions](https://docs.grok.com/build/agents-window/cloud-agent/mobile-development) describe Xcode and iOS Simulator on hosted macOS. The [macOS beta terms](https://docs.grok.com/build/agents-window/cloud-agent/macos) describe no Mac surcharge for eligible Cloud Agent plans while the beta lasts. Capacity and eligibility limits apply.
* [Plans](https://grok.com/help/account-and-billing/pricing) differ. The [model billing guide](https://docs.grok.com/build/agents-window/models-and-pricing) describes a weekly pool shared by Grok Build, Grok Bot and Grok apps on current subscription plans. Third-party model usage may draw from prepaid credit. Older plans have different pools and possible on-demand usage. A Mac being available says nothing about whether the chosen model, remaining allowance and account settings meet the spending rule. Do not use prepaid credits, on-demand usage or a plan change for this trial.
* In an isolated Linux profile without network access, `grok --version` reported 2.0.15. `grok usage --help` described a plan query requiring its background service. `grok cloud send --help` warned that local edits could be pushed to a temporary branch. `grok-build --help` identified the packaged editor as Cursor 3.35.11 and listed the two window flags. These checks did not start a cloud agent or qualify an account.
* The [offline launcher test](../scripts/check_grok_launch.py) opened the NixOS editor and bot from Formation on separate private Wayland displays. They reported window IDs `cursor` and `grok-bot`. Only the launch was exercised. There was no sign-in, remote task or Apple build. The [stand-in checks](../scripts/check_assistants_ui.py) inspect launch arguments and clipboard output separately.
* The [terminal client](https://docs.grok.com/build/cli/reference) and [Cloud Agents API](https://docs.grok.com/build/agents-window/cloud-agent/api/endpoints) have distinct authentication paths. Formation does not read native tokens or request API keys. Only Mac lab can request read-only metadata for a single agent. The user starts and stops actual cloud work in Grok Build. This workflow grants no permission to distribute an app.
