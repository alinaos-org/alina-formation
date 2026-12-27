# ADR 081 · Do a larger goal as several runs

**2026-12-26 · Implemented in the Linux worker and the desktop · Checked with synthetic replies, and on live runs recorded in [chapter 49](../49-development-workbench.md#split-goals-live)**

This builds on the [development workbench](077-development-workbench.md), the [run queue](079-run-queue.md) and [delivery](080-delivery-and-setup.md).

## Context

A run asks for one change and measures it once. That suits a small improvement. A larger goal needs a long reply, gives a reviewer too much to read and loses everything when one piece is wrong. An owner could write several goals by hand, but each run started from the repository's current commit, so none could build on the last one before it was merged.

## Decision

* **The owner chooses to split, and approves the parts.** A model proposes up to eight parts. The run then waits. Only the owner's host can start them, after it shows each one, and the owner can change them first. A policy can approve them in advance for unattended work. No model and no recorded reply can.
* **Each part is an ordinary run.** It has its own frozen criteria, tests, attempts and independent review. Parts run one at a time. Each starts in a private copy that holds the verified parts before it.
* **A later part cannot weaken an earlier one.** The tests that earlier parts added are closed to it.
* **The whole is judged once more.** When every part has joined, Formation runs the granted checks on the whole change and asks for a review against the whole goal. A rejection is corrected on the joined change, within the attempt limit.
* **One ceiling on requests.** It covers the whole goal and every part, and keeps one request for the last review. The owner can raise it on an open run.
* **Old faults are not swept in** (added 2026-12-27). A check that already fails on the untouched code stays out of the parts unless the goal asks for it to be fixed. The first live run on a larger library showed why. The request said every granted check had to pass after each part, so the model added lint and format repairs across the whole library to the first part. Its reply then passed the output limit twice. Since later that day each part, and the whole, also [shows what a left-out check newly prints](082-checks-outside-criteria.md).
* **A failure stops there.** Verified parts are kept. The owner can try the part again, change the parts that are left, or end with what is done.
* **One branch, one commit for each part.** A part cannot be delivered or removed by itself.

## Alternatives

* **Several parts at once.** Faster, but two changes to the same code would need a merge that nobody checked.
* **A longer single run.** It keeps the long reply and the large review.
* **Start the parts without asking.** A poor split wastes every request after it, and a short list is quick to read.
* **A branch for each part.** The owner would have to keep their order.
* **Let a model plan again after each part.** Possibly useful later. It makes the total work harder to foresee.

## Consequences

* A split goal asks more often than one run: two requests to plan, usually four for each part and one at the end.
* A part's checks run on the project as it stands then, so an early part can break something that only the end shows. The last checks and review exist for that.
* The ledger moves to version 5. An older Formation will not open it.
* The support summary counts a split goal as one run.

**Reconsider** if owners approve parts without changing any, if the last review often rejects what the parts passed, or if most of the time goes to parts that could safely run together.
