# ADR 054 · Bound the visible conversation and decision lists

**2026-12-23 · Native Linux preview · B11, N03**

## Decision

Render at most 32 entries from the current conversation, search or decision list. Keep the worker's complete ordered results. Use the same page calculation for all three lists. Count only saved decision records in the index. Switching projects or changing a search resets the conversation page. Clamp each page after deletions. Restore the current page when returning to the same list and put keyboard focus on the first row after a page change.

## Evidence

The [400-cycle trial](../benchmarks/2026-12-23/all-rows.json) opened Performance and returned to 2,500 conversations. Anonymous proportional memory rose 12,052 KiB between cycles 30 and 400. Thread and descriptor counts were stable. Two rounds of stationary key events had little effect. Opening the same list by mouse reproduced the growth. A diagnostic heap profile showed growing allocations associated with the layout engine assigning child lists. These observations identify a source of pressure. They do not prove an unbounded leak in the framework.

The first [paged implementation](../../desktop/gpui/src/library.rs) reduced the increase to 68 KiB under the same workload. See the [final repeat](../35-desktop-evaluation.md#final-package). The [accessibility test](../../scripts/check_library_ui.py) checks all record IDs on the selected pages, keyboard focus, pointer navigation, the oldest result, body search and the decision index on a narrow screen. The worker and saved data format are unchanged.

## Alternatives and consequences

Rendering a single long column costs increasing work on every redraw. A fixed-height virtual list would need different handling for wrapped model names, answer excerpts and changing zoom. Server-side paging would complicate the current conversation and decision index protocol. The fixed page keeps those boundaries stable. It adds an action for browsing long histories and still transfers full thread metadata. Reconsider if measured search, transfer or metadata costs dominate, or if operator testing favors continuous scrolling.
