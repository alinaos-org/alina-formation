# ADR 084 · Go on after a restart, and repeat

**2026-12-27 · Implemented in the Linux worker and the desktop · Checked with synthetic clients. Its service ran once under this computer's real service manager, on a disposable library**

This changes two consequences of [ADR 079](079-run-queue.md): the queue lasted only as long as its worker, and nothing started unless the owner was there. That record named this as a reason to reconsider.

[ADR 095](095-left-alone-for-a-week.md) adds what holds when nobody looks for a week.

## Decision

* **A start is written down.** Starting the queue records that it is open until it is empty, paused or stopped. A worker that is lost, for example in a restart, leaves it open.
* **Work can repeat.** The owner saves a goal, its policy, who answers and reviews, and a rhythm: every 1 to 30 days at a time of day on this computer's clock. When it is due it joins the queue by itself. The window offers this for [shifts](083-shifts.md). The headless request takes any policy.
* **It does nothing twice.** A repeat waits while the project's current commit is the one it started from last time. Results nobody took up would otherwise be made again, at the cost of another run. It starts soon after the project has a new commit.
* **The computer's own service manager wakes Formation, if the owner turns that on.** Formation writes one systemd user service and one timer, and removes both when it is turned off. Every quarter of an hour the service goes on with an open queue and with what repeats, and otherwise ends at once. Formation has no daemon.
* **An entry that only waits still waits.** Woken work is limited to a queue the owner started and work the owner repeats. A pause or a stop holds both until the owner starts the queue again.
* **All other limits stay.** Room, power, turns, requests, account ceilings and subscription limits work as in any queued run. A request with an unknown outcome is still never sent again.
* **One notice when it is done, if the owner wants it** (added 2026-12-27). When the queue has nothing left to do, Formation asks the desktop to show one notice. It holds counts and no goal, project or model, because a locked screen or a paired phone can show it. Turning it on shows one at once, and it stays off if the desktop does not answer. A queue its owner stopped tells them nothing.
* **It touches only its own files.** A unit with the same name that Formation did not write is left alone and reported. The unit names the installed program, so an upgrade keeps it.

## Alternatives

* **A Formation daemon.** It would have to be kept alive, updated and secured, and it would do nothing nearly all the time.
* **Cron, or a timer for each repeat.** Neither knows about the ledger, so each would need its own recovery. One timer and one ledger keep a single source of truth.
* **Repeat whatever the state of the project.** Simple, but a week away would leave seven copies of the same work.
* **Build on the last result nobody took up.** It would stack unread changes on each other. The owner should see each batch first.
* **Turn it on by default.** Work that spends an account should not start without anyone having said so.

## Consequences

* It runs while the owner is logged in. Running it after a restart before anyone logs in needs `loginctl enable-linger`, which is the owner's choice and not Formation's.
* A computer that sleeps at the chosen time starts the work soon after it wakes. Formation does not wake it.
* A repeat clears its own oldest results once a project holds more than 50 private copies. The last three always stay, and so does any verified change that is on no branch yet. Saving a repeat accepts this. If a project reaches its 100 copies anyway, the repeat says so and waits.
* A private voice or glasses session with the widest grant can start saved work once, after it read out the goal, the models and every limit and the owner confirmed. This is the first session command that reaches a model. It can only repeat what the owner chose on a trusted host. Sessions can also read that work repeats and stop the queue. They cannot add a repeat, change one or turn this on.
* On NixOS the program is found through the profile it is installed in. Started from a store path, for example with `nix run`, it stops working when that path is collected, and the queue says so.

## Reversal trigger

Remove the timer if it is found to start work its owner did not start or repeat, or if a supported desktop offers a portal that covers scheduled background work.
