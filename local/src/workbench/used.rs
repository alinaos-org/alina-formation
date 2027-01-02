//! What development work asked for over time, from Formation's own records.
//! Requests made in a client's own window are not known here, and no
//! provider is asked. What a removed run or conversation used is added up
//! before it goes, so a clean-up does not make a month look cheaper.
use super::{cycle, now, queue};
use crate::{Result, bench::*, budget};
use rusqlite::{Connection, params};
use std::collections::BTreeMap;

const DAY: i64 = 86_400;
/// Sums of removed work are kept a little longer than can be shown.
const KEEP: i64 = (MAX_USED_DAYS as i64 + 35) * DAY;

/// One request, before its day is known.
struct Asked {
    at: i64,
    project: i64,
    by: String,
    input: Option<u64>,
    output: Option<u64>,
    micros: i64,
}

/// Requests a run made itself. A recorded script asked nobody.
fn run(db: &Connection, id: &str) -> Result<Vec<Asked>> {
    let run = cycle::load(db, id)?;
    if run.script.is_some() {
        return Ok(vec![]);
    }
    Ok((run.memo.exchanges.iter().filter(|e| e.reached()))
        .map(|e| asked(e, if e.at > 0 { e.at } else { run.updated }, run.project))
        .collect())
}

fn asked(e: &Exchange, at: i64, project: i64) -> Asked {
    Asked {
        at,
        project,
        by: e.by.clone(),
        input: e.input_tokens,
        output: e.output_tokens,
        micros: (e.cost.as_deref())
            .and_then(|c| budget::parse(c).ok())
            .unwrap_or(0),
    }
}

/// Each time an agent answered in a conversation.
fn talk(db: &Connection, id: &str) -> Result<Vec<Asked>> {
    let rows = db
        .prepare(
            "SELECT t.project,i.said,i.at FROM talk_items i JOIN talks t ON t.id=i.talk
             WHERE i.talk=? AND json_extract(i.said,'$.kind')='ended'",
        )?
        .query_map([id], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(project, said, at)| match serde_json::from_str(&said) {
            Ok(Said::Ended {
                by,
                input_tokens,
                output_tokens,
                ..
            }) => Some(Asked {
                at,
                project,
                by,
                input: input_tokens,
                output: output_tokens,
                micros: 0,
            }),
            _ => None,
        })
        .collect())
}

/// Questions about results. They are no part of a run's own requests, and one
/// about a simulated run still asked a model. `which` picks from `q` and `r`.
fn answers(db: &Connection, which: &str, args: impl rusqlite::Params) -> Result<Vec<Asked>> {
    let rows = db
        .prepare(&format!(
            "SELECT r.project,q.said FROM questions q JOIN runs r ON r.id=q.run WHERE {which}"
        ))?
        .query_map(args, |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(project, said)| {
            let said: Inquiry = serde_json::from_str(&said).ok()?;
            let e = said.exchange.filter(|e| e.reached())?;
            Some(asked(&e, said.at, project))
        })
        .collect())
}

/// Keep the use of a run's questions up to this one, which go now.
pub(super) fn answers_go(db: &Connection, run: &str, number: i64) -> Result<()> {
    let mut all = BTreeMap::new();
    let gone = answers(db, "q.run=?1 AND q.number<=?2", params![run, number])?;
    add(db, &mut all, gone)?;
    keep(db, all)
}

type Key = (String, i64, String);

fn add(db: &Connection, all: &mut BTreeMap<Key, Use>, asked: Vec<Asked>) -> Result<()> {
    let mut day = db.prepare_cached("SELECT date(?,'unixepoch','localtime')")?;
    for a in asked {
        let day: String = day.query_row([a.at], |r| r.get(0))?;
        let one = Use {
            day: day.clone(),
            project: a.project,
            name: String::new(),
            by: a.by.clone(),
            requests: 1,
            unreported: u64::from(a.input.is_none() && a.output.is_none()),
            input_tokens: a.input.unwrap_or(0),
            output_tokens: a.output.unwrap_or(0),
            micros: a.micros,
        };
        all.entry((day, a.project, a.by))
            .and_modify(|u| u.add(&one))
            .or_insert(one);
    }
    Ok(())
}

/// Add up what these runs used, in the transaction that removes them.
pub(super) fn runs_go(db: &Connection, ids: &[String]) -> Result<()> {
    let mut all = BTreeMap::new();
    for id in ids {
        add(db, &mut all, run(db, id)?)?;
        add(db, &mut all, answers(db, "q.run=?1", [id])?)?;
    }
    keep(db, all)
}

pub(super) fn talk_goes(db: &Connection, id: &str) -> Result<()> {
    let mut all = BTreeMap::new();
    add(db, &mut all, talk(db, id)?)?;
    keep(db, all)
}

fn keep(db: &Connection, all: BTreeMap<Key, Use>) -> Result<()> {
    for ((day, project, by), u) in all {
        db.execute(
            "INSERT INTO used(day,project,by,requests,unreported,input,output,micros)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(day,project,by) DO UPDATE SET requests=requests+excluded.requests,
                unreported=unreported+excluded.unreported,input=input+excluded.input,
                output=output+excluded.output,micros=micros+excluded.micros",
            params![
                day,
                project,
                by,
                u.requests as i64,
                u.unreported as i64,
                u.input_tokens as i64,
                u.output_tokens as i64,
                u.micros
            ],
        )?;
    }
    db.execute(
        "DELETE FROM used WHERE day<date(?,'unixepoch','localtime')",
        [now() - KEEP],
    )?;
    Ok(())
}

/// The last `days` days, today included, of one project or of all.
pub(super) fn rows(db: &Connection, project: Option<i64>, days: u32) -> Result<Vec<Use>> {
    if !(1..=MAX_USED_DAYS).contains(&days) {
        return Err(format!("Look back 1 to {MAX_USED_DAYS} days.").into());
    }
    let first: String = db.query_row(
        "SELECT date(?1,'unixepoch','localtime',?2)",
        params![now(), format!("-{} days", days - 1)],
        |r| r.get(0),
    )?;
    let mut all = BTreeMap::new();
    // A run or conversation that ended before the first day asked nothing
    // since. A day more covers any time zone.
    let since = now() - (i64::from(days) + 1) * DAY;
    let ids = |table: &str| -> Result<Vec<String>> {
        Ok(db
            .prepare(&format!(
                "SELECT id FROM {table} WHERE updated>=?1 AND (?2 IS NULL OR project=?2)"
            ))?
            .query_map(params![since, project], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    };
    for id in ids("runs")? {
        // One that cannot be read must not hide the others.
        add(db, &mut all, run(db, &id).unwrap_or_default())?;
    }
    for id in ids("talks")? {
        add(db, &mut all, talk(db, &id)?)?;
    }
    let recent = "q.at>=?1 AND (?2 IS NULL OR r.project=?2)";
    add(db, &mut all, answers(db, recent, params![since, project])?)?;
    let mut gone = db.prepare(
        "SELECT day,project,by,requests,unreported,input,output,micros FROM used
         WHERE day>=?1 AND (?2 IS NULL OR project=?2)",
    )?;
    let gone = gone
        .query_map(params![first, project], |r| {
            let count = |i| r.get::<_, i64>(i).map(|n| n as u64);
            Ok(Use {
                day: r.get(0)?,
                project: r.get(1)?,
                name: String::new(),
                by: r.get(2)?,
                requests: count(3)?,
                unreported: count(4)?,
                input_tokens: count(5)?,
                output_tokens: count(6)?,
                micros: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for u in gone {
        all.entry((u.day.clone(), u.project, u.by.clone()))
            .and_modify(|sum| sum.add(&u))
            .or_insert(u);
    }
    let mut names = BTreeMap::<i64, String>::new();
    let mut rows: Vec<Use> = (all.into_values().filter(|u| u.day >= first))
        .map(|mut u| {
            let name = names
                .entry(u.project)
                .or_insert_with(|| queue::named(u.project));
            u.name.clone_from(name);
            u
        })
        .collect();
    rows.sort_by(|a, b| {
        (&b.day, b.requests, &a.name, &a.by).cmp(&(&a.day, a.requests, &b.name, &b.by))
    });
    Ok(rows)
}

pub(super) fn used(db: &Connection, days: u32) -> Result<View> {
    Ok(View::Used {
        days,
        rows: rows(db, None, days)?,
    })
}

/// The sum in one sentence.
pub(super) fn say(days: u32, rows: &[Use]) -> String {
    let when = match days {
        1 => "Today".into(),
        n => format!("In the last {n} days"),
    };
    let Some((_, all)) = sum_use(rows, |_| ()).pop() else {
        return format!("{when}, development work asked no model.");
    };
    let most = sum_use(rows, |u| u.by.clone());
    let most = match &most[..] {
        [(by, _)] => format!(" All went to {by}."),
        [(by, u), ..] => format!(" {by} got the most, with {}.", u.requests),
        [] => String::new(),
    };
    let cost = match all.micros {
        0 => String::new(),
        n => format!(" API accounts settled {} USD.", budget::usd(n)),
    };
    let missing = match all.unreported {
        0 => String::new(),
        n => format!(
            " {} did not report tokens.",
            cycle::count(n as usize, "request", "requests")
        ),
    };
    format!(
        "{when}, development work made {} with {} tokens in and {} out.{most}{cost}{missing}",
        cycle::count(all.requests as usize, "request", "requests"),
        tokens(all.input_tokens),
        tokens(all.output_tokens),
    )
}
