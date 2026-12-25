//! Team definitions are revisioned values. No team stores a project directory,
//! client session, provider login, tool binding or spending authority.
use super::*;
use rusqlite::Row;

fn edition(row: &Row<'_>) -> rusqlite::Result<Edition> {
    Ok(Edition {
        id: row.get(0)?,
        version: row.get(1)?,
        name: row.get(2)?,
        previous: row.get(3)?,
        latest: row.get(4)?,
    })
}

const LOOKUP: &str = "SELECT t.id,t.version,t.name,
         (SELECT id FROM teams p WHERE p.project=t.project AND p.family=t.family AND p.version=t.version-1),
         (SELECT id FROM teams f WHERE f.project=t.project AND f.family=t.family ORDER BY version DESC LIMIT 1),
         t.definition,t.family
     FROM teams t WHERE t.project=?1";

pub(super) fn list(db: &Connection, project: i64) -> Result<Vec<Edition>> {
    let mut q = db.prepare(&format!("{LOOKUP} AND NOT EXISTS(
         SELECT 1 FROM teams f WHERE f.project=t.project AND f.family=t.family AND f.version>t.version)
         ORDER BY t.id DESC"))?;
    Ok(q.query_map([project], edition)?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn get(db: &Connection, project: i64, id: i64) -> Result<(Edition, Team, String)> {
    let (info, text, family) = db
        .query_row(
            &format!("{LOOKUP} AND t.id=?2"),
            params![project, id],
            |r| Ok((edition(r)?, r.get::<_, String>(5)?, r.get(6)?)),
        )
        .map_err(|_| "Team version unavailable in this project. Refresh Develop.")?;
    let team: Team = serde_json::from_str(&text).map_err(|_| "Invalid saved team.")?;
    validate_team(&team)?;
    if team.name != info.name {
        return Err("Invalid team name in storage.".into());
    }
    Ok((info, team, family))
}

pub(super) fn version(db: &Connection, project: i64, id: i64) -> Result<View> {
    let (edition, team, _) = get(db, project, id)?;
    Ok(View::Version { edition, team })
}

pub(super) fn save(
    db: &mut Connection,
    project: i64,
    parent: Option<i64>,
    team: Team,
) -> Result<View> {
    validate_team(&team)?;
    let tx = db.transaction()?;
    let (family, number) = if let Some(id) = parent {
        let (info, old, family) = get(&tx, project, id)?;
        if info.latest != id {
            return Err("This team changed. Open the latest version or duplicate it.".into());
        }
        if old == team {
            return Err("No team changes to save.".into());
        }
        (
            family,
            info.version.checked_add(1).ok_or("Invalid team version.")?,
        )
    } else {
        (protocol::nonce()?, 1)
    };
    if tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM teams t WHERE project=?1 AND name=?2 COLLATE NOCASE AND family!=?3
           AND NOT EXISTS (SELECT 1 FROM teams f WHERE f.project=t.project AND f.family=t.family AND f.version>t.version))",
        params![project, team.name, family], |r| r.get::<_,bool>(0))? {
        return Err("Another team has this name. Give the copy a new name.".into());
    }
    tx.execute(
        "INSERT INTO teams(project,family,version,name,definition) VALUES(?,?,?,?,?)",
        params![
            project,
            family,
            number,
            team.name,
            serde_json::to_string(&team)?
        ],
    )?;
    let view = version(&tx, project, tx.last_insert_rowid())?;
    tx.commit()?;
    Ok(view)
}

pub(super) fn delete(db: &mut Connection, project: i64, latest: i64, name: &str) -> Result<()> {
    let tx = db.transaction()?;
    let (info, _, family) = get(&tx, project, latest)?;
    if latest != info.latest || name != info.name {
        return Err("Check the team name and latest version before deleting.".into());
    }
    tx.execute(
        "DELETE FROM teams WHERE project=? AND family=?",
        params![project, family],
    )?;
    tx.commit()?;
    Ok(())
}

pub(super) fn check(db: &Connection) -> Result<()> {
    let mut q = db.prepare("SELECT name,definition FROM teams")?;
    let mut rows = q.query([])?;
    while let Some(r) = rows.next()? {
        let team: Team = serde_json::from_str(&r.get::<_, String>(1)?)?;
        validate_team(&team)?;
        if r.get::<_, String>(0)? != team.name {
            return Err("Invalid saved team.".into());
        }
    }
    if db.prepare("SELECT 1 FROM teams GROUP BY project,family HAVING min(version)!=1 OR max(version)!=count(*) OR length(family)!=32 OR family GLOB '*[^0-9a-f]*' LIMIT 1")?.exists([])? {
        return Err("Incomplete team history.".into());
    }
    Ok(())
}
