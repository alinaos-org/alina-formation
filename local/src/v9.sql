-- Each live comparison family survives parent deletion. Copied turn IDs
-- represent the same attempt, even when other providers have since retried.
ALTER TABLE live_routes ADD COLUMN series INTEGER;
ALTER TABLE live_routes ADD COLUMN attempt INTEGER NOT NULL DEFAULT 1 CHECK(attempt>0);

-- The early one-off retry predates explicit source IDs. Recover only copies
-- created before their child chat, with identical parent data and timings.
UPDATE live_routes AS child
SET source_thread=coalesce(parent.source_thread,parent.thread),
    source_turn=coalesce(parent.source_turn,parent.turn)
FROM threads c
JOIN threads p ON p.id=c.parent AND p.project=c.project
JOIN live_routes parent ON parent.thread=p.id
JOIN turns original ON original.id=parent.turn AND original.thread=p.id
JOIN turns saved ON saved.thread=c.id
WHERE child.thread=c.id AND child.turn=saved.id AND child.source_turn IS NULL
  AND child.position=parent.position AND child.origin=parent.origin
  AND child.model=parent.model AND child.digest=parent.digest
  AND saved.created<c.created AND saved.created=original.created
  AND saved.prompt=original.prompt AND saved.answer=original.answer
  AND saved.state='complete' AND original.state='complete'
  AND saved.duration_ns=original.duration_ns
  AND saved.input_tokens IS original.input_tokens
  AND saved.output_tokens IS original.output_tokens;

WITH RECURSIVE family(id,root) AS (
    SELECT t.id,t.id FROM threads t
    WHERE EXISTS(SELECT 1 FROM live_routes WHERE thread=t.id)
      AND NOT EXISTS(SELECT 1 FROM live_routes WHERE thread=t.parent)
    UNION ALL
    SELECT t.id,f.root FROM threads t JOIN family f ON t.parent=f.id
    WHERE EXISTS(SELECT 1 FROM live_routes WHERE thread=t.id)
)
UPDATE live_routes SET series=(SELECT root FROM family WHERE id=thread);

CREATE INDEX live_series ON live_routes(series,origin,attempt);
WITH ranked AS MATERIALIZED (
    SELECT turn,dense_rank() OVER (
        PARTITION BY series,origin ORDER BY coalesce(source_turn,turn)
    ) AS n FROM live_routes
)
UPDATE live_routes SET attempt=(SELECT n FROM ranked WHERE ranked.turn=live_routes.turn);
PRAGMA user_version=9;
