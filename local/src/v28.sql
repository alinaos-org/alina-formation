-- The message preserves the selected passages. Keep the source identity and
-- monotonic revision local, including after an edit or an independent removal.
CREATE TABLE role_decisions (
    thread INTEGER PRIMARY KEY REFERENCES role_runs(thread) ON DELETE CASCADE,
    source_chat INTEGER NOT NULL CHECK(source_chat>0 AND source_chat<thread),
    revision INTEGER NOT NULL CHECK(revision>0),
    link_hash TEXT NOT NULL CHECK(length(link_hash)=64 AND link_hash NOT GLOB '*[^a-f0-9]*')
) STRICT;
CREATE INDEX role_decision_origins ON role_decisions(source_chat,revision);
PRAGMA user_version=28;
