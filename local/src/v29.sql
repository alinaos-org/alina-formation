-- Only the selected text lives in the outgoing packet. Keep ordered
-- attribution and attachment withdrawal even if a source is later removed.
CREATE TABLE role_passages (
    thread INTEGER NOT NULL REFERENCES role_runs(thread) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK(position BETWEEN 0 AND 3),
    source_chat INTEGER NOT NULL CHECK(source_chat>0 AND source_chat<thread),
    source_turn INTEGER NOT NULL CHECK(source_turn>0),
    source_hash TEXT NOT NULL CHECK(length(source_hash)=64 AND source_hash NOT GLOB '*[^a-f0-9]*'),
    link_hash TEXT NOT NULL CHECK(length(link_hash)=64 AND link_hash NOT GLOB '*[^a-f0-9]*'),
    PRIMARY KEY(thread,position),
    UNIQUE(thread,source_turn)
) STRICT;
CREATE INDEX role_passage_origins ON role_passages(source_chat,source_turn);
PRAGMA user_version=29;
