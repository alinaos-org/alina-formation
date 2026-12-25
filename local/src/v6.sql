-- A saved review copies three completed turns. Positions are independent of
-- streaming lanes. Original IDs describe provenance and survive source deletion.
CREATE TABLE comparison_sources (
    thread INTEGER NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK(position BETWEEN 0 AND 2),
    turn INTEGER NOT NULL UNIQUE REFERENCES turns(id) ON DELETE CASCADE,
    source_chat INTEGER NOT NULL,
    source_turn INTEGER NOT NULL,
    origin TEXT NOT NULL CHECK(origin IN ('ollama','codex','claude_code','chatgpt','claude')),
    model TEXT NOT NULL,
    digest TEXT NOT NULL,
    PRIMARY KEY(thread,position),
    UNIQUE(thread,source_turn)
) STRICT;
PRAGMA user_version=6;
