-- Edits to working notes never change an already approved decision.
CREATE TABLE deliberations (
    thread INTEGER PRIMARY KEY REFERENCES threads(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    notes TEXT NOT NULL
) STRICT;
ALTER TABLE decisions ADD COLUMN deliberation TEXT;
PRAGMA user_version=10;
