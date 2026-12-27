//! A comparison is admitted as a unit, and no comparison can spend money. Its
//! only bounded charges are rollback-only previews. Direct API requests in
//! `meter.rs` hold their worst case in this same ledger, under these caps.
use crate::{
    Result,
    protocol::{Caps, Event, Usage},
};
use rusqlite::{Connection, Transaction, TransactionBehavior, params};

#[path = "quote.rs"]
pub mod quote;

const MICRO: i64 = 1_000_000;

pub(crate) fn parse(s: &str) -> Result<i64> {
    let bad = "Enter USD using digits and up to six decimal places";
    let s = s.trim();
    let (whole, fraction) = s.split_once('.').unwrap_or((s, "0"));
    if whole.is_empty()
        || fraction.is_empty()
        || fraction.len() > 6
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(bad.into());
    }
    let units = whole.parse::<i64>().map_err(|_| bad)?;
    let part = fraction.parse::<i64>()? * 10i64.pow(6 - fraction.len() as u32);
    units
        .checked_mul(MICRO)
        .and_then(|x| x.checked_add(part))
        .ok_or_else(|| bad.into())
}
pub(crate) fn usd(n: i64) -> String {
    let mut s = format!("{}.{:06}", n / MICRO, n % MICRO);
    while s.ends_with('0') && s.len() > s.find('.').unwrap() + 3 {
        s.pop();
    }
    s
}

struct Policy {
    revision: i64,
    day: String,
    comparison: i64,
    project: i64,
    profile: i64,
}
fn policy(tx: &Transaction, project: i64) -> Result<Policy> {
    tx.query_row("SELECT revision,date('now'),coalesce(l.comparison,0),coalesce(l.daily,0),p.daily
        FROM spending_policy p CROSS JOIN selection s LEFT JOIN project_limits l ON l.project=s.project
        WHERE s.project=?",[project],|r|Ok(Policy{revision:r.get(0)?,day:r.get(1)?,comparison:r.get(2)?,project:r.get(3)?,profile:r.get(4)?}))
        .map_err(|_|"Reload the active project and limits".into())
}

pub(crate) fn usage(
    tx: &Transaction,
    day: &str,
    project: Option<i64>,
    cap: i64,
) -> Result<(Usage, i64)> {
    let (spent,held):(i64,i64)=tx.query_row("SELECT coalesce(sum(actual),0),
        coalesce(sum(CASE WHEN state IN ('reserved','started','uncertain') THEN maximum ELSE 0 END),0)
        FROM reservations WHERE day=?1 AND (?2 IS NULL OR project=?2)",params![day,project],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let left = cap.saturating_sub(spent).saturating_sub(held).max(0);
    Ok((
        Usage {
            spent: usd(spent),
            held: usd(held),
            remaining: usd(left),
        },
        left,
    ))
}

pub fn limits(db: &mut Connection, project: i64, update: Option<(i64, Caps)>) -> Result<Event> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let saved = update.is_some();
    if let Some((revision, caps)) = update {
        if policy(&tx, project)?.revision != revision {
            return Err("Limits changed. Close and reopen Limits.".into());
        }
        tx.execute(
            "UPDATE spending_policy SET revision=revision+1,daily=?",
            [parse(&caps.profile)?],
        )?;
        tx.execute(
            "INSERT OR REPLACE INTO project_limits VALUES(?,?,?)",
            params![project, parse(&caps.project)?, parse(&caps.comparison)?],
        )?;
        tx.execute(
            "UPDATE reservations SET state='released' WHERE state='reserved'",
            [],
        )?;
    }
    let p = policy(&tx, project)?;
    let event = Event::Limits {
        revision: p.revision,
        saved,
        caps: Caps {
            profile: usd(p.profile),
            project: usd(p.project),
            comparison: usd(p.comparison),
        },
        profile: usage(&tx, &p.day, None, p.profile)?.0,
        project: usage(&tx, &p.day, Some(project), p.project)?.0,
    };
    tx.commit()?;
    Ok(event)
}

pub fn recover(tx: &Transaction) -> Result<()> {
    // Only after acquiring the worker lease. Losing a connection cannot
    // establish that a started request cost nothing.
    tx.execute(
        "UPDATE reservations SET state='released' WHERE state='reserved'",
        [],
    )?;
    tx.execute(
        "UPDATE reservations SET state='uncertain' WHERE state='started'",
        [],
    )?;
    Ok(())
}

#[derive(Clone, Copy)]
pub enum Cost {
    Local,
    Bounded(i64),
    Unknown,
}

fn reserve(
    tx: &Transaction,
    project: i64,
    revision: i64,
    costs: &[Cost],
) -> Result<(i64, Vec<i64>)> {
    let p = policy(tx, project)?;
    if revision != p.revision {
        return Err("Limits changed. Close and reopen Limits.".into());
    }
    let mut total = 0_i64;
    for c in costs {
        match *c {
            Cost::Local => (),
            Cost::Bounded(n) if n >= 0 => {
                total = total.checked_add(n).ok_or("Combined cost overflow")?
            }
            _ => return Err("No enforceable cost bound. Automatic dispatch blocked.".into()),
        }
    }
    if total > p.comparison {
        return Err("Over the combined comparison limit".into());
    }
    if total > usage(tx, &p.day, Some(project), p.project)?.1 {
        return Err("Over the project daily limit".into());
    }
    if total > usage(tx, &p.day, None, p.profile)?.1 {
        return Err("Over the profile daily limit".into());
    }
    let mut ids = vec![];
    for c in costs {
        if let Cost::Bounded(n) = c
            && *n > 0
        {
            tx.execute("INSERT INTO reservations(project,revision,day,maximum,state) VALUES(?,?,?,?,'reserved')",params![project,revision,p.day,n])?;
            ids.push(tx.last_insert_rowid());
        }
    }
    Ok((total, ids))
}

fn start(tx: &Transaction, id: i64) -> Result<()> {
    if tx.execute(
        "UPDATE reservations SET state='started' WHERE id=? AND state='reserved'
        AND day=date('now') AND revision=(SELECT revision FROM spending_policy)
        AND project=(SELECT project FROM selection)",
        [id],
    )? != 1
    {
        return Err("Reservation expired, revoked or already used".into());
    }
    Ok(())
}
fn settle(tx: &Transaction, id: i64, actual: i64) -> Result<()> {
    if tx.execute(
        "UPDATE reservations SET state='settled',actual=?1 WHERE id=?2
        AND (state IN ('started','uncertain') OR (state='settled' AND actual=?1))
        AND ?1 BETWEEN 0 AND maximum",
        params![actual, id],
    )? != 1
    {
        return Err("Unconfirmed or conflicting charge".into());
    }
    Ok(())
}

pub fn authorize_local(db: &mut Connection, project: i64, costs: &[Cost]) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let revision = policy(&tx, project)?.revision;
    reserve(&tx, project, revision, costs)?;
    if costs.iter().any(|c| !matches!(c, Cost::Local)) {
        return Err("Paid dispatch disabled".into());
    }
    tx.commit()?;
    Ok(())
}

pub fn preview(
    db: &mut Connection,
    project: i64,
    revision: i64,
    lanes: [String; 2],
) -> Result<Event> {
    let quote = |s: &str| -> Result<Cost> {
        if s.trim().is_empty() {
            Ok(Cost::Unknown)
        } else {
            Ok(Cost::Bounded(parse(s)?))
        }
    };
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (total, ids) = reserve(
        &tx,
        project,
        revision,
        &[quote(&lanes[0])?, quote(&lanes[1])?],
    )?;
    for id in ids {
        start(&tx, id)?;
        let max = tx.query_row("SELECT maximum FROM reservations WHERE id=?", [id], |r| {
            r.get(0)
        })?;
        settle(&tx, id, max)?;
    }
    tx.rollback()?;
    Ok(Event::Preview { total: usd(total) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Cost::*;

    fn setup(db: &mut Connection) -> Result<()> {
        db.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE projects(id INTEGER PRIMARY KEY); INSERT INTO projects VALUES(1);
            CREATE TABLE selection(project INTEGER); INSERT INTO selection VALUES(1);")?;
        db.execute_batch(include_str!("v4.sql"))?;
        limits(db, 1, Some((0, caps("1"))))?;
        Ok(())
    }

    fn caps(n: &str) -> Caps {
        Caps {
            profile: n.into(),
            project: n.into(),
            comparison: n.into(),
        }
    }

    #[test]
    fn money_is_exact_and_overflow_denies_both_lanes() -> Result<()> {
        for n in [0, 1, 100, 1_234_567, i64::MAX] {
            assert_eq!(parse(&usd(n))?, n)
        }
        for s in [
            "",
            "1.",
            "-1",
            "1e6",
            "0.0000001",
            "+0",
            "NaN",
            "9223372036854.775808",
        ] {
            assert!(parse(s).is_err())
        }
        let mut db = Connection::open_in_memory()?;
        setup(&mut db)?;
        assert!(authorize_local(&mut db, 1, &[Local, Unknown]).is_err());
        assert!(authorize_local(&mut db, 1, &[Bounded(1)]).is_err());
        let tx = db.transaction()?;
        for bad in [Bounded(i64::MAX), Bounded(1), Unknown, Bounded(-1)] {
            assert!(reserve(&tx, 1, 1, &[Bounded(MICRO), bad]).is_err());
        }
        let day = policy(&tx, 1)?.day;
        assert_eq!(usage(&tx, &day, None, MICRO)?.1, MICRO);
        Ok(())
    }

    #[test]
    fn restart_releases_only_unsent_and_settlement_is_idempotent() -> Result<()> {
        let mut db = Connection::open_in_memory()?;
        setup(&mut db)?;
        let tx = db.transaction()?;
        let (_, ids) = reserve(&tx, 1, 1, &[Bounded(600000), Bounded(400000)])?;
        start(&tx, ids[0])?;
        assert!(start(&tx, ids[0]).is_err());
        tx.commit()?;
        let tx = db.transaction()?;
        recover(&tx)?;
        assert!(start(&tx, ids[1]).is_err());
        assert!(settle(&tx, ids[1], 1).is_err());
        assert!(settle(&tx, ids[0], 600001).is_err());
        assert!(reserve(&tx, 1, 1, &[Bounded(400001)]).is_err());
        settle(&tx, ids[0], 300000)?;
        settle(&tx, ids[0], 300000)?;
        assert!(settle(&tx, ids[0], 0).is_err());
        assert_eq!(usage(&tx, &policy(&tx, 1)?.day, None, MICRO)?.1, 700000);
        Ok(())
    }

    #[test]
    fn revised_limits_revoke_unsent_and_preserve_original_period() -> Result<()> {
        let mut db = Connection::open_in_memory()?;
        setup(&mut db)?;
        let tx = db.transaction()?;
        let (_, ids) = reserve(&tx, 1, 1, &[Bounded(700000), Bounded(1)])?;
        start(&tx, ids[0])?;
        tx.commit()?;
        limits(&mut db, 1, Some((1, caps("0.5"))))?;
        let tx = db.transaction()?;
        assert!(start(&tx, ids[1]).is_err());
        assert!(reserve(&tx, 1, 1, &[Bounded(1)]).is_err());
        assert!(reserve(&tx, 1, 2, &[Bounded(1)]).is_err());
        tx.execute("UPDATE reservations SET day='2000-01-01'", [])?;
        settle(&tx, ids[0], 600000)?;
        assert_eq!(usage(&tx, "2000-01-01", None, MICRO)?.0.spent, "0.60");
        reserve(&tx, 1, 2, &[Bounded(500000)])?;
        Ok(())
    }

    #[test]
    fn competing_writers_cannot_double_reserve() -> Result<()> {
        let path = std::env::temp_dir().join(format!(
            "formation-budget-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let mut db = Connection::open(&path)?;
        setup(&mut db)?;
        let barrier = std::sync::Barrier::new(2);
        let run = || {
            let mut db = Connection::open(&path).unwrap();
            barrier.wait();
            let tx = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .unwrap();
            let admitted = reserve(&tx, 1, 1, &[Bounded(750000)]).is_ok();
            tx.commit().unwrap();
            admitted
        };
        let results = std::thread::scope(|s| {
            let a = s.spawn(run);
            let b = s.spawn(run);
            (a.join().unwrap(), b.join().unwrap())
        });
        drop(db);
        std::fs::remove_file(path)?;
        assert_ne!(results.0, results.1);
        Ok(())
    }

    #[test]
    fn admission_matches_integer_oracle_under_contention() -> Result<()> {
        let mut db = Connection::open_in_memory()?;
        setup(&mut db)?;
        for first in [0, 1, 333333, 500000, 999999, MICRO] {
            for second in [
                -1,
                0,
                1,
                500000,
                666667,
                MICRO - first,
                MICRO - first + 1,
                i64::MAX,
            ] {
                let tx = db.transaction()?;
                reserve(&tx, 1, 1, &[Bounded(first)])?;
                for cost in [Unknown, Bounded(-1)] {
                    assert!(reserve(&tx, 1, 1, &[Local, cost]).is_err());
                }
                let accepted = reserve(&tx, 1, 1, &[Bounded(second), Local]).is_ok();
                assert_eq!(accepted, (0..=MICRO - first).contains(&second));
                let left = usage(&tx, &policy(&tx, 1)?.day, None, MICRO)?.1;
                assert_eq!(left, MICRO - first - if accepted { second } else { 0 });
                tx.rollback()?;
            }
        }
        Ok(())
    }
}
