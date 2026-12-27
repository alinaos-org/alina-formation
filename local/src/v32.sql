-- Direct API accounts. Off, without a key and with a zero ceiling until the
-- owner sets all three. Only the key's location is kept, never the key.
CREATE TABLE api_accounts (
    provider TEXT PRIMARY KEY CHECK(provider IN ('anthropic','openai')),
    revision INTEGER NOT NULL DEFAULT 0 CHECK(revision>=0),
    enabled INTEGER NOT NULL DEFAULT 0 CHECK(enabled IN (0,1)),
    key_file TEXT NOT NULL DEFAULT '',
    monthly INTEGER NOT NULL DEFAULT 0 CHECK(monthly>=0),
    blocked TEXT NOT NULL DEFAULT ''
) STRICT;
INSERT INTO api_accounts(provider) VALUES('anthropic'),('openai');

-- What each metered request was for. The amount is its reservation, so one
-- ledger holds every obligation. Rows outlive the project and the run.
CREATE TABLE api_charges (
    reservation INTEGER PRIMARY KEY REFERENCES reservations,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    month TEXT NOT NULL,
    input INTEGER CHECK(input>=0),
    cached INTEGER CHECK(cached>=0),
    output INTEGER CHECK(output>=0)
) STRICT;
CREATE INDEX api_charges_by_month ON api_charges(provider,month);
PRAGMA user_version=32;
