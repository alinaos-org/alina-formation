-- Offline comparisons keep the selected order and the original question for
-- each answer. An original conversation can be deleted independently.
CREATE TABLE role_reviews (
    thread INTEGER PRIMARY KEY REFERENCES threads(id) ON DELETE CASCADE,
    width INTEGER NOT NULL CHECK(width BETWEEN 2 AND 4),
    different INTEGER NOT NULL CHECK(different IN (0,1)),
    review_hash TEXT NOT NULL CHECK(length(review_hash)=64)
) STRICT;
CREATE TABLE role_copies (
    thread INTEGER NOT NULL REFERENCES role_reviews(thread) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK(position BETWEEN 0 AND 3),
    turn INTEGER NOT NULL UNIQUE REFERENCES turns(id) ON DELETE CASCADE,
    source_chat INTEGER NOT NULL CHECK(source_chat>0 AND source_chat<thread),
    source_turn INTEGER NOT NULL CHECK(source_turn>0 AND source_turn<turn),
    origin TEXT NOT NULL CHECK(origin IN ('ollama','codex','claude_code','gemini','manual')),
    model TEXT NOT NULL,
    digest TEXT NOT NULL,
    packet_hash TEXT NOT NULL CHECK(length(packet_hash)=64),
    reply_hash TEXT NOT NULL CHECK(length(reply_hash)=64),
    PRIMARY KEY(thread,position),
    UNIQUE(thread,source_turn)
) STRICT;
CREATE INDEX role_copy_origins ON role_copies(source_chat,source_turn);
CREATE VIEW all_comparisons AS
    SELECT thread,position,turn,source_chat,source_turn,origin,model,digest FROM comparison_sources
    UNION ALL
    SELECT thread,position,turn,source_chat,source_turn,origin,model,digest FROM role_copies;
CREATE TRIGGER inherit_on_role_copy AFTER INSERT ON role_copies
BEGIN
    INSERT INTO source_spans(thread,sha256)
    SELECT DISTINCT NEW.thread,s.sha256 FROM source_spans s
      JOIN threads p ON p.id=s.thread JOIN threads d ON d.id=NEW.thread
    WHERE p.id=NEW.source_chat AND p.project=d.project AND NOT EXISTS
      (SELECT 1 FROM source_spans c WHERE c.thread=NEW.thread AND c.sha256=s.sha256);
END;
PRAGMA user_version=26;
