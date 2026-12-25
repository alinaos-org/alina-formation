-- A serialized lane receives a slot only after the previous client has
-- returned. NULL means no local slot was recorded, not zero queue delay.
ALTER TABLE turn_metrics ADD COLUMN serial INTEGER NOT NULL DEFAULT 0 CHECK(serial IN (0,1));
ALTER TABLE turn_metrics ADD COLUMN wait_ms INTEGER CHECK(wait_ms IS NULL OR (serial=1 AND wait_ms>=0));

-- Separate a single-lane follow-up to a local pair from an ordinary single
-- chat. Use the receipt, not prompt text or adjacent turn IDs, as evidence.
CREATE VIEW project_scores AS
SELECT i.*, coalesce(m.serial,0) AS serial, m.wait_ms
FROM score_inputs i
LEFT JOIN turn_metrics m ON m.turn=i.turn
WHERE NOT EXISTS (
    SELECT 1 FROM local_outbox a JOIN threads h ON h.id=i.chat
    WHERE a.turn=i.turn AND h.second_model IS NOT NULL AND h.imported IS NULL
      AND NOT EXISTS (
          SELECT 1 FROM local_outbox b JOIN turns t ON b.turn=t.id
          WHERE b.request_id=a.request_id AND t.thread=h.id AND b.turn!=a.turn
      )
);
PRAGMA user_version=19;
