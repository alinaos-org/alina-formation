# 119 · Six small improvements for every day

**Date:** 2027-01-01 · **Status:** implemented in Linux preview. Extends [079](079-run-queue.md), [084](084-going-on-alone.md), [085](085-new-goals-from-a-session.md) and [095](095-left-alone-for-a-week.md)

## Context

The [comparison with T3 Code](../53-t3-code-comparison.md#12-small-improvements-that-fit-together-small) found six small gaps. A laptop that sleeps ends a night of work. Work for tonight needed a repeat that someone ended again. Old runs could only be listed. Private copies stayed until somebody removed them one by one. Use was shown for one run at a time. Nobody heard of a new version.

Four of these act while nobody looks, so each needs a clear limit.

## Decision

**Whatever acts by itself is off until its owner turns it on.**

* **Awake.** While a run works on this computer, a child of the worker holds systemd's `idle:sleep` inhibitor. It exists only on mains power and while the setting is on, and both are read again every five seconds. The child ends when its input closes, so a killed worker cannot leave the computer awake. The lid, a critical battery and the owner's own request are left alone. Turning the setting on tries it once, so a computer that cannot do it says so then.
* **A set time.** An entry of the queue can hold one moment. The owner reads whom it asks and confirms when setting it, as with a repeat. When it comes, the entry starts like any that its owner started. Missed times start once at the next look. A stop takes the time back and a pause holds it. The timer comes every quarter of an hour, so a worker stays for an entry that is due within 16 minutes.
* **Without the timer one worker waits.** This is the same rule as for a [usage limit](107-waiting-for-a-subscription.md). The health report says when nothing is there to start the work.
* **Search.** Every word must appear in a goal, a summary, a changed file, a branch or a pull request. The answer says where. It never searches source text or a model's full reply. An app that [controls Formation](111-other-agents-and-outside-control.md) finds runs only in the projects it may see.
* **Cleaning up.** Only whole, finished runs go. A verified one goes only if Git finds its commit on a local branch at that moment. A record of an earlier delivery is not enough, because its owner may have deleted the branch. The newest three of each project stay, and so does everything that unfinished work starts from. By hand, exactly the runs that were listed go, if they still fit. As a rule, at most 50 go in a day. A repeat's own clean-up now uses the same test.
* **Use.** The sums come from the journals of runs and conversations. Removing one adds its sums to a small table by day, project and model, in the same transaction, so cleaning up does not change the past. That table keeps no goal and no text. It is emptied after about a year.
* **New versions.** One request a day to GitHub's public address for the latest release, with the name `Formation` and nothing else. Only three numbers are read from the answer. Redirects are refused. A failure is silent, apart from when the setting is turned on. Nothing is downloaded or installed.

## Alternatives

* **Wake the computer with a timer.** This needs rights over the whole system, and a laptop could wake in a bag.
* **Block sleep on battery too.** An empty battery also ends the work.
* **Full text search over journals.** It would find more and would also repeat private source text on a shared screen or aloud.
* **Move old runs to an archive.** The copies are what fills the disk, and an archive is one more place to look after.
* **Ask the providers for use.** They report a plan as a whole, and this would need another client's sign-in.
* **Update by itself.** An update during the night would change what works on the owner's projects without their yes.

## Consequences

The run ledger moves to version 17. An older Formation refuses it. Records from before this version have no time for each answer, so their use is counted on the day the run last changed.

Awake needs systemd's login manager. macOS and Windows would need `caffeinate` and `SetThreadExecutionState`, and nothing of this was tried there. A desktop that puts the computer to sleep without asking systemd is not held off.

**Reversal trigger:** a clean-up that removed the only copy of a verified change, a start at a time its owner had taken back, or a computer kept awake with no run at work.

## Evidence

[`check_everyday.py`](../../scripts/check_everyday.py) runs the packaged worker with synthetic clients and a clock it moves. Requests to the computer and to GitHub are written down there and not made.
