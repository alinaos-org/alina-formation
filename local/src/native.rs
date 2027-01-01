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

/// Later than any plan's window. A reset further away is not believed, and a
/// clock that was set back does not make a client wait for years.
const FAR: i64 = 8 * 86_400;
/// How long to leave a client alone that did not say when its window resets.
const UNKNOWN: i64 = 3600;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

/// When to ask again after a limit that resets at this time.
fn again(reset: Option<i64>, now: i64) -> i64 {
    match reset {
        // A minute more, because the two clocks are never quite the same.
        Some(at) if at > now => at.saturating_add(60).min(now + FAR),
        // It is over by this clock and not by theirs.
        Some(_) => now + 900,
        None => now + UNKNOWN,
    }
}

/// Whether a pause that ends by itself has ended.
fn over(resumes: i64, now: i64) -> bool {
    resumes <= now || resumes > now + FAR + UNKNOWN
}

/// A time as its owner's clock shows it, with the day unless it is today.
pub(crate) fn clock(at: i64) -> String {
    Connection::open_in_memory()
        .and_then(|db| {
            db.query_row(
                "SELECT strftime(CASE WHEN date(?1,'unixepoch','localtime')=date('now','localtime')
                    THEN '%H:%M' ELSE '%H:%M on %Y-%m-%d' END,?1,'unixepoch','localtime')",
                [at],
                |r| r.get(0),
            )
        })
        .unwrap_or_else(|_| "the next reset".into())
}

fn full(origin: Origin, resumes: i64, reserve: u8) -> String {
    let name = match origin {
        Origin::ClaudeCode => "Claude",
        Origin::Codex => "Codex",
        _ => "Gemini",
    };
    let kept = match reserve {
        0 => String::new(),
        n => format!(" beyond your {n}% reserve"),
    };
    format!(
        "{name} has no room left in its plan now{kept}. It can be asked again after {}.",
        clock(resumes)
    )
}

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
    let mut resumes = [None; 3];
    let mut starts = [0; 3];
    let now = now();
    for (i, origin) in NATIVE.iter().enumerate() {
        (daily[i],blocked[i],resumes[i],starts[i])=db.query_row(
            "SELECT daily,blocked,resumes,coalesce(starts,0) FROM native_limits l LEFT JOIN native_usage u ON u.origin=l.origin AND u.day=?2
             WHERE l.origin=?1",params![origin.code(),day],
            |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
        // The plan has room again. `admit` writes that down.
        blocked[i] &= !resumes[i].is_some_and(|at| over(at, now));
        resumes[i] = resumes[i].filter(|_| blocked[i]);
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
        resumes,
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
            tx.execute(
                "UPDATE native_limits SET daily=?1,blocked=CASE WHEN ?2 THEN 0 ELSE blocked END,
                    resumes=CASE WHEN ?2 THEN NULL ELSE resumes END WHERE origin=?3",
                params![input.daily[i], clear[i], origin.code()],
            )?;
        }
        // These two say what is left before every request, so a new reserve is
        // measured afresh instead of waiting for the old one.
        tx.execute(
            "UPDATE native_limits SET blocked=0,resumes=NULL
             WHERE resumes IS NOT NULL AND origin<>'claude_code'",
            [],
        )?;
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
    if let Some(at) = policy.resumes[i] {
        return Err(full(origin, at, policy.settings.reserve_pct).into());
    }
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
        "UPDATE native_limits SET blocked=0,resumes=NULL WHERE origin=? AND resumes IS NOT NULL",
        [origin.code()],
    )?;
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

/// Leave a client alone until its owner has looked at billing.
pub fn block(origin: Origin) -> Result<()> {
    hold(&mut connection()?, origin, None)
}

/// Leave a client alone until its plan's window resets, and say so. This is
/// only for a limit of the plan itself, with no sign that more could be paid.
pub(crate) fn pause(origin: Origin, reset: Option<i64>) -> Result<String> {
    let at = again(reset, now());
    let mut db = connection()?;
    hold(&mut db, origin, Some(at))?;
    Ok(full(origin, at, read(&db)?.settings.reserve_pct))
}

fn hold(db: &mut Connection, origin: Origin, resumes: Option<i64>) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // A pause that waits for the owner is never turned into one that ends.
    tx.execute(
        "UPDATE native_limits SET blocked=1,resumes=?1 WHERE origin=?2
            AND (?1 IS NULL OR blocked=0 OR resumes IS NOT NULL)",
        params![resumes, origin.code()],
    )?;
    tx.execute("UPDATE native_policy SET revision=revision+1", [])?;
    tx.commit()?;
    Ok(())
}

/// The client itself says its plan has room, so waiting for it is over.
pub(crate) fn lift(origin: Origin) -> Result<()> {
    connection()?.execute(
        "UPDATE native_limits SET blocked=0,resumes=NULL WHERE origin=? AND resumes IS NOT NULL",
        [origin.code()],
    )?;
    Ok(())
}

/// Grok Build says itself, before every question, whether its plan has room.
/// When it has none, nothing was sent, and the report is read again later.
/// Reading it is free. `false` notes that there is room.
pub(crate) fn rest_grok(full: bool) -> Result<()> {
    connection()?.execute(
        "UPDATE native_policy SET grok=?",
        [full.then(|| now() + UNKNOWN)],
    )?;
    Ok(())
}

/// Until when Grok Build is left alone.
pub(crate) fn grok_rests() -> Result<Option<i64>> {
    grok(&connection()?)
}

fn grok(db: &Connection) -> Result<Option<i64>> {
    let until: Option<i64> = db.query_row("SELECT grok FROM native_policy", [], |r| r.get(0))?;
    let now = now();
    Ok(until.filter(|at| !over(*at, now)))
}

/// When each client that cannot be asked now may be asked again without its
/// owner: once its plan resets, or once the owner's own daily limit does.
fn waits(policy: &SubscriptionPolicy, now: i64) -> [Option<i64>; 3] {
    std::array::from_fn(|i| {
        if policy.blocked[i] {
            return policy.resumes[i];
        }
        let spent = policy.settings.daily[i].is_some_and(|n| n > 0 && policy.starts[i] >= n);
        // Days are counted in UTC.
        spent.then(|| (now.div_euclid(86_400) + 1) * 86_400)
    })
}

pub(crate) fn returning() -> Result<[Option<i64>; 3]> {
    Ok(waits(&read(&connection()?)?, now()))
}

/// The same for one client.
pub(crate) fn returns(origin: Origin) -> Option<i64> {
    let i = NATIVE.iter().position(|o| *o == origin)?;
    returning().ok()?[i]
}

/// Whether a wait until then still holds. Its owner may have ended it, or
/// raised the limit. Another computer's own limits are not known here.
pub(crate) fn closed(until: i64, elsewhere: bool) -> bool {
    let holds = || -> Result<bool> {
        Ok(returning()?.contains(&Some(until)) || grok_rests()? == Some(until))
    };
    !over(until, now()) && (elsewhere || holds().unwrap_or(true))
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

#[cfg(test)]
mod pause_tests {
    use super::*;
    use Origin::{ClaudeCode, Codex, Gemini};

    fn setup() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE live_routes(turn INTEGER PRIMARY KEY)")
            .unwrap();
        for sql in [
            include_str!("v14.sql"),
            include_str!("v17.sql"),
            include_str!("v34.sql"),
        ] {
            db.execute_batch(sql).unwrap();
        }
        db
    }

    #[test]
    fn a_reset_is_believed_only_within_reason() {
        let now = 1_800_000_000;
        assert_eq!(again(Some(now + 500), now), now + 560);
        // A reset that has passed here is not asked about over and over.
        assert_eq!(again(Some(now), now), now + 900);
        assert_eq!(again(None, now), now + UNKNOWN);
        assert_eq!(again(Some(i64::MAX), now), now + FAR);
        assert!(!over(now + FAR, now) && over(now, now));
        // The clock was set back after the time was written down.
        assert!(over(now + 400 * 86_400, now));
    }

    #[test]
    fn a_plan_limit_ends_by_itself_and_a_billing_pause_does_not() {
        let mut db = setup();
        let later = now() + 1000;
        hold(&mut db, ClaudeCode, Some(later)).unwrap();
        let policy = read(&db).unwrap();
        assert_eq!(policy.resumes, [None, Some(later), None]);
        let said = check(&policy, ClaudeCode, 1).unwrap_err().to_string();
        assert!(said.contains("asked again after") && said.len() <= 160);
        assert!(check(&policy, Codex, 1).is_ok());
        assert_eq!(waits(&policy, now())[1], Some(later));
        db.execute("UPDATE native_limits SET resumes=1 WHERE blocked=1", [])
            .unwrap();
        assert!(check(&read(&db).unwrap(), ClaudeCode, 1).is_ok());

        // A sign of paid use waits for the owner, whatever comes after it.
        hold(&mut db, ClaudeCode, None).unwrap();
        hold(&mut db, ClaudeCode, Some(later)).unwrap();
        let policy = read(&db).unwrap();
        assert!(policy.blocked[1] && policy.resumes[1].is_none());
        let said = check(&policy, ClaudeCode, 1).unwrap_err().to_string();
        assert!(said.contains("Verify billing"));
        assert_eq!(waits(&policy, now())[1], None);
    }

    #[test]
    fn groks_plan_is_looked_at_again_later() {
        let db = setup();
        assert_eq!(grok(&db).unwrap(), None);
        let later = now() + 1000;
        db.execute("UPDATE native_policy SET grok=?", [later])
            .unwrap();
        assert_eq!(grok(&db).unwrap(), Some(later));
        db.execute("UPDATE native_policy SET grok=1", []).unwrap();
        assert_eq!(grok(&db).unwrap(), None);
    }

    #[test]
    fn a_pause_from_before_this_version_still_waits_for_its_owner() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE live_routes(turn INTEGER PRIMARY KEY)")
            .unwrap();
        db.execute_batch(include_str!("v14.sql")).unwrap();
        db.execute("UPDATE native_limits SET blocked=1", [])
            .unwrap();
        db.execute_batch(include_str!("v34.sql")).unwrap();
        assert_eq!(read(&db).unwrap().blocked, [true; 3]);
        assert_eq!(read(&db).unwrap().resumes, [None; 3]);
    }

    #[test]
    fn the_owners_daily_limit_is_over_at_midnight_utc() {
        let db = setup();
        db.execute("UPDATE native_limits SET daily=2 WHERE origin='gemini'", [])
            .unwrap();
        db.execute("INSERT INTO native_usage SELECT 'gemini',date('now'),2", [])
            .unwrap();
        db.execute("UPDATE native_limits SET daily=0 WHERE origin='codex'", [])
            .unwrap();
        let policy = read(&db).unwrap();
        assert!(check(&policy, Gemini, 1).is_err() && check(&policy, Codex, 1).is_err());
        // A limit of zero is the owner's own pause.
        assert_eq!(
            waits(&policy, 86_400 * 3 + 5),
            [None, None, Some(86_400 * 4)]
        );
    }
}
