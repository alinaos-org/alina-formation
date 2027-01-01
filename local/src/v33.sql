-- More providers. The list of names is part of the table, so it is rebuilt.
CREATE TABLE api_accounts_next (
    provider TEXT PRIMARY KEY CHECK(provider IN
        ('anthropic','openai','xai','google','orcarouter','abliteration','explabs')),
    revision INTEGER NOT NULL DEFAULT 0 CHECK(revision>=0),
    enabled INTEGER NOT NULL DEFAULT 0 CHECK(enabled IN (0,1)),
    key_file TEXT NOT NULL DEFAULT '',
    monthly INTEGER NOT NULL DEFAULT 0 CHECK(monthly>=0),
    blocked TEXT NOT NULL DEFAULT ''
) STRICT;
INSERT INTO api_accounts_next SELECT provider,revision,enabled,key_file,monthly,blocked FROM api_accounts;
DROP TABLE api_accounts;
ALTER TABLE api_accounts_next RENAME TO api_accounts;
INSERT INTO api_accounts(provider)
    VALUES('xai'),('google'),('orcarouter'),('abliteration'),('explabs');

-- Prices a router gave with its own list of models, in micro-dollars for a
-- million tokens, and the day they were read.
CREATE TABLE api_prices (
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    day TEXT NOT NULL,
    input INTEGER NOT NULL CHECK(input>0),
    write INTEGER NOT NULL CHECK(write>0),
    cached INTEGER NOT NULL CHECK(cached>=0),
    output INTEGER NOT NULL CHECK(output>0),
    PRIMARY KEY(provider,model)
) STRICT;
PRAGMA user_version=33;
