//! Personal subscription controls. Count attempted prompt submissions, never infer credits.
use crate::{Result, Store, protocol::*, store::Intent};
use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};

// The package pins immutable Linux helper paths at build time. Standalone
// Cargo builds keep the original command names. Client lookup is independent.
pub(crate) const TIMEOUT: &str = match option_env!("FORMATION_TIMEOUT") {
    Some(path) => path,
    None => "timeout",
};
/// The download carries its own copy, because Ubuntu lets only programs with a
/// security profile take a client off the network.
pub(crate) fn unshare() -> &'static str {
    option_env!("FORMATION_UNSHARE")
        .unwrap_or_else(|| crate::tools::tools().map_or("unshare", |t| t.unshare.as_str()))
}
pub(crate) const SETPRIV: &str = match option_env!("FORMATION_SETPRIV") {
    Some(path) => path,
    None => "setpriv",
};

fn connection() -> Result<Connection> {
    // Caller owns the worker lease. Adapter threads use short, serialized WAL transactions.
    let db = Connection::open_with_flags(
        Store::root()?.join("chats.sqlite3"),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")?;
    Ok(db)
}

pub(crate) fn read(db: &Connection) -> Result<SubscriptionPolicy> {
    let (revision, day, parallel, reserve_pct) = db.query_row(
        "SELECT revision,date('now'),parallel,reserve_pct FROM native_policy",
        [],
        |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let mut daily = [None; 3];
    let mut blocked = [false; 3];
    let mut starts = [0; 3];
    for (i, origin) in NATIVE.iter().enumerate() {
        (daily[i],blocked[i],starts[i])=db.query_row(
            "SELECT daily,blocked,coalesce(starts,0) FROM native_limits l LEFT JOIN native_usage u ON u.origin=l.origin AND u.day=?2
             WHERE l.origin=?1",params![origin.code(),day],
            |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    }
    Ok(SubscriptionPolicy {
        revision,
        day,
        settings: SubscriptionSettings {
            parallel,
            reserve_pct,
            daily,
        },
        starts,
        blocked,
    })
}

pub fn settings(
    db: &mut Connection,
    update: Option<(i64, SubscriptionSettings, [bool; 3])>,
) -> Result<Event> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some((revision, input, clear)) = update {
        if !(1..=3).contains(&input.parallel)
            || input.reserve_pct > 99
            || input.daily.iter().flatten().any(|n| *n > 1_000_000)
        {
            return Err(
                "Choose 1–3 parallel clients, 0–99% reserve and at most 1,000,000 daily requests."
                    .into(),
            );
        }
        if tx.execute("UPDATE native_policy SET revision=revision+1,parallel=?,reserve_pct=? WHERE revision=?",
            params![input.parallel,input.reserve_pct,revision])?!=1 {
            return Err("Subscription settings changed. Reopen them before saving.".into());
        }
        for (i, origin) in NATIVE.iter().enumerate() {
            tx.execute("UPDATE native_limits SET daily=?,blocked=CASE WHEN ? THEN 0 ELSE blocked END WHERE origin=?",
                params![input.daily[i],clear[i],origin.code()])?;
        }
    }
    let policy = read(&tx)?;
    tx.commit()?;
    Ok(Event::Subscriptions {
        policy,
        saved: update.is_some(),
    })
}

pub(crate) fn check(policy: &SubscriptionPolicy, origin: Origin, count: u32) -> Result<()> {
    let i = NATIVE
        .iter()
        .position(|o| *o == origin)
        .ok_or("Unknown subscription")?;
    if policy.blocked[i] {
        return Err("Provider paused after a usage warning. Verify billing before resuming in Subscriptions.".into());
    }
    if let Some(limit) = policy.settings.daily[i] {
        if limit == 0 {
            return Err("Provider paused in Subscriptions.".into());
        }
        if count > limit.saturating_sub(policy.starts[i]) {
            return Err("Formation daily request limit reached. Check Subscriptions.".into());
        }
    }
    if origin == Origin::ClaudeCode && policy.settings.reserve_pct > 0 {
        return Err("Claude cannot verify a percentage reserve before sending.".into());
    }
    Ok(())
}

pub fn capacity(origin: Origin, count: u32) -> Result<u8> {
    let policy = read(&connection()?)?;
    check(&policy, origin, count)?;
    Ok(policy.settings.reserve_pct)
}

/// How many more requests the owner's own daily limit allows this client. None
/// is no limit. An error says why the client may not be asked at all.
pub(crate) fn left(origin: Origin) -> Result<Option<u32>> {
    let policy = read(&connection()?)?;
    check(&policy, origin, 1)?;
    let i = NATIVE
        .iter()
        .position(|o| *o == origin)
        .ok_or("Unknown subscription")?;
    Ok(policy.settings.daily[i].map(|daily| daily.saturating_sub(policy.starts[i])))
}

// The counted transition must precede the write to the native client's stdin.
// There is no refund on error, cancellation or lost acknowledgement.
pub fn admit(origin: Origin, turn: Option<i64>) -> Result<()> {
    let mut db = connection()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let policy = read(&tx)?;
    check(&policy, origin, 1)?;
    if let Some(turn) = turn {
        start(&tx, turn, origin)?;
    }
    tx.execute(
        "INSERT INTO native_usage(origin,day,starts) VALUES(?,?,1)
        ON CONFLICT(origin,day) DO UPDATE SET starts=starts+1",
        params![origin.code(), policy.day],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn start(db: &Connection, turn: i64, origin: Origin) -> Result<()> {
    let changed=db.execute("UPDATE live_routes SET dispatch='started'
        WHERE turn=? AND origin=? AND dispatch='queued' AND turn IN (SELECT id FROM turns WHERE state='streaming')",
        params![turn,origin.code()])?;
    if changed == 0
        && db.execute(
            "UPDATE followups SET dispatch='started'
        WHERE turn=? AND root IN (SELECT turn FROM live_routes WHERE origin=?) AND dispatch='queued'
        AND turn IN (SELECT id FROM turns WHERE state='streaming')",
            params![turn, origin.code()],
        )? != 1
    {
        return Err("Attempt is no longer queued.".into());
    }
    Ok(())
}

pub fn block(origin: Origin) -> Result<()> {
    let mut db = connection()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute(
        "UPDATE native_limits SET blocked=1 WHERE origin=?",
        [origin.code()],
    )?;
    tx.execute("UPDATE native_policy SET revision=revision+1", [])?;
    tx.commit()?;
    Ok(())
}

pub fn stage(db: &Connection, thread: i64, intent: &Intent) -> Result<()> {
    db.execute(
        "INSERT INTO receipts(request_id,body_hash,thread) VALUES(?,?,?)",
        params![intent.key, intent.hash, thread],
    )?;
    db.execute("UPDATE live_routes SET dispatch='queued' WHERE thread=? AND turn IN (SELECT id FROM turns WHERE state='streaming')",[thread])?;
    Ok(())
}

pub fn queue_order(db: &Connection) -> Result<Vec<(Origin, u8)>> {
    let order = db
        .prepare("SELECT origin,queue_position FROM native_limits ORDER BY queue_position")?
        .query_map([], |r| Ok((r.get::<_, Origin>(0)?, r.get::<_, u8>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if order.len() != NATIVE.len()
        || order
            .iter()
            .enumerate()
            .any(|(i, (origin, position))| i != usize::from(*position) || !NATIVE.contains(origin))
    {
        return Err("Invalid subscription queue. No clients were started.".into());
    }
    Ok(order)
}

/// A persistent least-recently-first order avoids starving a provider
/// when comparisons alternate between different subsets of the clients.
/// Only an actual choice of queue leader advances the order. No request
/// body, capacity check, usage reservation or dispatch happens here.
pub fn schedule(db: &Connection, selected: &[Origin]) -> Result<(usize, Vec<Origin>)> {
    if selected.is_empty() {
        return Ok((0, vec![]));
    }
    let tx = db.unchecked_transaction()?;
    let slots: u8 = tx.query_row("SELECT parallel FROM native_policy", [], |r| r.get(0))?;
    let order = queue_order(&tx)?;
    let chosen: Vec<_> = order
        .iter()
        .map(|(origin, _)| *origin)
        .filter(|o| selected.contains(o))
        .collect();
    if chosen.len() != selected.len() {
        return Err("Invalid or duplicate subscription client.".into());
    }
    if chosen.len() > 1 {
        let first = order
            .iter()
            .find(|(o, _)| *o == chosen[0])
            .ok_or("Missing first subscription")?
            .1;
        tx.execute(
            "UPDATE native_limits SET queue_position=CASE
                WHEN queue_position=?1 THEN 2
                WHEN queue_position>?1 THEN queue_position-1
                ELSE queue_position END",
            [first],
        )?;
    }
    tx.commit()?;
    Ok((slots as usize, chosen))
}

#[cfg(test)]
mod queue_tests {
    use super::*;
    use Origin::{ClaudeCode, Codex, Gemini};

    fn setup(cursor: i64) -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE live_routes(turn INTEGER PRIMARY KEY)")
            .unwrap();
        db.execute_batch(include_str!("v14.sql")).unwrap();
        db.execute("UPDATE native_policy SET cursor=?", [cursor])
            .unwrap();
        db.execute_batch(include_str!("v17.sql")).unwrap();
        db
    }
    #[test]
    fn upgrade_keeps_order_and_a_singleton_does_not_move_it() {
        for c in 0..6 {
            let db = setup(c);
            assert_eq!(schedule(&db, &[Gemini]).unwrap(), (2, vec![Gemini]));
            for n in 0..9 {
                let mut expected = NATIVE;
                expected.rotate_left((c + n) as usize % 3);
                assert_eq!(schedule(&db, &NATIVE).unwrap().1, expected);
            }
        }
    }
    #[test]
    fn varying_subsets_and_reordering_cannot_starve_a_continuous_candidate() {
        let db = setup(0);
        let mut last = [0; 3];
        for i in 1..=36 {
            let set = if i % 2 == 1 {
                vec![Gemini, Codex]
            } else {
                vec![ClaudeCode, Codex]
            };
            let (_, order) = schedule(&db, &set).unwrap();
            for (k, o) in NATIVE.iter().enumerate() {
                if order[0] == *o {
                    last[k] = 0;
                } else if set.contains(o) {
                    last[k] += 1;
                }
                assert!(last[k] <= 2);
            }
        }
        assert!(schedule(&db, &[Codex, Codex]).is_err());
        assert!(schedule(&db, &[Origin::Ollama]).is_err());
        db.execute("UPDATE native_limits SET queue_position=0", [])
            .unwrap();
        assert!(schedule(&db, &NATIVE).is_err());
    }
}
