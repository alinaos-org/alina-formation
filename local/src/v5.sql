-- Keep old Claude paste provenance intact. Only the native reader sets this bit.
ALTER TABLE threads ADD COLUMN claude_session INTEGER NOT NULL DEFAULT 0
    CHECK(claude_session=0 OR (claude_session=1 AND imported IS 'claude'));
PRAGMA user_version=5;
