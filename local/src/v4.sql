-- Amounts are integer millionths of USD. Policy changes invalidate unsent reservations.
CREATE TABLE spending_policy (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    revision INTEGER NOT NULL CHECK(revision>=0),
    daily INTEGER NOT NULL CHECK(daily>=0)
) STRICT;
INSERT INTO spending_policy VALUES(1,0,0);
CREATE TABLE project_limits (
    project INTEGER PRIMARY KEY REFERENCES projects ON DELETE CASCADE,
    daily INTEGER NOT NULL CHECK(daily>=0),
    comparison INTEGER NOT NULL CHECK(comparison>=0)
) STRICT;

-- Preserve financial obligations after project deletion. Project IDs never repeat.
CREATE TABLE reservations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    day TEXT NOT NULL,
    maximum INTEGER NOT NULL CHECK(maximum>0),
    state TEXT NOT NULL CHECK(state IN ('reserved','started','uncertain','released','settled')),
    actual INTEGER CHECK(actual BETWEEN 0 AND maximum),
    CHECK((state='settled')=(actual IS NOT NULL))
) STRICT;
CREATE INDEX usage_by_day ON reservations(day,project,state);
PRAGMA user_version=4;
