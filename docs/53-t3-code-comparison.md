# 53 · T3 Code compared with Formation

**Accessed 2026-12-31.** This chapter lists what [T3 Code](https://github.com/pingdotgg/t3code) does, what Formation does today and which differences are worth closing. It follows the earlier [trial of T3 Code 0.1.17](adr/025-t3-extension.md), which ended in the decision to stay independent.

| | What was read |
|---|---|
| T3 Code | Commit `7f089210`, its user guides, parts of its source, the notes of releases [0.1.16](https://github.com/pingdotgg/t3code/releases/tag/v0.1.16) to [0.1.18](https://github.com/pingdotgg/t3code/releases/tag/v0.1.18) and its most popular open [Ideas](https://github.com/pingdotgg/t3code/discussions) |
| Formation | `origin/main` at commit `5739a7c`, its documentation and source |

**Nothing was run for this comparison.** A T3 Code feature is listed because its guide or source describes it. "Missing" means that a search of Formation's source and documentation found nothing. Statements marked *from source* describe behavior that was read in code and not tried.

## The main difference

T3 Code runs coding agents that you already have, in conversations, and gives you many ways to watch and steer them. Formation takes a goal, freezes tests before the change exists, runs them without a network, asks another model to review and keeps the evidence. T3 Code has the wider set of features. Formation has a stricter idea of when work is done.

So the useful question is which T3 Code features help Formation finish tested work while nobody watches, and help its owner direct it without a screen. The ranking below uses that question.

## Feature table

**Has** means the same need is met. **Weaker** means partly met. **Different** means Formation chose another way on purpose. **In progress** means separate work has started on it, so it is not ranked below.

### Starting and steering work

| Feature | T3 Code | Formation today | Verdict |
|---|---|---|---|
| Work in a separate copy | [Worktree for each thread](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/thread-sidebar.md) | [Private copy for every run](49-development-workbench.md#how-a-run-works) | Has |
| Live conversation with a coding agent, steering and rewind | [Composer](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/composer.md) | [Edit live](55-edit-live.md), built after this comparison | Has |
| Same prompt to several models | [Shift-click several models](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/thread-sidebar.md) | [Two to four models race](49-development-workbench.md#race-several-models), each in its own copy, against the same frozen tests. The best change that passes is kept. Added after this comparison | Has, and it decides by tests |
| Loop toward a goal | [`/goal` in some agents](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/composer.md) | [Attempts until the frozen checks pass](49-development-workbench.md#how-a-run-works) | Has, with a stricter end |
| Find work by itself | Not found, apart from prompts on a schedule | [Shifts](49-development-workbench.md#let-formation-find-the-work) | Has, and T3 Code does not |
| Split a large goal | [Subagents](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/subagents.md) | [Parts, each tested and reviewed](49-development-workbench.md#split-a-larger-goal) | Has, one part at a time |
| Files and pictures with a prompt | [Up to 100 files, pictures and video](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/composer.md) | [Up to eight pictures and text files with a goal](49-development-workbench.md#give-a-goal-pictures-and-files) since this comparison. No PDF, video or window capture | Has, with fewer kinds |
| Capture a window into a prompt | [SnapShots](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/snap-shot.md), including Hyprland | None | Missing |
| Side question about a thread | [`/side` and `/btw`](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/thread-sidebar.md) | A session [reads a result](49-development-workbench.md#start-a-new-goal-from-a-private-session). It takes no free question about it | Missing |
| Comment on lines of a change | [Diff comments to the agent](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/source-control.md) | [Comments on lines](55-edit-live.md) of a finished result or a live edit, built after this comparison | Has |
| Project instructions for the model | The agents T3 Code starts normally read their own instruction files. This is known from those agents, not from a T3 Code guide | [The files you approve](49-development-workbench.md#follow-the-projects-own-rules) go with every request, in the exact words you read. A changed file asks again | Has |
| Prompt links and saved prompts | [Prompt links](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/prompt-links.md), [prompt stash](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/composer.md) | [Command](../cli/src/spec.rs) reads a goal from standard input | Weaker |
| Model for titles and commit text | [Text generation models](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/text-generation.md) | The [lightest fitting model](49-development-workbench.md#let-formation-choose-the-model) is chosen for each request | Has, in another form |

### Unattended work

| Feature | T3 Code | Formation today | Verdict |
|---|---|---|---|
| Queue across projects | [Queued messages in a thread](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/composer.md) | [One queue, up to four projects at once](49-development-workbench.md#queue-runs-across-projects) | Has, and wider |
| Repeat on a schedule | [Scheduled tasks](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/project-settings.md) | [Repeats every 1 to 30 days at a time](49-development-workbench.md#go-on-after-a-restart-and-repeat) | Has |
| Start once at a chosen time | [Once](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/project-settings.md) | None. [A repeat](../local/workbench.rs) has days and a time only | Missing |
| Continue after a restart or crash | [Continue threads](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/updating.md) | [Goes on within 15 minutes](49-development-workbench.md#leave-it-alone-for-a-week) and never resends an uncertain request | Has |
| Continue after a usage limit resets | [Resume at reset](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/thread-sidebar.md) | The client [stays blocked until the owner clears it](../local/src/native.rs). The reset time is not read | Missing |
| Start work from a webhook | [Signatures, filters, duplicates, delivery log](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/project-settings.md) | None. Formation [asks GitHub instead](adr/113-goals-from-github.md), so it needs no public address | Different |
| Start work from a new issue or pull request | [Workflow triggers](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/workflows.md) | [A label of the owner's on an issue, and failed checks of a branch](49-development-workbench.md#start-goals-from-github) since this comparison. A new pull request starts nothing | Has for issues and checks |
| Programs of several steps that survive restarts | [Workflows](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/workflows.md) (Labs) | Fixed stages, parts, shifts and repeats | Missing, partly on purpose |
| Keep the computer awake during work | [Setting](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/diagnostics.md) | [On mains power, if you turn it on](49-development-workbench.md#keep-the-computer-awake). Otherwise it goes on after it wakes | Has |
| Health and diagnostics | [Diagnostics, traces, `t3 doctor`](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/diagnostics.md) | [`formation health`](49-development-workbench.md#leave-it-alone-for-a-week) and a [private support report](../local/src/support.rs) | Has |
| Alerts on a phone | [Mobile notifications](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/remote-access.md) | [Encrypted alerts](52-phone.md#alerts) since this comparison. Not yet seen on a real phone | Has |

### Proving a change

| Feature | T3 Code | Formation today | Verdict |
|---|---|---|---|
| Tests frozen before the change | Not found | [Yes](49-development-workbench.md#how-a-run-works) | Has, and T3 Code does not |
| Independent review before a result counts | [Review guides](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/source-control.md) explain a change | [A different model can block a result](49-development-workbench.md#ask-a-subscription-client) | Has, and stronger |
| Sandbox for commands | [Permission modes](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/permission-modes.md). The default is Full access | [No network, credentials or home folder](49-development-workbench.md#limits) | Different, and stricter |
| Prepare a fresh copy | [Setup action in `t3.json`](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/t3-json.md) can install packages | Packages [must already be on the computer](49-development-workbench.md#limits). Formation tells the owner to fetch them | Weaker |
| Look at a web page | [Browser for people and agents](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/browser.md) with pictures and recordings | [Pictures before and after, compared and described in words](57-check-pages.md) | Has in runs. An agent cannot browse by itself |
| Look at a phone app | [Simulators and devices](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/devices.md) | [One fixed iPhone trial](39-mac-lab.md), outside runs | Missing in runs |
| Pictures and charts in an answer | [Visual replies](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/html-renders.md) | Text, patches and check output | Missing |

### Git, issues and projects

| Feature | T3 Code | Formation today | Verdict |
|---|---|---|---|
| Open, watch and merge pull requests | [Pull requests](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/source-control.md) | [Opens, follows and answers them](49-development-workbench.md#open-a-pull-request) since this comparison. Merging stays with the owner | Has, without the merge |
| GitLab, Forgejo, Bitbucket, Azure DevOps and others | [Hosts](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/source-control.md) | None | Missing |
| GitHub, Linear and Jira issues | [Issues](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/source-control.md) | [Issues on GitHub become goals](49-development-workbench.md#start-goals-from-github) since this comparison. Linear and Jira are missing | Has for GitHub |
| One project over several repositories | [Multi-repo projects](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/multi-repo-projects.md) | [Side by side in one private copy](56-several-repositories.md) since this comparison, with a branch in each or in none | Has |
| Git submodules | [Checked out in each worktree](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/multi-repo-projects.md) | [Read and tested at their commit](56-several-repositories.md#submodules) since this comparison, never changed | Has, read only |
| Partial checkout of a large repository | [Sparse patterns](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/project-settings.md) | None | Missing |
| Settings kept in the repository | [`t3.json`](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/t3-json.md) | Checks and limits are kept on each computer | Missing |
| Stay current with the main branch | [Automatic pull](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/project-settings.md) | [Results are made again on the newest commit](49-development-workbench.md#bring-a-finished-result-up-to-date) | Different |
| Clean up old copies | [Rules by age or merge](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/project-settings.md) | [Only a repeat removes its own](49-development-workbench.md#go-on-after-a-restart-and-repeat). Others go one at a time | Weaker |

### Models, tools and secrets

| Feature | T3 Code | Formation today | Verdict |
|---|---|---|---|
| Many agents, also through ACP | [Eleven kinds of provider](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/install.md) | [Three subscription clients, two APIs and Ollama](49-development-workbench.md#ask-a-subscription-client) | In progress |
| Several accounts for one provider | [Claude](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/providers-claude.md), [Codex](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/providers-codex.md) | One sign-in for each client | Different |
| Choose a model automatically | Not found | [`auto`, with reasons kept](49-development-workbench.md#let-formation-choose-the-model) | Has, and T3 Code does not |
| Tools and skills for agents | [MCP servers and skills](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/tools.md) | Clients [answer without tools](../local/src/live.rs) | Different, and in progress for MCP |
| Let another app control it | [MCP server](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/outside-agents.md) | JSON requests and a [command](../cli/src/spec.rs) | In progress |
| Usage and limits | [History, costs and reset times](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/usage.md) | Requests, daily limits, [ceilings](49-development-workbench.md#use-an-api-account) and a [scorecard](49-development-workbench.md#let-results-suggest-a-model) | Weaker |
| Secrets for an agent | [1Password and private cards](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/secrets.md) | Checks and models get none | Different |
| Rules set by an organization | [Managed policy](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/managed-policy.md) | Limits set by one owner | Missing, little value here |

### Devices, sharing and the window

| Feature | T3 Code | Formation today | Verdict |
|---|---|---|---|
| Use from a phone or browser | [Remote access](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/remote-access.md) | [A page for the phone](52-phone.md) since this comparison. Not yet tried on a real phone | Has |
| Work on another computer | [Linked machines, load balancing](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/remote-access.md) | [Send a run over SSH](49-development-workbench.md#run-on-another-computer) | Has, but the owner picks the computer |
| Share with a guest | [Guest links](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/remote-access.md) | None | Missing, little value here |
| Voice input | [Dictation, on the device or in a cloud](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/voice-input.md) | [Local English dictation with confirmation](48-project-controls.md) | Has |
| Read answers aloud | [Device, local or paid voices](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/composer.md) | Every answer has a sentence to speak. A [connected host](48-project-controls.md) has to speak it | Weaker |
| Use through glasses | Not found | [Private session with a reference host](48-project-controls.md), no device tested | Has, and T3 Code does not |
| Home screen widgets | [Preview](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/home-screen-widgets.md) | None | Missing |
| Terminal, file editor | [Terminal](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/terminal.md), [files](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/source-control.md) | None | Different |
| Find old work | [Search by title, branch, message](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/thread-sidebar.md) | [By words in a goal, summary, file, branch or pull request](49-development-workbench.md#find-an-earlier-run), also by voice | Has |
| Import old conversations | [Claude Code, Codex and Pi](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/install.md) | None | Missing |
| Themes | [Editor, VS Code themes, CSS](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/appearance.md) | [22 themes and your own file](50-getting-started.md) | Has |
| Change keyboard shortcuts | [Settings and a file](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/keybindings.md) | Fixed shortcuts | Missing |
| Replace the whole window | [Custom frontends](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/custom-frontends.md) | The [headless worker](49-development-workbench.md#use-it-without-a-display) serves any client | Different |
| Update itself | [In the app](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/updating.md) | [Nix or the installer](51-install.md). It [names a new version](49-development-workbench.md#hear-about-new-versions) if you turn that on | Weaker |
| macOS and Windows | [Both](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/install.md) | [Linux only](49-development-workbench.md#limits) | Missing |
| Usage reports to the maker | [On at Minimal by default](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/telemetry.md) | [None](../README.md) | Different |

## What to add, in order

Each size is an estimate. **Large** needs its own design record and its own line of work. **Small** can share a pull request with others.

### 1. Go on when a usage limit resets (medium)

When Claude reports that a limit is reached, Formation blocks that client in [`native.rs`](../local/src/native.rs), and only the owner can clear the block. So a limit that lasts a few hours can end a whole night of work, unless another allowed client can take over (*from source*). This is the most direct loss of unattended work in the table. Read the reset time each client reports, store it with the block and let the queue wait until then. Say the time in the window, in `formation health` and in the spoken status. It touches `local/src/live.rs`, `local/src/native.rs`, `local/src/workbench/queue.rs`, `health.rs` and the limits page. Keep the full block for any sign of paid overage, for an unknown limit and when no reset time came. A request that had already left still counts and is never sent again.

### 2. Fetch a project's packages with consent (medium)

T3 Code can install packages when it makes a worktree. Formation stops and tells the owner which command to run. [Project status](../PROJECT_STATUS.md) names two real projects that could not be tried for this reason. Without this, a new project cannot be started from glasses at all. Add one confirmed step that downloads exactly what the lock file names, in a sandbox that has the network but no home folder, credentials or access to the checkout beyond the lock files. Installation scripts stay off. Checks then run without a network, as now. It touches `local/src/workbench/outside.rs`, `suggest.rs`, `aside.rs`, the setup command and the setup page. It must not let a check use the network, must not change a lock file and must show which registries it will contact before the owner agrees.

### 3. Turn issues into goals, and start on new ones (large)

**Done for GitHub since this comparison.** See [how it works](49-development-workbench.md#start-goals-from-github) and [ADR 113](adr/113-goals-from-github.md). Linear and posting comments are open. A second label by the owner starts a second run, which differs from the last sentence here.

T3 Code links GitHub, Linear and Jira issues and can start a workflow when one is opened. For Formation, an issue list is a ready queue: the owner labels an issue from any device and finds a tested result later. Begin with GitHub through the same account that the pull request work uses. Read issues with one chosen label, queue each as a goal and name the issue in the result. Poll from the existing timer, so no public address is needed. Linear can follow behind the same interface. It touches a new module beside `queue.rs`, `background.rs`, `local/workbench.rs`, `cli/src/queue.rs` and the queue page. Issue text is written by other people, so it must be treated as untrusted: only the owner's label starts work, the set limits apply, and edits after labelling need a new look. Posting a comment is a separate permission. Each issue starts at most one run.

### 4. Check what a page looks like (large)

**Built on 2027-01-01.** [How it works](57-check-pages.md), [ADR 119](adr/119-check-pages.md). Reviewers read the description and not yet the pictures.

T3 Code agents can open a page, click through it and take pictures. Formation's checks see only exit codes and text, so a change to a user interface can pass and look wrong. Add a kind of check that starts the project's own server inside the sandbox, opens named pages in a headless browser over the sandbox's own loopback address, and keeps pictures before and after. Pages, sizes and steps are frozen with the criteria. Differences can fail the check, and a reviewer that accepts pictures can judge them. It touches `runner.rs`, `suggest.rs`, `cycle.rs`, the evidence format in `local/workbench.rs` and `desktop/gpui/src/runs/`. Every picture needs a spoken description of what changed, or this helps only people with a screen. It must not open the network or use the owner's browser profile, and a picture must never rescue a failed test.

### 5. Follow the project's own instructions (small)

**Built on 2027-01-01.** [How it works](49-development-workbench.md#follow-the-projects-own-rules), [ADR 117](adr/117-project-rules.md).

An `AGENTS.md` or `CLAUDE.md` file holds rules such as names, style and forbidden changes. The agents that T3 Code starts normally read such files themselves. Formation leaves it to chance whether a model chooses the file, and then tells the model that file text is not an instruction. Let the owner approve named instruction files for a project. Send them with every criteria, change and review request, marked as the owner's rules. It touches `cycle.rs`, `consult.rs`, `local/workbench.rs`, `cli/src/project.rs` and the setup page. Approval must cover the exact content, so a changed file asks again. Instructions can never widen the policy, grant a check or change the answer format.

### 6. One goal over several repositories (large)

**Built since.** [How it works](56-several-repositories.md), [ADR 118](adr/118-several-repositories.md). What follows is the plan it was built from.

Support for several repositories is the [most popular open idea](https://github.com/pingdotgg/t3code/discussions/7041) in T3 Code among those read, and its guide now describes it. Formation links one repository and refuses submodules. Start with submodules that are read and tested but not changed, which makes more projects usable. Then allow one goal to change several linked repositories, with one frozen set of checks over all of them and one branch in each. It touches `space.rs`, `gitbox.rs`, `runner.rs`, `weave.rs`, delivery and the link settings. Delivery has to put the change in every repository or in none, and say so if it was interrupted. Each repository keeps its own closed folders.

### 7. Give a goal pictures and files (medium)

**Done on 2027-01-01,** without window captures and live conversations. [How it works](49-development-workbench.md#give-a-goal-pictures-and-files), [ADR 121](adr/121-pictures-and-files-with-a-goal.md)

T3 Code accepts pictures, documents and window captures. In Formation the owner has to describe a wrong screen in words. Let `improve`, the window and a private session attach a few pictures or text files to a goal. Glasses with a camera would use the same entry. It touches `local/workbench.rs`, `cycle.rs`, `consult.rs`, the clients in `local/src/live.rs` and `api.rs`, and the runs page. Show exactly which files leave the computer and where they go. Remove location data from pictures. Keep them out of the repository, and refuse a model that cannot read them instead of dropping them silently.

### 8. Ask a question about a result (small to medium)

**Built on 2027-01-01.** [How it works](49-development-workbench.md#ask-a-question-about-a-result)

T3 Code has side chats. Formation can read a result aloud, but the owner cannot ask why a file changed or what was not tested. For someone without a screen, that question replaces reading the patch. Add a request that answers from the stored evidence only and changes nothing. It touches `local/workbench.rs`, `consult.rs`, `spoken.rs`, `local/src/interaction/` and the command. Name the model and count the request like any other. An answer is an opinion and never changes the state of a run.

### 9. Speak on this computer (small)

**Built on 2027-01-01** as part of the voice package. [How it works](48-project-controls.md#have-it-read-aloud)

T3 Code can read a reply aloud with a voice on the computer. Formation writes a spoken sentence for every answer, and then needs another program to say it. Add a local voice as an optional package. It touches the controls window, `local/src/interaction/` and the Nix packages. It must be off at first, use the private output the session chose, stop at once on a lock or a lost device, and send no text to a cloud voice.

### 10. Start work from an event (medium, after 3)

**Done for failed checks on GitHub since this comparison,** in the same way. Signed events from the owner's own devices are open.

T3 Code takes webhooks with signatures, filters and protection against duplicates. A failed nightly build is a good reason to start a run. Formation can get most of this without a public address by polling for failed checks on the main branch. A later local endpoint could accept signed events from the owner's own devices. It touches the module from item 3, `queue.rs` and `repeat.rs`. Text from an event is untrusted data. It may fill a goal the owner wrote in advance, and it may never choose a project, model or limit.

### 11. Keep project settings in the repository (medium)

**Built on 2027-01-01.** [How it works](49-development-workbench.md#keep-the-settings-in-the-repository), [ADR 117](adr/117-project-rules.md).

`t3.json` carries setup and defaults to every computer. Formation keeps checks and limits in its own library, so a second computer starts from nothing. Read an optional file that proposes checks, required checks and closed folders. It touches `suggest.rs`, `cli/src/project.rs` and the setup page. The file only proposes. Each computer's owner still grants the checks, and a changed file grants nothing new.

### 12. Small improvements that fit together (small)

Done on 2027-01-01. [ADR 120](adr/120-everyday-improvements.md)

| Improvement | Why | Files |
|---|---|---|
| Keep the computer awake while a run works | A laptop that sleeps stops the night's work. Hold sleep off only on mains power and only if the owner turned it on | `system.rs`, `queue.rs` |
| Start once at a time | "Do this tonight" needs no repeat. It also lets work begin after a known limit reset | `repeat.rs`, `local/workbench.rs` |
| Search results by goal, file or branch | A spoken list of fifty results is of no use | `cycle.rs`, `cli/src/runs.rs`, `local/src/interaction/` |
| Clean up by rule | Many finished copies use disk space. Never remove a verified change that is on no branch | `space.rs`, `repeat.rs`, `health.rs` |
| Show use over time | Requests and tokens for each project and model, from Formation's own records only | `scorecard.rs`, the command |
| Say when a new version exists | Ask only if the owner turned it on, because Formation now contacts nobody by itself | `health.rs` |

### Later: programs of several steps

Workflows are T3 Code's most ambitious feature for unattended work. They are TypeScript programs with saved steps, questions to a person, retries and schedules. Parts, shifts, repeats and items 3 and 10 cover the uses found so far with less risk. If those prove too rigid, begin with a short list of steps in a file, such as "find work, improve, ask me, open a pull request". Running owner-written code inside the worker would give that code the worker's rights, so it should not be the first form.

## What to leave out

| Feature | Why |
|---|---|
| Terminal, file editor, pop-out windows, thread groups | They make a better place to watch agents. They do not make unattended work more certain, and they need a screen |
| Reading the history or sign-in of other clients | Formation does not read other clients' tokens or private records. Its own counts are enough |
| Pooling many accounts of one provider | [T3 Code's own guide](https://github.com/pingdotgg/t3code/blob/7f0892102f5af282904d31c7a915b76f66ed840f/docs/user/faq.md) warns that this can cost the user an account |
| Importing cookies and signed-in browser profiles | A check must not hold the owner's sessions |
| Secrets inside a run | Checks work without credentials by design. Look again only if a real project cannot be tested otherwise |
| Managed policy and guest links | They serve companies and teams. Formation has one owner |
| Custom frontends and CSS | The headless worker already allows another client |
| Simulators and phones | Useful for mobile apps, but they need their own computers and a large sandbox exception. Do item 4 first |
| Other Git hosts | Wait until the GitHub work has settled the interface and a project needs one |
| macOS and Windows | Valuable for other people, and very large. The sandbox would have to be designed again. It does not help the current owner's Linux computers |

## Limits of this comparison

* T3 Code changes daily. Its guides at this commit can describe features that the latest stable release does not have yet.
* Votes on ideas show what its users ask for, not what Formation's owner needs.
* Labs and beta features were counted as features. Their reliability was not judged.
* The sizes and the order are recommendations. No design here has been tried.
