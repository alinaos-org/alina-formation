# 51 · Install, upgrade and remove

Formation runs on 64-bit x86 Linux with a Wayland session. The window needs a Vulkan driver. Without a graphics card, Mesa's software driver works. X11, macOS and Windows are not supported yet.

| Way | For | Checks for your own projects |
|---|---|---|
| [The download](#the-download) | Ubuntu, Debian, Fedora, Arch and others with glibc 2.35 or newer | [With your own tools](#checks-for-your-own-projects) |
| [NixOS or Home Manager](#nixos-and-home-manager) | A declared system or home | Yes |
| `nix profile add github:alinaos-org/alina-formation` | Any Linux with Nix | Yes |

## The download

Get it from [the releases page](https://github.com/alinaos-org/alina-formation/releases), check it, unpack it and install.

```sh
curl -LO https://github.com/alinaos-org/alina-formation/releases/download/v0.1.1/formation-0.1.1-x86_64-linux.tar.xz
curl -LO https://github.com/alinaos-org/alina-formation/releases/download/v0.1.1/SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
tar xf formation-0.1.1-x86_64-linux.tar.xz
./formation-0.1.1-x86_64-linux/install.sh
formation-desktop --demo
```

The last command opens the offline example. If your shell does not find it, use `~/.local/bin/formation-desktop --demo`.

You can also work [in a terminal](50-getting-started.md#in-a-terminal) with the `formation` command, which installs beside the window with its manual page and shell completions.

To see and steer your runs away from the computer, [turn on the page for your phone](52-phone.md). It is off until you do.

`install.sh` puts the programs in `~/.local/lib/formation`, links them in `~/.local/bin` and adds a menu entry. It then names what is missing. A desktop system usually has everything. A minimal one needs these packages.

```sh
sudo apt install xz-utils libwayland-client0 libxkbcommon0 libfontconfig1 libfreetype6 libvulkan1 mesa-vulkan-drivers fonts-dejavu-core
```

```sh
sudo dnf install xz libwayland-client libxkbcommon fontconfig freetype vulkan-loader mesa-vulkan-drivers dejavu-sans-fonts
```

To see what is missing without installing, run `./install.sh --check`.

### Upgrade or remove

Close Formation first. To upgrade, unpack the new archive and run its `install.sh`. It replaces the old programs. Your library [is copied before its format changes](50-getting-started.md#upgrades-and-going-back).

To remove Formation, run this. Your library stays in `~/.local/share/formation`. If you [use it from a phone](52-phone.md), run `formation phone off` first.

```sh
~/.local/lib/formation/*/install.sh --uninstall
```

### The sandbox

Formation runs project checks, and even its own Git commands, in a Linux sandbox. The download brings its own Bubblewrap and Git for this and does not use yours. The sandbox needs unprivileged user namespaces, which most distributions allow.

Ubuntu 24.04 and later allow them only to programs with an AppArmor profile. There, install for the whole system.

```sh
sudo ./formation-0.1.1-x86_64-linux/install.sh --system
```

If you already installed it for yourself, `install.sh` and `formation setup` print the one command that changes this. It replaces that copy and keeps your library.

This puts Formation in `/usr/local` and adds a profile at `/etc/apparmor.d/formation-sandbox`. The profile lets two helper files that Formation brings create user namespaces. One sets up the sandbox. The other reads whether Claude Code or Codex is signed in, with the network cut off. Only root can replace these files, which is why there is no profile for an install in your home folder. Remove both with `sudo /usr/local/lib/formation/*/install.sh --system --uninstall`.

### Checks for your own projects

Formation uses the compilers and test tools that are already on your computer. Install them from your distribution, or with rustup, nvm, uv or pyenv. For example, this covers Rust, Python, Node.js and Go projects on Ubuntu or Debian.

```sh
sudo apt install git cargo rustfmt rust-clippy golang-go nodejs npm python3-venv gcc libc6-dev
```

```sh
sudo dnf install git cargo rustfmt clippy golang nodejs npm python3 gcc
```

A check sees your copy of the project, the software in `/usr` and the one tool version it needs, all read-only except the copy. It does not see your home folder or the network. A system update can change the tools, and so a result. [ADR 096](adr/096-checks-with-the-systems-tools.md) has the rules. Programs in `/opt` or from a snap are not found.

### What the download cannot do yet

* **Dictate offline.** That is in the Nix `voice` package.
* **Show other companies' assistant icons.** They are not ours to give away.

## NixOS and Home Manager

Add the flake to your inputs.

```nix
inputs.formation.url = "github:alinaos-org/alina-formation";
```

On NixOS, import the module and turn it on.

```nix
{ imports = [ inputs.formation.nixosModules.default ]; programs.formation.enable = true; }
```

With Home Manager, use `inputs.formation.homeModules.default` and the same option.

| Option | Default | Meaning |
|---|---|---|
| `programs.formation.enable` | `false` | Install Formation with its menu entry |
| `programs.formation.dictation` | `false` | Include offline English dictation, with a speech model of about 75 MB |
| `programs.formation.package` | This flake's package | Use another build |

Do not make the flake's `nixpkgs` follow yours. The build is tested with the pinned one only.

## Build the download

You need Docker with BuildKit, Git and Python 3. The first build compiles the graphics libraries and takes a while.

```sh
packaging/linux/build.sh dist
packaging/linux/try.sh dist/formation-0.1.1-x86_64-linux.tar.xz
```

The second command takes the archive from download to the offline example in new Debian, Fedora and Ubuntu containers, and leaves a picture from each in `dist/tried`. `dist` also holds the complete source: this repository, every Rust package and the source of Git, Bubblewrap and util-linux.

## Make a release

1. Run `python3 scripts/release.py set 0.2.0` for a new version. It changes every manifest.
2. Write its section in [the release notes](../CHANGELOG.md) and put the date in place of "not yet published". Change the version in the download commands of this page and the [README](../README.md).
3. Open a pull request with that. When its checks pass, tag its last commit `v0.2.0` and push the tag.
4. GitHub builds the archives, tries them and prepares a **draft** release. Read it, publish it yourself, and then merge the pull request, so `main` never names a download that is not there.

Every pull request runs the same build and trials. [ADR 090](adr/090-distribution.md) explains the choices.
