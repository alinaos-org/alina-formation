# ADR 003 · Transactional local state and explicit uncertainty

**Proposed · 2026-12-16 · verify at B04–B05.**

Use one SQLite writer, local WAL on a patched build, immutable artifacts, ordered events and a transactional outbox. Store a receipt, state change and authorized dispatch intent together. An external effect cannot share that transaction. If the provider may have received it, retain liability and reconcile before another paid call.

File-only transcripts make atomic reservations and recovery harder. A server database or distributed workflow service imposes setup on the first local user. Reconsider PostgreSQL and Temporal or Restate when concurrent controllers, cross-machine timers or queue contention are demonstrated. Verify [crash and deletion cases](../15-data-model.md) before acceptance. Keep sensitive bytes out of structural audit records.
