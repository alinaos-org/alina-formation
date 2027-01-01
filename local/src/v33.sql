-- When a pause ends by itself, in seconds since 1970. NULL on a paused client
-- means its owner has to look at billing first, as every pause did before.
ALTER TABLE native_limits ADD COLUMN resumes INTEGER CHECK(resumes>0);
PRAGMA user_version=33;
