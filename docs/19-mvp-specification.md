# 19 · First usable release

**Device-independent controls · 2026-12-24.** The [local interaction layer](48-project-controls.md) can inspect and direct personal projects and goals without a desktop. The worker separates proposals from owner confirmation. The ordinary Linux desktop and the optional voice build use the same operations. The harness for private delivery has been tested with simulated devices. [Physical qualification](47-monitorless-computing.md#qualification-matrix), independent evidence review, live model dispatch and cloud control through glasses remain open.

**Development boundary · 2026-12-23.** The [review workspace](42-develop.md#review-several-replies-in-one-brief) lets a person bring independent replies to one reviewer without transcript sharing. [Ten engineering findings](41-engineering-review.md) replace the guided exercise as input to development. The first informed the [receipt and approval boundary](adr/061-supervised-roles.md). No current-practice timing, owner preference, next-day recall rate or human approval can be inferred from that review. The gates below remain criteria for a wider release. The [developer preview](42-develop.md) can proceed independently.

**Pilot qualification · December 23.** The packaged Linux [menu entry](../README.md#start-in-the-desktop) opens real saved projects. Its subscription action starts an empty comparison. The [pilot inspector](32-local-reviews.md#check-a-prepared-case-without-contacting-providers) separately checks input identity, a retained receipt and stored excerpts. The [engineering review](41-engineering-review.md) supplies development guidance. The optional human study has no matched result and its usefulness target remains unmeasured. Keep unsupported and unfunded routes explicitly unavailable.

**Phase 2 checkpoint · December 23.** Retain preview status. The [offline streaming fixture](adr/048-responses-fixtures.md), [confirmed choices](adr/046-confirmed-routes.md) and [archive checks](adr/051-archive-validation.md) extend evidence for the product test below. Neither [simulated improvements](30-history-evaluation.md) nor [two tiny local models](36-answer-keys.md) establish which subscriptions work best for the owner. See the [assessment by ticket](33-overnight-report.md#phase-2-assessment).

**Gate review · 2026-12-22.** [Paired local reviews](32-local-reviews.md) now exercise the shared-source scenario and [optional author notes](adr/044-decision-details.md) cover the additional decision fields below. A new file name is mandatory if an export exists. The [synthetic tariff trial](adr/042-synthetic-price-trial.md) rejects a stale price. The ten-case rehearsal uses synthetic clients. A person's next-day recovery, independent installation, physical accessibility checks, actual managed account restrictions and funded API qualification remain open. Keep Phase 2 in preview.

**Goal.** Use Formation to review its own architecture. Ask one question about selected documents, compare two independent answers, record a defensible decision and carry it into the next session. P1 delivers Single. P2 completes this release.

## Scope contract

| Required | Deliberately deferred |
|---|---|
| Packaged NixOS desktop and a headless diagnostic CLI sharing one engine | Background service, mobile, plugin host, automatic updates, public installers |
| Local projects, named threads, Markdown, code blocks, copy, edit-and-fork, search, deletion | Full IDE, terminal, auto-indexing a repository, semantic memory |
| Local Ollama, managed Codex subscription trial, optional OpenAI Responses API, deterministic fixtures | Additional subscription integrations, agents that act on files, additional hosted and custom adapters |
| Explicit plain-text and Markdown selections, shared snapshot, disclosures and exact request preview excluding secrets | Vision, PDF ingestion, background uploads and web search |
| Side-by-side streams, two lanes, independent stop, retry, follow-up, timing and usage | Arbitrary fan-out, model judge and automatic synthesis |
| Editable decision, selected excerpts, sources and dissent, Markdown and JSON export | Automatic Relay or workflow execution |

Local-only users may compare two installed models without a cloud account. Queue when memory is constrained and disclose serial timing. Absence of an eligible second route leaves Single usable. A paid route ships only after a capped, explicitly authorized smoke test. If funding is unavailable, mark that adapter unqualified. No paid request is implied by this document.

## Acceptance scenario

1. Launch from a packaged desktop entry outside a development shell on Hyprland. Create a personal project. With no service available, see setup instructions, a synthetic walkthrough and no download.
2. Connect a trusted local-only daemon. Select two public design documents, for example [architecture](08-system-architecture.md) and [storage](15-data-model.md). Ask “If the engine exits after sending a request, what can we safely retry? Cite the source.”
3. Run locally. Inspect the included spans and model digest. Next choose Compare with a second installed model, an eligible managed subscription or a separately enabled API route. Review recipients, estimated input, maximum output and gross exposure before sending. Refuse remote dispatch for a local-only project.
4. Both lanes receive the same logical question and selected sources. Mark a managed agent as adapted if it may add hidden context. Stop lane A during generation. B finishes independently. A keeps partial text, status and billing uncertainty. Explicit retry creates A2. A private follow-up to B never enters A2.
5. Save the conclusion, quote both responses, identify unresolved disagreement and link a source span. Export reviewed Markdown and JSON to a new chosen path. Confirm overwrite separately. Reopen originals and compare hashes. No secrets, hidden reasoning or unselected files appear.
6. Interrupt a new request after dispatch. Restart and inspect the partial run. No implicit paid retry. Resolve or retain disputed usage. Revoke a source. Verify it cannot travel in a later request.

## Decision export contract

Version, title, question, user-authored conclusion, rationale, alternatives, dissent, open questions, acceptance evidence, selected excerpts with source and attempt IDs, route display names, timing and usage provenance, snapshot digest, export timestamp and omitted-source flags. Use project-relative references or opaque IDs. Exclude absolute home paths and account identifiers by default. Local originals are separate from portable selected content. Warn that an exported copy is outside app deletion control.

## Exit gates

* Apply [F23 and N13](47-monitorless-computing.md#qualification-matrix) to the core actions above. Record which can run without the desktop and what still requires it, including identity and recovery. A desktop preview or headless test cannot establish completion on glasses. Keep the end goal open until the separate physical journeys pass.
* F01–F09 and [quality gates](06-nonfunctional-requirements.md) have recorded results. Pinned Linux launch, offline inference, managed subscription and API qualification are separate claims. Test an eligible subscription in an isolated text session. Block unsupported access and unapproved overages. Report any unqualified route explicitly. Test live concurrency with two eligible routes, even when a low-memory device must queue.
* One interruption test per dispatch boundary, one denied disclosure, one stale price, one revoked source and one overlapping reservation. All pass. No critical open security, corruption or double-charge findings.
* Complete ten non-sensitive project reviews. Proposed usefulness threshold is at least eight decisions with recoverable evidence the next day, no unauthorized transfers and a recorded comparison with current practice. Report negative results and revise scope if necessary.
* Use the first accepted decision to shape P3. A human reviews any resulting repository edits outside Formation until P5 qualifies the coding path.
