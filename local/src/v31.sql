-- A selection can change away and back with the same project ID. Invalidate
-- pending output even in that case. No session keys or device grants on disk.
CREATE TABLE control_scope (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    generation INTEGER NOT NULL CHECK(generation>=0)
) STRICT;
INSERT INTO control_scope VALUES(1,0);

CREATE TRIGGER control_selection AFTER UPDATE OF project ON selection
WHEN NEW.project != OLD.project BEGIN
    UPDATE control_scope SET generation=generation+1;
END;
CREATE TRIGGER control_rename AFTER UPDATE OF name ON projects
WHEN NEW.name COLLATE BINARY != OLD.name BEGIN
    UPDATE control_scope SET generation=generation+1;
END;

-- The last 32 local changes per project. A receipt is a reference only.
CREATE TABLE control_changes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    receipt TEXT NOT NULL UNIQUE CHECK(length(receipt)=32 AND receipt NOT GLOB '*[^a-f0-9]*'),
    project INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK(revision >= 0),
    operation TEXT NOT NULL CHECK(operation IN
      ('create','open','rename','add','choose','pause','outcome','verify','feedback')),
    surface TEXT NOT NULL CHECK(surface IN ('desktop','voice','ai_glasses','ar_glasses')),
    recorded INTEGER NOT NULL DEFAULT(unixepoch()) CHECK(recorded>=0)
) STRICT;
CREATE INDEX project_changes ON control_changes(project,id);
PRAGMA user_version=31;
