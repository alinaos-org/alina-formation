# ADR 095 · Left alone for a week

**2026-12-28 · Implemented in the Linux worker · Checked with a simulated week and synthetic clients. No real week has passed yet**

[ADR 084](084-going-on-alone.md) let Formation go on by itself. Its work had run for minutes, never for several real nights. This record says what must hold when nobody looks for a week, and what Formation does when the computer around it fails.

## Decision

* **A lost worker costs nothing that was not already sent.** The worker may end after any durable write. The next look by the timer goes on from there. Only a request that was on its way is left to the owner. A [shift](083-shifts.md) leaves out the improvement that request was for and goes on. If two in a row are lost this way, it waits.
* **An entry that names no run has asked nobody.** The run is written to the queue before the first request. An entry without one starts again, and what its opening left half made is cleared.
* **What is wrong with the computer is a reason to wait, not to fail.** Too little disk space, no network, a locked file and a newer Formation each keep the entry in the queue and say why. Before each request the worker looks at the network and the disk again. It reads the kernel's list of routes and contacts nobody.
* **A request that could not leave is tried again, less and less often.** It waits 15 minutes, then twice as long each time, up to 6 hours. The request is given back to the run, because nothing was sent and a long outage would otherwise use up its limit. This holds only while Formation goes on by itself. Otherwise the run waits for its owner, as before.
* **One entry does not hold up the others.** An entry that cannot be read is marked and passed over. One that does not fit on the computer now lets a smaller one go first, unless other runs are at work.
* **The time an owner gives a shift is time to work.** Sleep, and a clock that is set, are left out of it.
* **A repeat survives a wrong clock.** A next time that lies further ahead than its rhythm allows is worked out again.
* **A repeat tries again after a fault that was not its own**, on the same commit, until three of its runs wait for their owner.
* **An old worker finishes and leaves the rest.** When a newer Formation has changed the ledger, the old one ends what it does and starts nothing. A running check goes on although its program's file was replaced.
* **One copy of the ledger a day.** While going on by itself, Formation checks the ledger and keeps one copy beside it, readable only by its owner. A damaged ledger never replaces the copy. An empty or missing ledger is refused while a copy exists, instead of starting a new one unseen.
* **A repair the owner confirms.** `mend` puts the copy in place, keeps the damaged file for two weeks, pauses the queue and stops every open run. Requests may have left since the copy was made, so nothing goes on without the owner.
* **A check that got no sandbox is tried again.** An unattended system upgrade starts the user's service manager again, and for a moment it places nothing under limits. Nothing of the check has run then, so Formation waits 1, 4 and 10 seconds and tries again. A check that did start is never repeated this way.
* **One plain health report.** `health` has one line for each of saved work, going on by itself, the queue, repeats, the last seven days, the disk and any account that is near its ceiling or paused. Its spoken sentence names the first thing to do. It works when the ledger does not, and it contacts nobody. After four looks in a row that failed, the owner gets one notice if they turned notices on.

## Alternatives

* **Send an uncertain request again.** It would finish more nights. It could also spend twice, which [the owner's rules](007-autonomy.md) do not allow.
* **Ask a server whether the network works.** It would find a connection that leads nowhere. It would also contact someone every quarter of an hour. A request that cannot leave is already handled.
* **Repair a damaged ledger without asking.** The copy may be a day old. Going back silently would hide that work is gone, and could repeat requests.
* **Keep several copies.** Each holds what the owner has since deleted. One, at most a day old, is the smaller promise to break.
* **A second program that watches the first.** It would need watching too. The timer already comes back every quarter of an hour.

## Consequences

* While Formation goes on by itself, something the owner deletes stays in the copy for up to a day. Turning it off deletes the copy.
* A repair does not move the private copies of the projects back. A run that is older in the copy than on the disk may refuse to go on.
* A computer that is off or asleep still does nothing. The work starts after it wakes.
* The window has no view of the report and no button for the repair yet. `formation health`, the headless request and the spoken queue status are the way to them.

## Evidence

[`check_week.py`](../../scripts/check_week.py) runs the packaged worker with a small library that moves its clock, ends it at a chosen durable write and fills its disk. The library is never part of a package. [What it covers and found](../49-development-workbench.md#leave-it-alone-for-a-week).

## Reversal trigger

Go back to leaving every fault to the owner if a request is ever found to have been sent twice, or if a real week shows the timer holding work back that could have run.
