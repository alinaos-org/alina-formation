# ADR 079 · A queue for development runs across projects

**2026-12-25 · Implemented in the Linux worker and the run window · Checked with synthetic clients only**

## Decision

Let the owner queue development runs for several projects and start the queue once. A detached worker then takes each run as far as it can go alone. The ledger holds the queue, so closing the window or the session changes nothing.

* **Starting is the approval.** Adding an entry sends nothing. The entry names the goal, the policy, who answers and who reviews. The owner starts the queue after seeing everyone it may ask. Each run keeps its own cap on requests, and API accounts keep their ceilings.
* **Projects take turns.** The project that has waited longest goes next. One project never has two runs at once. The owner allows one to four at the same time, and one is the default.
* **Room first.** A run starts only when the computer has memory for the ceilings its checks were granted, a processor that is not already busy, no memory pressure and enough battery. Otherwise it waits and says why. A run that has started is not paused for this.
* **It stops where a person is needed.** A run that cannot continue alone is marked as needing the owner, and the queue goes on to the next one.
* **Nothing uncertain is repeated.** After a lost worker, a run with no request in flight continues from its journal. A run whose last request has an unknown outcome is left for the owner.
* **Stop means stop.** It pauses the queue, asks each run to stop and reports what was confirmed. Nothing else starts until the owner starts it again.

## Alternatives

* **A system service or timer.** It would run with no one having started it, and it would need installation on each computer. The queue can be driven by one later through the same action.
* **Start as many runs as there are projects.** Builds would compete for memory and slow the owner's own work.
* **Retry a failed run.** A run already has bounded attempts. Another try costs more requests, so the owner decides.
* **Pause running checks when the computer gets busy.** A paused build can exceed its time ceiling and look like a failure.

## Evidence

[`check_queue.py`](../../scripts/check_queue.py) covers order, turns, two runs at once, one run for each project, a pause, waiting for power, memory and processor, a stop that reaches two running requests, and a lost worker with and without a request in flight. It found that two requests from one worker collided over a private folder. That is fixed and has its own test.

## Consequences

* The queue lasts as long as its worker. After a restart of the computer the owner starts it again. [ADR 084](084-going-on-alone.md) changed this on 2026-12-27, if the owner turns it on.
* Room is judged when a run starts. Several large builds can still slow the computer later.
* Queue controls are in the run window and the headless worker. Voice and glasses sessions can read the queue and, after the host confirms, stop it. They cannot start it or add to it.

**Reconsider** if runs need to start with nobody present, if one computer is not enough, or if waiting for room starves a project.
