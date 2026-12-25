-- A role may ask the same question independently of several selected
-- subscriptions. Preserve the width so a lost lane cannot become a valid run.
ALTER TABLE role_runs ADD COLUMN destinations INTEGER NOT NULL DEFAULT 1
    CHECK(destinations BETWEEN 1 AND 3);
PRAGMA user_version=24;
