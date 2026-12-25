//! Only an explicit project edit changes the current goal. No model response
//! or imported role can select a goal or change the development policy.
use super::*;
use rusqlite::OptionalExtension;

const CHANGED: &str = "Project goals changed. Reload the goals before continuing.";
const INVALID: &str = "Invalid saved project goals.";

// Bind a synthetic timing report to the exact claim and target it measured.
// This detects accidental reuse. It is not authority or a signature.
pub(super) fn check_trial(g: &Goal, target: Target) -> Result<()> {
    if let Some(t) = &g.synthetic_trial {
        let scope = serde_json::to_vec(&(
            "formation.synthetic-trial/1",
            target,
            g.workload,
            &g.outcome,
            &g.verify,
            &g.feedback,
            &t.report_sha256,
            t.pairs,
            t.rust_ns,
            t.rattle_ns,
            t.upper_ratio_bp,
            t.minimum_gain_bp,
        ))?;
        if snapshot::hash(&scope) != t.scope_sha256 {
            return Err("The comparison no longer matches the goal. Clear it or remeasure.".into());
        }
    }
    Ok(())
}

fn encode(plan: &GoalPlan) -> Result<String> {
    plan.validate()?;
    for g in &plan.goals {
        check_trial(g, plan.target)?;
    }
    let raw = serde_json::to_string(plan)?;
    if raw.len() > 49152 {
        return Err("Shorten the project goals to fit in 48 KiB.".into());
    }
    Ok(raw)
}

fn digest(project: i64, revision: i64, raw: &str) -> Result<String> {
    Ok(snapshot::hash(&serde_json::to_vec(&(
        "formation.goals/1",
        project,
        revision,
        raw,
    ))?))
}

pub(crate) fn read(db: &Connection, project: i64) -> Result<GoalBook> {
    let row: Option<(i64, String, String)> = db
        .query_row(
            "SELECT revision,document,digest FROM project_goals WHERE project=?",
            [project],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((revision, raw, hash)) = row else {
        return Ok(GoalBook::default());
    };
    if revision < 1 || raw.len() > 49152 || digest(project, revision, &raw)? != hash {
        return Err(INVALID.into());
    }
    let plan: GoalPlan = serde_json::from_str(&raw).map_err(|_| INVALID)?;
    if encode(&plan)? != raw {
        return Err(INVALID.into());
    }
    Ok(GoalBook { revision, plan })
}

/// Keep project names, inactive goals, instructions and unrelated fields off a
/// compact surface. This is a private local read, never a grant to relay data.
pub(super) fn brief(db: &Store, project: i64, detail: Option<GoalRead>) -> Result<View> {
    scope(db, project)?;
    let GoalBook { revision, plan } = read(&db.db, project)?;
    let focus = plan.focus();
    let detail = if let Some(request) = detail {
        if request.revision != revision {
            return Err("Goal changed. Refresh the goal status.".into());
        }
        let goal = plan.current().ok_or("No goal selected for handoffs.")?;
        let text = match request.field {
            GoalField::Outcome => &goal.outcome,
            GoalField::Verify => &goal.verify,
            GoalField::Feedback => &goal.feedback,
        };
        Some(GoalDetail {
            field: request.field,
            text: text.clone(),
        })
    } else {
        None
    };
    Ok(View::GoalBrief {
        project,
        revision,
        focus,
        detail,
    })
}

pub(super) fn save(db: &mut Store, project: i64, previous: i64, plan: GoalPlan) -> Result<View> {
    scope(db, project)?;
    let tx = db.db.transaction()?;
    let revision = write(&tx, project, previous, &plan)?;
    tx.commit()?;
    Ok(View::Goals {
        project,
        book: GoalBook { revision, plan },
    })
}

pub(crate) fn write(
    tx: &rusqlite::Transaction<'_>,
    project: i64,
    previous: i64,
    plan: &GoalPlan,
) -> Result<i64> {
    let raw = encode(plan)?;
    let old = read(tx, project)?;
    if old.revision != previous {
        return Err(CHANGED.into());
    }
    let revision = previous.checked_add(1).ok_or(CHANGED)?;
    let hash = digest(project, revision, &raw)?;
    tx.execute(
        "INSERT INTO project_goals(project,revision,document,digest) VALUES(?,?,?,?)
        ON CONFLICT(project) DO UPDATE SET revision=excluded.revision,
        document=excluded.document,digest=excluded.digest",
        params![project, revision, raw, hash],
    )?;
    Ok(revision)
}

pub(super) fn selected(db: &Connection, draft: &Draft) -> Result<Option<GoalContext>> {
    let book = read(db, draft.project)?;
    if draft.goals_revision != (book.revision > 0).then_some(book.revision) {
        return Err(CHANGED.into());
    }
    Ok(GoalContext::selected(&book.plan))
}

pub(super) fn check(db: &Connection) -> Result<()> {
    let mut rows = db.prepare("SELECT project FROM project_goals")?;
    for id in rows.query_map([], |row| row.get::<_, i64>(0))? {
        read(db, id?)?;
    }
    Ok(())
}
