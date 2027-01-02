# One goal, several repositories

A server and its web page often live in two Git repositories. Formation can work on both for one goal. It writes one set of checks before the change, runs them on all the repositories together, and puts the finished change on a branch in each repository it touched.

It also reads and tests Git submodules.

## Add a repository

In a terminal, in the project's first repository:

```sh
formation repositories ../web              # a goal may change it
formation repositories ../docs --read-only # read and tested, never changed
formation repositories                     # what the project has now
formation checks --suggest                 # checks for all of them
```

In the window, press **Ctrl+L** on the runs page. The card lists the project's repositories. Choose **Add to** the project, give the folder and press **Ctrl+Shift+L**.

A project takes eight repositories beside its first.

**Folders.** In a private copy each repository has its own folder, named after the folder it is in on your computer. They sit side by side, so a path such as `../web` works in the copy as it does for you. A repository that lies inside another one stays at its place there. `--name` gives another name, for instance when two folders have the same one.

**What moves when you add the first one.** Your checks and your open or closed folders are then named by their new place, such as `api/src`. Formation changes them for you. Results you already have stay, but they cannot be brought up to date or tested again until the project has the same repositories as when they were made.

**Closed folders.** Each repository keeps its own. `formation repositories ../web --closed migrations` closes that folder to every goal. Give the command again to change it. Folders you close for one run with `--deny` work as before, by their place in the copy.

**Rules files** such as `AGENTS.md` [count for their own repository](49-development-workbench.md#follow-the-projects-own-rules) once you approve them. Each repository can also have a `formation.json`.

**Take one out** with `formation repositories --remove web`. The repository stays as it is. Formation refuses while a run is unfinished.

## The branch goes to all of them or to none

`formation deliver` names every repository that will get the branch. Each gets its own commits on top of the commit the run started from, and only if the change touches it. Your files and current branches stay as they are.

If a branch of that name exists in one of them, or Git refuses it there, none of them gets it. Formation takes back what it had already added and says which one refused.

A power cut can come between two repositories. Formation writes down what it is about to do before it adds the first branch. The run then says in which repositories the branch is and in which it is not. Ask for the branch again to finish, or take it back with `formation undo`. Until then the run cannot be removed.

Taking a branch back works the same way. If one of the branches has moved, or a worktree is on it, all of them stay.

Merge the branch in each repository yourself. Formation cannot make several merges happen at once, and neither can Git.

## Submodules

Nothing has to be set up. Formation copies every submodule at the commit your repository names, so the checks can use it. It never changes one, nor the `.gitmodules` file that says where it comes from. To change a submodule's code, add that repository to a project of its own.

A submodule has to be checked out once. If it is not, Formation names it and gives the command:

```sh
git submodule update --init --recursive
```

Up to 32 submodules are copied, at most four deep.

## From voice, glasses or another program

A private session names the repositories before it asks you to confirm a branch, and says when a delivery was interrupted. Repositories are added in the window or a terminal.

```json
{"v": 1, "action": {"action": "add_repository", "project": 1, "root": "/home/you/projects/web", "read_only": false, "closed": ["migrations"]}}
{"v": 1, "action": {"action": "remove_repository", "project": 1, "at": "web", "confirmed": true}}
```

`desk` lists them under `companions` and `submodules`. A run has `lands`, the repositories its change touches, and `unfinished` when a delivery was cut off.

## Limits

| Area | Limit |
|---|---|
| Pull requests | Only for a change in one repository. For several, deliver the branches and open the pull requests yourself |
| Another computer | A run can go there. Its result is checked against each repository's limits again when it comes back |
| Packages | One folder with outside Python packages and one with outside Node.js packages for the whole project |
| Development shell | The first repository with a `flake.nix` gives the tools |
| Object names | Repositories are put together only when their commits have SHA-1 names, as nearly all do |
| Merging | Yours, one repository at a time |

[ADR 118](adr/118-several-repositories.md) has the reasons. [`check_repositories.py`](../scripts/check_repositories.py) has the tests.
