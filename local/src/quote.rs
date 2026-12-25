//! A synthetic, text-only price simulation. No live profile, credentials,
//! adapter, approval capability, real tariff or dispatch code is reachable.
use super::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, Read};

const LIMIT: u64 = 32 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trial {
    format: String,
    reviewed_at: u64,
    start_at: u64,
    caps: Caps,
    reviewed: Tariff,
    current: Tariff,
    bounds: [Bounds; 2],
    receipts: [Receipt; 2],
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Tariff {
    revision: u32,
    valid_from: u64,
    expires: u64,
    usd_per_million: [Price; 2],
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Price {
    lane: u8,
    input: String,
    cached: String,
    output: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bounds {
    input: u32,
    output: u32,
}

#[derive(Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
enum Receipt {
    Missing {},
    Metered {
        lane: u8,
        revision: u32,
        input: u32,
        cached: u32,
        output: u32,
        reasoning: u32,
    },
}

impl Price {
    // Cached input is a subset of input. Output already contains reasoning.
    // Use a wide intermediate and round up once per lane, never per category.
    fn amount(&self, input: u32, cached: u32, output: u32) -> Result<i64> {
        let full = i128::from(parse(&self.input)?);
        let discount = i128::from(parse(&self.cached)?);
        let generated = i128::from(parse(&self.output)?);
        if full == 0 || generated == 0 || discount > full || cached > input {
            return Err("Unbounded or inconsistent synthetic tariff".into());
        }
        let numerator = full * i128::from(input - cached)
            + discount * i128::from(cached)
            + generated * i128::from(output);
        let scale = i128::from(MICRO);
        i64::try_from((numerator + scale - 1) / scale).map_err(|_| "Synthetic cost overflow".into())
    }

    fn maximum(&self, index: u8, bound: &Bounds) -> Result<i64> {
        if self.lane != index || bound.input == 0 || bound.output == 0 {
            return Err("Missing synthetic lane or token bound".into());
        }
        self.amount(bound.input, 0, bound.output)
    }

    fn metered(&self, revision_id: u32, bound: &Bounds, receipt: &Receipt) -> Result<Option<i64>> {
        if let Receipt::Metered {
            lane,
            revision,
            input,
            cached,
            output,
            reasoning,
        } = *receipt
            && lane == self.lane
            && revision == revision_id
            && cached <= input
            && reasoning <= output
            && input <= bound.input
            && output <= bound.output
        {
            return self.amount(input, cached, output).map(Some);
        }
        Ok(None)
    }
}

fn simulate(trial: Trial) -> Result<Value> {
    let t = trial.reviewed;
    if trial.format != "formation.synthetic-price.v1"
        || t.revision == 0
        || t.valid_from > trial.reviewed_at
        || trial.reviewed_at > trial.start_at
        || trial.start_at >= t.expires
        || trial.current != t
    {
        return Err("Synthetic tariff changed, expired or unrecognized".into());
    }
    let prices = &t.usd_per_million;
    let maximum = [
        prices[0].maximum(0, &trial.bounds[0])?,
        prices[1].maximum(1, &trial.bounds[1])?,
    ];
    let mut db = Connection::open_in_memory()?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA temp_store=MEMORY;")?;
    crate::Store::migrate(&mut db)?;
    limits(&mut db, 1, Some((0, trial.caps)))?;
    let tx = db.transaction()?;
    let p = policy(&tx, 1)?;
    let (total, ids) = reserve(&tx, 1, p.revision, &maximum.map(Cost::Bounded))?;
    if ids.len() != 2 {
        return Err("Expected two synthetic reservations".into());
    }
    let mut lanes = vec![];
    for (i, id) in ids.into_iter().enumerate() {
        start(&tx, id)?;
        let actual = prices[i].metered(t.revision, &trial.bounds[i], &trial.receipts[i])?;
        if let Some(n) = actual {
            settle(&tx, id, n)?;
        }
        lanes.push(json!({
            "lane": i, "maximum": usd(maximum[i]), "settled": actual.map(usd),
            "state": if actual.is_some() { "settled" } else { "uncertain" },
        }));
    }
    recover(&tx)?;
    let report = json!({
        "format": "formation.synthetic-price-result.v1", "synthetic": true,
        "real_dispatch": false, "persisted": false, "revision": t.revision,
        "maximum_usd": usd(total), "lanes": lanes,
        "project": usage(&tx, &p.day, Some(1), p.project)?.0,
        "profile": usage(&tx, &p.day, None, p.profile)?.0,
    });
    tx.rollback()?;
    Ok(report)
}

pub fn run() -> Result<()> {
    let mut data = Vec::new();
    io::stdin().take(LIMIT + 1).read_to_end(&mut data)?;
    if data.len() as u64 > LIMIT {
        return Err("Synthetic example too large".into());
    }
    let trial = serde_json::from_slice(&data).map_err(|_| "Invalid synthetic price fixture")?;
    println!("{}", simulate(trial)?);
    Ok(())
}
