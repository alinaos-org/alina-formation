-- Preserve the established read contract for citations and all comparisons.
-- Only the legacy writer addresses the three-lane table directly.
DROP VIEW all_comparisons;
ALTER TABLE comparison_sources RENAME TO comparison_triples;
CREATE VIEW comparison_sources AS
    SELECT thread,position,turn,source_chat,source_turn,origin,model,digest FROM comparison_triples
    UNION ALL
    SELECT thread,position,turn,source_chat,source_turn,origin,model,digest FROM role_copies;

-- A saved task is a local editable brief. File paths, answer excerpts,
-- pending external transfers and execution permissions have no field here.
CREATE TABLE dev_tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK(revision>=1),
    document TEXT NOT NULL CHECK(length(CAST(document AS BLOB)) BETWEEN 1 AND 32768),
    digest TEXT NOT NULL CHECK(length(digest)=64 AND digest NOT GLOB '*[^a-f0-9]*'),
    modified INTEGER NOT NULL DEFAULT(unixepoch())
) STRICT;
CREATE INDEX tasks_by_project ON dev_tasks(project,modified DESC,id DESC);

-- A lost save acknowledgement must not create a second task. Removing a task
-- clears the association but keeps the opaque request ID retired.
CREATE TABLE task_saves (
    request_id TEXT PRIMARY KEY CHECK(length(request_id)=32 AND request_id NOT GLOB '*[^a-f0-9]*'),
    task INTEGER REFERENCES dev_tasks(id) ON DELETE SET NULL,
    revision INTEGER NOT NULL CHECK(revision>=1),
    UNIQUE(task,revision)
) STRICT;

-- Store the local association separately from the outgoing packet. A run
-- remains a normal chat when the task is removed.
CREATE TABLE task_runs (
    thread INTEGER PRIMARY KEY REFERENCES role_runs(thread) ON DELETE CASCADE,
    task INTEGER NOT NULL REFERENCES dev_tasks(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK(revision>=1),
    FOREIGN KEY(task,revision) REFERENCES task_saves(task,revision)
) STRICT;
CREATE INDEX tasks_by_run ON task_runs(task,thread);
PRAGMA user_version=27;
