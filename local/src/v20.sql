-- The current rating can inform predictions only for questions that came
-- after this edit. Keep no past values. Chat IDs increase even across removal.
ALTER TABLE turn_metrics ADD COLUMN rated_after_chat INTEGER CHECK(rated_after_chat>0);

-- Reuse the project_threads index. Keep projects separate even if two
-- conversations were started in the same second or the clock moved back.
CREATE VIEW rating_position AS
SELECT t.id AS turn,
       (SELECT max(h.id) FROM threads h WHERE h.project=src.project) AS latest
FROM turns t JOIN threads src ON src.id=t.thread;

-- Existing ratings are known now but their original times are unknown.
UPDATE turn_metrics SET rated_after_chat=(
    SELECT latest FROM rating_position p WHERE p.turn=turn_metrics.turn
) WHERE preference IS NOT NULL;

CREATE TRIGGER initial_rating AFTER INSERT ON turn_metrics
WHEN NEW.preference IS NOT NULL
BEGIN
    UPDATE turn_metrics SET rated_after_chat=(
        SELECT latest FROM rating_position WHERE turn=NEW.turn
    ) WHERE turn=NEW.turn;
END;

CREATE TRIGGER changed_rating AFTER UPDATE OF preference ON turn_metrics
WHEN OLD.preference IS NOT NEW.preference
BEGIN
    UPDATE turn_metrics SET rated_after_chat=CASE WHEN NEW.preference IS NOT NULL THEN (
        SELECT latest FROM rating_position WHERE turn=NEW.turn
    ) END WHERE turn=NEW.turn;
END;
PRAGMA user_version=20;
