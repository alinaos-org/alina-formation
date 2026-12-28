# 093 · What real projects need

**Date:** 2026-12-28 · **Status:** implemented in Linux preview

## Context

Formation had been tried on a few unfamiliar libraries, most of them small. More were taken from what this computer already had and tried without a model: Formation suggests the checks, brings in the outside packages and runs every check on the untouched code. [The table](../49-development-workbench.md#more-real-projects) says what worked and what did not. This record covers what had to change.

## Decision

* **A project's Nix shell is read where there is no network.** Nix was told to be offline and still downloaded a flake's missing inputs. Formation had promised that nothing is downloaded. Nix now runs in its own network namespace. It also asks the Nix service to build nothing, because that service has a network of its own. A shell the owner has not entered once is refused with that advice.
* **A Go project with a vendor folder is tested with it.** `go test -mod=vendor` needs no other packages. The flag is on the command, so one grant can cover folders of both kinds.
* **Python source installed by name is found.** Tools such as uv leave a `.pth` file that points at a folder of the project instead of copying it. Formation reads these files as text, keeps only folders inside the linked checkout and puts them on the check's Python path. It runs no line of them.
* **C and C++ with CMake is a kind of its own.** `ctest --build-and-test` configures, builds and tests with one command, so no shell script has to be written into a grant. It is suggested only for a `CMakeLists.txt` at the top that turns on CTest. The build folder is kept in the private copy, outside the source. CMake is told not to download.
* **Common small programs are granted when this computer has them.** Tests of real projects call `git`, `bash`, `grep`, `sed` and a few more. They used to fail in a check with "not found". Formation adds those it finds in the Nix store from a short fixed list, after the project's own tools on the path, and never asks for one that is missing.
* **A program is found when a folder above it is the link.** A Nix profile or environment that holds one package links its whole `bin` folder. Formation used to follow only links to the program itself, so it missed whole Python environments.
* **A version file that the build writes is written for the check.** setuptools-scm and hatch-vcs put a Python file into the source at build time, and the commit leaves it out, so the package cannot be imported from a copy of the commit. When `pyproject.toml` names such a file, the Python check first writes one with the version 0.0.0 into its private copy. Formation says so beside the suggestion. A file name with anything but plain characters is ignored.
* **Looking for failing tests leaves pytest's long reports out.** Many failures could end the check at its output limit before the list of names. Only the tries add `--tb=no`, not the command that is offered.
* **Failing CTest tests can be left out by name,** like those of the [other tools](087-tests-that-were-already-there.md).

## Alternatives

* **Trust Nix's `--offline`.** It lowers the time limits and still tries. A fast connection is enough to download.
* **Let the Nix service build a missing shell.** Its builds can download sources, and they run what the project says.
* **Copy vendored Go modules into the store as well.** They are already in the commit, and a second copy could differ from it.
* **Let Python read `.pth` files itself.** Python runs any line in them that starts with `import`.
* **Separate checks for configure, build and test.** Each check starts by itself, and a result would depend on their order.
* **Install the project before its tests.** That runs its build with everything the build needs, which is often not on this computer.
* **Give the private copy a Git history made for the check.** It would help tests that only need some repository. Tests that look up a real commit would still fail, and each check would take longer.
* **Java first.** Its build tools and libraries were not on this computer.

## Consequences

* An owner has to enter a project's Nix shell once before Formation can use it. The message says so. A Nix cleanup can remove the shell again, and then the same message returns. It happened once in these trials.
* A project whose build writes part of its source, or whose published copy lacks test data, still cannot be tested.
* A check can run `git`, but the private copy has no `.git` folder. Tests that ask Git about the project itself still fail.
* A test that reads the package's real version sees 0.0.0 when Formation wrote the file.
* Only one CMake project fits in a grant, the one at the top.
* A CMake project that needs a system library gets it from its own Nix development shell or not at all.

## Reversal trigger

Offer to enter the shell for the owner, with the download named first, if many projects stop at that step.
