-- Keep the randomized orders and verified reports local, including across approval.
ALTER TABLE syntheses ADD COLUMN blind TEXT;
ALTER TABLE decisions ADD COLUMN blind TEXT;
PRAGMA user_version=12;
