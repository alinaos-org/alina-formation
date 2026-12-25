# ADR 062 · Local project files and isolated Git review

**2026-12-23 · Accepted for read-only Linux development · B14 and part of B20**

## Decision

A user opens a specific local folder in [Develop](../42-develop.md). List one directory at a time and allow an explicit working tree status query. Show the current file or its combined change from HEAD. Selecting a range attaches a reference to the local draft. Only reviewed text, line numbers and content hashes enter the handoff. The worker excludes paths and Git file headers from the generated fields. It cannot redact paths already written into code or free text. Users must inspect that content.

The [source reader](../../local/src/develop/source.rs) checks path components, canonical form, the opened object, file type, size, link count and text validity. Refuse sensitive locations and obvious credential names. The [packet compiler](../../local/src/develop/packet.rs) reopens the file and rebuilds the selection for preview, copy or dispatch. Bind file identity to the review. An excerpt of a Git change also binds the complete hunk text. Unrelated changes to HEAD which preserve the exact diff and working file do not affect this evidence.

The [packaged adapter](../../local/src/develop/git.rs) uses the [pinned Git closure](../../flake.nix) and bubblewrap with separate namespaces and no inherited environment, network, repository config or user config. Bind checked Git metadata read-only. For status only, bind the selected checkout read-only with its real Git directory hidden. For diff, provide one frozen working file to a synthetic working tree. Supply fixed options, literal paths, no external diff or text conversion, disabled hooks and an empty program search path. Bound time, output, memory and file size. No direct Git fallback runs if isolation is unavailable.

## Evidence

[Disposable checkout tests](../../scripts/check_source_browser.py) install hostile configuration and a fake Git on the search path, compare the tree before and after, and check missing metadata, symlinks, hardlinks, traversal, control characters, an oversized file, edits and changed diffs. [The desktop test](../../scripts/check_source_browser_ui.py) checks colored additions and deletions at two widths, then compares the selected two lines with the exact simulated client request. The [guest rehearsal](../17-testing-and-evaluation.md#fresh-linux-guest) exercises namespaces from a clean temporary root.

## Alternatives and consequences

Running the user's ordinary Git inside their repository could load configured programs. A parser for packfiles, attributes, indices and historical blob formats would add significant untested code. The chosen adapter uses a packaged Git and omits custom filters, linked worktrees, submodules, deleted files, binary rendering and historical commits other than HEAD. The status list shows currently readable entries. It is unsuitable for a complete audit of a checkout. A directory handle has session lifetime. Restarting requires a fresh selection.

## Reversal trigger

Withdraw Git queries if confinement, input identity or fail-closed behavior changes. Qualify any additional back end independently. Editing working files, running project code, fetching and writing refs each require separate controls.
