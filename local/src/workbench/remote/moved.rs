//! A run as it moves between two ledgers.
//!
//! The rows travel by column name and the files as Git packs, so each side
//! stores exactly what the other had. Coming home, history that was already
//! here is never replaced: new journal lines, checkpoints and results are
//! added after it, and the preserved patch is made again from the files.
use super::{
    super::{
        MIGRATIONS, attach, cycle, looks, now, parts, repos,
        runner::{self, readable},
        space,
    },
    wire::{Parcel, Row},
};
use crate::{Result, bench::*, snapshot};
use rusqlite::{Connection, ToSql, TransactionBehavior, params, types::ValueRef};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::DirBuilderExt,
};

#[cfg(test)]
mod held_tests;
#[cfg(test)]
mod left_tests;

const BAD: &str = "What came back does not belong to this run.";
/// Marks a result that was measured before the run left.
const HOME: &str = "~";

fn rows(db: &Connection, sql: &str, run: &str) -> Result<Vec<Row>> {
    let mut q = db.prepare(sql)?;
    let names: Vec<String> = q.column_names().map(str::to_owned).collect();
    let mut found = q.query([run])?;
    let mut out = vec![];
    while let Some(row) = found.next()? {
        let mut cells = Row::new();
        for (i, name) in names.iter().enumerate() {
            let value = match row.get_ref(i)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => n.into(),
                ValueRef::Text(t) => std::str::from_utf8(t)?.into(),
                _ => return Err("This run cannot be moved.".into()),
            };
            cells.insert(name.clone(), value);
        }
        out.push(cells);
    }
    Ok(out)
}

/// Add one row. The column names are this ledger's own, never the sender's.
fn insert(db: &Connection, table: &str, row: &Row) -> Result<i64> {
    let names: Vec<String> = db
        .prepare(&format!("PRAGMA table_info({table})"))?
        .query_map([], |r| r.get(1))?
        .collect::<rusqlite::Result<_>>()?;
    if row.keys().any(|k| !names.contains(k)) {
        return Err(BAD.into());
    }
    let mut values: Vec<Box<dyn ToSql>> = vec![];
    for value in row.values() {
        values.push(match value {
            Value::Null => Box::new(None::<i64>),
            Value::String(t) => Box::new(t.clone()),
            Value::Number(n) => Box::new(n.as_i64().ok_or(BAD)?),
            _ => return Err(BAD.into()),
        });
    }
    let columns: Vec<&str> = row.keys().map(String::as_str).collect();
    let marks = vec!["?"; columns.len()].join(",");
    db.execute(
        &format!("INSERT INTO {table}({}) VALUES({marks})", columns.join(",")),
        rusqlite::params_from_iter(values.iter()),
    )?;
    Ok(db.last_insert_rowid())
}

fn text<'a>(row: &'a Row, key: &str) -> Result<&'a str> {
    row.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| BAD.into())
}

fn number(row: &Row, key: &str) -> Result<i64> {
    row.get(key)
        .and_then(Value::as_i64)
        .ok_or_else(|| BAD.into())
}

fn object<'a>(row: &'a Row, key: &str) -> Result<&'a str> {
    let id = text(row, key)?;
    if !hex(id, &[40, 64]) {
        return Err(BAD.into());
    }
    Ok(id)
}

/// Point a run's memory at the results' new numbers. A number without a new
/// one is dropped where that is allowed and refused where it is not.
fn renumber(value: &mut Value, ids: &BTreeMap<i64, i64>) -> Result<()> {
    match value {
        Value::Array(items) => items.iter_mut().try_for_each(|v| renumber(v, ids))?,
        Value::Object(fields) => {
            for (key, value) in fields {
                match (key.as_str(), value.as_i64()) {
                    ("before_result" | "after_result", Some(old)) => {
                        *value = ids.get(&old).map_or(Value::Null, |n| (*n).into());
                    }
                    ("result", Some(old)) => {
                        *value = (*ids.get(&old).ok_or("A result of this run is missing.")?).into();
                    }
                    _ => renumber(value, ids)?,
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// Every name of a checkpoint in a run's memory must be one, because Git is
/// asked for it later.
fn plain_names(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().all(plain_names),
        Value::Object(fields) => fields.iter().all(|(key, value)| {
            let name = matches!(key.as_str(), "head" | "frozen" | "checkpoint");
            match value.as_str() {
                Some(id) if name => id.is_empty() || hex(id, &[40, 64]),
                _ => plain_names(value),
            }
        }),
        _ => true,
    }
}

/// The checkpoints a copy needs so that nothing in its history is lost.
fn checkpoints(parcel: &Parcel, id: &str) -> Result<Vec<String>> {
    let mut wanted = BTreeSet::new();
    for row in &parcel.spaces {
        if text(row, "id")? == id {
            wanted.insert(object(row, "head")?.to_owned());
            wanted.insert(object(row, "origin")?.to_owned());
        }
    }
    for row in &parcel.marks {
        if text(row, "space")? == id {
            wanted.insert(object(row, "checkpoint")?.to_owned());
            wanted.insert(object(row, "parent")?.to_owned());
        }
    }
    for row in &parcel.runs {
        if text(row, "space")? == id {
            let memo: Value = serde_json::from_str(text(row, "memo")?)?;
            for at in ["/frozen", "/kept/head"] {
                if let Some(c) = memo.pointer(at).and_then(Value::as_str)
                    && !c.is_empty()
                {
                    wanted.insert(c.to_owned());
                }
            }
        }
    }
    Ok(wanted.into_iter().collect())
}

/// The commits of each copy of a run that this ledger knows.
pub(super) fn known(db: &Connection, run: &str) -> Result<BTreeMap<String, Vec<String>>> {
    let parcel = read(db, run, "")?;
    let mut found = BTreeMap::new();
    for row in &parcel.spaces {
        let id = text(row, "id")?.to_owned();
        let held = space::holds(&space::dir(&id)?, &checkpoints(&parcel, &id)?);
        found.insert(id, held);
    }
    Ok(found)
}

fn read(db: &Connection, run: &str, trip: &str) -> Result<Parcel> {
    const OF: &str = "(SELECT space FROM runs WHERE id=?1 OR whole=?1)";
    let of = |sql: &str| rows(db, &sql.replace("$of", OF), run);
    Ok(Parcel {
        schema: MIGRATIONS.len() as i64,
        run: run.to_owned(),
        trip: trip.to_owned(),
        identity: String::new(),
        grant: None,
        spaces: of("SELECT * FROM spaces WHERE id IN $of")?,
        marks: of("SELECT * FROM marks WHERE space IN $of ORDER BY space,seq")?,
        // A result that is not settled stays with the computer that has it.
        checks: of("SELECT * FROM checks WHERE space IN $of AND settled=1 ORDER BY id")?,
        runs: of("SELECT * FROM runs WHERE id=?1 OR whole=?1 ORDER BY whole IS NOT NULL,part")?,
        steps: of(
            "SELECT * FROM steps WHERE run IN (SELECT id FROM runs WHERE id=?1 OR whole=?1) ORDER BY run,seq",
        )?,
        packs: vec![],
        attached: vec![],
        pictures: vec![],
    })
}

/// A run, its parts and the files the other side does not have. The caller
/// knows that nothing works on it.
pub(super) fn pack(
    db: &Connection,
    run: &str,
    trip: &str,
    known: &BTreeMap<String, Vec<String>>,
    grant: bool,
) -> Result<(Parcel, Vec<u8>)> {
    let project = cycle::load(db, run)?.project;
    let mut parcel = read(db, run, trip)?;
    parcel.identity = db.query_row(
        "SELECT identity FROM links WHERE project=?",
        [project],
        |r| r.get(0),
    )?;
    if grant {
        parcel.grant = runner::saved(db, project)?.map(|s| s.runner);
        parcel.attached = attach::pack(&cycle::load(db, run)?.policy)?;
    }
    let mut bytes = vec![];
    let mut packs = vec![];
    for row in &parcel.spaces {
        let id = text(row, "id")?.to_owned();
        let dir = space::dir(&id)?;
        let have = known
            .get(&id)
            .map_or_else(Vec::new, |k| space::holds(&dir, k));
        let wanted: Vec<String> = space::holds(&dir, &checkpoints(&parcel, &id)?)
            .into_iter()
            .filter(|c| !have.contains(c))
            .collect();
        let pack = if wanted.is_empty() {
            vec![]
        } else {
            space::bundle(&dir, &wanted, &have)?
        };
        if (bytes.len() + pack.len()) as u64 > super::wire::MAX_BLOB {
            return Err("This run and its parts are too large to move.".into());
        }
        packs.push((id, pack.len()));
        bytes.extend(pack);
    }
    parcel.packs = packs;
    // A picture that no longer fits stays behind. Its description does not.
    for row in &parcel.checks {
        let id = text(row, "space")?.to_owned();
        let shots: Vec<Shot> = serde_json::from_str(text(row, "looks")?)?;
        for shot in shots {
            if parcel
                .pictures
                .iter()
                .any(|(i, s, _)| *i == id && *s == shot.sha256)
            {
                continue;
            }
            if let Some(png) = looks::read(&space::dir(&id)?, &shot.sha256)
                && (bytes.len() + png.len()) as u64 <= super::wire::MAX_BLOB
            {
                parcel.pictures.push((id.clone(), shot.sha256, png.len()));
                bytes.extend(png);
            }
        }
    }
    Ok((parcel, bytes))
}

/// Put the files in place. Nothing refers to them until the rows do.
fn unpack(parcel: &Parcel, bytes: &[u8]) -> Result<()> {
    let mut rest = bytes;
    for (id, len) in &parcel.packs {
        let row = parcel
            .spaces
            .iter()
            .find(|r| text(r, "id").is_ok_and(|i| i == id))
            .ok_or(BAD)?;
        let (pack, after) = rest.split_at_checked(*len).ok_or(BAD)?;
        rest = after;
        let dir = space::dir(id)?;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)?;
        let _writer = space::lock(&dir)?;
        space::receive(&dir, object(row, "head")?, pack)?;
    }
    for (id, sha, len) in &parcel.pictures {
        if !parcel.packs.iter().any(|(i, _)| i == id) {
            return Err(BAD.into());
        }
        let (png, after) = rest.split_at_checked(*len).ok_or(BAD)?;
        rest = after;
        // One that is not what it says is left out, and shows as missing.
        looks::keep(
            &space::dir(id)?,
            &BTreeMap::from([(sha.clone(), png.to_vec())]),
        );
    }
    if !rest.is_empty() || parcel.packs.len() != parcel.spaces.len() {
        return Err(BAD.into());
    }
    Ok(())
}

/// Take in a run that came from its owner's computer.
pub(super) fn settle_in(db: &mut Connection, mut parcel: Parcel, bytes: &[u8]) -> Result<()> {
    if parcel.schema != MIGRATIONS.len() as i64 {
        return Err(
            "Formation there is another version. Use the same version on both computers to move a run."
                .into(),
        );
    }
    let grant = parcel
        .grant
        .take()
        .ok_or("Save a runner for this project first.")?;
    validate_runner(&grant)?;
    super::portable(&grant)?;
    let first = parcel.runs.first().ok_or(BAD)?;
    if text(first, "id")? != parcel.run || !hex(&parcel.identity, &[40, 64]) {
        return Err(BAD.into());
    }
    let project = number(first, "project")?;
    attach::unpack(&parcel.attached)?;
    unpack(&parcel, bytes)?;
    let body = serde_json::to_string(&grant)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute(
        "INSERT INTO links(project,root,identity,linked) VALUES(?1,?2,?3,?4) ON CONFLICT(project) DO UPDATE SET identity=?3",
        params![
            project,
            // The linked repository is not on this computer.
            format!("/formation/elsewhere/{project}"),
            parcel.identity,
            now()
        ],
    )?;
    tx.execute(
        "INSERT INTO runners(project,revision,digest,body,saved) VALUES(?1,1,?2,?3,?4)
         ON CONFLICT(project) DO UPDATE SET revision=revision+1,digest=?2,body=?3,saved=?4",
        params![project, snapshot::hash(body.as_bytes()), body, now()],
    )?;
    for row in &parcel.spaces {
        insert(&tx, "spaces", row)?;
    }
    for row in &parcel.marks {
        insert(&tx, "marks", row)?;
    }
    let mut ids = BTreeMap::new();
    for row in &mut parcel.checks {
        let old = number(row, "id")?;
        row.remove("id");
        row.insert("place".into(), Value::Null);
        if text(row, "placed")?.is_empty() {
            row.insert("placed".into(), HOME.into());
        }
        ids.insert(old, insert(&tx, "checks", row)?);
    }
    for row in &mut parcel.runs {
        let mut memo: Value = serde_json::from_str(text(row, "memo")?)?;
        renumber(&mut memo, &ids)?;
        row.insert("memo".into(), memo.to_string().into());
        insert(&tx, "runs", row)?;
    }
    for row in &parcel.steps {
        insert(&tx, "steps", row)?;
    }
    tx.commit()?;
    Ok(())
}

/// Take a run back in. Everything here came from another computer and is
/// checked against what this one already knows.
pub(super) fn come_home(
    db: &mut Connection,
    parcel: Parcel,
    bytes: &[u8],
    machine: i64,
    name: &str,
    note: &str,
) -> Result<()> {
    let whole = cycle::load(db, &parcel.run)?;
    let base = space::load(db, &whole.space)?.base;
    if parcel.schema != MIGRATIONS.len() as i64 {
        return Err("Formation there is another version now.".into());
    }
    let mine: BTreeSet<String> = parts::ids(db, &whole.id)?
        .into_iter()
        .chain([whole.id.clone()])
        .collect();
    // Which copies this run may speak about, and which of them are new.
    let (mut spaces, mut fresh) = (BTreeMap::new(), BTreeSet::new());
    for row in &parcel.runs {
        let (id, copy) = (text(row, "id")?, text(row, "space")?);
        if !hex(id, &[32]) || !hex(copy, &[32]) {
            return Err(BAD.into());
        }
        if mine.contains(id) {
            if cycle::load(db, id)?.space != copy {
                return Err(BAD.into());
            }
        } else {
            let policy: Policy = serde_json::from_str(text(row, "policy")?)?;
            validate_policy(&policy)?;
            let fits = text(row, "whole")? == whole.id
                && number(row, "project")? == whole.project
                && policy.allow == whole.policy.allow
                && policy.attached == whole.policy.attached
                && whole.policy.deny.iter().all(|d| policy.deny.contains(d))
                && valid_goal(text(row, "goal")?)
                && cycle::load(db, id).is_err()
                && space::load(db, copy).is_err();
            if !fits {
                return Err(BAD.into());
            }
            fresh.insert(copy.to_owned());
        }
        if spaces.insert(copy.to_owned(), id.to_owned()).is_some() {
            return Err(BAD.into());
        }
    }
    if !spaces.contains_key(&whole.space) || spaces.len() != parcel.spaces.len() {
        return Err(BAD.into());
    }
    for row in &parcel.spaces {
        let known = spaces.contains_key(text(row, "id")?);
        if !known || object(row, "base")? != base || number(row, "project")? != whole.project {
            return Err(BAD.into());
        }
        object(row, "origin")?;
        object(row, "head")?;
    }
    unpack(&parcel, bytes)?;

    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for row in &parcel.spaces {
        let id = text(row, "id")?;
        if fresh.contains(id) {
            let mut row = row.clone();
            row.insert("branch".into(), Value::Null);
            insert(&tx, "spaces", &row)?;
            // What its folders are was never sent, and does not come back.
            repos::inherit(&tx, &whole.space, id)?;
        } else {
            tx.execute(
                "UPDATE spaces SET head=? WHERE id=?",
                params![object(row, "head")?, id],
            )?;
        }
    }
    for row in &parcel.marks {
        let id = text(row, "space")?;
        object(row, "checkpoint")?;
        object(row, "parent")?;
        if !spaces.contains_key(id) || !cycle::plain(text(row, "change")?, 128) {
            return Err(BAD.into());
        }
        let last: i64 = tx.query_row(
            "SELECT coalesce(max(seq),0) FROM marks WHERE space=?",
            [id],
            |r| r.get(0),
        )?;
        if number(row, "seq")? > last {
            let mut row = row.clone();
            let summary = readable(text(&row, "summary")?.as_bytes());
            row.insert("summary".into(), summary.into());
            insert(&tx, "marks", &row)?;
        }
    }
    let mut ids = BTreeMap::new();
    for row in &parcel.checks {
        let (old, copy) = (number(row, "id")?, text(row, "space")?);
        if !spaces.contains_key(copy) {
            return Err(BAD.into());
        }
        // A result that was here before the run left is this ledger's own.
        let own: Option<i64> = tx
            .prepare("SELECT id FROM checks WHERE space=? AND unit=?")?
            .query_map([copy, text(row, "unit")?], |r| r.get(0))?
            .next()
            .transpose()?;
        if let Some(own) = own {
            ids.insert(old, own);
            continue;
        }
        let detail: Detail = serde_json::from_str(text(row, "detail")?)?;
        if !text(row, "placed")?.is_empty()
            || Outcome::parse(text(row, "outcome")?).is_none_or(|o| o == Outcome::Running)
            || !valid_check_name(text(row, "name")?)
            || !hex(text(row, "command")?, &[64])
        {
            return Err(BAD.into());
        }
        object(row, "checkpoint")?;
        let mut new = row.clone();
        new.remove("id");
        let detail = Detail {
            reason: super::link::sentence(&detail.reason),
            ..detail
        };
        new.insert("detail".into(), serde_json::to_string(&detail)?.into());
        let output = readable(text(row, "output")?.as_bytes());
        new.insert("output".into(), output.into());
        let shots = looks::safe(serde_json::from_str(text(row, "looks")?)?);
        new.insert("looks".into(), serde_json::to_string(&shots)?.into());
        new.insert("place".into(), machine.into());
        new.insert("placed".into(), name.into());
        ids.insert(old, insert(&tx, "checks", &new)?);
    }
    for row in &parcel.runs {
        let id = text(row, "id")?;
        let mut memo: Value = serde_json::from_str(text(row, "memo")?)?;
        if !plain_names(&memo) || memo.get("delivered").is_some_and(|d| !d.is_null()) {
            return Err(BAD.into());
        }
        // The owner's rules are theirs, whatever another computer sends back.
        let fields = memo.as_object_mut().ok_or(BAD)?;
        fields.remove("rules");
        fields.remove("unruled");
        if id == whole.id && !whole.memo.rules.is_empty() {
            fields.insert("rules".into(), serde_json::to_value(&whole.memo.rules)?);
        }
        renumber(&mut memo, &ids)?;
        let state = RunState::parse(text(row, "state")?).ok_or(BAD)?;
        Stage::parse(text(row, "stage")?).ok_or(BAD)?;
        remake(&tx, text(row, "space")?, state, &mut memo)?;
        // Read once as what it must be.
        let _: cycle::Memo = serde_json::from_value(memo.clone())?;
        let memo = memo.to_string();
        if mine.contains(id) {
            tx.execute(
                "UPDATE runs SET cursor=?,state=?,stage=?,attempt=?,memo=?,updated=? WHERE id=?",
                params![
                    number(row, "cursor")?,
                    state.code(),
                    text(row, "stage")?,
                    number(row, "attempt")?,
                    memo,
                    now(),
                    id
                ],
            )?;
        } else {
            let mut new = row.clone();
            new.insert("memo".into(), memo.into());
            insert(&tx, "runs", &new)?;
        }
    }
    let last = |id: &str| -> Result<i64> {
        Ok(tx.query_row(
            "SELECT coalesce(max(seq),0) FROM steps WHERE run=?",
            [id],
            |r| r.get(0),
        )?)
    };
    for row in &parcel.steps {
        let id = text(row, "run")?;
        if !spaces.values().any(|r| r == id) || Stage::parse(text(row, "stage")?).is_none() {
            return Err(BAD.into());
        }
        if number(row, "seq")? > last(id)? {
            let mut row = row.clone();
            let summary = readable(text(&row, "summary")?.as_bytes());
            row.insert("summary".into(), summary.into());
            insert(&tx, "steps", &row)?;
        }
    }
    let mut line = format!("Came back from {name}.");
    if !note.is_empty() {
        line.push(' ');
        line.push_str(note);
    }
    super::jot(&tx, &whole.id, &line)?;
    tx.execute("DELETE FROM away WHERE run=?", [&whole.id])?;
    tx.commit()?;
    Ok(())
}

/// Make the preserved patch again from the files that came back. A finished
/// run whose patch is not what its files say is refused.
fn remake(db: &Connection, copy: &str, state: RunState, memo: &mut Value) -> Result<()> {
    if state != RunState::Verified {
        return Ok(());
    }
    let View::Patch {
        head,
        files,
        patch,
        sha256,
        ..
    } = space::patch(db, copy)?
    else {
        return Err(BAD.into());
    };
    let kept = memo.get_mut("kept").filter(|k| k.is_object()).ok_or(BAD)?;
    let said = |key: &str| kept.get(key).and_then(Value::as_str);
    if said("head") != Some(&head) || said("sha256") != Some(&sha256) {
        return Err("The patch that came back is not what its files say.".into());
    }
    kept["files"] = serde_json::to_value(files)?;
    kept["patch"] = patch.into();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_runs_memory_follows_its_results_to_their_new_numbers() {
        let ids = BTreeMap::from([(7, 70), (8, 80)]);
        let mut memo = json!({
            "table": [{"before_result": 7, "after_result": 9}],
            "undo": {"memo": {"rehearsed": [{"check": "result", "result": 8}]}},
            "consults": 7,
        });
        renumber(&mut memo, &ids).unwrap();
        assert_eq!(
            memo,
            json!({
                "table": [{"before_result": 70, "after_result": null}],
                "undo": {"memo": {"rehearsed": [{"check": "result", "result": 80}]}},
                "consults": 7,
            })
        );
        assert!(renumber(&mut json!({"result": 9}), &ids).is_err());
    }

    #[test]
    fn a_checkpoint_from_elsewhere_is_never_a_git_option() {
        let good = "a".repeat(40);
        assert!(plain_names(&json!({"frozen": "", "kept": {"head": good}})));
        assert!(!plain_names(&json!({"kept": {"head": "--output=x"}})));
        assert!(!plain_names(&json!({"portions": [{"head": "HEAD"}]})));
    }

    #[test]
    fn a_row_brings_no_column_names_of_its_own() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE t(a INTEGER,b TEXT) STRICT")
            .unwrap();
        let row = |v: Value| serde_json::from_value::<Row>(v).unwrap();
        assert_eq!(
            insert(&db, "t", &row(json!({"a": 1, "b": "x"}))).unwrap(),
            1
        );
        for bad in [
            json!({"a) VALUES(1);--": 1}),
            json!({"a": 1.5}),
            json!({"a": [1]}),
            json!({"a": "text"}),
        ] {
            assert!(insert(&db, "t", &row(bad)).is_err());
        }
    }
}
