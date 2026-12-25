-- Path-free provenance survives removal of an ancestor. A null turn records
-- inherited context. Keep a single inherited row per file version and chat.
CREATE TABLE source_spans (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    thread INTEGER NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    turn INTEGER REFERENCES turns(id) ON DELETE CASCADE,
    slot INTEGER,
    sha256 TEXT NOT NULL CHECK(length(sha256)=64 AND sha256 NOT GLOB '*[^0-9a-f]*'),
    first_line INTEGER,
    last_line INTEGER,
    CHECK ((turn IS NULL AND slot IS NULL AND first_line IS NULL AND last_line IS NULL)
         OR (turn IS NOT NULL AND slot IS NOT NULL AND slot BETWEEN 0 AND 3
             AND first_line IS NOT NULL AND last_line IS NOT NULL
             AND first_line>0 AND last_line>=first_line)),
    UNIQUE(turn,slot)
) STRICT;
CREATE INDEX source_threads ON source_spans(thread, sha256);
CREATE INDEX source_versions ON source_spans(sha256, thread);
CREATE UNIQUE INDEX inherited_file ON source_spans(thread, sha256) WHERE turn IS NULL;
INSERT INTO source_spans(thread,turn,slot,sha256,first_line,last_line)
SELECT t.thread,o.turn,0,o.source_hash,o.first_line,o.last_line
FROM local_outbox o JOIN turns t ON t.id=o.turn WHERE o.source_hash IS NOT NULL;

-- Migrate existing, still-linked branches and review snapshots conservatively.
WITH RECURSIVE edges(parent,child) AS (
    SELECT parent,id FROM threads WHERE parent IS NOT NULL
    UNION SELECT source_chat,thread FROM comparison_sources
), ancestry(thread,sha256) AS (
    SELECT thread,sha256 FROM source_spans
    UNION
    SELECT e.child,a.sha256 FROM ancestry a JOIN edges e ON a.thread=e.parent
      JOIN threads p ON p.id=e.parent JOIN threads d ON d.id=e.child
      WHERE p.project=d.project
)
INSERT INTO source_spans(thread,sha256)
SELECT a.thread,a.sha256 FROM ancestry a
WHERE NOT EXISTS (SELECT 1 FROM source_spans s WHERE s.thread=a.thread AND s.sha256=a.sha256);

CREATE TRIGGER inherit_on_branch AFTER INSERT ON threads WHEN NEW.parent IS NOT NULL
BEGIN
    INSERT INTO source_spans(thread,sha256)
    SELECT DISTINCT NEW.id,s.sha256 FROM source_spans s JOIN threads p ON p.id=s.thread
    WHERE p.id=NEW.parent AND p.project=NEW.project;
END;
CREATE TRIGGER inherit_on_comparison AFTER INSERT ON comparison_sources
BEGIN
    INSERT INTO source_spans(thread,sha256)
    SELECT DISTINCT NEW.thread,s.sha256 FROM source_spans s
      JOIN threads p ON p.id=s.thread JOIN threads d ON d.id=NEW.thread
    WHERE p.id=NEW.source_chat AND p.project=d.project AND NOT EXISTS
      (SELECT 1 FROM source_spans c WHERE c.thread=NEW.thread AND c.sha256=s.sha256);
END;

-- Any removal of a tracked file invalidates unresolved previews, including
-- one with no conversation yet. The clock contains no source identifier.
CREATE TABLE source_clock(singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    revision INTEGER NOT NULL CHECK(revision>=0)) STRICT;
INSERT INTO source_clock VALUES (1,0);
CREATE TRIGGER expire_previews AFTER DELETE ON source_spans
BEGIN
    UPDATE source_clock SET revision=revision+1 WHERE singleton=1;
END;
PRAGMA user_version=18;
