-- One personal installation, shared across projects. Never store account identifiers.
CREATE TABLE native_policy (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    revision INTEGER NOT NULL DEFAULT 0 CHECK(revision>=0),
    parallel INTEGER NOT NULL DEFAULT 2 CHECK(parallel BETWEEN 1 AND 3),
    reserve_pct INTEGER NOT NULL DEFAULT 0 CHECK(reserve_pct BETWEEN 0 AND 99),
    cursor INTEGER NOT NULL DEFAULT 0 CHECK(cursor>=0)
) STRICT;
INSERT INTO native_policy(singleton) VALUES(1);
CREATE TABLE native_limits (
    origin TEXT PRIMARY KEY CHECK(origin IN ('codex','claude_code','gemini')),
    daily INTEGER CHECK(daily BETWEEN 0 AND 1000000),
    blocked INTEGER NOT NULL DEFAULT 0 CHECK(blocked IN (0,1))
) STRICT;
INSERT INTO native_limits(origin) VALUES('codex'),('claude_code'),('gemini');
CREATE TABLE native_usage (
    origin TEXT NOT NULL REFERENCES native_limits(origin),
    day TEXT NOT NULL,
    starts INTEGER NOT NULL CHECK(starts>0),
    PRIMARY KEY(origin,day)
) STRICT;
-- NULL for historical or copied answers. Start means the prompt may have been sent.
ALTER TABLE live_routes ADD COLUMN dispatch TEXT CHECK(dispatch IN ('queued','started'));
PRAGMA user_version=14;
