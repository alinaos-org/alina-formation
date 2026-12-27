# ADR 086 · Find system libraries for compiled Python packages

**2026-12-27 · Implemented in the Linux worker · Checked with made-up packages in the suite and once by hand with the published NumPy 2.5.4 wheel**

This closes a limit named in [ADR 080](080-delivery-and-setup.md).

## Context

A compiled Python package from an index brings most of its libraries, and expects a few from the system. NumPy asks for `libstdc++` and `libz`. A check sees only Nix store paths, and Nix has no common library folder, so `import numpy` failed in every check. Any project that used it could not be worked on.

## Decision

* **Read what each file asks for.** While Formation copies the packages, it reads the library names in each compiled file. It reads the file's tables itself and runs no package code. A damaged file is passed over.
* **Look only in what the check is granted.** That is the Python from Nix with everything it needs, and the project's Nix development shell when it has one. Nothing is downloaded and the grant gains no other program. When several versions are there, the newest is used.
* **Add only those libraries.** The copy gains one folder of links, and the check's `LD_LIBRARY_PATH` names that folder. Libraries that come with the packages or with the C library are left alone.
* **Name what is missing.** The offer lists libraries it could not find and says how to add them. The checks are still offered, because a package often works without an optional part.

## Alternatives

* **Rewrite the files, as `patchelf` does.** It changes what the package's author published, and some files break.
* **Grant every library folder of the Nix paths.** Simpler, but it can replace libraries that other programs in the check were built with.
* **Use the computer's own library folder.** NixOS may have none, and a result would then depend on what is installed there.
* **Ask the project to use Python packages from Nix.** That already works, but most projects do not.

## Consequences

* The check's own programs see the same few libraries. They come from the same Nix closure as Python.
* A package that needs graphics, a GPU driver or a database client still needs that library in the project's Nix development shell.
* Only Python packages are covered. Compiled Node.js packages are not. (2026-12-27: vitest 5 with its compiled rolldown part [ran without this](../49-development-workbench.md#shifts-live).)

## Reversal trigger

Use rewritten copies if a program in a check fails because of a library on this path.
