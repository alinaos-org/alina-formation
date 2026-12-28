# 090 · A download for ordinary Linux, and how a release is made

**Date:** 2026-12-27 · **Status:** implemented, nothing published

## Context

Formation installed only through Nix, from a private repository. Its worker takes Git, Bubblewrap and the tools for project checks from fixed Nix store paths, so a copied binary would open a window and then refuse most work. People on Ubuntu, Debian or Fedora had no way in.

## Decision

* **One archive built against glibc 2.35, in containers.** It uses the graphics drivers, Wayland libraries and fonts of the computer it runs on. [How to build it](../51-install.md#build-the-download).
* **Formation brings its own Git and Bubblewrap.** Both are static programs built from pinned sources. So is `unshare`, which takes a client off the network while Formation reads its sign-in. The worker finds them beside itself in `libexec/formation`, and refuses them if they are links or another account could have changed them. It never falls back to the computer's own copies. Git still runs alone in its sandbox, now without any library beside it.
* **An installer that needs no root.** It touches only its own files and refuses to replace a program it did not install. It never opens the library.
* **An AppArmor profile only for the system-wide install.** Ubuntu 24.04 stops unprivileged sandboxes without one. A profile for a file in a home folder would let any program of that user take the file's place, so there is none.
* **One module for NixOS and Home Manager,** with the same options. A new virtual machine with only that module opens the offline example as a test.
* **One version number.** `scripts/release.py` reads it from every manifest, fails if they differ and changes them together.
* **GitHub prepares a draft and a person publishes it.** Pushing a version tag builds the archives, tries them on clean distributions and stops at a draft release. Actions are pinned to commits, and only the draft job can write.

## Alternatives

* **AppImage.** It needs FUSE or unpacks itself at each start, and its mount path changes each time, which breaks the menu entry, the background service and any security profile. It can be added around the same files.
* **The Nix closure in one file.** Everything would work as in Nix, but it needs user namespaces just to open the window, which Ubuntu 24.04 refuses. Its graphics libraries cannot load the computer's NVIDIA driver.
* **Flatpak.** Its sandbox does not allow the nested one that project checks need.
* **The distribution's Git and Bubblewrap.** Ubuntu 24.04 has Bubblewrap 0.9 and Debian 12 has 0.8. Both lack the option to mount an already opened folder, which Formation uses so that a path cannot be swapped.
* **Packages for each distribution.** Worth doing when there are users to maintain them for.

## Consequences

* Security fixes in Git, Bubblewrap and util-linux need a new Formation release.
* The archive's contents come from pinned sources, a pinned compiler and pinned base images. The Ubuntu build packages are not pinned, so two builds can differ.
* Project checks still need tools from the Nix store. On other distributions that means installing Nix. Allowing a distribution's own compilers is a change to the sandbox's rules and needs its own record.
* The menu entry, icon and file layout are now shared by Nix and the archive, so they cannot drift.

**Revisit when** a second architecture is wanted, when most users ask for a distribution package, or when checks can use a distribution's own tools.
