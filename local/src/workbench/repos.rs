//! Several repositories in one private copy. Each sits in a folder of its
//! own, so a change, its checks and its review see one tree and nothing else
//! has to know that there are several. This module puts that tree together,
//! says what a goal may change in it, and takes it apart again when the
//! result is delivered: one branch in each repository it changes, in all of
//! them or in none.
//!
//! Submodules are held at the commit their repository names. They are read
//! and tested, and never changed.
use super::{
    gitbox::{COPY, Call, SOURCE},
    now, rules,
    runner::{self, wipe},
    space::{self, Commit, Unfit, dir, load, lock},
};
use crate::{Result, bench::*, snapshot};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Component, Path, PathBuf},
};

/// Repositories beside a project's first one.
const MOST: usize = 8;
/// Submodules in one copy, and how deep one may sit in another.
const PINNED: usize = 32;
const DEPTH: usize = 4;
/// A linked repository that is on another computer.
const ELSEWHERE: &str = "/formation/elsewhere/";

pub(super) const CHANGED: &str = "This project has other repositories now than when this copy was made. Start it again, so that it holds what the project has today.";
const LARGE: &str = "The linked repository did not take this change. Export the patch instead.";

// A copy borrows a repository's objects for these commands only.
const BORROW: [(&str, &str); 3] = [
    ("GIT_DIR", "/git"),
    ("GIT_WORK_TREE", "/tree"),
    ("GIT_ALTERNATE_OBJECT_DIRECTORIES", "/source/objects"),
];
/// A throwaway index beside the copy's own.
const ASIDE: [(&str, &str); 3] = [
    ("GIT_DIR", "/git"),
    ("GIT_WORK_TREE", "/tree"),
    ("GIT_INDEX_FILE", "/git/aside.index"),
];

pub(super) fn under(folder: &str, name: &str) -> String {
    match (folder, name) {
        ("", name) => name.to_owned(),
        (folder, "") => folder.to_owned(),
        _ => format!("{folder}/{name}"),
    }
}

/// The rest of a path below a folder. Empty for the folder itself.
pub(super) fn below<'a>(folder: &str, path: &'a str) -> Option<&'a str> {
    if folder.is_empty() || folder == path {
        return Some(if folder == path { "" } else { path });
    }
    path.strip_prefix(folder)?.strip_prefix('/')
}

/// The place that holds a path most closely.
pub(super) fn holder<'a, T>(all: &'a [T], at: impl Fn(&T) -> &str, path: &str) -> Option<&'a T> {
    all.iter()
        .filter(|m| below(at(m), path).is_some())
        .max_by_key(|m| at(m).len())
}

// ------------------------------------------------- what a project is linked to

/// One linked repository of a project.
#[derive(Clone)]
pub(super) struct Linked {
    pub at: String,
    pub name: String,
    pub root: PathBuf,
    pub identity: String,
    pub read_only: bool,
    pub closed: Vec<String>,
    pub linked: i64,
    pub first: bool,
}

/// Every repository of a project, its first one first.
pub(super) fn linked(db: &Connection, project: i64) -> Result<Vec<Linked>> {
    let first = db
        .query_row(
            "SELECT l.root,l.identity,l.linked,coalesce(s.at,''),coalesce(s.closed,'[]')
             FROM links l LEFT JOIN seats s ON s.project=l.project WHERE l.project=?",
            [project],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .optional()?;
    let (root, identity, when, at, closed) =
        first.ok_or("Link a repository to this project first.")?;
    let mut all = vec![Linked {
        name: folder_name(Path::new(&root)),
        at,
        root: root.into(),
        identity,
        read_only: false,
        closed: serde_json::from_str(&closed)?,
        linked: when,
        first: true,
    }];
    let rows = db
        .prepare(
            "SELECT at,name,root,identity,read_only,closed,linked FROM companions
             WHERE project=? ORDER BY linked,rowid",
        )?
        .query_map([project], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, bool>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (at, name, root, identity, read_only, closed, linked) in rows {
        all.push(Linked {
            at,
            name,
            root: root.into(),
            identity,
            read_only,
            closed: serde_json::from_str(&closed)?,
            linked,
            first: false,
        });
    }
    Ok(all)
}

/// A folder's own name in letters, digits, dashes, dots and underscores.
fn folder_name(root: &Path) -> String {
    let name = root.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let name: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '-'
            }
        })
        .take(40)
        .collect();
    let name = name.trim_matches(['.', '-']);
    if name.is_empty() {
        "repository".into()
    } else {
        name.to_owned()
    }
}

/// Where each repository sits in a private copy. One that is inside another
/// on disk stays there. The others sit side by side, so a path such as `../web`
/// that holds on disk holds in the copy as well.
fn arrange(all: &[(PathBuf, String)]) -> Result<Vec<String>> {
    let parent = |i: usize| {
        (0..all.len())
            .filter(|j| *j != i && all[*j].0 != all[i].0 && all[i].0.starts_with(&all[*j].0))
            .max_by_key(|j| all[*j].0.components().count())
    };
    let tops: Vec<usize> = (0..all.len()).filter(|i| parent(*i).is_none()).collect();
    let mut at: Vec<String> = vec![String::new(); all.len()];
    if tops.len() > 1 {
        let mut taken: Vec<String> = vec![];
        for i in &tops {
            let name = std::iter::once(all[*i].1.clone())
                .chain((2..100).map(|n| format!("{}-{n}", all[*i].1)))
                .find(|n| !taken.contains(&n.to_ascii_lowercase()))
                .ok_or("Give this repository a name of its own.")?;
            taken.push(name.to_ascii_lowercase());
            at[*i] = name;
        }
    }
    let mut inner: Vec<usize> = (0..all.len()).filter(|i| parent(*i).is_some()).collect();
    inner.sort_by_key(|i| all[*i].0.components().count());
    for i in inner {
        let above = parent(i).ok_or("That folder cannot be used.")?;
        let rest = all[i].0.strip_prefix(&all[above].0)?;
        at[i] = under(
            &at[above],
            rest.to_str()
                .ok_or("Use a folder with a plain text name.")?,
        );
        valid_path(&at[i])?;
    }
    Ok(at)
}

/// Refuse while something works in a copy that is laid out the old way.
fn quiet(db: &Connection, project: i64) -> Result<()> {
    let busy: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM runs WHERE project=?1
                AND state IN ('working','waiting','stopped'))
             OR EXISTS(SELECT 1 FROM queue WHERE project=?1 AND state='running')",
        [project],
        |r| r.get(0),
    )?;
    if busy {
        return Err("This project has unfinished runs, and they hold its repositories as they are now. Finish or remove them first.".into());
    }
    Ok(())
}

/// Write down a new arrangement. Saved checks and the folders that waiting
/// work may change are named by their new place in the same step.
fn rearrange(db: &mut Connection, project: i64, mut all: Vec<Linked>) -> Result<()> {
    let was = linked(db, project)?;
    let roots: Vec<_> = all
        .iter()
        .map(|l| (l.root.clone(), l.name.clone()))
        .collect();
    for (l, at) in all.iter_mut().zip(arrange(&roots)?) {
        l.at = at;
    }
    // A path moves with the repository it was in.
    let placed = |path: &str| -> Option<(&Linked, String)> {
        let old = holder(&was, |l| &l.at, path)?;
        let new = all.iter().find(|l| l.root == old.root)?;
        Some((new, under(&new.at, below(&old.at, path)?)))
    };
    let moved = |path: &str| placed(path).map_or_else(|| path.to_owned(), |p| p.1);
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    quiet(&tx, project)?;
    tx.execute("DELETE FROM companions WHERE project=?", [project])?;
    tx.execute("DELETE FROM seats WHERE project=?", [project])?;
    for l in &all {
        let closed = serde_json::to_string(&l.closed)?;
        if l.first {
            if !l.at.is_empty() || !l.closed.is_empty() {
                tx.execute(
                    "INSERT INTO seats(project,at,closed) VALUES(?,?,?)",
                    params![project, l.at, closed],
                )?;
            }
            continue;
        }
        tx.execute(
            "INSERT INTO companions(project,at,name,root,identity,read_only,closed,linked)
             VALUES(?,?,?,?,?,?,?,?)",
            params![
                project,
                l.at,
                l.name,
                l.root
                    .to_str()
                    .ok_or("Use a folder with a plain text name.")?,
                l.identity,
                l.read_only,
                closed,
                l.linked
            ],
        )?;
    }
    if let Some(saved) = runner::saved(&tx, project)? {
        let mut new = saved.runner.clone();
        for check in &mut new.checks {
            check.folder = moved(&check.folder);
        }
        if new != saved.runner {
            validate_runner(&new)?;
            let body = serde_json::to_string(&new)?;
            tx.execute(
                "UPDATE runners SET revision=revision+1,digest=?,body=?,saved=? WHERE project=?",
                params![snapshot::hash(body.as_bytes()), body, now(), project],
            )?;
        }
    }
    rules::moved(&tx, project, placed)?;
    for table in ["queue", "repeats", "allowed", "watches"] {
        let rows = tx
            .prepare(&format!("SELECT rowid,policy FROM {table} WHERE project=?"))?
            .query_map([project], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (row, policy) in rows {
            let was: Policy = serde_json::from_str(&policy)?;
            let mut new = was.clone();
            for rule in new.allow.iter_mut().chain(&mut new.deny) {
                *rule = moved(rule);
            }
            if new != was {
                tx.execute(
                    &format!("UPDATE {table} SET policy=? WHERE rowid=?"),
                    params![serde_json::to_string(&new)?, row],
                )?;
            }
        }
    }
    tx.commit()?;
    Ok(())
}

/// Add a repository to a project, or settle again what a goal may do with one
/// that is there. Returns whether it was there.
pub(super) fn add(
    db: &mut Connection,
    project: i64,
    root: &str,
    name: &str,
    read_only: bool,
    closed: &[String],
) -> Result<bool> {
    let mut all = linked(db, project)?;
    let (root, identity) = super::repository(root)?;
    let root = PathBuf::from(root);
    if closed.len() > 32 || closed.iter().any(|c| valid_path(c).is_err()) {
        return Err("Name up to 32 closed folders by their path in that repository.".into());
    }
    if !name.is_empty() && (valid_path(name).is_err() || name != folder_name(Path::new(name))) {
        return Err("Name it with letters, digits, dashes, dots and underscores.".into());
    }
    let there = all.iter_mut().find(|l| l.root == root);
    let known = there.is_some();
    match there {
        Some(l) if l.first && read_only => {
            return Err("The project's first repository is the one its goals change. Add the others as read only.".into());
        }
        Some(l) => {
            l.read_only = read_only;
            l.closed = closed.to_vec();
            if !name.is_empty() {
                if l.first {
                    return Err("The project's first repository keeps its folder's name.".into());
                }
                l.name = name.to_owned();
            }
        }
        None => {
            if all.len() > MOST {
                return Err(
                    format!("A project takes {MOST} repositories beside its first.").into(),
                );
            }
            all.push(Linked {
                at: String::new(),
                name: if name.is_empty() {
                    folder_name(&root)
                } else {
                    name.to_owned()
                },
                root: root.clone(),
                identity,
                read_only,
                closed: closed.to_vec(),
                linked: now(),
                first: false,
            });
        }
    }
    // Whether a copy can hold them together is known now, so it is said now.
    let roots: Vec<_> = all
        .iter()
        .map(|l| (l.root.clone(), l.name.clone()))
        .collect();
    let mut tried = all.clone();
    for (l, at) in tried.iter_mut().zip(arrange(&roots)?) {
        l.at = at;
    }
    room(&tried)?;
    rearrange(db, project, all)?;
    Ok(known)
}

pub(super) fn remove(db: &mut Connection, project: i64, at: &str, confirmed: bool) -> Result<()> {
    if !confirmed {
        return Err("Confirm taking this repository out of the project.".into());
    }
    let mut all = linked(db, project)?;
    let found = all
        .iter()
        .position(|l| l.at == at)
        .or_else(|| all.iter().position(|l| l.name == at))
        .ok_or("This project has no repository with that name.")?;
    if all[found].first {
        return Err("This is the project's first repository. Unlink the project instead.".into());
    }
    all.remove(found);
    rearrange(db, project, all)
}

/// The repositories beside the first as the desk shows them.
pub(super) fn companions(all: &[Linked]) -> Vec<Companion> {
    all.iter()
        .filter(|l| !l.first)
        .map(|l| Companion {
            at: l.at.clone(),
            root: l.root.to_string_lossy().into_owned(),
            identity: l.identity.clone(),
            read_only: l.read_only,
            closed: l.closed.clone(),
            linked: l.linked,
            checkout: super::checkout(&l.root),
        })
        .collect()
}

// ------------------------------------------------------- what a copy is made of

/// One commit to put into a copy, and the Git directory that has it.
#[derive(Clone)]
struct Source {
    at: String,
    role: Role,
    git: PathBuf,
    identity: String,
    commit: String,
    branch: Option<String>,
    closed: Vec<String>,
}

fn head(git: &Path) -> Result<String> {
    let at = Call::new(&["rev-parse", "--verify", "HEAD^{commit}"])
        .store(git)
        .env(SOURCE)
        .line()
        .map_err(|_| "A linked repository could not be read.")?;
    if !hex(&at, &[40, 64]) {
        return Err("Git returned an unexpected object name.".into());
    }
    Ok(at)
}

/// Kind and name of the objects at these paths of a commit, where there are any.
fn objects(git: &Path, commit: &str, paths: &[&str]) -> Result<Vec<(String, String, String)>> {
    let mut args = vec!["ls-tree", "-z", "--full-tree", commit, "--"];
    args.extend_from_slice(paths);
    let out = Call::new(&args)
        .store(git)
        .env(SOURCE)
        .limit(1024 * 1024)
        .run()?;
    let mut found = vec![];
    for item in out.split(|c| *c == 0).filter(|i| !i.is_empty()) {
        let text = std::str::from_utf8(item)?;
        let (meta, path) = text.split_once('\t').ok_or("Unsupported Git listing.")?;
        let fields: Vec<&str> = meta.split(' ').collect();
        let [_, kind, id] = fields[..] else {
            return Err("Unsupported Git listing.".into());
        };
        found.push((path.to_owned(), kind.to_owned(), id.to_owned()));
    }
    Ok(found)
}

/// The submodules a commit names: path, name and commit. Its own settings
/// file is project text, so a path and a name are used only once they are
/// plain, and a path only where the commit really has a submodule.
fn named(git: &Path, commit: &str) -> Result<Vec<(String, String, String)>> {
    let blob = format!("{commit}:.gitmodules");
    let (there, out) = Call::new(&[
        "config",
        "-z",
        "--no-includes",
        "--blob",
        &blob,
        "--get-regexp",
        r"^submodule\..*\.path$",
    ])
    .store(git)
    .env(SOURCE)
    .limit(1024 * 1024)
    .status()?;
    if !there {
        return Ok(vec![]);
    }
    let mut asked: Vec<(String, String)> = vec![];
    for item in out.split(|c| *c == 0).filter(|i| !i.is_empty()) {
        let Ok(text) = std::str::from_utf8(item) else {
            continue;
        };
        let Some((key, path)) = text.split_once('\n') else {
            continue;
        };
        let name = key
            .strip_prefix("submodule.")
            .and_then(|k| k.strip_suffix(".path"))
            .unwrap_or_default();
        let plain = Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        if !name.is_empty() && plain && valid_path(path).is_ok() {
            asked.push((path.to_owned(), name.to_owned()));
        }
    }
    if asked.is_empty() {
        return Ok(vec![]);
    }
    if asked.len() > PINNED {
        return Err(format!("A project takes up to {PINNED} submodules.").into());
    }
    let paths: Vec<&str> = asked.iter().map(|(p, _)| p.as_str()).collect();
    let mut found = vec![];
    for (path, kind, id) in objects(git, commit, &paths)? {
        if kind == "commit"
            && let Some((_, name)) = asked.iter().find(|(p, _)| *p == path)
        {
            found.push((path, name.clone(), id));
        }
    }
    Ok(found)
}

/// The Git directory of a submodule, when it is checked out at that commit.
fn kept(git: &Path, tree: Option<&Path>, path: &str, name: &str, commit: &str) -> Option<PathBuf> {
    let own = tree.map(|t| t.join(path).join(".git"));
    [Some(git.join("modules").join(name)), own]
        .into_iter()
        .flatten()
        .find(|at| {
            // Nothing in a project may point a copy at another folder.
            at.canonicalize().is_ok_and(|real| real == *at)
                && at.is_dir()
                && Call::new(&["cat-file", "-e", &format!("{commit}^{{commit}}")])
                    .store(at)
                    .env(SOURCE)
                    .status()
                    .is_ok_and(|(held, _)| held)
        })
}

/// Follow a commit's submodules, and theirs. The second list names those
/// that are not here.
fn submodules(
    at: &str,
    git: &Path,
    tree: Option<&Path>,
    commit: &str,
    depth: usize,
    found: &mut Vec<Source>,
    absent: &mut Vec<(String, String)>,
) -> Result<()> {
    for (path, name, pinned) in named(git, commit)? {
        let place = under(at, &path);
        let Some(own) = kept(git, tree, &path, &name, &pinned) else {
            absent.push((place, pinned));
            continue;
        };
        if depth == DEPTH || found.len() >= PINNED {
            return Err(format!(
                "A project takes up to {PINNED} submodules, at most {DEPTH} deep."
            )
            .into());
        }
        found.push(Source {
            at: place.clone(),
            role: Role::Pinned,
            git: own.clone(),
            identity: String::new(),
            commit: pinned.clone(),
            branch: None,
            closed: vec![],
        });
        let inner = tree.map(|t| t.join(&path));
        submodules(
            &place,
            &own,
            inner.as_deref(),
            &pinned,
            depth + 1,
            found,
            absent,
        )?;
    }
    Ok(())
}

/// Whether each repository that sits inside another has a free folder there.
fn room(all: &[Linked]) -> Result<()> {
    for l in all {
        let above: Vec<&Linked> = all.iter().filter(|a| a.at != l.at).collect();
        let Some(above) = holder(&above, |a| &a.at, &l.at) else {
            continue;
        };
        let rest = below(&above.at, &l.at).unwrap_or_default();
        let mut steps: Vec<&str> = rest.match_indices('/').map(|(i, _)| &rest[..i]).collect();
        steps.push(rest);
        let git = above.root.join(".git");
        for (path, kind, _) in objects(&git, &head(&git)?, &steps)? {
            if path == rest && kind == "commit" {
                return Err(format!("{rest} is a submodule of {}. Formation reads and tests it as it is. A goal cannot change it there.", named_as(&above.at, &above.name)).into());
            }
            if path == rest || kind != "tree" {
                return Err(format!("{} already has files of its own at {path}, so the other repository has no folder there.", named_as(&above.at, &above.name)).into());
            }
        }
    }
    Ok(())
}

fn named_as<'a>(at: &'a str, name: &'a str) -> &'a str {
    if at.is_empty() { name } else { at }
}

/// What a copy is made of, and the submodules that are not here, each by its
/// place and commit.
type Found = (Vec<Source>, Vec<(String, String)>);

/// What a new copy of this project holds: its repositories at their current
/// commits and every submodule, each after the one it sits in.
fn sources(db: &Connection, project: i64, base: Option<&str>) -> Result<Found> {
    let all = linked(db, project)?;
    if all.len() > 1 {
        room(&all)?;
    }
    let (mut found, mut pinned, mut absent) = (vec![], vec![], vec![]);
    for l in &all {
        let git = l.root.join(".git");
        let commit = match base.filter(|_| l.first) {
            None => head(&git)?,
            Some(base) => Call::new(&[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{base}^{{commit}}"),
            ])
            .store(&git)
            .env(SOURCE)
            .line()
            .map_err(|_| "That commit is not in the linked repository.")?,
        };
        // Only a copy of the current commit belongs to the current branch.
        let branch = if base.is_some() && l.first {
            None
        } else {
            let (ok, name) = Call::new(&["symbolic-ref", "-q", "--short", "HEAD"])
                .store(&git)
                .env(SOURCE)
                .status()?;
            ok.then(|| String::from_utf8_lossy(&name).trim().to_owned())
                .filter(|b| !b.is_empty() && b.len() <= 255)
        };
        submodules(
            &l.at,
            &git,
            Some(&l.root),
            &commit,
            0,
            &mut pinned,
            &mut absent,
        )?;
        found.push(Source {
            at: l.at.clone(),
            role: if l.read_only {
                Role::Read
            } else {
                Role::Change
            },
            git,
            identity: l.identity.clone(),
            commit,
            branch,
            closed: l.closed.clone(),
        });
    }
    found.extend(pinned);
    Ok((found, absent))
}

/// The submodules of a project as the desk shows them.
pub(super) fn pinned(db: &Connection, project: i64) -> Result<Vec<Submodule>> {
    let (found, absent) = sources(db, project, None)?;
    let mut all: Vec<Submodule> = found
        .into_iter()
        .filter(|s| s.role == Role::Pinned)
        .map(|s| Submodule {
            at: s.at,
            commit: s.commit,
            reason: String::new(),
        })
        .chain(absent.into_iter().map(|(at, commit)| Submodule {
            reason: missing(&at),
            at,
            commit,
        }))
        .collect();
    all.sort_by(|a, b| a.at.cmp(&b.at));
    Ok(all)
}

fn missing(at: &str) -> String {
    format!(
        "The submodule {at} is not checked out at the commit its repository names. Run git submodule update --init --recursive in that repository once, then try again."
    )
}

/// A new private copy of a project's current commits.
pub(super) fn open(db: &Connection, id: &str, project: i64, base: Option<&str>) -> Result<Made> {
    let (sources, absent) = sources(db, project, base)?;
    if let Some((at, _)) = absent.first() {
        return Err(missing(at).into());
    }
    let first = &sources[0];
    let (commit, branch) = (first.commit.clone(), first.branch.clone());
    // One repository without anything to add to it is copied as it is.
    if sources.len() == 1 && first.closed.is_empty() {
        return Ok(Made {
            commit,
            branch,
            layout: None,
        });
    }
    let (origin, members) = compose(&dir(id)?, &sources, &commit)?;
    Ok(Made {
        commit,
        branch,
        layout: Some((origin, members)),
    })
}

pub(super) struct Made {
    pub commit: String,
    pub branch: Option<String>,
    /// The checkpoint a copy that is already filled starts from, and what it
    /// holds. None when one plain repository is still to be copied.
    pub layout: Option<(String, Vec<Member>)>,
}

/// Fill a new folder with several commits, each in its own folder.
fn compose(dir: &Path, sources: &[Source], base: &str) -> Result<(String, Vec<Member>)> {
    if sources.iter().any(|s| s.commit.len() != 40) {
        return Err(
            "Formation puts repositories together only when Git names their commits with SHA-1."
                .into(),
        );
    }
    for part in ["git", "tree", "cache"] {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir.join(part))?;
    }
    let made = (|| {
        let _writer = lock(dir)?;
        Call::new(&["init", "-q", "--template="])
            .space(dir)
            .env(COPY)
            .run()?;
        let aside = |args: &[&str]| {
            Call::new(args)
                .space(dir)
                .env(&ASIDE)
                .seconds(120)
                .run()
                .map(|_| ())
        };
        let mut order: Vec<&Source> = sources.iter().collect();
        // What holds another comes before it.
        order.sort_by_key(|s| (!s.at.is_empty(), s.at.split('/').count()));
        let mut trees = vec![];
        for s in order {
            let tree = Call::new(&["rev-parse", "--verify", &format!("{}^{{tree}}", s.commit)])
                .store(&s.git)
                .env(SOURCE)
                .line()?;
            Call::new(&[
                "pack-objects",
                "--revs",
                "-q",
                "--max-pack-size=400m",
                "/git/objects/pack/pack",
            ])
            .store(&s.git)
            .space(dir)
            .env(&BORROW)
            .input(format!("{tree}\n").as_bytes())
            .seconds(600)
            .run()
            .map_err(|_| match s.at.as_str() {
                "" => "The linked repository could not be copied.".into(),
                at => format!("{at} could not be copied."),
            })?;
            if s.at.is_empty() {
                aside(&["read-tree", &tree])?;
            } else {
                if s.role == Role::Pinned {
                    aside(&["update-index", "--force-remove", "--", &s.at])?;
                }
                aside(&["read-tree", &format!("--prefix={}/", s.at), &tree])?;
            }
            trees.push((s.at.clone(), tree));
        }
        let whole = Call::new(&["write-tree"])
            .space(dir)
            .env(&ASIDE)
            .seconds(120)
            .line()?;
        let _ = fs::remove_file(dir.join("git/aside.index"));
        let origin = Call::new(&["commit-tree", &whole, "-m", &format!("Base {base}")])
            .space(dir)
            .env(COPY)
            .line()?;
        if !hex(&origin, &[40]) {
            return Err("Git returned an unexpected object name.".into());
        }
        Call::new(&["update-ref", "HEAD", &origin])
            .space(dir)
            .env(COPY)
            .run()?;
        space::restore(dir, &origin)?;
        // What the files on disk come to has to be what was committed.
        Call::new(&["add", "-A", "-f", "."])
            .space(dir)
            .env(COPY)
            .seconds(300)
            .run()?;
        let now = Call::new(&["write-tree"]).space(dir).env(COPY).line()?;
        if now != whole {
            return Err("The copy differs from the commits it was made of. Content filters are not supported yet, and every submodule has to be named in .gitmodules.".into());
        }
        let members = sources
            .iter()
            .map(|s| Member {
                at: s.at.clone(),
                role: s.role,
                identity: s.identity.clone(),
                base: s.commit.clone(),
                branch: s.branch.clone(),
                tree: trees
                    .iter()
                    .find(|(at, _)| *at == s.at)
                    .map(|(_, t)| t.clone())
                    .unwrap_or_default(),
                closed: s.closed.clone(),
            })
            .collect();
        Ok((origin, members))
    })();
    if made.is_err() {
        let _ = wipe(dir);
    }
    made
}

/// The files of a project's current commits in a folder of their own that no
/// ledger knows, for reading its build files. Its checkpoint comes with it.
pub(super) fn sketch(db: &Connection, project: i64, to: &Path) -> Result<(String, Vec<Member>)> {
    let (sources, absent) = sources(db, project, None)?;
    if let Some((at, _)) = absent.first() {
        return Err(missing(at).into());
    }
    compose(to, &sources, &sources[0].commit)
}

/// Whether a copy of this project holds more than one plain commit.
pub(super) fn several(db: &Connection, project: i64) -> Result<bool> {
    let (sources, absent) = sources(db, project, None)?;
    Ok(sources.len() > 1 || !absent.is_empty())
}

// ---------------------------------------------------------- what a copy allows

pub(super) fn members(db: &Connection, space: &str) -> Result<Vec<Member>> {
    let text: Option<String> = db
        .query_row("SELECT members FROM layouts WHERE space=?", [space], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(text
        .map(|t| serde_json::from_str(&t))
        .transpose()?
        .unwrap_or_default())
}

pub(super) fn keep(db: &Connection, space: &str, members: &[Member]) -> Result<()> {
    if !members.is_empty() {
        db.execute(
            "INSERT OR REPLACE INTO layouts(space,members) VALUES(?,?)",
            params![space, serde_json::to_string(members)?],
        )?;
    }
    Ok(())
}

/// Refuse a copy that was made when the project had other repositories. Its
/// files are in other places than the checks and limits of today name.
pub(super) fn current(db: &Connection, space: &Space) -> Result<()> {
    if same(&linked(db, space.project)?, space) {
        Ok(())
    } else {
        Err(CHANGED.into())
    }
}

fn same(all: &[Linked], space: &Space) -> bool {
    let first = &all[0];
    if first.root.starts_with(ELSEWHERE) {
        return true;
    }
    if space.members.is_empty() {
        return all.len() == 1;
    }
    let held: Vec<_> = space
        .members
        .iter()
        .filter(|m| m.role != Role::Pinned)
        .map(|m| (&m.at, &m.identity))
        .collect();
    held == all.iter().map(|l| (&l.at, &l.identity)).collect::<Vec<_>>()
}

/// The files that say where a project's submodules come from. A change there
/// would fetch other code on the owner's next update.
fn origins(members: &[Member]) -> impl Iterator<Item = String> + '_ {
    members
        .iter()
        .filter(|m| m.role == Role::Pinned)
        .filter_map(|p| {
            let above: Vec<&Member> = members.iter().filter(|m| m.at != p.at).collect();
            holder(&above, |m| &m.at, &p.at).map(|m| under(&m.at, ".gitmodules"))
        })
}

/// Why this copy may not be changed there. None when it may.
pub(super) fn barred(members: &[Member], path: &str) -> Option<String> {
    if members.is_empty() {
        return None;
    }
    let Some(m) = holder(members, |m| &m.at, path) else {
        let names: Vec<&str> = open_to(members).map(|m| m.at.as_str()).collect();
        return Some(format!(
            "{path} is in none of this project's repositories. Each has its own folder: {}.",
            names.join(", ")
        ));
    };
    if origins(members).any(|o| o == path) {
        return Some(format!(
            "{path} says where the submodules come from. Formation does not change it."
        ));
    }
    match m.role {
        Role::Read => Some(format!(
            "{} is a repository this project reads and does not change.",
            m.at
        )),
        Role::Pinned => Some(format!(
            "{} is a submodule. Formation reads and tests it and does not change it.",
            m.at
        )),
        Role::Change => m
            .closed
            .iter()
            .map(|c| under(&m.at, c))
            .find(|c| covers(c, path))
            .map(|c| format!("The owner closed {c} to every goal.")),
    }
}

fn open_to(members: &[Member]) -> impl Iterator<Item = &Member> {
    members.iter().filter(|m| m.role == Role::Change)
}

/// Refuse a change that reaches where this copy may not be changed.
pub(super) fn fits(members: &[Member], edits: &[Edit]) -> Result<()> {
    match edits.iter().find_map(|e| barred(members, e.path())) {
        Some(why) => Err(Unfit(why).into()),
        None => Ok(()),
    }
}

/// A run's policy with what its copy does not allow. Whoever proposes a
/// change is then told of it before, and a run keeps it wherever it works.
pub(super) fn bound(members: &[Member], policy: &Policy) -> Result<Policy> {
    let mut policy = policy.clone();
    if members.is_empty() {
        return Ok(policy);
    }
    for m in members {
        let closed = match m.role {
            Role::Change => m.closed.iter().map(|c| under(&m.at, c)).collect(),
            Role::Read | Role::Pinned => vec![m.at.clone()],
        };
        for path in closed {
            if !policy.deny.iter().any(|d| covers(d, &path)) {
                policy.deny.push(path);
            }
        }
    }
    for path in origins(members) {
        if !policy.deny.iter().any(|d| covers(d, &path)) {
            policy.deny.push(path);
        }
    }
    let open: Vec<&str> = open_to(members).map(|m| m.at.as_str()).collect();
    if policy.allow.is_empty() {
        if !open.contains(&"") {
            policy.allow = open.iter().map(|at| (*at).to_owned()).collect();
        }
    } else if let Some(rule) = policy.allow.iter().find(|rule| {
        !open
            .iter()
            .any(|at| below(at, rule).is_some() || below(rule, at).is_some())
    }) {
        return Err(format!(
            "{rule} is in no repository this goal may change. Each has its own folder: {}.",
            open.join(", ")
        )
        .into());
    }
    validate_policy(&policy).map_err(|_| "This project closes more than 64 folders, counting its submodules and the repositories it only reads. Close fewer.")?;
    Ok(policy)
}

/// What a model is told about the folders of its copy.
pub(super) fn told(members: &[Member]) -> String {
    let list = |role: Role| -> Vec<&str> {
        members
            .iter()
            .filter(|m| m.role == role && !m.at.is_empty())
            .map(|m| m.at.as_str())
            .collect()
    };
    let (change, read, pinned) = (list(Role::Change), list(Role::Read), list(Role::Pinned));
    let mut out = String::new();
    if open_to(members).count() > 1 {
        let top = open_to(members).any(|m| m.at.is_empty());
        out.push_str(&format!(
            "This project is several Git repositories in one tree. {}: {}. One change may touch more than one of them when the goal needs it, and each gets its own branch. Keep each able to stand alone, and leave alone those the goal does not concern.",
            if top {
                "One is at the top, and these folders are repositories of their own"
            } else {
                "Each of these folders is a repository of its own"
            },
            change.join(", ")
        ));
    } else if !read.is_empty() && !change.is_empty() {
        out.push_str(&format!(
            "This project is several Git repositories in one tree. Only the one in {} may be changed.",
            change.join(", ")
        ));
    }
    for (names, what) in [
        (
            read,
            "These folders are other repositories, there to be read and tested. They cannot be changed",
        ),
        (
            pinned,
            "These folders are submodules, held at a fixed commit. They cannot be changed",
        ),
    ] {
        if !names.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&format!("{what}: {}.", names.join(", ")));
        }
    }
    out
}

/// The repositories these files are in, in the project's order.
pub(super) fn lands(members: &[Member], files: &[Touched]) -> Vec<String> {
    if members.iter().filter(|m| m.role != Role::Pinned).count() < 2 {
        return vec![];
    }
    members
        .iter()
        .filter(|m| {
            files
                .iter()
                .any(|f| holder(members, |m| &m.at, &f.path).is_some_and(|h| h.at == m.at))
        })
        .map(|m| m.at.clone())
        .collect()
}

/// The names that fit in one request, an equal part from each repository, so
/// a large one does not hide the others.
pub(super) fn share(members: &[Member], mut names: Vec<String>, most: usize) -> Vec<String> {
    if names.len() <= most {
        return names;
    }
    if members.len() < 2 {
        names.truncate(most);
        return names;
    }
    let mut groups: Vec<Vec<String>> = vec![vec![]; members.len()];
    for name in names {
        let own = holder(members, |m| &m.at, &name);
        let at = own.and_then(|own| members.iter().position(|m| m.at == own.at));
        groups[at.unwrap_or(0)].push(name);
    }
    // The smallest first, so what one leaves free goes to the larger ones.
    groups.sort_by_key(Vec::len);
    let (mut left, mut out) = (most, vec![]);
    let count = groups.len();
    for (i, group) in groups.into_iter().enumerate() {
        let part = group.len().min(left / (count - i));
        left -= part;
        out.extend(group.into_iter().take(part));
    }
    out.sort_unstable();
    out
}

// ----------------------------------------------------- where the project is now

/// The commit each linked repository is at now. None when one is unreadable.
pub(super) fn heads(db: &Connection, project: i64) -> Option<(Vec<Linked>, Vec<String>)> {
    let all = linked(db, project).ok()?;
    let heads = all
        .iter()
        .map(|l| head(&l.root.join(".git")).ok())
        .collect::<Option<Vec<_>>>()?;
    Some((all, heads))
}

/// Whether any of them has left the commit this copy started from. None when
/// that cannot be said, because the project has other repositories now.
pub(super) fn left((all, heads): &(Vec<Linked>, Vec<String>), space: &Space) -> Option<bool> {
    if !same(all, space) {
        return None;
    }
    if space.members.is_empty() {
        return Some(heads[0] != space.base);
    }
    let bases = space.members.iter().filter(|m| m.role != Role::Pinned);
    Some(!bases.map(|m| &m.base).eq(heads))
}

/// One name for where all of a project's repositories are.
pub(super) fn at(db: &Connection, project: i64) -> Result<String> {
    let (_, heads) = heads(db, project).ok_or("Its repository could not be read.")?;
    Ok(match &heads[..] {
        [one] => one.clone(),
        all => snapshot::hash(all.join("\n").as_bytes()),
    })
}

/// Whether two copies were made from the same commits.
pub(super) fn alike(a: &Space, b: &Space) -> bool {
    let bases = |s: &Space| -> Vec<(String, String)> {
        s.members
            .iter()
            .map(|m| (m.at.clone(), m.base.clone()))
            .collect()
    };
    a.base == b.base && bases(a) == bases(b)
}

/// Whether the project's current commits hold a delivered change.
pub(super) fn holding(db: &Connection, project: i64, there: &Delivered) -> bool {
    let Ok(all) = linked(db, project) else {
        return false;
    };
    let held = |root: &Path, commit: &str| {
        Call::new(&["merge-base", "--is-ancestor", commit, "HEAD"])
            .source(root)
            .env(SOURCE)
            .status()
            .is_ok_and(|(held, _)| held)
    };
    if there.places.is_empty() {
        return held(&all[0].root, &there.commit);
    }
    there
        .places
        .iter()
        .all(|p| all.iter().any(|l| l.at == p.at && held(&l.root, &p.commit)))
}

// -------------------------------------------------------------------- delivery

/// A part of a delivery: one repository and the commits it gets.
pub(super) struct Share {
    pub at: String,
    pub root: PathBuf,
    pub base: String,
    pub commits: Vec<String>,
}

impl Share {
    fn tip(&self) -> &str {
        self.commits.last().unwrap_or(&self.base)
    }
    /// How a refusal names it.
    fn name(&self) -> String {
        if self.at.is_empty() {
            "The linked repository".into()
        } else {
            self.at.clone()
        }
    }
}

/// The files of one repository at a checkpoint, as its own tree: without the
/// repositories inside it, and with its submodules named as they were.
fn split(dir: &Path, head: &str, member: &Member, all: &[Member]) -> Result<String> {
    let object = if member.at.is_empty() {
        format!("{head}^{{tree}}")
    } else {
        format!("{head}:{}", member.at)
    };
    let tree = Call::new(&["rev-parse", "--verify", &object])
        .space(dir)
        .env(COPY)
        .line()
        .map_err(|_| Unfit(format!("This change removes every file of {}.", member.at)))?;
    let inner: Vec<(&Member, &str)> = all
        .iter()
        .filter(|m| m.at != member.at)
        .filter_map(|m| Some((m, below(&member.at, &m.at)?)))
        .collect();
    if inner.is_empty() {
        return Ok(tree);
    }
    let aside = |args: &[&str]| Call::new(args).space(dir).env(&ASIDE).seconds(120).run();
    aside(&["read-tree", &tree])?;
    for (_, path) in &inner {
        aside(&[
            "rm",
            "-r",
            "-q",
            "-f",
            "--cached",
            "--ignore-unmatch",
            "--",
            path,
        ])?;
    }
    for (m, path) in &inner {
        // One inside another belongs to that one.
        let direct = !inner
            .iter()
            .any(|(_, p)| p != path && below(p, path).is_some());
        if m.role == Role::Pinned && direct {
            aside(&[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("160000,{},{path}", m.base),
            ])?;
        }
    }
    let own = String::from_utf8(aside(&["write-tree"])?)?
        .trim()
        .to_owned();
    let _ = fs::remove_file(dir.join("git/aside.index"));
    Ok(own)
}

/// Make the commits each changed repository gets, oldest first, in the
/// private copy. The linked repositories are only read. The dates come from
/// the run, so repeating this names the same commits. The caller holds the
/// copy.
fn shares(db: &Connection, space: &Space, commits: &[Commit]) -> Result<Vec<Share>> {
    let dir = dir(&space.id)?;
    let all = linked(db, space.project)?;
    if space.members.is_empty() {
        let made = commits
            .iter()
            .map(|c| {
                let tree = Call::new(&["rev-parse", "--verify", &format!("{}^{{tree}}", c.head)])
                    .space(&dir)
                    .env(COPY)
                    .line()?;
                Ok((tree, c.message.clone(), c.at))
            })
            .collect::<Result<Vec<_>>>()?;
        let root = all[0].root.clone();
        return Ok(vec![Share {
            at: String::new(),
            commits: line_up(&dir, &root, &space.base, &made)?,
            base: space.base.clone(),
            root,
        }]);
    }
    let last = commits.last().ok_or("No change was kept.")?;
    // The files may have come from another computer, so what they touch is
    // looked at once more here.
    let files = space::changed(&dir, &space.origin, &last.head)?;
    if let Some(why) = files.iter().find_map(|f| barred(&space.members, &f.path)) {
        return Err(Unfit(why).into());
    }
    let touched: Vec<&Member> = open_to(&space.members)
        .filter(|m| {
            files
                .iter()
                .any(|f| holder(&space.members, |m| &m.at, &f.path).is_some_and(|h| h.at == m.at))
        })
        .collect();
    let names: Vec<&str> = touched.iter().map(|m| m.at.as_str()).collect();
    let mut shares = vec![];
    for m in &touched {
        let link = all
            .iter()
            .find(|l| l.at == m.at && l.identity == m.identity)
            .ok_or_else(|| {
                format!("{} is no longer one of this project's repositories. Add it again to deliver this change.", m.at)
            })?;
        if link.read_only {
            return Err(format!(
                "This project only reads {} now, so nothing is added to it.",
                m.at
            )
            .into());
        }
        let mut steps = vec![];
        let mut before = m.tree.clone();
        for c in commits {
            let tree = split(&dir, &c.head, m, &space.members)?;
            if tree == before {
                continue;
            }
            before.clone_from(&tree);
            let message = if names.len() > 1 {
                format!(
                    "{}\nFormation-Repositories: {}\n",
                    c.message.trim_end(),
                    names
                        .iter()
                        .map(|n| if n.is_empty() {
                            all[0].name.as_str()
                        } else {
                            n
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            } else {
                c.message.clone()
            };
            steps.push((tree, message, c.at));
        }
        if steps.is_empty() {
            continue;
        }
        shares.push(Share {
            at: m.at.clone(),
            commits: line_up(&dir, &link.root, &m.base, &steps)?,
            base: m.base.clone(),
            root: link.root.clone(),
        });
    }
    if shares.is_empty() {
        return Err("This change leaves every repository as it was.".into());
    }
    Ok(shares)
}

/// The same for someone who delivers by another way.
pub(super) fn build(db: &Connection, id: &str, commits: &[Commit]) -> Result<Vec<Share>> {
    let _writer = lock(&dir(id)?)?;
    shares(db, &load(db, id)?, commits)
}

fn line_up(
    dir: &Path,
    root: &Path,
    base: &str,
    steps: &[(String, String, i64)],
) -> Result<Vec<String>> {
    let mut made: Vec<String> = vec![];
    for (tree, message, at) in steps {
        let date = format!("{at} +0000");
        let dated = [
            BORROW[0],
            BORROW[1],
            BORROW[2],
            ("GIT_AUTHOR_DATE", date.as_str()),
            ("GIT_COMMITTER_DATE", date.as_str()),
        ];
        let parent = made.last().map_or(base, String::as_str);
        let next = Call::new(&["commit-tree", tree, "-p", parent, "-F", "-"])
            .source(root)
            .space(dir)
            .env(&dated)
            .input(message.as_bytes())
            .line()
            .map_err(
                |_| "The linked repository no longer holds the commit this run started from.",
            )?;
        if !hex(&next, &[40, 64]) {
            return Err("Git returned an unexpected object name.".into());
        }
        made.push(next);
    }
    Ok(made)
}

fn tip(root: &Path, name: &str) -> Result<Option<String>> {
    let (there, at) = Call::new(&["rev-parse", "--verify", "-q", name])
        .source(root)
        .env(SOURCE)
        .status()?;
    if there {
        return Ok(Some(String::from_utf8_lossy(&at).trim().to_owned()));
    }
    // An unreadable repository must not look like a missing branch.
    Call::new(&["rev-parse", "--verify", "HEAD^{commit}"])
        .source(root)
        .env(SOURCE)
        .run()
        .map_err(|_| "The linked repository could not be read.")?;
    Ok(None)
}

/// Point a new branch at a commit. An all-zero old value makes Git refuse a
/// branch that appeared since.
fn point(root: &Path, name: &str, commit: &str) -> Result<()> {
    let none = "0".repeat(commit.len());
    Call::new(&["update-ref", "--no-deref", name, commit, &none])
        .source(root)
        .adding()
        .env(SOURCE)
        .run()
        .map_err(|_| "Git refused that branch. Choose another name.")?;
    if tip(root, name)?.as_deref() != Some(commit) {
        return Err("The new branch could not be confirmed. Look at it before you use it.".into());
    }
    Ok(())
}

/// Remove a branch while it still points at this commit. Git compares them as
/// it removes the branch, so one that moves in between is never lost.
fn unpoint(root: &Path, name: &str, commit: &str) -> Result<()> {
    Call::new(&["update-ref", "--no-deref", "-d", name, commit])
        .source(root)
        .adding()
        .env(SOURCE)
        .run()
        .map_err(|_| "Git did not remove that branch. It may have moved or been packed. Nothing was removed. You can use git branch -D.")?;
    if tip(root, name)?.is_some() {
        return Err("The branch is still there. Look at it before you use it.".into());
    }
    Ok(())
}

/// Where a branch was being added when its worker was lost.
#[derive(Serialize, Deserialize)]
struct Landing {
    branch: String,
    places: Vec<Place>,
}

fn landing(db: &Connection, space: &str) -> Result<Option<Landing>> {
    let row: Option<(String, String)> = db
        .query_row(
            "SELECT branch,places FROM landings WHERE space=?",
            [space],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    row.map(|(branch, places)| {
        Ok(Landing {
            branch,
            places: serde_json::from_str(&places)?,
        })
    })
    .transpose()
}

/// The branch is written down where its owner sees it, or nowhere.
pub(super) fn settled(db: &Connection, space: &str) -> Result<()> {
    db.execute("DELETE FROM landings WHERE space=?", [space])?;
    Ok(())
}

/// A delivery that was cut off, as the repositories show it now. None while
/// someone is at work on it, or when `delivered` already tells of it.
pub(super) fn unfinished(
    db: &Connection,
    space: &str,
    delivered: Option<&Delivered>,
) -> Result<Option<Unfinished>> {
    let Some(landing) = landing(db, space)? else {
        return Ok(None);
    };
    if delivered.is_some_and(|d| d.branch == landing.branch && d.places == landing.places)
        || space::try_lock(&dir(space)?)?.is_none()
    {
        return Ok(None);
    }
    let all = linked(db, load(db, space)?.project)?;
    let name = format!("refs/heads/{}", landing.branch);
    let (mut with, mut without) = (vec![], vec![]);
    for p in &landing.places {
        let has = all
            .iter()
            .find(|l| l.at == p.at)
            .is_some_and(|l| tip(&l.root, &name).is_ok_and(|t| t.as_ref() == Some(&p.commit)));
        let shown = if p.at.is_empty() { &all[0].name } else { &p.at };
        if has { &mut with } else { &mut without }.push(shown.clone());
    }
    Ok((!with.is_empty()).then_some(Unfinished {
        branch: landing.branch,
        with,
        without,
    }))
}

pub(super) struct Landed {
    pub commit: String,
    pub places: Vec<Place>,
}

/// Add one new branch to each linked repository that a change touches, with
/// one commit for each checkpoint that changes it, on top of the commit its
/// copy started from. Nothing that exists there is changed. Either all of them
/// have the branch in the end or none has. Repeating this finds the branches
/// in place. With several repositories the caller calls `settled` once the
/// result is written down.
pub(super) fn deliver(
    db: &Connection,
    id: &str,
    commits: &[Commit],
    branch: &str,
) -> Result<Landed> {
    let dir = dir(id)?;
    let _writer = lock(&dir)?;
    let space = load(db, id)?;
    let shares = shares(db, &space, commits)?;
    let name = format!("refs/heads/{branch}");
    let places: Vec<Place> = if space.members.is_empty() {
        vec![]
    } else {
        shares
            .iter()
            .map(|s| Place {
                at: s.at.clone(),
                commit: s.tip().to_owned(),
            })
            .collect()
    };
    let earlier = landing(db, id)?;
    if let Some(l) = &earlier
        && (l.branch != branch || l.places != places)
        && let Some(cut) = unfinished_under(db, &space, l)?
    {
        return Err(format!("Adding branch {} was interrupted, and it is in {}. Take it back before you add this one.", cut.branch, whereabouts(cut.with.iter().map(String::as_str))).into());
    }
    let mut new = vec![];
    for s in &shares {
        match tip(&s.root, &name)? {
            Some(at) if at == s.tip() => {}
            Some(_) if shares.len() == 1 && s.at.is_empty() => {
                return Err(
                    "The linked repository already has a branch with that name. Choose another."
                        .into(),
                );
            }
            Some(_) => {
                return Err(format!(
                    "{} already has a branch with that name. Choose another. Nothing was added.",
                    s.name()
                )
                .into());
            }
            None => new.push(s),
        }
    }
    for s in &new {
        let pack = Call::new(&[
            "pack-objects",
            "--stdout",
            "--revs",
            "-q",
            "--no-reuse-delta",
        ])
        .source(&s.root)
        .space(&dir)
        .env(&BORROW)
        .input(format!("{}\n^{}\n", s.tip(), s.base).as_bytes())
        .limit(64 * 1024 * 1024)
        .seconds(120)
        .run()
        .map_err(|_| LARGE)?;
        Call::new(&["unpack-objects", "-q", "--strict"])
            .source(&s.root)
            .adding()
            .env(SOURCE)
            .input(&pack)
            .seconds(120)
            .run()
            .map_err(|_| LARGE)?;
    }
    if shares.len() > 1 {
        db.execute(
            "INSERT OR REPLACE INTO landings(space,branch,places,at) VALUES(?,?,?,?)",
            params![id, branch, serde_json::to_string(&places)?, now()],
        )?;
    }
    // A branch this same delivery added before it was cut off is taken back
    // with the others. One that was there without any record of it is not.
    let resumed = earlier.is_some_and(|l| l.branch == branch && l.places == places);
    let mut added: Vec<&Share> = if resumed {
        let old = |s: &&Share| !new.iter().any(|n| n.at == s.at);
        shares.iter().filter(old).collect()
    } else {
        vec![]
    };
    for s in &new {
        let Err(why) = point(&s.root, &name, s.tip()) else {
            added.push(s);
            continue;
        };
        if shares.len() == 1 {
            return Err(why);
        }
        // Git may have made it and only the answer was lost.
        added.push(s);
        let stuck: Vec<String> = added
            .iter()
            .filter(|a| match tip(&a.root, &name) {
                Ok(Some(at)) if at == a.tip() => unpoint(&a.root, &name, a.tip()).is_err(),
                Ok(_) => false,
                Err(_) => true,
            })
            .map(|a| a.name())
            .collect();
        if stuck.is_empty() {
            settled(db, id)?;
            return Err(format!(
                "{} did not take the branch, so it was added to no repository. {why}",
                s.name()
            )
            .into());
        }
        return Err(format!("{} did not take the branch, and it could not be taken back from {}. Add it again to finish, or take it back. {why}", s.name(), stuck.join(", ")).into());
    }
    Ok(Landed {
        commit: shares[0].tip().to_owned(),
        places,
    })
}

/// `unfinished`, for the one who holds the copy.
fn unfinished_under(
    db: &Connection,
    space: &Space,
    landing: &Landing,
) -> Result<Option<Unfinished>> {
    let all = linked(db, space.project)?;
    let name = format!("refs/heads/{}", landing.branch);
    let (mut with, mut without) = (vec![], vec![]);
    for p in &landing.places {
        let Some(l) = all.iter().find(|l| l.at == p.at) else {
            continue;
        };
        let has = tip(&l.root, &name)?.as_ref() == Some(&p.commit);
        let shown = if p.at.is_empty() { &l.name } else { &p.at };
        if has { &mut with } else { &mut without }.push(shown.clone());
    }
    Ok((!with.is_empty()).then_some(Unfinished {
        branch: landing.branch.clone(),
        with,
        without,
    }))
}

/// What a cut off delivery left, so it can be taken back like a whole one.
pub(super) fn begun(db: &Connection, space: &str) -> Result<Option<Delivered>> {
    Ok(landing(db, space)?.map(|l| Delivered {
        commit: l
            .places
            .first()
            .map_or_else(String::new, |p| p.commit.clone()),
        branch: l.branch,
        places: l.places,
        at: 0,
    }))
}

/// Remove a delivered branch from every repository that has it, while each
/// still points where Formation left it. False when it is already gone from
/// all. When one cannot be removed, the others keep theirs.
pub(super) fn undeliver(db: &Connection, id: &str, there: &Delivered) -> Result<bool> {
    let space = load(db, id)?;
    let all = linked(db, space.project)?;
    let name = format!("refs/heads/{}", there.branch);
    let several = there.places.len() > 1;
    let places = if there.places.is_empty() {
        vec![(all[0].root.clone(), String::new(), there.commit.clone())]
    } else {
        there
            .places
            .iter()
            .map(|p| {
                let link = all.iter().find(|l| l.at == p.at).ok_or_else(|| {
                    format!("{} is no longer one of this project's repositories. Add it again, or remove the branch yourself.", p.at)
                })?;
                Ok((link.root.clone(), p.at.clone(), p.commit.clone()))
            })
            .collect::<Result<Vec<_>>>()?
    };
    let mut found = vec![];
    for (root, at, commit) in places {
        match tip(&root, &name)? {
            None => continue,
            Some(now) if now != commit => {
                return Err(if several {
                    format!("That branch has moved in {at} since Formation made it, so it was left alone everywhere. Remove it yourself if you no longer want it.")
                } else {
                    "That branch has moved since Formation made it, so it was left alone. Remove it yourself if you no longer want it.".into()
                }
                .into());
            }
            Some(_) => {}
        }
        if space::in_use(&root.join(".git"), &name)? {
            return Err(format!(
                "A worktree{} is on that branch. Switch it to another branch first. Nothing was removed.",
                if several { format!(" of {at}") } else { String::new() }
            )
            .into());
        }
        found.push((root, at, commit));
    }
    for (i, (root, at, commit)) in found.iter().enumerate() {
        let Err(why) = unpoint(root, &name, commit) else {
            continue;
        };
        if !several {
            return Err(why);
        }
        let lost: Vec<&str> = found[..i]
            .iter()
            .filter(|(root, _, commit)| point(root, &name, commit).is_err())
            .map(|(_, at, _)| at.as_str())
            .collect();
        return Err(if lost.is_empty() {
            format!("The branch could not be removed from {at}, so every repository still has it. Look at it there, or remove it yourself with git branch -D.")
        } else {
            format!("The branch could not be removed from {at}, and it is already gone from {}. Take it back again to finish.", lost.join(", "))
        }
        .into());
    }
    Ok(!found.is_empty())
}

/// Refuse to forget a copy while its branch is in only some repositories.
pub(super) fn whole(db: &Connection, id: &str) -> Result<()> {
    let Some(l) = landing(db, id)? else {
        return Ok(());
    };
    match unfinished_under(db, &load(db, id)?, &l)? {
        Some(cut) if !cut.without.is_empty() => Err(cut.said().into()),
        _ => Ok(()),
    }
}

/// Copies this project's run and its new parts hold the same repositories.
pub(super) fn inherit(db: &Connection, from: &str, to: &str) -> Result<()> {
    keep(db, to, &members(db, from)?)
}

#[cfg(test)]
mod tests;
