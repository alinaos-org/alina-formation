-- One bounded annotation for the chosen original only. No snapshots of
-- rejected alternatives, billing terms, prompts, reasons or feedback.
CREATE TABLE route_notes (
    turn INTEGER PRIMARY KEY REFERENCES turn_metrics(turn) ON DELETE CASCADE,
    note TEXT NOT NULL CHECK(length(note) BETWEEN 1 AND 256)
) STRICT;
PRAGMA user_version=22;
