-- A non-null digest represents an explicitly pasted, unverified reply.
-- Never record a live route, allowance debit or metric for these snapshots.
ALTER TABLE role_runs ADD COLUMN manual_reply_hash TEXT
    CHECK(manual_reply_hash IS NULL OR
        (destinations=1 AND length(manual_reply_hash)=64 AND manual_reply_hash NOT GLOB '*[^0-9a-f]*'));
PRAGMA user_version=25;
