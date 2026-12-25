-- Optional owner-authored fields. Save, erase and restore with this revision.
ALTER TABLE decisions ADD COLUMN decision_details TEXT;
PRAGMA user_version=21;
