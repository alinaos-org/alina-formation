//! Finding an earlier run by what its owner remembers of it: words of its
//! goal or summary, a file it changed, its branch or its pull request.
use super::{cycle, project_name};
use crate::{Result, bench::*};
use rusqlite::Connection;

const MOST: usize = 50;
const LONGEST: usize = 200;

/// The words that must all be there.
fn words(text: &str) -> Result<Vec<String>> {
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() || text.len() > LONGEST || text.chars().any(hidden) {
        return Err(format!("Name what to look for in 1 to {LONGEST} plain characters.").into());
    }
    Ok(words)
}

/// The run's own places to look in, each with how it is called.
fn places(run: &cycle::Run, goals: String, summaries: String) -> Vec<(&'static str, String)> {
    let memo = &run.memo;
    let mut all = vec![("goal", goals), ("summary", summaries)];
    if let Some(kept) = &memo.kept {
        let files: Vec<_> = kept.files.iter().map(|f| f.path.as_str()).collect();
        all.push(("changed file", files.join("\n")));
    }
    if let Some(d) = &memo.delivered {
        all.push(("branch", d.branch.clone()));
    }
    if let Some(p) = &memo.pull {
        let pull = format!("#{} {} {}", p.number, p.branch, p.url);
        all.push(("pull request", pull));
    }
    all.push(("run", run.id.clone()));
    for (_, text) in &mut all {
        *text = text.to_lowercase();
    }
    all
}

/// Where the words were found, when every one was. Letters alone could be
/// part of any run's number, so that needs its start.
fn found(words: &[String], places: &[(&'static str, String)]) -> Option<String> {
    let mut named = Vec::<&str>::new();
    for word in words {
        let (name, _) = places.iter().find(|(name, text)| match *name {
            "run" => word.len() >= 4 && text.starts_with(word.as_str()),
            _ => text.contains(word.as_str()),
        })?;
        if !named.contains(name) {
            named.push(name);
        }
    }
    Some(format!("In its {}.", named.join(" and ")))
}

/// Every match, newest first, up to `most`, and how many more there are.
pub(super) fn look(
    db: &Connection,
    project: Option<i64>,
    text: &str,
    most: usize,
) -> Result<(Vec<Hit>, usize)> {
    let words = words(text)?;
    let ids = db
        .prepare(
            "SELECT id FROM runs WHERE whole IS NULL AND (?1 IS NULL OR project=?1)
             ORDER BY updated DESC,rowid DESC",
        )?
        .query_map([project], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut inside = db.prepare(
        "SELECT goal,coalesce(json_extract(memo,'$.summary'),'') FROM runs WHERE whole=?",
    )?;
    let (mut hits, mut more) = (vec![], 0);
    for id in ids {
        // One that cannot be read must not hide the others.
        let Ok(run) = cycle::load(db, &id) else {
            continue;
        };
        let (mut goals, mut summaries) = (run.goal.clone(), run.memo.summary.clone());
        for part in inside.query_map([&id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })? {
            let (goal, summary) = part?;
            goals = format!("{goals}\n{goal}");
            summaries = format!("{summaries}\n{summary}");
        }
        let Some(why) = found(&words, &places(&run, goals, summaries)) else {
            continue;
        };
        if hits.len() == most {
            more += 1;
            continue;
        }
        hits.push(Hit {
            why,
            ..cycle::hit(db, &id)?
        });
    }
    Ok((hits, more))
}

pub(super) fn find(db: &Connection, project: Option<i64>, text: &str) -> Result<View> {
    if let Some(project) = project {
        project_name(project)?;
    }
    let (hits, more) = look(db, project, text, MOST)?;
    Ok(View::Found {
        project,
        text: text.trim().into(),
        hits,
        more,
        days: None,
        removed: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_has_to_be_found_and_says_where() {
        let places = [
            ("goal", "refuse a negative amount".to_owned()),
            ("changed file", "src/pay.py\ntests/test_pay.py".into()),
            ("run", "ab12cd34".into()),
        ];
        let find = |text: &str| found(&words(text).unwrap(), &places);
        assert_eq!(find("Negative").unwrap(), "In its goal.");
        assert_eq!(
            find("amount PAY.py").unwrap(),
            "In its goal and changed file."
        );
        assert_eq!(find("ab12").unwrap(), "In its run.");
        assert!(find("12cd").is_none() && find("negative balance").is_none());
        assert!(words("  ").is_err() && words("a\u{202e}b").is_err());
        assert!(words(&"a".repeat(LONGEST + 1)).is_err());
    }
}
