# ADR 094 · Run on another computer over SSH

**2026-12-27 · Implemented in the Linux worker, and since 2026-12-28 on the runs page and in the `formation` command · Checked against a throwaway SSH server on the same computer, not yet between two computers**

This adds a place to work to [ADR 077](077-development-workbench.md) and [ADR 079](079-run-queue.md).

## Context

Every check and every run uses the computer Formation is opened on. A laptop is then busy for as long as a shift takes, and closing it ends the work. Many owners have a stronger computer that is always on. Work there must not give up what makes a result worth something here: exact commands, enforced limits, a stop that is real and no action repeated blindly.

## Decision

* **The owner names the computer.** One address, one user, one key file or the SSH agent, and the full path of Formation there. Formation shows the fingerprint of the key that computer presents. Nothing else is sent until the owner has compared and confirmed it. A different key later stops everything.
* **SSH is only the wire.** The packaged OpenSSH runs with Formation's own settings and one fixed command, `formation-local --remote-host`. It reads no SSH configuration, forwards nothing and never asks for a password. So the owner can limit the key on the other computer to that one program:

  ```text
  restrict,command="/path/to/formation-local --remote-host" ssh-ed25519 AAAA...
  ```

* **Formation there does the work, under its own limits.** The same sandbox and the same ceilings apply. It keeps what it receives in a folder of its own for each sender, away from that computer's conversations, projects and runs.
* **A check sends little.** It sends the files of one checkpoint as Git objects, the grant's settings and one command. It sends no goal, history, reply, sign-in or key.
* **Only tools from Nix are used there.** A store path holds the same files on both computers. The [system's own tools](096-checks-with-the-systems-tools.md) and packages Formation gathered here do not, so a project that uses them is refused.
* **Work is named before it is sent.** The name is written down here first. Sending the same name twice finds the same work, so an uncertain connection never starts a check twice.
* **A connection is not a lifeline.** A service of the user's own service manager holds each check and each run there. When the connection is lost, Formation connects again and follows the same work. When Formation here is lost, the next request finds the result.
* **A stop is confirmed there or not claimed.** The other computer ends the whole control group and says so. If it cannot be reached, the result says that the stop is not confirmed. A check that never arrived is refused if it arrives later.
* **A run moves and is never in two places.** Its records and files go together. While it is away, everything here that would change it is refused. It comes back by itself once it ends, stops or needs its owner.
* **What comes back is checked.** Journal lines, checkpoints and results that were here before are never replaced. New ones are added with the computer's name. The preserved patch is made again here from the files that came back, and a finished run whose patch differs is refused.
* **Models answer there with that computer's own sign-in.** No sign-in or key travels. Only subscription clients are used, because the ceilings of an API account are kept on the computer that holds it. An [automatic choice](092-automatic-model-choice.md) is refused too when its bounds name an API account.
* **The owner can take a run back** as it was when it left. Formation says when the other copy may still be working, and has it removed at the next contact.

## What is trusted

The owner trusts the other computer with the files sent to it and with telling the truth about a result. Formation checks the shape and the patch. It cannot prove that a check ran. A result from there always names the computer, and one measured there is not reused as if it were measured here.

The other computer trusts whoever holds the key with one account's rights to start checks and runs. Nothing is opened on a network by Formation itself.

## Alternatives

* **Send each command over SSH.** No program is needed there, but a lost connection leaves processes nobody can account for, and no ceiling is enforced.
* **A service that listens on a port.** It needs its own sign-in, encryption and updates. SSH already has all three.
* **Use the owner's SSH configuration.** Shorter to set up. A forwarded agent, a proxy command or an accepted key would then apply without anyone having chosen it for this.
* **Share the ledger over a network folder.** SQLite and file locks are not safe there.
* **Keep the run here and send only its checks.** This exists too, and suits a run that is followed. It does not let the laptop close.
* **Rent a computer for each run.** Not built. It needs a spending ceiling and the owner's yes. Such a computer would be reached the same way.

## Consequences

* Both computers need Linux, a systemd user manager and Nix, and the project's checks need their tools from Nix. Checks need the same version of the protocol on both. Whole runs need the same version of the ledger.
* Work there ends when its user signs out, unless `loginctl enable-linger` was run once. Formation reports which of the two holds and changes nothing.
* A project's tools have to be in the other computer's Nix store. Formation asks that computer's own caches first and copies the rest. Nix there refuses unsigned paths from a user it does not trust, and Formation says so.
* A run moves in one piece of at most 512 MiB, and a copy's files in at most 256 MiB.
* A run taken back without the other computer's word may still use the subscription signed in there until it hears from this one.

## Reversal trigger

Move to a persistent service with its own identity if owners need several people, several senders for one run or a computer that SSH cannot reach.
