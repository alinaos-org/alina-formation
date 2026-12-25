-- One living decision per conversation, scoped through the parent thread.
CREATE TABLE decisions (
    thread INTEGER PRIMARY KEY REFERENCES threads(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL UNIQUE,
    title TEXT NOT NULL,
    conclusion TEXT NOT NULL,
    dissent TEXT NOT NULL
);
CREATE TABLE evidence (
    thread INTEGER NOT NULL REFERENCES decisions(thread) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    turn INTEGER NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
    start_byte INTEGER NOT NULL CHECK(start_byte >= 0),
    end_byte INTEGER NOT NULL CHECK(end_byte > start_byte),
    PRIMARY KEY(thread,position),
    UNIQUE(thread,turn)
);
-- Monotonic across deletion and recreation, so a stale editor cannot overwrite a new decision.
CREATE TABLE decision_clock (revision INTEGER NOT NULL);
INSERT INTO decision_clock VALUES (0);
ALTER TABLE threads ADD COLUMN imported TEXT CHECK(imported IN ('chatgpt','claude','codex'));
PRAGMA user_version=3;
