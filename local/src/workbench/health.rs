//! Whether Formation can be left alone. One plain report says how its saved
//! work, its timer, the queue and the computer are, and what its owner should
//! do. While it goes on by itself it keeps a daily copy of the ledger, so a
//! damaged file does not end everything. Nothing here asks a model.
use super::{clean, cycle, news, now, queue, repeat, rules};
use crate::{Result, Store, bench::*, meter, protocol::nonce};
use rusqlite::{Connection, OpenFlags, backup::NO_PROGRESS, params};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

const LEDGER: &str = "workbench.sqlite3";
const COPY: &str = "workbench-copy.sqlite3";
const KEPT: &str = "workbench-health.json";
/// What a repair set aside. It holds what the owner deletes later, so it goes
/// after a while.
const ASIDE: &str = "damaged-workbench-";
const KEEP: i64 = 14 * DAY;
const DAY: i64 = 86_400;
const HOUR: i64 = 3600;
/// Four looks in a row that failed are an hour of nothing.
const FAILING: u32 = 4;
pub(super) const EMPTY: &str = "Formation's saved development work is missing or empty. Read its health to bring back the last copy.";
/// What brings the copy back. Only a report that has one names it.
const MEND: &str = "formation health --repair";
/// The line about new versions, and its title while there is one.
pub(super) const NEWS: &str = "news";
pub(super) const NEWER: &str = "New version";
const DAMAGED: &str = "Formation's saved development work is damaged.";

/// What each look by the timer leaves for the next report. It lives beside
/// the ledger, because the ledger may be what is wrong.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// When the timer last woke Formation, by the wall and by a clock that
    /// stands still while the computer sleeps.
    woke: i64,
    awake: i64,
    /// Looks that failed in a row, the first of them and why.
    failed: u32,
    since: i64,
    trouble: String,
    /// The owner wants notices, and had one about this.
    tell: bool,
    told: bool,
    copied: i64,
}

fn read(root: &Path) -> Kept {
    fs::read(root.join(KEPT))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn write(root: &Path, kept: &Kept) -> Result<()> {
    let part = root.join(format!("{KEPT}.part"));
    let _ = fs::remove_file(&part);
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&part)?;
    file.write_all(&serde_json::to_vec(kept)?)?;
    Ok(fs::rename(&part, root.join(KEPT))?)
}

/// Seconds this computer has been awake since it started.
fn awake() -> i64 {
    // SAFETY: the call fills one value it is given.
    unsafe {
        let mut at: libc::timespec = std::mem::zeroed();
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut at);
        at.tv_sec
    }
}

fn broken(error: &(dyn std::error::Error + 'static)) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    [EMPTY, DAMAGED].contains(&error.to_string().as_str())
        || error
            .downcast_ref::<rusqlite::Error>()
            .and_then(rusqlite::Error::sqlite_error_code)
            .is_some_and(|c| matches!(c, DatabaseCorrupt | NotADatabase))
}

fn explain(error: &(dyn std::error::Error + 'static)) -> String {
    let said = error.to_string();
    if broken(error) {
        DAMAGED.into()
    } else if cycle::plain(&said, 200) {
        said
    } else {
        "Formation could not open its saved work.".into()
    }
}

fn sound(db: &Connection) -> Result<bool> {
    Ok(db.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))? == "ok")
}

/// An empty file opens as a new ledger. Where a copy shows that there was
/// one, that would hide the loss and then replace the copy.
pub(super) fn lost(root: &Path) -> bool {
    root.join(COPY).exists() && fs::metadata(root.join(LEDGER)).map_or(true, |m| m.len() == 0)
}

/// Whether a repair set a damaged ledger aside. It may name copies the
/// repaired one does not.
pub(super) fn damaged() -> bool {
    Store::private_root().is_ok_and(|root| !aside(&root).is_empty())
}

fn aside(root: &Path) -> Vec<PathBuf> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(ASIDE))
        .map(|e| e.path())
        .collect()
}

/// What the timer asks for, with a note of how it went.
pub(super) fn attend(emit: &mut cycle::Emit) -> Result<View> {
    let root = Store::private_root()?;
    let done = super::ledger().and_then(|mut db| {
        look(&root, &db)?;
        queue::attend(&mut db, true, emit)
    });
    let mut kept = read(&root);
    kept.woke = now();
    kept.awake = awake();
    match &done {
        Ok(_) => {
            kept.failed = 0;
            kept.trouble.clear();
            kept.told = false;
        }
        Err(e) => {
            if kept.failed == 0 {
                kept.since = now();
            }
            kept.failed += 1;
            kept.trouble = explain(e.as_ref());
            if kept.tell && !kept.told && kept.failed >= FAILING {
                kept.told = true;
                super::notice::trouble();
            }
        }
    }
    let _ = write(&root, &kept);
    done
}

/// Once a day, make sure the ledger is sound and keep a copy of it. A copy is
/// never replaced by one of a damaged ledger.
fn look(root: &Path, db: &Connection) -> Result<()> {
    let mut kept = read(root);
    kept.woke = now();
    kept.awake = awake();
    kept.tell = db.query_row("SELECT tell FROM queue_policy", [], |r| r.get(0))?;
    for old in aside(root) {
        let age = old
            .file_name()
            .and_then(|n| {
                n.to_str()?
                    .strip_prefix(ASIDE)?
                    .split('.')
                    .next()?
                    .parse()
                    .ok()
            })
            .map_or(0, |at: i64| now() - at);
        if age > KEEP {
            let _ = fs::remove_file(old);
        }
    }
    let age = now() - kept.copied;
    if !(0..DAY - HOUR).contains(&age) && !queue::disk().1 {
        if !sound(db)? {
            return Err(DAMAGED.into());
        }
        // Without room for a copy the work itself still goes on.
        if copy(db, root).is_ok() {
            kept.copied = now();
        }
    }
    let _ = write(root, &kept);
    Ok(())
}

/// Written whole beside the old one and then put in its place.
fn copy(db: &Connection, root: &Path) -> Result<()> {
    let part = root.join(format!("{COPY}.part"));
    let _ = fs::remove_file(&part);
    let save = || -> Result<()> {
        File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&part)?;
        db.backup("main", &part, NO_PROGRESS)?;
        File::open(&part)?.sync_all()?;
        fs::rename(&part, root.join(COPY))?;
        Ok(File::open(root)?.sync_all()?)
    };
    let saved = save();
    let _ = fs::remove_file(&part);
    saved
}

/// The timer was turned on just now, so it can only be late from here on.
pub(super) fn began() {
    if let Ok(root) = Store::private_root() {
        let mut kept = read(&root);
        kept.awake = awake();
        let _ = write(&root, &kept);
    }
}

/// The timer is off, so nothing keeps the copy fresh any more.
pub(super) fn forget() {
    if let Ok(root) = Store::private_root() {
        for name in [COPY, KEPT] {
            let _ = fs::remove_file(root.join(name));
        }
    }
}

fn line(key: &str, title: &str, done: bool, detail: String) -> Need {
    Need {
        key: key.into(),
        title: title.into(),
        done,
        detail,
        command: String::new(),
    }
}

fn ago(seconds: i64) -> String {
    let (n, unit) = match seconds.max(0) {
        s if s < 120 => return "just now".into(),
        s if s < 2 * HOUR => (s / 60, "minutes"),
        s if s < 2 * DAY => (s / HOUR, "hours"),
        s => (s / DAY, "days"),
    };
    format!("{n} {unit} ago")
}

pub(super) fn report() -> Result<View> {
    let root = Store::private_root()?;
    let mut kept = read(&root);
    if kept.copied == 0 {
        // The note beside the ledger is gone. The copy itself has a date.
        kept.copied = fs::metadata(root.join(COPY))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |at| at.as_secs() as i64);
    }
    let opened = super::ledger().and_then(|db| {
        if sound(&db)? {
            Ok(db)
        } else {
            Err(DAMAGED.into())
        }
    });
    let there = root.join(COPY).is_file();
    let mut needs = Vec::new();
    match opened {
        Ok(db) => {
            needs.push(line(
                "ledger",
                "Saved work",
                true,
                match (there, damaged()) {
                    (_, true) => "It is sound, after a repair. The damaged file is kept for two weeks.".into(),
                    (true, _) => format!("It is sound. A copy was made {}.", ago(now() - kept.copied)),
                    _ => "It is sound. A daily copy is made while Formation goes on by itself.".into(),
                },
            ));
            needs.extend(lines(&db, &kept)?);
            needs.extend(ruled(&db)?);
        }
        Err(e) if broken(e.as_ref()) && there => needs.push(Need {
            command: MEND.into(),
            ..line(
                "ledger",
                "Saved work",
                false,
                format!(
                    "{DAMAGED} A repair brings back the copy made {}. Work since then is not in it.",
                    ago(now() - kept.copied)
                ),
            )
        }),
        Err(e) if broken(e.as_ref()) => needs.push(line(
            "ledger",
            "Saved work",
            false,
            format!("{DAMAGED} There is no copy of it. Your projects are not touched."),
        )),
        Err(e) => needs.push(line("ledger", "Saved work", false, explain(e.as_ref()))),
    }
    Ok(View::Health {
        well: needs.iter().all(|n| n.done),
        needs,
    })
}

/// Rules files that are not what their owner approved any more. Work goes on
/// with the approved words, so this waits for nobody and only says so.
fn ruled(db: &Connection) -> Result<Option<Need>> {
    let drifted = rules::drifted(db)?;
    let Some((project, _)) = drifted.first() else {
        return Ok(None);
    };
    let files: usize = drifted.iter().map(|d| d.1).sum();
    Ok(Some(Need {
        command: format!("formation rules --project {project}"),
        ..line(
            "rules",
            "Project rules",
            false,
            format!(
                "{} changed or went since you approved {}. Runs follow the words you approved until you read the new ones.",
                cycle::count(files, "rules file", "rules files"),
                if files == 1 { "it" } else { "them" },
            ),
        )
    }))
}

/// How many things need the owner, for a compact card.
pub(super) fn wants(db: &Connection) -> usize {
    Store::private_root()
        .and_then(|root| lines(db, &read(&root)))
        .map_or(0, |l| l.iter().filter(|n| !n.done).count())
}

fn lines(db: &Connection, kept: &Kept) -> Result<Vec<Need>> {
    let View::Queue {
        items,
        policy,
        working,
        repeats,
        watches,
        background,
        ..
    } = queue::list(db)?
    else {
        return Err("The queue could not be read.".into());
    };
    let mut needs = Vec::new();
    // How long the computer was awake since the timer's last look.
    let quiet = match awake() - kept.awake {
        s if s < 0 => awake(),
        s => s,
    };
    let (done, detail) = if !background.note.is_empty() {
        (false, background.note.clone())
    } else if !background.on && !(repeats.is_empty() && watches.is_empty()) {
        (
            false,
            "It is off, so repeated work and work from GitHub do not start. Turn it on in the queue.".into(),
        )
    } else if !background.on {
        (
            true,
            "It is off. Formation works only when you start it.".into(),
        )
    } else if kept.failed > 0 {
        (
            false,
            format!(
                "The last {} did not work, since {}. {}",
                cycle::count(kept.failed as usize, "look", "looks"),
                ago(now() - kept.since),
                kept.trouble
            ),
        )
    } else if working {
        (true, "It is on, and working now.".into())
    } else if quiet > 2 * HOUR {
        (
            false,
            "It is on, but this computer's timer has not started it for hours. Turn it off and on again.".into(),
        )
    } else if kept.woke == 0 {
        (
            true,
            "It is on. Its first look comes within 15 minutes.".into(),
        )
    } else {
        (
            true,
            format!("It is on. It last looked {}.", ago(now() - kept.woke)),
        )
    };
    needs.push(line("background", "Going on by itself", done, detail));

    let count = |s| items.iter().filter(|i| i.state == s).count();
    let (queued, running) = (count(QueueState::Queued), count(QueueState::Running));
    let stuck = items
        .iter()
        .filter(|i| {
            i.state == QueueState::Failed
                || i.state == QueueState::Done && i.outcome == Some(RunState::Waiting)
        })
        .count();
    let held = items
        .iter()
        .find(|i| i.state == QueueState::Queued && !i.note.is_empty())
        .map_or_else(String::new, |i| format!(" {}", i.note));
    // A time that nothing will act on.
    let set = queue::soonest(&items);
    let alone = set.is_some() && (policy.paused || !background.on && !working);
    let set = set.map_or_else(String::new, |due| {
        let (on, why) = (due.say.as_str(), "nothing is there to start it");
        match alone {
            true if policy.paused => format!(" One is set for {on}, but it is paused."),
            true => format!(" One is set for {on}, and {why}."),
            false => format!(" The next one starts at {on}."),
        }
    });
    needs.push(line(
        "queue",
        "Queue",
        stuck == 0 && !alone,
        format!(
            "{}{queued} waiting and {running} running.{}{set}{held}",
            match stuck {
                0 => String::new(),
                1 => "1 entry stopped and needs you. ".into(),
                n => format!("{n} entries stopped and need you. "),
            },
            if policy.paused { " It is paused." } else { "" },
        ),
    ));

    if !repeats.is_empty() {
        let late: Vec<_> = repeats
            .iter()
            .filter(|r| r.due < now() - HOUR && !r.note.is_empty() && !repeat::patient(&r.note))
            .collect();
        needs.push(line(
            "repeats",
            "Repeated work",
            late.is_empty(),
            match late.first() {
                Some(r) => format!(
                    "{} could not start. {}",
                    cycle::count(late.len(), "repeat", "repeats"),
                    r.note
                ),
                None => format!(
                    "{} on time.",
                    cycle::count(repeats.len(), "repeat is", "repeats are")
                ),
            },
        ));
    }

    if !watches.is_empty() {
        let stuck: Vec<_> = watches.iter().filter(|w| w.stuck).collect();
        needs.push(line(
            "watches",
            "Work from GitHub",
            stuck.is_empty(),
            match stuck.first() {
                Some(w) => w.note.clone(),
                None => "Formation looks there on time.".into(),
            },
        ));
    }

    let (verified, ended): (i64, i64) = db.query_row(
        "SELECT count(*) FILTER (WHERE state='verified'),count(*) FILTER (WHERE state='unverified')
         FROM runs WHERE whole IS NULL AND script IS NULL AND updated>=?",
        [now() - 7 * DAY],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    needs.push(line(
        "week",
        "Last seven days",
        true,
        format!(
            "{} and {ended} without one.",
            cycle::count(
                verified as usize,
                "run ended with a verified change",
                "runs ended with a verified change"
            )
        ),
    ));

    let (free, low) = queue::disk();
    if let Some(free) = free {
        needs.push(line(
            "disk",
            "Disk space",
            !low,
            format!(
                "{} GiB is free.{}",
                free / 1024,
                if low {
                    " Runs wait until there is more."
                } else {
                    ""
                }
            ),
        ));
    }

    if let Some(rule) = clean::say(db)? {
        needs.push(line("clean", "Cleaning up", true, rule));
    }
    if policy.news {
        let own = env!("CARGO_PKG_VERSION");
        // It can wait, so it is never counted as something that needs them.
        needs.push(match news::newer(db)? {
            Some(newest) => line(
                NEWS,
                NEWER,
                true,
                format!("Formation {newest} is out. You have {own}."),
            ),
            None => line(
                NEWS,
                "Version",
                true,
                format!("You have {own}, the newest known."),
            ),
        });
    }

    if let Ok(View::Accounts { accounts, .. }) = meter::accounts() {
        for a in accounts.iter().filter(|a| a.enabled) {
            let near = super::near_ceiling(a);
            if !a.blocked.is_empty() || near {
                needs.push(line(
                    a.provider.code(),
                    a.provider.name(),
                    a.blocked.is_empty(),
                    if a.blocked.is_empty() {
                        "It is close to its monthly ceiling.".into()
                    } else {
                        format!("It is paused. {}", a.blocked)
                    },
                ));
            }
        }
    }
    Ok(needs)
}

/// Put the last copy in place of a damaged ledger. The damaged file is kept.
/// Requests may have left since the copy was made, so nothing goes on by
/// itself afterwards.
pub(super) fn mend(confirmed: bool) -> Result<View> {
    if !confirmed {
        return Err("Confirm going back to the last copy. Work since then is not in it.".into());
    }
    let root = Store::private_root()?;
    let Some(_worker) = queue::worker_lock()? else {
        return Err("The queue is working. Stop it first.".into());
    };
    match super::ledger().and_then(|db| sound(&db)) {
        Ok(true) => {
            return Err("Formation's saved work is sound. There is nothing to repair.".into());
        }
        Ok(false) => {}
        Err(e) if broken(e.as_ref()) => {}
        Err(e) => return Err(e),
    }
    let from = root.join(COPY);
    if !from.is_file() {
        return Err("There is no copy to go back to. Nothing was changed.".into());
    }
    let new = root.join(format!(".mend-{}", nonce()?));
    let ready = prepare(&from, &new).and_then(|()| {
        // The damaged file is copied first, so a lost worker leaves either it
        // or the repaired one in place.
        let stamp = now();
        for end in ["", "-wal"] {
            let old = root.join(format!("{LEDGER}{end}"));
            if old.is_file() {
                let to = root.join(format!("{ASIDE}{stamp}.sqlite3{end}"));
                fs::copy(&old, &to)?;
                File::open(&to)?.sync_all()?;
            }
        }
        for end in ["-wal", "-shm"] {
            let old = root.join(format!("{LEDGER}{end}"));
            if old.exists() {
                fs::remove_file(old)?;
            }
        }
        fs::rename(&new, root.join(LEDGER))?;
        Ok(File::open(&root)?.sync_all()?)
    });
    let _ = fs::remove_file(&new);
    ready?;
    let mut kept = read(&root);
    kept.failed = 0;
    kept.trouble.clear();
    let _ = write(&root, &kept);
    report()
}

/// A copy of the copy, with everything open in it stopped.
fn prepare(from: &Path, new: &Path) -> Result<()> {
    let source = Connection::open_with_flags(
        from,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    if !sound(&source)? {
        return Err("The copy is damaged too. Nothing was changed.".into());
    }
    File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(new)?;
    source.backup("main", new, NO_PROGRESS)?;
    let mut db = Connection::open(new)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.execute_batch(
        "PRAGMA trusted_schema=OFF; PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL;",
    )?;
    super::migrate(&mut db)?;
    let tx = db.transaction()?;
    tx.execute(
        "UPDATE queue_policy SET revision=revision+1,paused=1,open=0",
        [],
    )?;
    tx.execute(
        "UPDATE queue SET state='done',changed=?1,note=?2 WHERE state='running' OR state='queued' AND run IS NOT NULL",
        params![
            now(),
            "Formation went back to a copy from before this ended. Resume the run yourself."
        ],
    )?;
    // A run on another computer may have come home since. Looking for it
    // again could send it a second time.
    tx.execute("DELETE FROM away", [])?;
    tx.execute(
        "UPDATE runs SET state='stopped' WHERE state IN ('working','waiting')",
        [],
    )?;
    tx.commit()?;
    db.close().map_err(|(_, e)| e)?;
    Ok(File::open(new)?.sync_all()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_says_when_in_plain_words() {
        assert_eq!(ago(-5), "just now");
        assert_eq!(ago(15 * 60), "15 minutes ago");
        assert_eq!(ago(5 * HOUR), "5 hours ago");
        assert_eq!(ago(9 * DAY), "9 days ago");
    }

    #[test]
    fn a_copy_comes_back_with_nothing_running() {
        let root = std::env::temp_dir().join(format!("formation-health-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        assert!(!lost(&root));
        let mut db = Connection::open(root.join(LEDGER)).unwrap();
        super::super::migrate(&mut db).unwrap();
        db.execute_batch(
            "UPDATE queue_policy SET open=1;
             INSERT INTO links VALUES(1,'/a','0000000000000000000000000000000000000000',1);
             INSERT INTO queue(project,goal,policy,advisor,state,created,changed)
                VALUES(1,'g','{}','{}','running',1,1),(1,'g','{}','{}','queued',1,1);",
        )
        .unwrap();
        copy(&db, &root).unwrap();
        drop(db);
        assert!(!lost(&root));
        fs::write(root.join(LEDGER), "").unwrap();
        assert!(lost(&root));
        let new = root.join("new");
        prepare(&root.join(COPY), &new).unwrap();
        let db = Connection::open(&new).unwrap();
        let states: Vec<String> = db
            .prepare("SELECT state FROM queue ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        // One that never started has sent nothing, so it can still wait.
        assert_eq!(states, ["done", "queued"]);
        let policy: (bool, bool) = db
            .query_row("SELECT paused,open FROM queue_policy", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(policy, (true, false));
        fs::write(
            root.join(COPY),
            "not a database, but long enough to look at",
        )
        .unwrap();
        assert!(prepare(&root.join(COPY), &root.join("other")).is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
