//! The rules every run in a project follows: files such as AGENTS.md that
//! their owner read and approved, closed folders and required checks.
use crate::{
    Ctx, project,
    term::{Term, clean, count},
    wb::{self, Action, Rules, RulesFile, RulesState, Standards, View},
    worker::{self, Fail, Res},
};

pub fn read(project: i64, also: &[String]) -> Res<(String, Box<Standards>)> {
    match worker::ask(Action::Rules {
        project,
        also: also.to_vec(),
    })? {
        (say, View::Rules { rules }) => Ok((say, rules)),
        _ => project::unexpected(),
    }
}

fn save(term: &Term, now: &Standards, rules: Rules) -> Res<()> {
    wb::validate_rules(&rules).map_err(Fail::new)?;
    let (say, view) = worker::ask(Action::SaveRules {
        project: now.project,
        previous: now.revision,
        rules,
    })?;
    term.mark("✓", &say);
    term.view(&say, view);
    Ok(())
}

fn scope(file: &RulesFile) -> String {
    if file.folder.is_empty() {
        "the whole project".into()
    } else {
        file.folder.clone()
    }
}

fn size(text: &str) -> String {
    count(text.lines().count(), "line", "lines")
}

/// A file as its owner reads it before it counts. Every line is led by a bar,
/// so nothing in it can pass for a line of this command.
fn print(term: &Term, file: &RulesFile) {
    let bar = |line: &str| term.line(&format!("  │ {line}"));
    if file.state == RulesState::Changed {
        term.heading(&format!("{}  what changed", file.path));
        for line in &file.change {
            bar(line);
        }
        if file.change.is_empty() {
            bar("Only its line endings changed.");
        }
    } else {
        term.heading(&format!("{}  for {}", file.path, scope(file)));
        for line in file.text.lines() {
            bar(line);
        }
    }
    term.line("");
}

fn show(term: &Term, now: &Standards) {
    for file in &now.files {
        let (mark, says) = match file.state {
            RulesState::Followed => ("✓", format!("is followed for {}.", scope(file))),
            RulesState::Changed => (
                "!",
                "changed since you approved it. Runs follow the words you approved.".into(),
            ),
            RulesState::Gone => (
                "!",
                "cannot be read in the last commit any more, so new runs leave it out if it is gone."
                    .into(),
            ),
            RulesState::Waiting => (
                "·",
                format!(
                    "is not followed. It has {}{}.",
                    size(&file.text),
                    if file.proposed {
                        ", and the project proposes it"
                    } else {
                        ""
                    }
                ),
            ),
        };
        term.mark(mark, &format!("{} {says}", file.path));
    }
    if now.files.is_empty() {
        term.mark("·", "The project has no rules file that Formation knows, such as AGENTS.md. Name any text file to follow it.");
    }
    if !now.closed.is_empty() {
        term.mark(
            "✓",
            &format!("Closed to every change: {}", now.closed.join(", ")),
        );
    }
    if !now.must.is_empty() {
        term.mark(
            "✓",
            &format!("Must pass after every change: {}", now.must.join(", ")),
        );
    }
    for note in &now.notes {
        term.mark("·", note);
    }
    let (closed, must) = now.news();
    if !closed.is_empty() {
        term.mark(
            "·",
            &format!(
                "{} proposes to close: {}",
                wb::PROJECT_FILE,
                closed.join(", ")
            ),
        );
    }
    if !must.is_empty() {
        term.mark(
            "·",
            &format!(
                "{} proposes to require: {}",
                wb::PROJECT_FILE,
                must.join(", ")
            ),
        );
    }
}

/// What to type next, for what still waits.
fn hints(term: &Term, now: &Standards) {
    let (closed, must) = now.news();
    if now.waiting().next().is_some() {
        term.next("Read and approve with", "formation rules --approve");
    }
    if !closed.is_empty() || !must.is_empty() {
        term.next(
            "Take what the project proposes with",
            "formation rules --accept",
        );
    }
}

/// Show these files and add them, exactly as they were shown.
fn approve(term: &Term, now: &Standards, rules: &mut Rules, paths: &[String]) -> Res<()> {
    for path in paths {
        let Some(file) = now.files.iter().find(|f| f.path == *path) else {
            let why = now.notes.iter().find(|n| n.contains(path.as_str()));
            return Err(Fail::new(
                why.cloned()
                    .unwrap_or_else(|| format!("{} cannot be followed.", clean(path))),
            ));
        };
        if !now.with(rules, path) {
            return Err(Fail::new(format!(
                "{} is not in the project's last commit.",
                clean(path)
            )));
        }
        if file.state != RulesState::Followed {
            print(term, file);
        }
    }
    Ok(())
}

fn question(files: usize) -> String {
    format!(
        "Follow {} in every run here? The text goes to each model you ask.",
        if files == 1 {
            "this file".into()
        } else {
            format!("these {files} files")
        }
    )
}

pub fn rules(ctx: &Ctx) -> Res<u8> {
    let (term, line) = (&ctx.term, &ctx.line);
    let p = project::choose(line.get("project"))?;
    let named: Vec<String> = line
        .words
        .iter()
        .map(|w| w.strip_prefix("./").unwrap_or(w).to_owned())
        .collect();
    for path in &named {
        wb::valid_path(path).map_err(|_| {
            Fail::usage(
                "Name a file by its path from the top of the project, such as docs/STYLE.md.",
            )
        })?;
    }
    let (say, now) = read(p.project, &named)?;
    if line.has("export") {
        if term.json {
            term.view(&say, View::Rules { rules: now });
        } else {
            term.raw(&now.file);
        }
        return Ok(0);
    }
    let alone = ["approve", "drop", "accept"].iter().filter(|o| line.has(o));
    if alone.count() > 1 {
        return Err(Fail::usage("Use one of --approve, --drop and --accept."));
    }
    let mut next = now.settled();
    let mut ask = vec![];
    if line.has("approve") {
        let paths: Vec<String> = if named.is_empty() {
            now.waiting().map(|f| f.path.clone()).collect()
        } else {
            named.clone()
        };
        if let Some(seen) = line.get("seen") {
            let same = |f: &RulesFile| f.path == paths[0] && !seen.is_empty() && f.sha256 == seen;
            if paths.len() != 1 {
                return Err(Fail::usage("--seen takes the digest of one named file."));
            }
            if !now.files.iter().any(same) {
                return Err(Fail::new(
                    "That file has other content now. Read it again. Nothing was saved.",
                ));
            }
        }
        approve(term, &now, &mut next, &paths)?;
        if !paths.is_empty() {
            ask.push(question(paths.len()));
        }
    } else if line.has("seen") {
        return Err(Fail::usage("--seen goes with --approve."));
    }
    if line.has("drop") {
        if named.is_empty() {
            return Err(Fail::usage("Name the files to stop following."));
        }
        for path in &named {
            let before = next.files.len();
            next.files.retain(|f| f.path != *path);
            if next.files.len() == before {
                return Err(Fail::new(format!("{path} is not followed.")));
            }
        }
    }
    if line.has("accept") {
        let Some(proposal) = &now.proposal else {
            return Err(Fail::new(now.notes.first().cloned().unwrap_or_else(|| {
                format!("The project's last commit has no {}.", wb::PROJECT_FILE)
            })));
        };
        let paths: Vec<String> = now
            .waiting()
            .filter(|f| proposal.rules.contains(&f.path))
            .map(|f| f.path.clone())
            .collect();
        approve(term, &now, &mut next, &paths)?;
        let (closed, must) = now.news();
        if !paths.is_empty() {
            ask.push(question(paths.len()));
        }
        if !closed.is_empty() {
            ask.push(format!("Close {} to every change?", closed.join(", ")));
        }
        if !must.is_empty() {
            ask.push(format!("Require {} every time?", must.join(", ")));
        }
        next.closed.extend(closed);
        next.must.extend(must);
    }
    let plain = |path: &str| path.trim_end_matches('/').to_owned();
    for path in line.all("open").iter().map(|p| plain(p)) {
        let before = next.closed.len();
        next.closed.retain(|c| *c != path);
        if next.closed.len() == before {
            return Err(Fail::new(format!("{path} is not closed.")));
        }
    }
    for path in line.all("close").iter().map(|p| plain(p)) {
        if !next.closed.contains(&path) {
            next.closed.push(path);
        }
    }
    for name in line.all("not-must") {
        let before = next.must.len();
        next.must.retain(|m| *m != name);
        if next.must.len() == before {
            return Err(Fail::new(format!("The check {name} is not required.")));
        }
    }
    for name in line.all("must") {
        if !next.must.contains(&name) {
            next.must.push(name);
        }
    }
    if next == now.settled() {
        let asked = ["approve", "accept", "close", "must"]
            .iter()
            .any(|o| line.has(o));
        if term.json {
            term.view(&say, View::Rules { rules: now });
            return Ok(0);
        }
        for file in now.files.iter().filter(|f| named.contains(&f.path)) {
            print(term, file);
        }
        term.heading(&format!("Rules of {}", p.name));
        show(term, &now);
        if asked {
            term.line("That is settled already, so nothing changed.");
        } else {
            hints(term, &now);
        }
        return Ok(0);
    }
    // Closing a folder or requiring a check narrows what runs may do, and the
    // owner just typed it. Only text that will be followed is asked about.
    if !ask.is_empty() {
        if term.json && !term.yes {
            term.view(&say, View::Rules { rules: now });
            return Ok(0);
        }
        term.confirm(&ask.join(" "))?;
    }
    save(term, &now, next)?;
    Ok(0)
}

/// The last step of the setup. A general yes does not cover text that nobody
/// read, so then it only says what waits.
pub fn step(term: &Term, project: i64) -> Res<()> {
    let (_, now) = read(project, &[])?;
    let (closed, must) = now.news();
    let waiting: Vec<String> = now.waiting().map(|f| f.path.clone()).collect();
    if waiting.is_empty() && closed.is_empty() && must.is_empty() && now.revision == 0 {
        return Ok(());
    }
    term.heading("5  Rules this project's runs follow");
    show(term, &now);
    let mut next = now.settled();
    if term.json || term.yes || !term.asks() {
        hints(term, &now);
        return Ok(());
    }
    if !waiting.is_empty() && term.agreed("Read what waits for you now?")? {
        let mut with = next.clone();
        approve(term, &now, &mut with, &waiting)?;
        if term.agreed(&question(waiting.len()))? {
            next = with;
        }
    }
    if !closed.is_empty()
        && term.agreed(&format!("Close {} to every change?", closed.join(", ")))?
    {
        next.closed.extend(closed);
    }
    if !must.is_empty() && term.agreed(&format!("Require {} every time?", must.join(", ")))? {
        next.must.extend(must);
    }
    if next == now.settled() {
        hints(term, &now);
        return Ok(());
    }
    save(term, &now, next)
}
