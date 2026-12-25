# ADR 042 · Offline verification of a two-lane price review

**2026-12-22 · Accepted for offline tests only · B09, B11**

## Decision

Give the packaged worker a separate `--simulate-quote` command. Accept one small, versioned, fictitious two-lane example on standard input. It opens an in-memory database, applies the real schema migrations, uses the existing reservation functions, reports the result and rolls back. It has no live profile, network client, credential field or route from the GPUI send action. Passing the test grants no authority to dispatch. All API dispatch remains disabled.

From the repository root after `nix build .`, try the [input fixture](../fixtures/synthetic-price-v1.json).

```sh
result/bin/formation-local --simulate-quote < docs/fixtures/synthetic-price-v1.json
python3 -B scripts/check_quotes.py
```

## Contract

* Input has a maximum size of 32 KiB. Use two fixed, positional lanes 0 and 1. The prices are invented USD strings per million tokens with up to six decimal places. Synthetic review and start times use the same arbitrary integer clock. Dates and revision identifiers in this example have no meaning outside it.
* Require a positive revision and an identical tariff at review and start, including literal strings, lane numbers and the validity interval. The review must be at or after the start of validity. The simulated start must be at or after review and strictly before expiry. A real provider could change terms between starts. Real dispatch would need another check at each actual start.
* Use positive input and output bounds per lane. Reserve the maximum with all input billed at full rate. Cached input is a subset of input with a price no higher than the full rate. Reasoning is a subset of output. The simulation permits only these charges. Ignore no unknown field, tool surcharge or extra price class. Compute in wide integers and round **up once per lane** to one millionth of a dollar. Check arithmetic and the combined comparison, project and profile limits before starting either simulated lane.
* For a syntactically valid receipt, check lane, revision, subsets and token bounds. Hold the full maximum when the receipt is missing or contradicts those bounds. An unsupported document or receipt shape fails validation before the trial starts. Empty and malformed data cannot become a free price.
* The [example](../fixtures/synthetic-price-v1.json) has a combined maximum of $0.027136. Lane 0 settles at $0.004560. Lane 1 retains $0.011776 because no receipt was supplied. Every amount is synthetic. No data survives this command.

## Alternatives, evidence and reversal

The existing manual estimate exercises budget caps but has no tariff or usage units. A new provider SDK or authenticated experiment would add credentials and billing exposure. Keeping this test separate also avoids an editable quote being mistaken for a spending authorization. [The independent test](../../scripts/check_quotes.py) checks 64 seeded Decimal comparisons, cap boundaries, invalid quantities, stale and changed prices, missing receipts, overflows, field handling and an untouched temporary home. [Budget tests](../../scripts/check_budget.py) separately exercise persisted recovery.

This closes an offline price test only. It establishes no vendor schema, price, service tier, maximum usage guarantee, account eligibility or real settlement. Supersede the fixture for provider qualification only after obtaining a versioned contract, binding a scoped approval to the actual request and tariff, verifying the enforceable bound and recovery, and receiving explicit funded authorization for a separate test. Retain these deterministic regression cases.
