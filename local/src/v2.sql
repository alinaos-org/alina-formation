CREATE TABLE projects (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE
);
INSERT INTO projects(name) VALUES('Personal');
CREATE TABLE selection (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    project INTEGER NOT NULL REFERENCES projects(id)
);
INSERT INTO selection VALUES(1,1);

-- Rebuild both tables in the migration transaction to enforce project membership
-- on old rows as well as new ones. Original thread and turn IDs remain stable.
ALTER TABLE turns RENAME TO old_turns;
ALTER TABLE threads RENAME TO old_threads;
CREATE TABLE threads (
    id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL,
    model TEXT NOT NULL, digest TEXT NOT NULL,
    created INTEGER NOT NULL DEFAULT (unixepoch()),
    project INTEGER NOT NULL DEFAULT 1 REFERENCES projects(id),
    parent INTEGER REFERENCES threads(id) ON DELETE SET NULL,
    second_model TEXT, second_digest TEXT,
    CHECK ((second_model IS NULL) = (second_digest IS NULL))
);
INSERT INTO threads(id,title,model,digest,created)
    SELECT id,title,model,digest,created FROM old_threads;
CREATE TABLE turns (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    thread INTEGER NOT NULL REFERENCES threads ON DELETE CASCADE,
    prompt TEXT NOT NULL, answer TEXT NOT NULL DEFAULT '',
    state TEXT NOT NULL CHECK(state IN ('streaming','complete','interrupted','length')),
    input_tokens INTEGER, output_tokens INTEGER, duration_ns INTEGER,
    created INTEGER NOT NULL DEFAULT (unixepoch()),
    lane INTEGER NOT NULL DEFAULT 0 CHECK(lane IN (0,1))
);
INSERT INTO turns(id,thread,prompt,answer,state,input_tokens,output_tokens,duration_ns,created)
    SELECT id,thread,prompt,answer,state,input_tokens,output_tokens,duration_ns,created FROM old_turns;
UPDATE sqlite_sequence AS current SET seq=max(seq, coalesce((SELECT seq FROM sqlite_sequence WHERE name='old_' || current.name),0)) WHERE name IN ('turns','threads');
DROP TABLE old_turns;
DROP TABLE old_threads;
CREATE INDEX turn_order ON turns(thread,id);
CREATE INDEX project_threads ON threads(project,id);
PRAGMA user_version=2;
