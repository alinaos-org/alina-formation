-- Copied answers retain their original IDs even if the source chat is deleted.
ALTER TABLE live_routes ADD COLUMN source_thread INTEGER;
ALTER TABLE live_routes ADD COLUMN source_turn INTEGER
    CHECK ((source_thread IS NULL) = (source_turn IS NULL));
PRAGMA user_version=8;
