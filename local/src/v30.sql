-- Only the current, user-written project goals and settings. Existing projects
-- have no selected goal. Deleting a project removes its goal book.
CREATE TABLE project_goals (
    project INTEGER PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK(revision > 0),
    document TEXT NOT NULL CHECK(length(CAST(document AS BLOB)) BETWEEN 1 AND 49152),
    digest TEXT NOT NULL CHECK(length(digest)=64 AND digest NOT GLOB '*[^a-f0-9]*')
) STRICT;
PRAGMA user_version=30;
