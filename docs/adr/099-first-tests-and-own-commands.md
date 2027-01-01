# 099 · First tests, and an owner's own command

**Date:** 2026-12-29 · **Status:** implemented

## Context

Version 0.1.0 was installed from its public page on a new Ubuntu 24.04, and typical projects were set up there. Three of eight ended at "There are no checks to allow": a project without tests, a Rust project without rustfmt and Clippy, and any project of a kind that Formation does not know.

## Decision

* **A Python or Node.js project without tests gets a check that passes until there are some.** A run must show a check that fails before the change and passes after it, so its criteria bring the first tests. An empty check cannot verify anything. It is offered only when no other part of the project has a check.
* **An owner can give their own command** in the window with Ctrl Shift D, with `formation checks --command`, or `command` in the `suggest` action. It runs through `sh` in the same sandbox, with the packages the suggested checks would have had. The command comes from the owner only, never from project text, and is shown before it is allowed.
* **A Rust project without rustfmt or Clippy gets the test check alone,** and a note says what is missing.

## Alternatives

* Have a model propose the check. That would let project text and a model choose what runs, which [ADR 096](096-checks-with-the-systems-tools.md) keeps with the owner.
* Read Makefiles and scripts for a test target. Their names promise little, and a wrong guess looks like a working check.

## Evidence

Three live runs on made-up projects from the built download, on Ubuntu's files without Nix, were verified: two on a Python project that began without tests, and one on a shell project with its own command. [Project status](../../PROJECT_STATUS.md) lists the checks.

## Consequences

* A weak own command makes a weak check. The reviewer still reads the change, but Formation cannot tell that a command tests nothing.
* TypeScript projects without tests are left out, because older Node.js versions cannot run them.

**Look again** if runs on projects without tests are verified by tests that prove little.
