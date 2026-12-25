-- An immutable revision contains only portable role definitions. Project
-- identity and ancestry stay local. Removing a team leaves its runs readable.
CREATE TABLE teams (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    family TEXT NOT NULL CHECK(length(family)=32),
    version INTEGER NOT NULL CHECK(version>=1),
    name TEXT NOT NULL CHECK(length(name) BETWEEN 1 AND 60),
    definition TEXT NOT NULL CHECK(length(definition) BETWEEN 1 AND 32768),
    UNIQUE(project,family,version)
) STRICT;
CREATE INDEX teams_by_project ON teams(project,id);
-- A run owns a normal thread, one staged turn, and a v2 receipt. The prompt
-- is the exact packet. Never persist the local path or duplicate source text.
CREATE TABLE role_runs (
    thread INTEGER PRIMARY KEY REFERENCES threads(id) ON DELETE CASCADE,
    team_revision INTEGER REFERENCES teams(id) ON DELETE SET NULL,
    input_turn INTEGER REFERENCES turns(id) ON DELETE SET NULL,
    packet_hash TEXT NOT NULL CHECK(length(packet_hash)=64 AND packet_hash NOT GLOB '*[^0-9a-f]*')
) STRICT;
CREATE INDEX role_revisions ON role_runs(team_revision);
CREATE INDEX role_inputs ON role_runs(input_turn);
PRAGMA user_version=23;
