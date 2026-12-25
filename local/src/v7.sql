-- Live runs own their turns. Snapshot sources still point at the original IDs.
CREATE TABLE live_routes (
    thread INTEGER NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK(position BETWEEN 0 AND 3),
    turn INTEGER NOT NULL UNIQUE REFERENCES turns(id) ON DELETE CASCADE,
    origin TEXT NOT NULL CHECK(origin IN ('ollama','codex','claude_code','gemini')),
    model TEXT NOT NULL,
    digest TEXT NOT NULL,
    problem TEXT,
    PRIMARY KEY(thread,position),
    UNIQUE(thread,origin)
) STRICT;
PRAGMA user_version=7;
