-- The receipt survives deletion so a stale client cannot recreate a deleted chat.
CREATE TABLE receipts (
    request_id TEXT PRIMARY KEY NOT NULL,
    body_hash TEXT NOT NULL,
    thread INTEGER REFERENCES threads(id) ON DELETE SET NULL,
    created INTEGER NOT NULL DEFAULT (unixepoch())
);
-- The staged body and dispatch intent have the same lifetime as the turn.
CREATE TABLE local_outbox (
    turn INTEGER PRIMARY KEY REFERENCES turns(id) ON DELETE CASCADE,
    request_id TEXT NOT NULL REFERENCES receipts(request_id),
    payload BLOB NOT NULL,
    source_hash TEXT,
    first_line INTEGER,
    last_line INTEGER,
    phase TEXT NOT NULL DEFAULT 'queued' CHECK(phase IN ('queued','started','unsent','uncertain','complete','length'))
);
CREATE INDEX local_request ON local_outbox(request_id);
CREATE TRIGGER settle_local AFTER UPDATE OF state ON turns
WHEN OLD.state='streaming' AND NEW.state!='streaming'
BEGIN
    UPDATE local_outbox SET phase=CASE
        WHEN NEW.state IN ('complete','length') THEN NEW.state
        WHEN phase='queued' THEN 'unsent'
        ELSE 'uncertain' END WHERE turn=NEW.id;
END;
PRAGMA user_version=13;
