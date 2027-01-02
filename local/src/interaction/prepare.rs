//! Generate the same bounded view for each surface. Values are labeled data,
//! separate from instructions. Only the trusted host sees these fields.
use super::{
    intent::{plain, safe},
    library::{Available, Current, Edit, Prepared},
    runs::Kind,
    *,
};
use crate::{
    bench::{Ask, CLASHES, Outcome, RunState, sum_use, tokens},
    protocol::{Command, develop::Goal as GoalRecord},
    workbench::{AS_IT_WAS, Glance, aloud},
};
use rusqlite::{Connection, OptionalExtension};

pub(super) fn part(label: &str, text: &str) -> Part {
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

/// The card for a development run: a read, or the review of a stop or a
/// resume. It carries the owner's goal, Formation's own words for the state,
/// counts, a time and the sentence every surface speaks. Evidence, criteria,
/// patches, journal lines and check output never become a field.
pub(super) fn run(kind: Kind, glance: Option<&Glance>) -> Card {
    let Some(Glance {
        run, say, changed, ..
    }) = glance
    else {
        return Card {
            title: "No development runs".into(),
            fields: vec![],
            note: "This project has nothing to stop or resume.".into(),
        };
    };
    // A long goal is cut to fit one card. A goal with a private path,
    // credential or hidden character is named, never shown.
    let shown = cut(&run.goal, 420);
    let state = match run.state {
        RunState::Working if run.halting => "Stopping",
        RunState::Working if run.active => "Working",
        RunState::Working => "Worker lost",
        RunState::Waiting if matches!(run.ask.as_deref(), Some(Ask::Approve { .. })) => {
            if run.policy.shift.is_some() {
                "Waiting for you to approve what it found"
            } else {
                "Waiting for you to approve its parts"
            }
        }
        RunState::Waiting if run.active && run.policy.shift.is_some() => {
            "Working on an improvement"
        }
        RunState::Waiting if matches!(run.ask.as_deref(), Some(Ask::Race { .. })) => {
            if run.active || !run.asking.is_empty() {
                "Several models at work"
            } else {
                "Waiting for its models"
            }
        }
        RunState::Waiting if run.active => "Working on a part",
        RunState::Waiting if run.resumes.is_some() => "Waiting for its subscription",
        RunState::Waiting => "Waiting for a reply",
        RunState::Stopped => "Stopped",
        RunState::Verified => "Verified",
        RunState::Unverified => "Not verified",
    };
    let mut fields = vec![
        part("Goal", &shown),
        part("State", state),
        part(
            "Progress",
            &format!("S{}, {}", &run.stage.progress()[1..], run.stage.doing()),
        ),
    ];
    if kind == Kind::Read {
        read(&mut fields, glance.unwrap());
    } else if kind != Kind::Stop {
        fields.push(part(
            "Attempts",
            &format!("{} of {} used", run.attempt, run.policy.attempts),
        ));
        let shift = run.policy.shift.is_some();
        if shift {
            let done = run.parts.iter().filter(|p| p.done).count();
            let left = run.parts.iter().filter(|p| !p.left.is_empty()).count();
            fields.push(part(
                "Improvements",
                &format!("{done} done, {left} left out"),
            ));
        }
        if let Kind::Keep(n) = kind {
            let now = run.racers.iter().find(|r| r.kept);
            let new = &run.racers[usize::from(n) - 1];
            fields.push(part("Keeps", &entered(new)));
            if let Some(old) = now {
                fields.push(part("Instead of", &entered(old)));
            }
        } else {
            for (i, racer) in run.racers.iter().enumerate() {
                let name = format!("Model {}", i + 1);
                let text = format!("{} {}", aloud(&racer.by), racer.doing);
                fields.push(part(&name, &cut(&text, 240)));
            }
        }
        if let Kind::Leave(n) = kind {
            let at = usize::from(n) - 1;
            fields.push(part(&format!("Leaves out {n}"), &told(&run.parts[at])));
            for (i, piece) in run.parts.iter().enumerate() {
                if i != at && piece.done {
                    fields.push(part(&format!("Keeps {}", i + 1), &told(piece)));
                }
            }
        }
        if let Some(why) = run
            .journal
            .last()
            .filter(|j| j.summary.ends_with(AS_IT_WAS))
        {
            fields.push(part("Nothing left out", &cut(&why.summary, 420)));
        }
        // Without the file's name, which stays on the screen.
        if run
            .journal
            .last()
            .is_some_and(|j| j.summary.ends_with(CLASHES))
        {
            fields.push(part(
                "Not brought up to date",
                &format!("Your project changed the same place since. {CLASHES}"),
            ));
        }
        for (i, piece) in run.parts.iter().enumerate() {
            // A shift can try many. Only what is still to come is read out.
            if shift && (piece.done || !piece.left.is_empty()) {
                continue;
            }
            // Nobody approves what they were not told. A part that cannot be
            // shown stops the approval in `present`.
            let safe = kind == Kind::Approve || plain(&piece.goal, 400, false).is_ok();
            let text = if safe { &piece.goal } else { "Not shown" };
            let name = if piece.done {
                format!("Part {}, done", i + 1)
            } else if shift {
                format!("Improvement {}", i + 1)
            } else {
                format!("Part {}", i + 1)
            };
            fields.push(part(&name, text));
        }
        if !run.table.is_empty() {
            fields.push(part("Checks", &checks(run)));
        }
        // By number only. A check's name and output stay on the screen.
        let worse = run.beside.iter().filter(|a| a.worse()).count();
        if worse > 0 {
            fields.push(part("Outside the criteria", &worsened(worse)));
        }
        fields.extend(looked(&run.sights));
        if !run.altered.is_empty() {
            fields.push(part("Earlier tests", &rewritten(run.altered.len())));
        }
        if !run.searching.is_empty() {
            fields.push(part("New tests", &searching(run.searching.len())));
        }
        if run.simulated {
            fields.push(part("Replies", "Simulated from a recorded script"));
        }
        // The goal is part of a branch's name, so it is held to the same rule.
        let branch = run.delivered.as_ref().map(|d| ("Branch", &d.branch));
        let branch = branch.or((kind == Kind::Deliver).then_some(("New branch", &run.branch)));
        if let Some((name, branch)) = branch {
            let safe = plain(branch, 420, true).is_ok();
            let text = if safe { branch } else { "Named after the goal" };
            fields.push(part(name, text));
        }
        // A repository is named by its folder, so the same rule holds.
        if run.lands.len() > 1 {
            let names = run.lands.join(", ");
            let all = format!("{}: {names}", run.lands.len());
            let few = format!("{} of this project's repositories", run.lands.len());
            let safe = plain(&names, 420, true).is_ok();
            fields.push(part("Repositories", if safe { &all } else { &few }));
        }
        fields.push(part("Updated (UTC)", changed));
    }
    let (title, note) = match kind {
        Kind::Status => ("Development run", say.as_str()),
        Kind::Read => (
            "Finished change",
            "The description is in the words of the model that made it. Read the code on your computer before you merge it.",
        ),
        Kind::Stop => (
            "Stop this development run?",
            "Sends a stop request only. Ask for the run status to learn what ended.",
        ),
        Kind::Resume => (
            "Resume this development run?",
            "Continues this run in its private copy with the checks you already granted, sandboxed and offline. No model, spending or publication.",
        ),
        Kind::Approve => (
            if run.policy.shift.is_some() {
                "Start these improvements?"
            } else {
                "Start these parts?"
            },
            "Each one runs in a private copy, in this order, with the checks you already granted. This asks no model. A run that came through the queue goes back to it.",
        ),
        Kind::Leave(_) => (
            "Leave this improvement out?",
            "Puts the others together again in the private copy and runs every check on them. It asks no model. If they do not pass, everything stays as it is. If they do, this cannot be taken back.",
        ),
        Kind::Keep(_) => (
            "Keep this model's change instead?",
            "Both changes passed the same checks. This makes the other one the result, in the private copy. It asks no model, and you can change your mind until the result is on a branch.",
        ),
        Kind::Refresh => (
            "Bring this change up to date?",
            "Makes the same change on the commit your project is at now, in a new private copy, and runs your granted checks there. It asks no model. If the change comes out different it may wait for a review. This result stays as it is.",
        ),
        Kind::Deliver if run.lands.len() > 1 => (
            "Put this change on a new branch in each repository?",
            "Adds the same branch to every linked repository this change touches, in all of them or in none. Your files, current branches and other branches stay as they are. Nothing is pushed.",
        ),
        Kind::Deliver if run.parts.iter().filter(|p| p.done).count() > 1 => (
            "Put this change on a new branch?",
            "Adds one branch, with a commit for each finished part, to the linked repository on this computer. Your files, current branch and other branches stay as they are. Nothing is pushed.",
        ),
        Kind::Deliver => (
            "Put this change on a new branch?",
            "Adds one commit and one branch to the linked repository on this computer. Your files, current branch and other branches stay as they are. Nothing is pushed.",
        ),
    };
    Card {
        title: title.into(),
        fields,
        note: note.into(),
    }
}

fn checks(run: &crate::bench::RunView) -> String {
    let total = run.table.len();
    let passed = |after: bool| {
        run.table
            .iter()
            .filter(|r| (if after { r.after } else { r.before }) == Some(Outcome::Passed))
            .count()
    };
    let mut text = format!("{} of {total} passed before the change.", passed(false));
    if run.table.iter().any(|r| r.after.is_some()) {
        text.push_str(&format!(" {} of {total} passed after it.", passed(true)));
    }
    text
}

fn worsened(count: usize) -> String {
    format!(
        "{count} other {} may be worse than before.",
        if count == 1 { "check" } else { "checks" }
    )
}

/// How the pages look now, for someone who sees no picture. Each page is told
/// once, at the first size where it differs. The words were made from the
/// pictures, and what they quote from a page is held to the rule of `cut`.
fn looked(sights: &[crate::bench::Sight]) -> Vec<Part> {
    use crate::bench::Seeing;
    if sights.is_empty() {
        return vec![];
    }
    let changed: Vec<_> = sights
        .iter()
        .filter(|s| s.state != Seeing::Same || !s.fault.is_empty())
        .collect();
    let mut told: Vec<&crate::bench::Sight> = vec![];
    for s in &changed {
        if !told.iter().any(|t| t.check == s.check && t.page == s.page) {
            told.push(s);
        }
    }
    let mut out = vec![part(
        "Pages",
        &match changed.len() {
            0 => format!("Look the same as before in all pictures, {}.", sights.len()),
            n => format!("Look different in {n} of {} pictures.", sights.len()),
        },
    )];
    for s in told.iter().take(3) {
        let text = if s.fault.is_empty() { &s.say } else { &s.fault };
        out.push(part("Page", &cut(text, 400)));
    }
    if told.len() > 3 {
        out.push(part("Page", &format!("{} more changed.", told.len() - 3)));
    }
    out
}

/// By number only, for the same reason.
fn rewritten(count: usize) -> String {
    format!(
        "It removes or rewrites lines in {count} test {} you already had. Read {} before you keep it.",
        if count == 1 { "file" } else { "files" },
        if count == 1 { "that" } else { "those" }
    )
}

/// By number only, for the same reason.
fn searching(count: usize) -> String {
    format!(
        "{count} test {} the code and {} not run it. It passes whatever the code does.",
        if count == 1 {
            "file searches"
        } else {
            "files search"
        },
        if count == 1 { "does" } else { "do" }
    )
}

/// Text of up to `most` characters, or that it is withheld.
pub(super) fn cut(text: &str, most: usize) -> String {
    let text = text.trim();
    let mut shown: String = text.chars().take(most).collect();
    if shown.len() < text.len() {
        shown.pop();
        shown.push('…');
    }
    if plain(&shown, 420, false).is_err() {
        shown = "Not shown. It holds text these controls withhold.".into();
    }
    shown
}

/// What one finished part does.
fn told(piece: &crate::bench::Portion) -> String {
    let text = if piece.summary.is_empty() {
        &piece.goal
    } else {
        &piece.summary
    };
    cut(text, 240)
}

/// Let each improvement of a result be taken out from its own line.
pub(super) fn choose(card: &mut Card, run: &crate::bench::RunView, result: u8) {
    for (i, piece) in run.parts.iter().enumerate() {
        let name = format!("Improvement {}", i + 1);
        if piece.done
            && let Some(field) = card.fields.iter_mut().find(|f| f.label == name)
        {
            field.pick = Some(Intent::LeaveOut {
                improvement: i as u8 + 1,
                result: Some(result),
            });
        }
    }
}

/// A model's finished change in a race, as it is read out.
fn entered(racer: &crate::bench::Racer) -> String {
    let did = if racer.summary.is_empty() {
        "It gave no description."
    } else {
        &racer.summary
    };
    cut(
        &format!(
            "{}, {} changed {}. {did}",
            aloud(&racer.by),
            racer.lines,
            if racer.lines == 1 { "line" } else { "lines" }
        ),
        320,
    )
}

/// Let each other change that stands be kept from its own line.
pub(super) fn exchange(card: &mut Card, run: &crate::bench::RunView, result: u8) {
    for (i, racer) in run.racers.iter().enumerate() {
        let name = format!("Model {}", i + 1);
        if racer.stands()
            && !racer.kept
            && let Some(field) = card.fields.iter_mut().find(|f| f.label == name)
        {
            field.pick = Some(Intent::KeepChange {
                model: i as u8 + 1,
                result: Some(result),
            });
        }
    }
}

/// What a finished change does, how much it touches and who accepted it.
fn read(fields: &mut Vec<Part>, glance: &Glance) {
    let run = &glance.run;
    fields.truncate(1);
    let done: Vec<_> = run
        .parts
        .iter()
        .enumerate()
        .filter(|(_, p)| p.done)
        .collect();
    if done.is_empty() {
        if !glance.told.summary.is_empty() {
            fields.push(part("What it does", &cut(&glance.told.summary, 420)));
        }
    } else {
        // Each part says it better than the sentence that joins them.
        let name = if run.policy.shift.is_some() {
            "Improvement"
        } else {
            "Part"
        };
        for (i, piece) in done {
            fields.push(part(&format!("{name} {}", i + 1), &told(piece)));
        }
    }
    // Each change that stands, and why this one was kept.
    for (i, racer) in run.racers.iter().enumerate() {
        if racer.stands() {
            fields.push(part(&format!("Model {}", i + 1), &entered(racer)));
        }
        if racer.kept {
            fields.push(part("Why this one", &cut(&racer.why, 240)));
        }
    }
    let files = glance.told.files;
    fields.push(part(
        "Size",
        &format!(
            "{files} {} changed",
            if files == 1 { "file" } else { "files" }
        ),
    ));
    if !run.table.is_empty() {
        fields.push(part("Checks", &checks(run)));
    }
    if let Some(by) = &glance.told.accepted {
        fields.push(part("Accepted by", &cut(by, 120)));
    }
    let worse = run.beside.iter().filter(|a| a.worse()).count();
    if worse > 0 {
        fields.push(part("Outside the criteria", &worsened(worse)));
    }
    fields.extend(looked(&run.sights));
    if !run.altered.is_empty() {
        fields.push(part("Earlier tests", &rewritten(run.altered.len())));
    }
    if !run.searching.is_empty() {
        fields.push(part("New tests", &searching(run.searching.len())));
    }
    if run.simulated {
        fields.push(part("Replies", "Simulated from a recorded script"));
    }
    if let Some(d) = &run.delivered {
        fields.push(part("Branch", &cut(&d.branch, 420)));
    }
    fields.push(part("Finished (UTC)", &glance.changed));
}

/// Ways on from one finished change.
pub(super) fn beside(card: &mut Card, number: u8, more: bool, keep: bool, renew: bool) {
    let mut way = |label: &str, text: String, pick: Intent| {
        card.fields.push(Part {
            pick: Some(pick),
            ..part(label, &text)
        });
    };
    if keep {
        way(
            "Keep it",
            format!("Put result {number} on a branch"),
            Intent::DeliverResult { number },
        );
    }
    if renew {
        way(
            "Your project moved on",
            format!("Bring result {number} up to date"),
            Intent::RefreshResult { number },
        );
    }
    if more {
        let number = number + 1;
        way(
            "Next",
            format!("Read result {number}"),
            Intent::ReadResult { number },
        );
    }
}

/// Finished changes that are not on a branch, newest first.
pub(super) fn results(
    page: u8,
    first: usize,
    shown: &[Option<Glance>],
    numbered: usize,
    all: usize,
    words: Option<&str>,
) -> Card {
    if shown.is_empty() && words.is_some() {
        return Card {
            title: "Nothing found".into(),
            fields: vec![],
            note: "No run of this project holds all of these words.".into(),
        };
    }
    if shown.is_empty() {
        return Card {
            title: "Nothing is waiting for you".into(),
            fields: vec![],
            note: "This project has no finished change that is not on a branch yet.".into(),
        };
    }
    let mut fields = vec![];
    for (i, glance) in shown.iter().enumerate() {
        let number = (first + i + 1) as u8;
        let text = match glance {
            None => "Discarded".to_owned(),
            Some(g) if g.run.policy.shift.is_some() => {
                let done = g.run.parts.iter().filter(|p| p.done).count();
                let word = if done == 1 {
                    "improvement"
                } else {
                    "improvements"
                };
                format!("{done} {word} Formation found")
            }
            Some(g) => cut(&g.run.goal, 240),
        };
        // A search also finds runs that have no finished change.
        let stands = glance.as_ref().map_or("", |g| match g.run.state {
            _ if g.run.delivered.is_some() => " · On a branch",
            RunState::Verified => "",
            RunState::Unverified => " · Not verified",
            RunState::Stopped => " · Stopped",
            RunState::Working | RunState::Waiting => " · Not finished",
        });
        fields.push(Part {
            pick: glance.as_ref().map(|_| Intent::ReadResult { number }),
            ..part(&format!("Result {number}{stands}"), &text)
        });
    }
    let more = first + shown.len() < numbered;
    pages(
        &mut fields,
        (page > 1).then(|| match words {
            Some(words) if page == 2 => Intent::Find { text: words.into() },
            _ => Intent::Results { page: page - 1 },
        }),
        more.then(|| Intent::Results { page: page + 1 }),
    );
    let hidden = all.saturating_sub(numbered);
    let mut note = "Newest first. Say Read result and a number to hear what it does.".to_owned();
    if hidden > 0 {
        note.push_str(&format!(" {hidden} older on your computer."));
    }
    Card {
        title: match words {
            Some(_) => format!("Runs found · Page {page}"),
            None => format!("Finished changes · Page {page}"),
        },
        fields,
        note,
    }
}

/// Say that the project has moved on since some of them, with the way on.
pub(super) fn behind(card: &mut Card, late: usize) {
    if late > 0 {
        let text = match late {
            1 => "Bring 1 result up to date".to_owned(),
            n => format!("Bring {n} results up to date"),
        };
        card.fields.push(Part {
            pick: Some(Intent::RefreshAll),
            ..part("Your project moved on", &text)
        });
    }
}

/// The results that would follow the project, oldest first as they are done.
pub(super) fn follow(goals: &[String]) -> Card {
    const SHOWN: usize = 6;
    let mut fields: Vec<Part> = goals
        .iter()
        .take(SHOWN)
        .enumerate()
        .map(|(i, goal)| part(&format!("Change {}", i + 1), &cut(goal, 240)))
        .collect();
    if goals.len() > SHOWN {
        let more = goals.len() - SHOWN;
        fields.push(part(
            "Also",
            &format!("{more} more, listed on your computer"),
        ));
    }
    Card {
        title: match goals.len() {
            1 => "Bring 1 finished change up to date?".into(),
            n => format!("Bring {n} finished changes up to date?"),
        },
        fields,
        note: "Makes the same changes on the commit your project is at now, each in a new private copy, and runs your granted checks there. It asks no model. One that cannot come along is left for you. These results stay as they are.".into(),
    }
}

/// Saved work, with everyone it asks and every limit it has.
pub(super) fn repeat(saved: &crate::bench::Repeated, paused: bool) -> Card {
    let safe = plain(&saved.goal, 400, false).is_ok();
    let goal = if safe {
        saved.goal.as_str()
    } else {
        "Read it on the screen"
    };
    let mut limits = format!("At most {} model requests.", saved.policy.consults);
    if let Some(shift) = saved.policy.shift {
        limits.push_str(&format!(" Up to {} improvements.", shift.most));
        if shift.minutes > 0 {
            limits.push_str(&format!(" None starts after {} minutes.", shift.minutes));
        }
    }
    let mut fields = vec![
        part("Goal", goal),
        part("Answers", &saved.policy.asks(&saved.advisor)),
        part("Limits", &limits),
        part("Repeats", &saved.every.say()),
    ];
    if let Some(reviewer) = &saved.reviewer {
        fields.insert(2, part("Reviews", &saved.policy.asks(reviewer)));
    }
    Card {
        title: "Do this repeated work once now?".into(),
        fields,
        note: format!(
            "Sends this project's text to the models named, as you saved it, within these limits. It works in private copies. Nothing goes on a branch until you ask.{}",
            if paused { STOPPED } else { "" }
        ),
    }
}

const STOPPED: &str = " The queue is stopped. This starts it again, for this and for what repeats.";

/// A new goal, or why it cannot start.
pub(super) fn work(
    goal: &str,
    attached: &[crate::bench::Attached],
    earlier: Option<&crate::bench::RunView>,
    known: Option<(&crate::bench::Allowed, bool)>,
    begins: Option<&str>,
) -> Card {
    let Some((a, paused)) = known else {
        return Card {
            title: "New work is off here".into(),
            fields: vec![],
            note: "On your computer, open Development runs, then the queue, and allow voice and glasses to start new goals in this project.".into(),
        };
    };
    if a.used >= a.daily {
        return Card {
            title: "Today's goals are used".into(),
            fields: vec![part(
                "Started",
                &format!("{} of {} in 24 hours", a.used, a.daily),
            )],
            note: "Try again later, or allow more in Development runs on your computer.".into(),
        };
    }
    let (title, first, policy) = match earlier {
        Some(run) => (
            "Ask for these changes?",
            vec![
                part("Change", goal),
                part("Finished result", &cut(&run.goal, 420)),
            ],
            a.policy.single(),
        ),
        None => (
            "Start this new work?",
            vec![part("Goal", goal)],
            a.policy.clone(),
        ),
    };
    // A change to a result takes along what its goal had.
    let attached = match earlier {
        Some(run) => &run.policy.attached[..],
        None => attached,
    };
    let mut fields = first;
    if let Some(begins) = begins {
        fields.push(part("Starts", &format!("At {begins}")));
    }
    if !attached.is_empty() {
        let names: Vec<String> = attached.iter().map(|f| cut(&f.name, 45)).collect();
        fields.push(part("Files that go along", &names.join(", ")));
    }
    fields.extend([
        part("Answers", &policy.asks(&a.advisor)),
        part("Reviews", &policy.asks(&a.reviewer)),
        part(
            "Limits",
            &format!("At most {} model requests.", policy.consults),
        ),
        part("Today", &format!("{} of {} started", a.used, a.daily)),
    ]);
    if earlier.is_some() {
        return Card {
            title: title.into(),
            fields,
            note: format!(
                "Sends this and this project's text to the models named. A new run starts from the finished result, which stays as it is. Nothing goes on a branch until you ask.{}",
                if paused { STOPPED } else { "" }
            ),
        };
    }
    Card {
        title: title.into(),
        fields,
        note: format!(
            "Sends this goal and this project's text to the models named. It works in a private copy. Nothing goes on a branch until you ask.{}{}",
            if begins.is_some() {
                " It starts by itself if this computer is on then, or soon after."
            } else {
                ""
            },
            if paused { STOPPED } else { "" }
        ),
    }
}

/// What the last week asked for. Only the models with the most requests are
/// named, because the whole list could not be listened to.
pub(super) fn used(say: &str, rows: &[crate::bench::Use]) -> Card {
    const NAMED: usize = 4;
    let count = |u: &crate::bench::Use| {
        let requests = if u.requests == 1 {
            "request"
        } else {
            "requests"
        };
        format!(
            "{} {requests}, {} tokens in, {} out",
            u.requests,
            tokens(u.input_tokens),
            tokens(u.output_tokens)
        )
    };
    let by = sum_use(rows, |u| u.by.clone());
    let mut fields: Vec<_> = (by.iter().take(NAMED))
        .map(|(by, u)| part(&cut(&aloud(by), 120), &count(u)))
        .collect();
    if by.len() > NAMED {
        fields.push(part("More models", &(by.len() - NAMED).to_string()));
    }
    Card {
        title: "Use in the last 7 days".into(),
        fields,
        note: format!(
            "{} Counted by Formation in this project only.",
            cut(say, 420)
        ),
    }
}

/// The queue, in counts.
/// Counts of the project's rules. Reading and approving one takes a screen or
/// the command, because its exact words are what counts.
pub(super) fn rules(seen: Option<&crate::bench::Standards>) -> Card {
    use crate::bench::RulesState;
    let Some(r) = seen else {
        return Card {
            title: "No rules are settled".into(),
            fields: vec![],
            note: "Link this project to a repository first.".into(),
        };
    };
    let of = |state| r.files.iter().filter(|f| f.state == state).count();
    let (closed, must) = r.news();
    let held = r.files.iter().filter(|f| !f.approved.is_empty()).count();
    let mut fields = vec![part("Followed files", &held.to_string())];
    for (name, n) in [
        ("Changed since approved", of(RulesState::Changed)),
        ("No longer there", of(RulesState::Gone)),
        ("Waiting for you", of(RulesState::Waiting)),
        ("Closed paths", r.closed.len()),
        ("Required checks", r.must.len()),
        ("Proposed by the project", closed.len() + must.len()),
    ] {
        if n > 0 {
            fields.push(part(name, &n.to_string()));
        }
    }
    let waits = r.waiting().next().is_some();
    Card {
        title: if waits {
            "Some rules wait for you"
        } else {
            "The rules are settled"
        }
        .into(),
        fields,
        note: if waits {
            "Nothing that waits is followed. Read and approve it in the window or with the command formation rules."
        } else {
            "Every run here follows the words you approved."
        }
        .into(),
    }
}

pub(super) fn queue(seen: Option<&crate::workbench::QueueGlance>, stop: bool) -> Card {
    let finished = seen.map_or(0, |q| q.own_finished);
    let finished = (finished > 0 && !stop).then(|| {
        part(
            "Finished here",
            &format!("{finished} not on a branch. Say Results"),
        )
    });
    let Some(q) = seen.filter(|q| q.queued + q.running + q.own_repeats > 0 || q.working) else {
        return Card {
            title: "The queue is empty".into(),
            fields: finished.into_iter().collect(),
            note: "No development run is waiting its turn.".into(),
        };
    };
    let count = |queued: usize, running: usize| format!("{queued} waiting, {running} running");
    let mut fields = vec![
        part(
            "State",
            if q.stopping {
                "Stopping"
            } else if q.working {
                "Working through the queue"
            } else if q.queued + q.running == 0 {
                "Empty"
            } else {
                "Not started"
            },
        ),
        part("This project", &count(q.own_queued, q.own_running)),
        part("All projects", &count(q.queued, q.running)),
    ];
    if let Some(next) = &q.own_next {
        fields.push(part("Next start here", next));
    }
    if q.own_repeats > 0 {
        fields.push(part("Repeats here", &q.own_repeats.to_string()));
    }
    if q.wants > 0 && !stop {
        fields.push(part("Health", &format!("{} to look at", q.wants)));
    }
    if let Some(newer) = q.newer.as_ref().filter(|_| !stop) {
        fields.push(part("New version", &format!("{newer} is out")));
    }
    fields.extend(finished);
    let (title, note) = if stop {
        (
            "Stop the queue?",
            "Starts nothing more and asks its running runs, in every project, to stop. Waiting runs stay listed. Ask for the queue status to learn what ended.",
        )
    } else {
        (
            "Development queue",
            "Only the desktop or a headless request can add to the queue or start it.",
        )
    };
    Card {
        title: title.into(),
        fields,
        note: note.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::{
        Ask, Before, CRITERIA_SCHEMA, Criteria, Edit as FileEdit, Row, Stage, Step,
    };

    fn glance(run: crate::bench::RunView) -> Glance {
        Glance {
            say: "Run 01234567 is stopped while building and testing. Resume continues from there."
                .into(),
            changed: "2026-12-24 19:06:45".into(),
            told: Default::default(),
            run,
            behind: false,
        }
    }

    fn text(card: &Card, label: &str) -> Option<String> {
        card.fields
            .iter()
            .find(|p| p.label == label)
            .map(|p| p.text.clone())
    }

    #[test]
    fn a_page_is_told_once_and_in_words_these_controls_allow() {
        let sight = |page: &str, width, state, say: &str| crate::bench::Sight {
            check: "pages".into(),
            page: page.into(),
            width,
            height: 800,
            state,
            part: 40,
            area: [0; 4],
            before: String::new(),
            after: String::new(),
            say: say.into(),
            fault: String::new(),
        };
        use crate::bench::Seeing::{Changed, Same};
        assert!(looked(&[]).is_empty());
        let same = looked(&[sight("home", 800, Same, "Home looks the same.")]);
        assert_eq!(same.len(), 1);
        assert_eq!(same[0].text, "Look the same as before in all pictures, 1.");
        let got: Vec<String> = looked(&[
            sight("home", 800, Same, "Home looks the same."),
            sight("dark", 800, Changed, "Dark changed."),
            sight("dark", 390, Changed, "Dark changed here too."),
            sight("odd", 390, Changed, "Odd \u{202e} changed."),
        ])
        .into_iter()
        .map(|p| p.text)
        .collect();
        assert_eq!(
            got[..2],
            ["Look different in 3 of 4 pictures.", "Dark changed."]
        );
        assert_eq!(got.len(), 3);
        assert!(got[2].starts_with("Not shown."));
    }

    #[test]
    fn a_run_card_never_carries_source_paths_patches_or_output() {
        let mut stopped = runs::fixture(RunState::Stopped, Stage::Test);
        let criteria = Criteria {
            looks: vec![],
            schema: CRITERIA_SCHEMA.into(),
            statement: "SECRET statement".into(),
            expect: vec![],
            tests: vec![FileEdit::Write {
                path: "tests/secret_test.py".into(),
                text: "SECRET test body".into(),
                executable: None,
            }],
            protect: vec!["tests".into()],
        };
        stopped.criteria = Some(Box::new(criteria.clone()));
        stopped.ask = Some(Box::new(Ask::Review {
            sights: vec![],
            goal: stopped.goal.clone(),
            criteria: Box::new(criteria),
            patch: "diff --git a/src/secret.rs b/src/secret.rs\n+SECRET line\n".into(),
            results: vec![],
            beside: vec![],
            searching: vec![],
            author: "model: SECRET builder".into(),
        }));
        stopped.journal = vec![Step {
            seq: 1,
            stage: Stage::Evidence,
            summary: "Read src/secret.rs SECRET".into(),
            at: 0,
        }];
        let row = |check: &str, before, after| Row {
            check: check.into(),
            expected_before: Before::Any,
            before,
            after,
            before_millis: Some(7),
            after_millis: Some(9),
            before_result: Some(41),
            after_result: Some(42),
        };
        stopped.table = vec![
            row("unit-SECRET", Some(Outcome::Failed), Some(Outcome::Passed)),
            row("soak-SECRET", Some(Outcome::Passed), None),
        ];
        stopped.simulated = true;
        let seen = glance(stopped);
        for kind in [
            Kind::Status,
            Kind::Stop,
            Kind::Resume,
            Kind::Deliver,
            Kind::Approve,
        ] {
            let card = run(kind, Some(&seen));
            let all = serde_json::to_string(&card).unwrap();
            for leak in ["SECRET", "src/", "tests/", "diff --git", "model:"] {
                assert!(!all.contains(leak), "{leak} in {all}");
            }
            assert!(card.fields.iter().all(|p| p.pick.is_none()));
            assert_eq!(text(&card, "Goal").unwrap(), "Add a triple function.");
            assert_eq!(text(&card, "State").unwrap(), "Stopped");
            assert_eq!(
                text(&card, "Progress").unwrap(),
                "Stage 7 of 13, building and testing"
            );
            // A stop has the shortest review. The others show where it stands.
            assert_eq!(
                card.fields.len(),
                match kind {
                    Kind::Stop => 3,
                    Kind::Deliver => 8,
                    _ => 7,
                }
            );
            if kind != Kind::Stop {
                assert_eq!(text(&card, "Attempts").unwrap(), "1 of 3 used");
                assert_eq!(
                    text(&card, "Checks").unwrap(),
                    "1 of 2 passed before the change. 1 of 2 passed after it."
                );
                assert_eq!(
                    text(&card, "Replies").unwrap(),
                    "Simulated from a recorded script"
                );
                assert_eq!(text(&card, "Updated (UTC)").unwrap(), "2026-12-24 19:06:45");
            }
            for part in &card.fields {
                plain(&part.text, 420, false).unwrap();
            }
        }
        assert_eq!(run(Kind::Status, Some(&seen)).note, seen.say);
        assert!(run(Kind::Stop, Some(&seen)).note.contains("request only"));
        assert!(
            run(Kind::Resume, Some(&seen))
                .note
                .contains("No model, spending or publication")
        );
        let none = run(Kind::Status, None);
        assert!(none.fields.is_empty() && none.title == "No development runs");
    }

    #[test]
    fn a_finished_change_is_told_without_its_source() {
        let mut done = runs::fixture(RunState::Verified, Stage::Prepare);
        done.ask = Some(Box::new(Ask::Review {
            sights: vec![],
            goal: done.goal.clone(),
            criteria: Box::new(Criteria {
                looks: vec![],
                schema: CRITERIA_SCHEMA.into(),
                statement: "SECRET".into(),
                expect: vec![],
                tests: vec![],
                protect: vec![],
            }),
            patch: "+SECRET line".into(),
            results: vec![],
            beside: vec![],
            searching: vec![],
            author: "SECRET builder".into(),
        }));
        let mut seen = glance(done);
        seen.told = crate::workbench::Told {
            summary: "Triples a number.".into(),
            files: 1,
            accepted: Some("Claude Code".into()),
        };
        let mut card = run(Kind::Read, Some(&seen));
        assert!(!serde_json::to_string(&card).unwrap().contains("SECRET"));
        assert_eq!(text(&card, "What it does").unwrap(), "Triples a number.");
        assert_eq!(text(&card, "Size").unwrap(), "1 file changed");
        assert_eq!(text(&card, "Accepted by").unwrap(), "Claude Code");
        assert!(text(&card, "Checks").is_none());
        beside(&mut card, 2, true, false, false);
        assert_eq!(text(&card, "Next").unwrap(), "Read result 3");
        assert!(text(&card, "Keep it").is_none());
        // A model wrote this, so it is held to the rule for every card.
        for bad in ["Reads /home/someone/notes", "api_key=fixture", "a\u{202e}b"] {
            seen.told.summary = bad.into();
            let card = run(Kind::Read, Some(&seen));
            assert!(
                text(&card, "What it does")
                    .unwrap()
                    .starts_with("Not shown")
            );
        }
        // A night's work is told as the improvements it kept.
        let piece = |goal: &str, summary: &str, done| crate::bench::Portion {
            goal: goal.into(),
            run: String::new(),
            state: None,
            summary: summary.into(),
            why: String::new(),
            left: String::new(),
            done,
            failed: vec![],
        };
        let mut night = runs::fixture(RunState::Verified, Stage::Prepare);
        night.policy.shift = Some(crate::bench::Shift {
            most: 3,
            minutes: 60,
        });
        night.parts = vec![
            piece("Fix the count.", "Counts the last row.", true),
            piece("Rename it.", "", false),
            piece("Close the file.", "", true),
        ];
        let night = glance(night);
        let card = run(Kind::Read, Some(&night));
        assert_eq!(
            text(&card, "Improvement 1").unwrap(),
            "Counts the last row."
        );
        assert_eq!(text(&card, "Improvement 3").unwrap(), "Close the file.");
        let racer = |by: &str, kept| crate::bench::Racer {
            by: by.into(),
            run: "b".repeat(32),
            state: Some(RunState::Verified),
            doing: "passed its check on attempt 1".into(),
            attempt: 1,
            consults: 2,
            summary: "Adds the function.".into(),
            accepted: String::new(),
            files: 1,
            lines: 3,
            worse: 0,
            altered: 0,
            kept,
            why: if kept { "You chose it." } else { "" }.into(),
        };
        let mut race = runs::fixture(RunState::Verified, Stage::Prepare);
        race.racers = vec![racer("Codex", true), racer("Claude Code", false)];
        let read = run(Kind::Read, Some(&glance(race.clone())));
        assert_eq!(text(&read, "Why this one").unwrap(), "You chose it.");
        assert!(
            text(&read, "Model 2")
                .unwrap()
                .starts_with("Claude Code, 3 changed lines.")
        );
        let mut offered = read;
        exchange(&mut offered, &race, 1);
        let picks = offered.fields.iter().filter_map(|f| f.pick.as_ref());
        let picks: Vec<_> = picks.collect();
        let other = Intent::KeepChange {
            model: 2,
            result: Some(1),
        };
        assert!(picks.len() == 1 && *picks[0] == other);
        let keep = run(Kind::Keep(2), Some(&glance(race)));
        assert!(text(&keep, "Keeps").unwrap().starts_with("Claude Code"));
        assert!(text(&keep, "Instead of").unwrap().starts_with("Codex"));
        // The number is the one its owner can leave it out by.
        assert!(text(&card, "Improvement 2").is_none());
        let card = results(1, 0, &[Some(night)], 1, 1, None);
        let found = text(&card, "Result 1").unwrap();
        assert_eq!(found, "2 improvements Formation found");
        // A list names what each one was for, and says what it leaves out.
        let card = results(1, 0, &[Some(seen), None], 4, 6, None);
        assert_eq!(text(&card, "Result 1").unwrap(), "Add a triple function.");
        assert_eq!(text(&card, "Result 2").unwrap(), "Discarded");
        assert_eq!(text(&card, "Browse").unwrap(), "Next page");
        assert!(card.note.ends_with("2 older on your computer."));
        assert!(results(1, 0, &[], 0, 0, None).fields.is_empty());
    }

    #[test]
    fn a_run_card_names_each_state_and_bounds_the_goal() {
        let state = |change: fn(&mut crate::bench::RunView)| {
            let mut run = runs::fixture(RunState::Working, Stage::Criteria);
            change(&mut run);
            text(&run_card(run), "State").unwrap()
        };
        fn run_card(run: crate::bench::RunView) -> Card {
            run_of(Kind::Status, run)
        }
        fn run_of(kind: Kind, run: crate::bench::RunView) -> Card {
            super::run(kind, Some(&glance(run)))
        }
        assert_eq!(state(|_| {}), "Worker lost");
        assert_eq!(state(|r| r.active = true), "Working");
        assert_eq!(state(|r| r.halting = true), "Stopping");
        assert_eq!(
            state(|r| r.state = RunState::Waiting),
            "Waiting for a reply"
        );
        assert_eq!(state(|r| r.state = RunState::Verified), "Verified");
        assert_eq!(state(|r| r.state = RunState::Unverified), "Not verified");
        // Before any criteria there are no checks to count, and a run that
        // answers for itself says nothing about a script.
        let early = run_card(runs::fixture(RunState::Working, Stage::Inspect));
        assert!(text(&early, "Checks").is_none() && text(&early, "Replies").is_none());
        for (goal, shown) in [
            ("Tidy /home/someone/notes", None),
            ("Use api_key=fixture", None),
            ("Hide\u{200b}this", None),
            (
                "  Keep this goal.\nOn two lines.  ",
                Some("Keep this goal.\nOn two lines."),
            ),
        ] {
            let mut run = runs::fixture(RunState::Stopped, Stage::Test);
            run.goal = goal.into();
            let card = run_of(Kind::Resume, run);
            let field = text(&card, "Goal").unwrap();
            match shown {
                Some(expected) => assert_eq!(field, expected),
                None => assert_eq!(field, "Not shown. It holds text these controls withhold."),
            }
            assert!(!serde_json::to_string(&card).unwrap().contains("someone"));
        }
        let mut long = runs::fixture(RunState::Stopped, Stage::Test);
        long.goal = "é".repeat(4000 / 2);
        let field = text(&run_of(Kind::Stop, long), "Goal").unwrap();
        assert!(field.chars().count() == 420 && field.ends_with('…'));
        plain(&field, 420, false).unwrap();
    }
}
