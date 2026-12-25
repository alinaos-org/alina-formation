CREATE TABLE threads (
    id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL,
    model TEXT NOT NULL, digest TEXT NOT NULL, created INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE TABLE turns (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    thread INTEGER NOT NULL REFERENCES threads ON DELETE CASCADE,
    prompt TEXT NOT NULL, answer TEXT NOT NULL DEFAULT '',
    state TEXT NOT NULL CHECK(state IN ('streaming','complete','interrupted','length')),
    input_tokens INTEGER, output_tokens INTEGER, duration_ns INTEGER,
    created INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE INDEX turn_order ON turns(thread,id);
PRAGMA user_version=1;
