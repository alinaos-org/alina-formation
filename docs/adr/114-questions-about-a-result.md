# 114 · Questions about a result, and a local voice

**Date:** 2027-01-01 · **Status:** implemented in Linux preview. Extends [085](085-new-goals-from-a-session.md) and [097](097-changes-to-a-finished-result.md)

## Context

Formation could say that a run passed its checks. It could not say why a file changed or what was not tested. With a screen the owner reads the patch. Without one, they had nothing to go on but one sentence. [The comparison with T3 Code](../53-t3-code-comparison.md) lists this as a gap, and a voice on this computer as another.

## Decision

* **A question is a request of its own beside the run.** It gets the goal, the frozen criteria, the change, what each check did, the reviews, the journal and the earlier questions. Formation puts that together from its own records. The model is told to use nothing else and to say when the records do not show something.
* **An answer is an opinion.** It is stored apart from the run. It cannot change the run's state, its checks, its files or its own request limit. Every surface says whose opinion it is, and says so when that model wrote part of the change.
* **Formation checks what it can.** A file that an answer names and the evidence does not have is left out and counted out loud. An answer given before the run changed is marked as older.
* **It counts like any other request.** It waits behind the same subscription, API and agent limits, and can be stopped. One question at a time is answered for a run. If the worker is lost, the record says so and nothing is sent again.
* **Someone else than the author answers by default.** The window and a session ask the run's reviewer. The command lets Formation choose, and it prefers a model that did not write the change.
* **A private session needs its own permission.** The owner sets how many questions a day it may ask, in the window or a terminal. The right to start goals does not include it. The owner hears the question and who answers before they confirm.
* **The local voice is a separate package and off at first.** espeak-ng turns the text into sound in the sandbox that the offline dictation already uses, with no network, home folder or files. The sound goes to the output that was in use when reading began, and never moves to another one.
* **Reading stops** with Escape, the lock, a lost output, the end of the session, or the end of the program. A window also stops when it is no longer the active one. After a lock the voice is off again.

## Alternatives

* **Let a question continue the run's own conversation.** Then an answer could be mistaken for a step of the run, and would use up its requests.
* **Answer from the repository as it is now.** It may have moved on. The answer has to be about what was checked.
* **Answer with fixed sentences and no model.** Those exist already as the status and the result card. They cannot answer a question nobody foresaw.
* **Piper, a neural voice.** It sounds much better. Its closure is far larger, and it needs a downloaded voice model. It can replace espeak-ng later behind the same program option.
* **A cloud voice or speech-dispatcher.** The first sends private text away. The second hands it to whatever speaker the desktop set up.

## Consequences

The run ledger is now version 18, so an older Formation cannot open it afterwards. Only the 40 newest questions of a run are kept, and they go when the run is removed. A long patch is cut to what fits, and the model is told which files were left out.

An [agent the owner added](111-other-agents-and-outside-control.md) works in a copy of the project, as it does for every request. It can therefore read more than the evidence. The instructions tell it not to, and Formation cannot prove that it did not.

`formation ask --aloud` is a plain command. It does not know when the screen locks, and Ctrl C ends it. The phone page and the MCP server do not take questions yet.

**Reversal trigger:** an answer that changes anything in a run, a question sent twice, a session that asks without its owner's permission, or a word spoken on an output the owner did not choose.

## Evidence

[`check_ask.py`](../../scripts/check_ask.py) uses synthetic clients. [`check_read_aloud.py`](../../scripts/check_read_aloud.py) records the voice on a virtual output and has the offline decoder read it back. No real model has answered a question yet, and nobody has listened through a physical speaker or glasses.
