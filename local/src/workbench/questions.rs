//! Questions about a result, answered from what Formation recorded of it.
//!
//! An owner without a screen cannot read a patch. They can ask why a file
//! changed or what was not tested. The model named gets the run's recorded
//! evidence and the question, and nothing of a run depends on its answer: no
//! state, no attempt and none of the run's own requests. The answer is kept
//! beside the run with the name of whoever gave it. A question whose worker
//! was lost is never sent again by itself.
use super::{
    agents,
    choose::{self, Chooser},
    consult,
    cycle::{self, Run},
    now, project_name, queue, remote, runner, space, spoken,
};
use crate::{Result, bench::*};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::{
    fs::{self, File},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const DAY: i64 = 86_400;
/// Earlier questions a request carries, and the bytes of one answer.
const EARLIER: usize = 6;
/// Bytes of a failing check's output, and how many of them.
const PRINTED: usize = 4 * 1024;
const MOST_PRINTED: usize = 6;
/// Steps of the journal a request carries.
const STEPS: usize = 60;
/// Characters of the spoken sentence, of each further one, and how many.
const SHORT: usize = 300;
const LINE: usize = 400;
const LINES: usize = 12;
/// Routes an automatic choice may try while none of them was reached.
const TRIES: usize = 4;

pub(super) const BUSY: &str =
    "A question about this run is still being answered. Stop it, or wait for the answer.";
const LOST: &str = "Formation's worker was lost. Whether the question was sent or counted is not known. Ask again if you want to.";
const STOPPED: &str = "You stopped it.";
const AWAY: &str = "This run is on another computer. Take it back before you ask about it.";
const OFF: &str = "Sessions cannot ask questions about results in this project.";

/// One question at a time for a run. The lock ends with its process.
pub(super) fn hold(space: &str) -> Result<Option<File>> {
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(space::dir(space)?.join("ask.lock"))
        .map_err(|_| "This run's private copy is no longer here.")?;
    // A reader holds it for an instant to see whether anyone is asked.
    for _ in 0..20 {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(fs::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(15)),
            Err(fs::TryLockError::Error(e)) => return Err(e.into()),
        }
    }
    Ok(None)
}

fn halt_file(space: &str) -> Result<PathBuf> {
    Ok(space::dir(space)?.join("ask.halt"))
}

fn code(state: InquiryState) -> Result<String> {
    Ok(serde_json::to_value(state)?
        .as_str()
        .unwrap_or_default()
        .to_owned())
}

/// What an answer about this run depends on, so an older one can say so.
fn standing(run: &Run) -> Result<String> {
    Ok(crate::snapshot::hash(&serde_json::to_vec(&(
        run.state,
        run.attempt,
        run.memo.attempts.len(),
        run.memo.opinions.len(),
        run.memo.kept.as_ref().map(|k| &k.sha256),
    ))?))
}

/// A question whose worker is gone. The caller holds the lock.
fn settle(db: &Connection, run: &str) -> Result<()> {
    let open = db
        .prepare("SELECT number,said FROM questions WHERE run=? AND state='asking'")?
        .query_map([run], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (number, said) in open {
        let mut said: Inquiry = serde_json::from_str(&said)?;
        said.state = InquiryState::Lost;
        said.why = LOST.into();
        save(db, run, number, &said)?;
    }
    Ok(())
}

fn save(db: &Connection, run: &str, number: i64, said: &Inquiry) -> Result<()> {
    db.execute(
        "UPDATE questions SET state=?3,said=?4 WHERE run=?1 AND number=?2",
        params![run, number, code(said.state)?, serde_json::to_string(said)?],
    )?;
    Ok(())
}

fn all(db: &Connection, run: &Run) -> Result<Vec<Inquiry>> {
    let stands = standing(run)?;
    db.prepare("SELECT number,said,stood FROM questions WHERE run=? ORDER BY number")?
        .query_map([&run.id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .map(|row| {
            let (number, said, stood) = row?;
            let mut said: Inquiry = serde_json::from_str(&said)?;
            said.number = number;
            said.older = stood != stands;
            Ok(said)
        })
        .collect()
}

pub(super) fn list(db: &Connection, id: &str) -> Result<View> {
    let run = cycle::load(db, id)?;
    // A copy that is gone has nobody at work on it either.
    if let Ok(Some(_held)) = hold(&run.space) {
        settle(db, id)?;
    }
    Ok(View::Questions {
        questions: all(db, &run)?,
        run: run.id,
        goal: run.goal,
    })
}

/// Ask whoever is answering to stop. What was already sent stays counted.
pub(super) fn stop(db: &Connection, id: &str) -> Result<View> {
    let run = cycle::load(db, id)?;
    if hold(&run.space)?.is_some() {
        return Err("No question about this run is being answered.".into());
    }
    cycle::touch(&halt_file(&run.space)?)?;
    list(db, id)
}

// ------------------------------------------------------------- the request

/// The patch as one piece for each file, named by its path now.
fn pieces(patch: &str, files: &[Touched]) -> Vec<Excerpt> {
    let mut starts: Vec<usize> = patch
        .match_indices("diff --git ")
        .map(|(at, _)| at)
        // Every line of a hunk begins with a mark, so this is a header.
        .filter(|at| *at == 0 || patch.as_bytes()[at - 1] == b'\n')
        .collect();
    starts.push(patch.len());
    starts
        .windows(2)
        .enumerate()
        .map(|(i, at)| {
            let text = &patch[at[0]..at[1]];
            // Git lists and prints the files in the same order.
            let path = match files.get(i) {
                Some(f) if files.len() + 1 == starts.len() => f.path.clone(),
                _ => text
                    .lines()
                    .next()
                    .and_then(|l| l.rsplit_once(" b/"))
                    .map_or_else(|| "unknown".into(), |(_, p)| p.to_owned()),
            };
            Excerpt {
                path,
                text: text.to_owned(),
                sha256: String::new(),
            }
        })
        .collect()
}

fn state(run: &Run, simulated: bool) -> String {
    let mut say = match run.state {
        RunState::Verified => "The change passed every check its criteria name, and it is finished. It is kept apart until its owner puts it on a branch.",
        RunState::Unverified => "The run ended without a change that stands.",
        RunState::Stopped => "The run was stopped before it finished.",
        RunState::Waiting => "The run is not finished. It waits for a reply.",
        RunState::Working => "The run is still at work.",
    }
    .to_owned();
    if simulated {
        say.push_str(" Its replies came from a recorded script, not from a model.");
    }
    say
}

fn request(db: &Connection, run: &Run, question: &str) -> Result<Ask> {
    let bundle = cycle::evidence(db, &run.id)?;
    let (mut files, mut patch) = (bundle.files, bundle.patch);
    // A run that kept nothing may still be asked why, so it shows the last
    // change that it tried.
    let mut unfinished = false;
    if patch.is_empty()
        && let Some(at) = bundle
            .attempts
            .iter()
            .rev()
            .find_map(|a| a.checkpoint.as_deref())
        && let Ok(copy) = space::load(db, &run.space)
        && let Ok(View::Patch {
            files: f, patch: p, ..
        }) = space::between(db, &run.space, &copy.origin, at)
    {
        (files, patch, unfinished) = (f, p, true);
    }
    let checks: Vec<Granted> = runner::grant(db, run.project)?
        .map_or_else(Vec::new, |(_, c)| c)
        .into_iter()
        .map(|c| Granted {
            now: None,
            output: String::new(),
            ..c
        })
        .collect();
    let never_ran = checks
        .iter()
        .map(|c| &c.name)
        .filter(|name| {
            !bundle
                .table
                .iter()
                .any(|r| r.check == **name && r.after.is_some())
                && !bundle.beside.iter().any(|a| a.check == **name)
        })
        .cloned()
        .collect();
    let mut output: Vec<Printed> = bundle
        .results
        .iter()
        .rev()
        .filter(|r| r.outcome != Outcome::Passed && !r.output.trim().is_empty())
        .take(MOST_PRINTED)
        .map(|r| Printed {
            check: r.name.clone(),
            outcome: r.outcome,
            end: cycle::tail(&r.output, PRINTED),
        })
        .collect();
    output.reverse();
    let skip = bundle.journal.len().saturating_sub(STEPS);
    let (criteria, tests) = bundle.criteria.map_or_else(Default::default, |c| {
        let tests = c.tests.iter().map(|t| t.path().to_owned()).collect();
        (c.statement, tests)
    });
    let facts = Recorded {
        state: state(run, bundle.simulated),
        criteria,
        tests,
        checks,
        never_ran,
        results: bundle.table,
        pages: bundle
            .sights
            .into_iter()
            .map(|s| format!("{} {}", s.say, s.fault).trim().to_owned())
            .collect(),
        beside: bundle.beside,
        output,
        altered: bundle.altered,
        searching: bundle.searching,
        review: bundle.policy.review,
        opinions: bundle.opinions,
        attempts: bundle
            .attempts
            .into_iter()
            .map(|a| Attempt { table: vec![], ..a })
            .collect(),
        unfinished,
        parts: bundle.parts,
        racers: bundle.racers,
        journal: bundle
            .journal
            .into_iter()
            .skip(skip)
            .map(|s| s.summary)
            .collect(),
        files: files.clone(),
    };
    let mut earlier: Vec<Asked> = all(db, run)?
        .into_iter()
        .rev()
        .filter(|q| !q.older && matches!(q.state, InquiryState::Answered | InquiryState::Unknown))
        .take(EARLIER)
        .map(|q| Asked {
            question: q.question,
            answer: [vec![q.short], q.more].concat().join(" "),
        })
        .collect();
    earlier.reverse();
    Ok(Ask::Question {
        goal: run.aim(),
        question: question.to_owned(),
        earlier,
        facts: Box::new(facts),
        evidence: pieces(&patch, &files),
    })
}

// -------------------------------------------------------------- the answer

/// One plain line of at most `most` characters, cut at a word.
fn line(text: &str, most: usize) -> String {
    let text: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !hidden(*c) && *c != '`')
        .collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= most {
        return text;
    }
    let cut: String = text.chars().take(most - 3).collect();
    let cut = cut
        .rsplit_once(' ')
        .map_or(cut.as_str(), |(whole, _)| whole);
    format!("{cut}...")
}

/// Write an answer down. What it says is not checked and is never believed.
/// Only the files it names are compared with those the evidence has.
fn take(said: &mut Inquiry, answer: Answer, known: &[String]) {
    match answer {
        Answer::Told {
            short,
            more,
            files,
            known: knows,
        } => {
            said.short = line(&short, SHORT);
            if said.short.is_empty() {
                said.state = InquiryState::Failed;
                said.why = "The answer was empty.".into();
                return;
            }
            said.state = if knows {
                InquiryState::Answered
            } else {
                InquiryState::Unknown
            };
            // A sentence that was cut is still there whole.
            if said.short.ends_with("...") {
                said.more.push(line(&short, LINE));
            }
            said.more.extend(
                more.iter()
                    .map(|l| line(l, LINE))
                    .filter(|l| !l.is_empty())
                    .take(LINES),
            );
            let mut astray = vec![];
            for file in files {
                let bare = file.strip_prefix("./").unwrap_or(&file);
                match known.iter().find(|k| *k == bare) {
                    Some(k) if !said.files.contains(k) => said.files.push(k.clone()),
                    Some(_) => {}
                    None if !astray.contains(&file) => astray.push(file),
                    None => {}
                }
            }
            said.astray = astray.len() as u32;
        }
        Answer::Decline { reason } => {
            said.state = InquiryState::Declined;
            said.short = line(&reason, SHORT);
        }
        _ => {
            said.state = InquiryState::Failed;
            said.why = "It did not answer the question.".into();
        }
    }
}

/// Who asks: the owner here, or a private session under its arrangement.
struct Terms<'a> {
    advisor: &'a Advisor,
    /// Whose routes an automatic choice may take.
    policy: &'a Policy,
    /// Questions a session may ask in a day. None for the owner here.
    daily: Option<u32>,
}

pub(super) fn ask(db: &mut Connection, id: &str, text: &str, advisor: &Advisor) -> Result<View> {
    let run = cycle::load(db, id)?;
    let policy = run.policy.clone();
    put(
        db,
        run,
        text,
        &Terms {
            advisor,
            policy: &policy,
            daily: None,
        },
    )
}

/// One question from a private session. Its owner heard who answers and how
/// many are left, and `seen` names exactly that.
pub(super) fn from_session(
    db: &mut Connection,
    id: &str,
    text: &str,
    seen: &str,
    confirmed: bool,
) -> Result<View> {
    if !confirmed {
        return Err("Confirm this question and who answers it first.".into());
    }
    let run = cycle::load(db, id)?;
    let a = spoken::of(db, run.project)?.ok_or(OFF)?;
    if a.questions == 0 {
        return Err(OFF.into());
    }
    if a.seen != seen {
        return Err("What sessions may ask here changed since it was read. Hear it again.".into());
    }
    put(
        db,
        run,
        text,
        &Terms {
            advisor: &a.reviewer,
            policy: &a.policy,
            daily: Some(a.questions),
        },
    )
}

/// Let sessions ask, or take that back.
pub(super) fn allow(db: &Connection, project: i64, daily: u32) -> Result<View> {
    project_name(project)?;
    if daily > MAX_QUESTIONS {
        return Err(format!("Allow up to {MAX_QUESTIONS} questions a day.").into());
    }
    if db.execute(
        "UPDATE allowed SET questions=?2 WHERE project=?1",
        params![project, daily],
    )? != 1
    {
        return Err("First let sessions start goals in this project. Their reviewer is who answers questions.".into());
    }
    queue::list(db)
}

fn put(db: &mut Connection, run: Run, text: &str, terms: &Terms) -> Result<View> {
    let question = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !valid_question(&question) {
        return Err(format!("Ask one question in up to {MAX_QUESTION} plain characters.").into());
    }
    if remote::elsewhere(&run.space)? {
        return Err(AWAY.into());
    }
    if run.state == RunState::Working {
        return Err("This run is still at work. Ask once it waits or is finished.".into());
    }
    consult::check(terms.advisor)?;
    let named = agents::full(db, terms.advisor)?;
    // The records answer a question. The pictures and files of the goal stay
    // here, because its owner was told only of the records.
    let words = Policy {
        attached: vec![],
        ..terms.policy.clone()
    };
    let Some(_held) = hold(&run.space)? else {
        return Err(BUSY.into());
    };
    settle(db, &run.id)?;
    // A stop request nobody was left to honour must not end this one.
    let halt = halt_file(&run.space)?;
    let _ = fs::remove_file(&halt);
    let request = request(db, &run, &question)?;
    let rules = cycle::rules(db, &run.id)?;
    let known: Vec<String> = match &request {
        Ask::Question { facts, .. } => facts.files.iter().map(|f| f.path.clone()).collect(),
        _ => vec![],
    };
    let mut chooser = match named.client {
        Client::Auto => Some(Chooser::new(db, run.project)?),
        _ => None,
    };
    let pick = |db: &Connection, chooser: &Option<Chooser>| -> Result<(Advisor, String)> {
        match chooser {
            Some(c) => Ok(c.answerer(db, &run, &words, &request)??),
            None => Ok((named.clone(), String::new())),
        }
    };
    let (mut who, mut chosen) = pick(db, &chooser)?;
    let wrote = |who: &Advisor| super::parts::wrote(&run).any(|by| !who.independent(by));
    let mut said = Inquiry {
        number: 0,
        question,
        by: who.label(),
        chosen: chosen.clone(),
        wrote: wrote(&who),
        state: InquiryState::Asking,
        short: String::new(),
        more: vec![],
        files: vec![],
        astray: 0,
        why: String::new(),
        older: false,
        exchange: None,
        at: now(),
    };
    let (number, counted) = open(db, &run, &said, terms.daily)?;
    let started = Instant::now();
    for tried in 1.. {
        let agent = match who.client {
            Client::Agent => agents::place(db, &who, &run.space).map(|p| Some(p.apart())),
            _ => Ok(None),
        };
        let (asked, mut exchange, allowance, stopped) = match agent {
            Ok(agent) => watched(&halt, |stop| {
                consult::put(
                    &who,
                    agent.as_ref(),
                    (run.project, &words),
                    &request,
                    &rules,
                    "",
                    stop,
                )
            }),
            Err(e) => (Err(e.to_string()), Exchange::default(), None, false),
        };
        choose::allowance(db, who.client, allowance)?;
        // Nothing left this computer, or the plan had no room, so asking
        // another route repeats nothing.
        if let Some(c) = chooser.as_mut()
            && !stopped
            && !exchange.reached()
            && asked.as_ref().is_err_and(|why| !consult::oversized(why))
            && tried < TRIES
        {
            c.refused(&who);
            if let Ok(next) = pick(db, &chooser) {
                (who, chosen) = next;
                said.by = who.label();
                said.chosen = chosen.clone();
                said.wrote = wrote(&who);
                save(db, &run.id, number, &said)?;
                continue;
            }
        }
        let used = match asked {
            Ok(answer) => {
                take(&mut said, answer, &known);
                matches!(said.state, InquiryState::Answered | InquiryState::Unknown)
            }
            Err(_) if stopped => {
                said.state = InquiryState::Stopped;
                said.why = if exchange.sent {
                    format!("{STOPPED} Whether it was counted is not known.")
                } else {
                    STOPPED.into()
                };
                false
            }
            Err(why) => {
                said.state = InquiryState::Failed;
                said.why = why;
                false
            }
        };
        let sent = exchange.reached();
        exchange = Exchange {
            request: request.code().into(),
            by: said.by.clone(),
            chosen: chosen.clone(),
            used,
            stopped: said.state == InquiryState::Stopped,
            millis: started.elapsed().as_millis() as u64,
            ..exchange
        };
        said.exchange = Some(Box::new(exchange));
        // A question that never left does not use the day's share.
        if let Some(row) = counted.filter(|_| !sent) {
            db.execute("DELETE FROM asked WHERE rowid=?", [row])?;
        }
        break;
    }
    save(db, &run.id, number, &said)?;
    let _ = fs::remove_file(&halt);
    drop(_held);
    list(db, &run.id)
}

/// Write the question down before anything leaves, and count it.
fn open(
    db: &mut Connection,
    run: &Run,
    said: &Inquiry,
    daily: Option<u32>,
) -> Result<(i64, Option<i64>)> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut counted = None;
    if let Some(daily) = daily {
        tx.execute(
            "DELETE FROM asked WHERE at<=? OR at>?",
            [now() - DAY, now()],
        )?;
        let used: u32 = tx.query_row(
            "SELECT count(*) FROM asked WHERE project=?",
            [run.project],
            |r| r.get(0),
        )?;
        if used >= daily {
            return Err("The questions allowed for one day are used.".into());
        }
        tx.execute(
            "INSERT INTO asked VALUES(?1,?2)",
            params![run.project, now()],
        )?;
        counted = Some(tx.last_insert_rowid());
    }
    let number: i64 = tx.query_row(
        "SELECT coalesce(max(number),0)+1 FROM questions WHERE run=?",
        [&run.id],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO questions(run,number,state,said,stood,at) VALUES(?1,?2,?3,?4,?5,?6)",
        params![
            run.id,
            number,
            code(said.state)?,
            serde_json::to_string(said)?,
            standing(run)?,
            said.at
        ],
    )?;
    let old = number - KEPT_QUESTIONS as i64;
    super::used::answers_go(&tx, &run.id, old)?;
    tx.execute(
        "DELETE FROM questions WHERE run=?1 AND number<=?2",
        params![run.id, old],
    )?;
    tx.commit()?;
    Ok((number, counted))
}

/// Ask while a stop request can end it, and say whether one did.
fn watched(
    halt: &std::path::Path,
    work: impl FnOnce(&AtomicBool) -> (cycle::Asked, Exchange, Option<u8>),
) -> (cycle::Asked, Exchange, Option<u8>, bool) {
    let (stop, done) = (AtomicBool::new(false), AtomicBool::new(false));
    let (asked, exchange, allowance) = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Ordering::Acquire) {
                if halt.symlink_metadata().is_ok() {
                    stop.store(true, Ordering::Release);
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let made = work(&stop);
        done.store(true, Ordering::Release);
        made
    });
    (asked, exchange, allowance, stop.load(Ordering::Acquire))
}

/// The newest question of a project's run, for a private session.
pub(super) fn latest(db: &Connection, project: i64) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT q.run FROM questions q JOIN runs r ON r.id=q.run
             WHERE r.project=? ORDER BY q.at DESC,q.rowid DESC LIMIT 1",
            [project],
            |r| r.get(0),
        )
        .optional()?)
}

/// The last question and its answer in one line that can be read aloud.
pub(super) fn say(questions: &[Inquiry]) -> String {
    let Some(q) = questions.last() else {
        return "Nobody has asked about this run.".into();
    };
    let caution = q.caution();
    let end = match q.state {
        InquiryState::Answered if q.wrote => " It wrote part of this change.".to_owned(),
        _ => String::new(),
    } + &(if caution.is_empty() {
        String::new()
    } else {
        format!(" {caution}")
    });
    let lead = match q.state {
        InquiryState::Answered => format!("{} says: ", q.by),
        InquiryState::Unknown => format!("{} says the evidence does not show this: ", q.by),
        InquiryState::Declined => format!("{} declined: ", q.by),
        _ => {
            let say = q.stands();
            return if cycle::plain(&say, choose::SPOKEN) {
                say
            } else {
                "There is no answer.".into()
            };
        }
    };
    let mut room = choose::SPOKEN.saturating_sub(lead.len() + end.len());
    let mut short = q.short.clone();
    // The limit is in bytes, and a letter can be several.
    while short.len() > choose::SPOKEN.saturating_sub(lead.len() + end.len()) {
        short = line(&q.short, room.max(4));
        if room <= 4 {
            break;
        }
        room -= 4;
    }
    format!("{lead}{short}{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said() -> Inquiry {
        Inquiry {
            number: 1,
            question: "Why?".into(),
            by: "Codex".into(),
            chosen: String::new(),
            wrote: false,
            state: InquiryState::Asking,
            short: String::new(),
            more: vec![],
            files: vec![],
            astray: 0,
            why: String::new(),
            older: false,
            exchange: None,
            at: 0,
        }
    }

    fn told(short: &str, more: &[&str], files: &[&str]) -> Answer {
        let all = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect();
        Answer::Told {
            short: short.into(),
            more: all(more),
            files: all(files),
            known: true,
        }
    }

    fn touched(path: &str) -> Touched {
        Touched {
            status: "M".into(),
            path: path.into(),
        }
    }

    #[test]
    fn a_patch_is_sent_in_one_piece_for_each_file() {
        // A removed line that looks like a header stays in its file.
        let one = "diff --git a/a.py b/a.py\n--- a/a.py\n+++ b/a.py\n@@ -1 +1 @@\n-diff --git a/x b/x\n+two\n";
        let two = "diff --git a/b c.py b/b c.py\n@@ -1 +1 @@\n-1\n+2\n";
        let patch = format!("{one}{two}");
        for files in [vec![touched("a.py"), touched("b c.py")], vec![]] {
            let found = pieces(&patch, &files);
            let named: Vec<_> = found
                .iter()
                .map(|e| (e.path.as_str(), e.text.as_str()))
                .collect();
            assert_eq!(named, [("a.py", one), ("b c.py", two)]);
        }
        assert!(pieces("", &[]).is_empty());
    }

    #[test]
    fn an_answer_is_cleaned_and_its_files_are_compared() {
        let known = ["src/calc.py".to_owned()];
        let mut q = said();
        take(
            &mut q,
            told(
                "It adds\n`triple`\u{202e}.",
                &["", "More."],
                &["./src/calc.py", "src/calc.py", "src/gone.py", "src/gone.py"],
            ),
            &known,
        );
        assert_eq!(q.state, InquiryState::Answered);
        assert_eq!((q.short.as_str(), q.astray), ("It adds triple.", 1));
        assert_eq!((q.more.len(), q.files.clone()), (1, known.to_vec()));
        assert!(
            q.caution()
                .contains("named a file the evidence does not have")
        );

        let mut empty = said();
        take(&mut empty, told(" \u{202e} ", &[], &[]), &known);
        assert_eq!(empty.state, InquiryState::Failed);
        let mut other = said();
        take(&mut other, Answer::Evidence { paths: vec![] }, &known);
        assert_eq!(other.state, InquiryState::Failed);
        assert!(other.short.is_empty() && !other.why.is_empty());

        // What was cut from the spoken sentence is still there to read.
        let long = "word ".repeat(70);
        let mut cut = said();
        take(&mut cut, told(&long, &["x"; 40], &[]), &known);
        assert!(cut.short.ends_with("...") && cut.short.chars().count() <= SHORT);
        assert_eq!(cut.more[0], long.trim());
        assert_eq!(cut.more.len(), LINES + 1);
    }

    #[test]
    fn what_is_read_aloud_names_its_source_and_fits() {
        assert_eq!(say(&[]), "Nobody has asked about this run.");
        let mut q = said();
        assert_eq!(say(std::slice::from_ref(&q)), "Codex is answering.");
        q.state = InquiryState::Answered;
        q.short = "It adds a guard.".into();
        assert_eq!(
            say(std::slice::from_ref(&q)),
            "Codex says: It adds a guard."
        );
        q.wrote = true;
        q.older = true;
        assert_eq!(
            say(std::slice::from_ref(&q)),
            "Codex says: It adds a guard. It wrote part of this change. The run has changed since."
        );
        // The limit is in bytes, whatever the letters are.
        for text in ["word ".repeat(60), "\u{65e5}\u{672c} ".repeat(100)] {
            q.short = line(&text, SHORT);
            let heard = say(std::slice::from_ref(&q));
            assert!(heard.len() <= choose::SPOKEN, "{}", heard.len());
            assert!(heard.ends_with("The run has changed since."), "{heard}");
        }
        q.state = InquiryState::Lost;
        q.why = LOST.into();
        assert_eq!(say(std::slice::from_ref(&q)), LOST);
    }
}
