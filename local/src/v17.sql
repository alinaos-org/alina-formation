-- Fairness follows a client across changes to the selected subset. Seed the
-- least-recently-first order from the old full-set rotation, preserving caps,
-- starts, blocks and subscription policy revision.
ALTER TABLE native_limits ADD COLUMN queue_position INTEGER NOT NULL DEFAULT 0
    CHECK(queue_position BETWEEN 0 AND 2);
UPDATE native_limits
   SET queue_position=(CASE origin WHEN 'codex' THEN 0 WHEN 'claude_code' THEN 1 ELSE 2 END
                      +3-(SELECT cursor%3 FROM native_policy))%3;
PRAGMA user_version=17;
