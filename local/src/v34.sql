-- When a pause ends by itself, in seconds since 1970. NULL on a paused client
-- means its owner has to look at billing first, as every pause did before.
ALTER TABLE native_limits ADD COLUMN resumes INTEGER CHECK(resumes>0);
-- The same for Grok Build, which reports its plan before every question and
-- has no row of its own there. NULL means nothing is known against asking.
ALTER TABLE native_policy ADD COLUMN grok INTEGER CHECK(grok>0);
PRAGMA user_version=34;
