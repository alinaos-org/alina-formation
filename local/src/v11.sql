-- A null proposal survives an uncertain outcome. No automatic replay.
CREATE TABLE syntheses (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    thread INTEGER NOT NULL UNIQUE REFERENCES threads(id) ON DELETE CASCADE,
    reviewer INTEGER NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
    proposal TEXT,
    problem TEXT
) STRICT;
ALTER TABLE decisions ADD COLUMN reviewer INTEGER REFERENCES turns(id) ON DELETE CASCADE;
PRAGMA user_version=11;
