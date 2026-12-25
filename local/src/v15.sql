-- Replies belong to an exact live answer in this comparison, even for a copied lane.
CREATE TABLE followups (
    turn INTEGER PRIMARY KEY REFERENCES turns(id) ON DELETE CASCADE,
    root INTEGER NOT NULL REFERENCES live_routes(turn) ON DELETE CASCADE,
    request_id TEXT NOT NULL UNIQUE REFERENCES receipts(request_id),
    dispatch TEXT NOT NULL DEFAULT 'queued' CHECK(dispatch IN ('queued','started')),
    problem TEXT
) STRICT;
CREATE INDEX followup_history ON followups(root,turn);
PRAGMA user_version=15;
