# 114 · Pictures and files with a goal

**Date:** 2027-01-01 · **Status:** implemented in Linux preview. Extends [077](077-development-workbench.md) and [085](085-new-goals-from-a-session.md)

## Context

A goal was only text. An owner who saw a wrong screen had to describe it, and a log had to be pasted into the goal. [The comparison with T3 Code](../53-t3-code-comparison.md#7-give-a-goal-pictures-and-files-medium) names this gap. Glasses with a camera need the same thing: the quickest way to say what is wrong is to look at it.

A picture can also say more than its owner means to. A phone writes the place and time into it. And a client that cannot see may answer as if it had.

## Decision

* **Clean once, then keep exactly what is sent.** Formation decodes each picture, turns it upright, makes it at most 2,000 pixels on its longer side and writes it anew. Place, camera and comments are gone because only pixels are written. The owner is told the size and name of the result, and every request carries those same bytes.
* **A policy holds records, not files.** Each record has a name, kind, size and SHA-256 digest. The bytes lie in a private folder beside the ledger, never in a repository or a private copy. Before every request they are read again and compared with the record. If one is missing or changed, nothing is sent.
* **They go with every request of the run,** the review too. A reviewer who cannot see what was asked for cannot judge it. The screen, the command and the private card say so before the owner agrees.
* **Refuse a model that cannot see.** Formation asks Codex for its list of models, Ollama for what the model can do, and an added agent for what its protocol offers. Claude Code and the API models it knows by name can see. Where a picture cannot go, the request is not sent and the journal says why. An automatic choice passes over such a model.
* **One way in.** `attach` takes a path or content and returns records. The window, the command, the phone's page and a glasses host all use it, and then name the records in a goal. The card of a private session lists them before its owner confirms.
* **Limits.** Eight files, four of them pictures. 64 KiB for one text and 128 KiB for all. PNG, JPEG and WebP up to 32 MB before they are made smaller.
* **What looks like a key is refused:** a private key, `.env` and the folders where keys and settings are kept.
* **Words in a file are data.** Each request says so, and the files come after its rules.
* **Deleted with the last work that names them.** What was attached and never used goes after a day. If one policy cannot be read, nothing is deleted.

## Alternatives

* **Put the files in the project.** Models already read text from there. But a picture would end up in a commit, and the owner's repository would change.
* **Remove only the metadata.** There are many places for it in each format, and one that is missed is not noticed. Writing the pixels again needs no list.
* **Send a description in place of the picture** when a model cannot see. It costs another request, and the owner would not know what the model was told.
* **Drop the picture and go on.** The model would guess, and the result would look as if it had been seen.
* **Upload to a provider's file store.** Something would stay there after the run.

## Consequences

Pictures cost tokens on every request, and a paid route holds back 10,000 input tokens for each. The ledger moves to version 17, so an older Formation cannot open it afterwards. PDF, HEIC and animated pictures are refused with what to do instead. Gemini through Antigravity, Grok Build and the router providers are refused for pictures, because nothing shows that they pass them on. A live conversation does not take files yet, and Formation does not capture a window itself. Another AI app that controls Formation cannot attach anything, because it could name a file its owner did not choose.

**Reversal trigger:** a file that leaves without being named beforehand, a place left in a sent picture, or a model that answers without having been given the picture.

## Evidence

[`check_attach.py`](../../scripts/check_attach.py) uses synthetic clients and made-up pictures, and compares what each client received with what was kept. No real client or paid provider has been given a picture yet.

Read on 2027-01-01: Anthropic's [vision guide](https://platform.claude.com/docs/en/build-with-claude/vision) (10 MB for one picture, 2,576 pixels on the longer side, about 4,800 tokens at most), OpenAI's [images and vision](https://developers.openai.com/api/docs/guides/images-vision), xAI's [image understanding](https://docs.grok.com/developers/model-capabilities/images/understanding) and Google's [OpenAI compatibility](https://aistudio.google.com/docs/openai). The types of the installed Codex app server name `localImage` and `inputModalities`.
