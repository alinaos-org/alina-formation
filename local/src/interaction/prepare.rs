//! Generate the same bounded view for each surface. Values are labeled data,
//! separate from instructions. Only the trusted host sees these fields.
use super::{
    intent::safe,
    library::{Available, Current, Edit, Prepared},
    *,
};
use crate::protocol::{Command, develop::Goal as GoalRecord};
use rusqlite::{Connection, OptionalExtension};

fn part(label: &str, text: &str) -> Part {
    Part {
        label: label.to_owned(),
        text: text.to_owned(),
        pick: None,
    }
}
fn pages(fields: &mut Vec<Part>, previous: Option<Intent>, next: Option<Intent>) {
    for (pick, text) in [(previous, "Previous page"), (next, "Next page")] {
        if pick.is_some() {
            fields.push(Part {
                pick,
                ..part("Browse", text)
            });
        }
    }
}
fn result(title: &str, fields: Vec<Part>, note: &str) -> Prepared {
    Prepared {
        card: Card {
            title: title.into(),
            fields,
            note: note.into(),
        },
        change: None,
    }
}
fn review(mut prepared: Prepared, key: &'static str, edit: Edit) -> Prepared {
    prepared.change = Some((key, edit));
    prepared
}

pub(super) fn build(db: &Connection, now: Current, intent: &Intent) -> Answer<Prepared> {
    use Intent::*;
    let mut plan = now.book.plan;
    // A spoken title must identify exactly one goal. The first line also
    // supports named, multi-line outcomes saved in the desktop editor.
    let named;
    let intent = if let GoalNamed { name } | ChooseNamed { name } = intent {
        let mut matches = plan.goals.iter().enumerate().filter(|(_, g)| {
            g.outcome.lines().next().is_some_and(|line| {
                line.trim()
                    .trim_end_matches(['?', '.', '!'])
                    .eq_ignore_ascii_case(name.trim_end_matches(['?', '.', '!']))
            })
        });
        let number = matches.next().ok_or(Reason::Missing)?.0 as u8 + 1;
        if matches.next().is_some() {
            return Err(Reason::Ambiguous);
        }
        named = if matches!(intent, GoalNamed { .. }) {
            GoalAt { number }
        } else {
            Choose { number }
        };
        &named
    } else {
        intent
    };
    let active = plan.active;
    let current = || active.ok_or(Reason::Missing);
    let project = now.mark.project;
    let title = || -> Answer<Part> {
        safe(&now.name, 80)?;
        Ok(part("Project", &now.name))
    };
    let goal = |n: u8| -> Answer<usize> {
        n.checked_sub(1)
            .map(usize::from)
            .filter(|&i| i < plan.goals.len())
            .ok_or(Reason::Missing)
    };
    match intent {
        Status => {
            let message = match active {
                Some(i) => format!("Goal {} of {} selected", i + 1, plan.goals.len()),
                None if plan.goals.is_empty() => "No project goals".to_string(),
                None => "Goal guidance paused".to_string(),
            };
            return Ok(result(
                &message,
                vec![part("Revision", &now.book.revision.to_string())],
                "Guidance affects future handoffs only.",
            ));
        }
        Project => {
            return Ok(result(
                "Current project",
                vec![title()?],
                "Personal library",
            ));
        }
        Projects { page } => {
            let mut query = db
                .prepare("SELECT name FROM projects ORDER BY id LIMIT 6 OFFSET ?")
                .available()?;
            let mut names = query
                .query_map([(i64::from(*page) - 1) * 5], |r| r.get::<_, String>(0))
                .available()?
                .collect::<rusqlite::Result<Vec<_>>>()
                .available()?;
            if names.is_empty() {
                return Err(Reason::Missing);
            }
            let more = names.len() > 5;
            names.truncate(5);
            let mut fields = Vec::new();
            for name in names {
                safe(&name, 80)?;
                let current = name == now.name;
                let mut entry = part(if current { "Current" } else { "Project" }, &name);
                if !current {
                    entry.pick = Some(Open { name });
                }
                fields.push(entry);
            }
            pages(
                &mut fields,
                (*page > 1).then(|| Projects { page: page - 1 }),
                page.checked_add(1)
                    .filter(|_| more)
                    .map(|page| Projects { page }),
            );
            return Ok(result(
                &format!("Projects · Page {page}"),
                fields,
                if more {
                    "More projects on the next page."
                } else {
                    "End of project list."
                },
            ));
        }
        Goals { page } => {
            let first = (usize::from(*page) - 1) * 3;
            let mut fields = vec![];
            for (i, g) in plan.goals.iter().enumerate().skip(first).take(3) {
                let number = i as u8 + 1;
                let selected = active == Some(i);
                let mut entry = part(
                    &format!("Goal {number}{}", if selected { " · Selected" } else { "" }),
                    &g.outcome,
                );
                if !selected {
                    entry.pick = Some(Choose { number });
                }
                fields.push(entry);
            }
            if fields.is_empty() {
                return Err(Reason::Missing);
            }
            let more = first + fields.len() < plan.goals.len();
            pages(
                &mut fields,
                (*page > 1).then(|| Goals { page: page - 1 }),
                more.then(|| Goals { page: page + 1 }),
            );
            return Ok(result(
                &format!("Goals · Page {page}"),
                fields,
                "Choose a goal to review the change.",
            ));
        }
        Goal | GoalAt { .. } | Verify | Feedback => {
            let index = if let GoalAt { number } = intent {
                goal(*number)?
            } else {
                current()?
            };
            let g = &plan.goals[index];
            let (label, text) = match intent {
                Verify => ("How to verify", &g.verify),
                Feedback => ("Feedback", &g.feedback),
                _ => ("Outcome", &g.outcome),
            };
            return Ok(result(
                &format!("Goal {}", index + 1),
                vec![part(label, text)],
                if text.is_empty() {
                    "No feedback saved."
                } else {
                    "Saved text"
                },
            ));
        }
        LastChange => {
            let record = db
                .query_row(
                    "SELECT operation,revision,receipt,surface,datetime(recorded,'unixepoch') FROM control_changes
                WHERE project=? ORDER BY id DESC LIMIT 1",
                    [project],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, i64>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, String>(4)?,
                        ))
                    },
                )
                .optional()
                .available()?;
            return Ok(
                if let Some((action, revision, receipt, surface, stamp)) = record {
                    let description = match action.as_str() {
                        "create" => "Created and opened the project",
                        "open" => "Opened the project",
                        "rename" => "Renamed the project",
                        "add" => "Added and selected a goal",
                        "choose" => "Selected a goal",
                        "pause" => "Paused goal guidance",
                        "outcome" => "Changed the outcome",
                        "verify" => "Changed the verification",
                        "feedback" => "Changed the feedback",
                        _ => return Err(Reason::Unavailable),
                    };
                    let mode = match surface.as_str() {
                        "desktop" => "Desktop",
                        "voice" => "Voice",
                        "ai_glasses" => "AI glasses",
                        "ar_glasses" => "AR glasses",
                        _ => return Err(Reason::Unavailable),
                    };
                    result(
                        "Last confirmed change",
                        vec![
                            part("Action", description),
                            part("Saved (UTC)", &stamp),
                            part("Interface", mode),
                            part("Goal revision", &revision.to_string()),
                            part("Receipt", &receipt),
                        ],
                        "Local project controls only.",
                    )
                } else {
                    result(
                        "No confirmed changes",
                        vec![],
                        "Local project controls only.",
                    )
                },
            );
        }
        Create { name } | Open { name } | Rename { name } => {
            let found = db
                .query_row("SELECT id,name FROM projects WHERE name=?", [name], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                })
                .optional()
                .available()?;
            let (key, heading, cmd, destination) = match intent {
                Open { .. } => {
                    let (id, resolved) = found.ok_or(Reason::Missing)?;
                    if id == project {
                        return Err(Reason::Unchanged);
                    }
                    (
                        "open",
                        "Switch projects?",
                        Command::SelectProject { id },
                        resolved,
                    )
                }
                Create { .. } => {
                    if found.is_some() {
                        return Err(Reason::Duplicate);
                    }
                    (
                        "create",
                        "Create and open project?",
                        Command::CreateProject { name: name.clone() },
                        name.clone(),
                    )
                }
                _ => {
                    if now.name == *name {
                        return Err(Reason::Unchanged);
                    }
                    if found.is_some_and(|(id, _)| id != project) {
                        return Err(Reason::Duplicate);
                    }
                    (
                        "rename",
                        "Rename this project?",
                        Command::RenameProject {
                            id: project,
                            name: name.clone(),
                        },
                        name.clone(),
                    )
                }
            };
            safe(&destination, 80)?;
            return Ok(review(
                result(
                    heading,
                    vec![title()?, part("New selection", &destination)],
                    "Updates the personal library on all surfaces.",
                ),
                key,
                Edit::Project(cmd),
            ));
        }
        _ => {}
    }
    let original = plan.clone();
    let mut fields = vec![title()?];
    let mut drop_trial = false;
    let (key, heading) = match intent {
        Add { outcome, verify } => {
            plan.active = Some(plan.goals.len());
            plan.goals.push(GoalRecord {
                outcome: outcome.clone(),
                verify: verify.clone(),
                ..Default::default()
            });
            fields.extend([part("Outcome", outcome), part("How to verify", verify)]);
            ("add", "Add and select goal?")
        }
        Pause => {
            let i = current()?;
            fields.push(part("Selected goal", &plan.goals[i].outcome));
            plan.active = None;
            ("pause", "Pause guidance for new handoffs?")
        }
        Choose { number } => {
            let i = goal(*number)?;
            fields.push(part(&format!("Goal {number}"), &plan.goals[i].outcome));
            plan.active = Some(i);
            ("choose", "Select this goal?")
        }
        SetGoal { text } | SetVerify { text } | SetFeedback { text } => {
            let i = current()?;
            let g = &mut plan.goals[i];
            drop_trial = g.synthetic_trial.take().is_some();
            if !matches!(intent, SetGoal { .. }) {
                fields.push(part("Goal", &g.outcome));
            }
            let (key, heading, value) = match intent {
                SetGoal { .. } => ("outcome", "Replace the outcome?", &mut g.outcome),
                SetVerify { .. } => ("verify", "Replace the verification?", &mut g.verify),
                _ => ("feedback", "Replace the feedback?", &mut g.feedback),
            };
            if *value == *text {
                return Err(Reason::Unchanged);
            }
            fields.extend([part("Before", value), part("After", text)]);
            *value = text.clone();
            (key, heading)
        }
        _ => return Err(Reason::Denied),
    };
    if plan == original {
        return Err(Reason::Unchanged);
    }
    plan.validate().map_err(|_| Reason::Incomplete)?;
    let note = if drop_trial {
        "This retires the earlier measurement. No work starts."
    } else if key == "pause" {
        "Running work continues. Use Stop work to interrupt a run."
    } else {
        "Applies to new handoffs. No work starts."
    };
    Ok(review(
        result(heading, fields, note),
        key,
        Edit::Goals(plan),
    ))
}
