//! Issues and failed checks on GitHub that become goals.
use crate::{
    Ctx, project,
    queue::{self, Now},
    runs,
    term::{Term, brief, clean, count},
    wb::{self, Action, Issue, Origin, Source, View, Watch},
    worker::{self, Fail, Res},
};

struct Found {
    say: String,
    repository: String,
    issues: Vec<Issue>,
    more: bool,
    view: View,
}

fn read(project: i64, label: &str, number: Option<u64>) -> Res<Found> {
    let (say, view) = worker::ask(Action::Issues {
        project,
        label: label.into(),
        number,
    })?;
    let View::Issues {
        repository,
        issues,
        more,
        ..
    } = &view
    else {
        return project::unexpected();
    };
    Ok(Found {
        say,
        repository: repository.clone(),
        issues: issues.clone(),
        more: *more,
        view,
    })
}

fn whole(text: &str) -> Res<u64> {
    let text = text.strip_prefix('#').unwrap_or(text);
    let number = text.parse().ok().filter(|n| *n > 0);
    number.ok_or_else(|| Fail::usage("Name the issue by its number, such as 12."))
}

fn one(found: &Found, number: u64) -> Res<&Issue> {
    let issue = found.issues.iter().find(|i| i.number == number);
    issue.ok_or_else(|| {
        Fail::new(format!(
            "{} has no open issue {number}.",
            clean(&found.repository)
        ))
    })
}

/// The goal an issue makes, with what the owner adds to it.
pub fn goal(ctx: &Ctx, number: &str, words: &str) -> Res<(String, Origin)> {
    let number = whole(number)?;
    let p = runs::chosen(ctx)?;
    let found = read(p.project, "", Some(number))?;
    let mut goal = one(&found, number)?.goal.clone();
    if !words.is_empty() {
        goal = format!("{words}\n\n{goal}");
        if !wb::valid_goal(&goal) {
            return Err(Fail::usage(
                "The issue and your own words are too long together. Say it in fewer words.",
            ));
        }
    }
    let repository = found.repository;
    Ok((goal, Origin::Issue { repository, number }))
}

/// The open issues, or one of them as the goal it would make.
pub fn issues(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let p = project::choose(ctx.line.get("project"))?;
    let number = ctx.line.word().map(whole).transpose()?;
    let found = read(p.project, ctx.line.get("label").unwrap_or(""), number)?;
    if let Some(number) = number {
        let issue = one(&found, number)?;
        term.heading(&format!("Issue {number} of {}", found.repository));
        for line in issue.goal.lines() {
            term.line(&format!("  {line}"));
        }
        if issue.shortened {
            term.line("The issue is longer than a goal may be, so its end is left out.");
        }
        term.next("Do it with", &format!("formation improve --issue {number}"));
    } else {
        for i in &found.issues {
            let labels = if i.labels.is_empty() {
                String::new()
            } else {
                format!("  [{}]", i.labels.join(", "))
            };
            let text = format!("{}  {}{labels}", i.number, brief(&i.title, 80));
            term.mark("·", &text);
        }
        term.line(&found.say);
        if !found.issues.is_empty() {
            term.next("Do one with", "formation improve --issue N");
        }
    }
    term.view(&found.say, found.view);
    Ok(0)
}

pub fn show(term: &Term, w: &Watch) {
    let note = if w.note.is_empty() {
        String::new()
    } else {
        format!("\n{}", w.note)
    };
    term.mark(
        if w.stuck { "!" } else { "·" },
        &format!(
            "{}  GitHub starts work in {}: {} in {}. {} of {} used in the last day.{note}",
            w.id,
            w.name,
            w.source.say(),
            w.repository,
            w.used,
            w.daily
        ),
    );
}

fn report(term: &Term, now: Now) {
    for w in now.watches() {
        show(term, w);
    }
    if now.watches().is_empty() {
        term.line("Nothing on GitHub starts work.");
        term.next("Let your labels do it with", "formation watch issues");
    } else if !now.background() {
        term.next(
            "It does not look by itself yet. To look every 10 to 15 minutes, run",
            "formation queue background on",
        );
    }
    term.view(&now.say.clone(), now.view);
}

fn chosen<'a>(ctx: &Ctx, now: &'a Now) -> Res<&'a Watch> {
    let id: Option<i64> = ctx.line.words.get(1).and_then(|w| w.parse().ok());
    let id = id.ok_or_else(|| Fail::usage("Name it by its number in 'formation watch'."))?;
    let found = now.watches().iter().find(|w| w.id == id);
    found.ok_or_else(|| Fail::new("There is nothing with that number in 'formation watch'."))
}

/// What on GitHub may start work.
pub fn watch(ctx: &Ctx) -> Res<u8> {
    let (term, line) = (&ctx.term, &ctx.line);
    let source = match line.word() {
        None => {
            report(term, Now::read()?);
            return Ok(0);
        }
        Some("now") => {
            let now = Now::read()?;
            let w = chosen(ctx, &now)?;
            let names = queue::asked([(&w.policy, &w.advisor, Some(&w.reviewer))].into_iter());
            term.confirm(&format!(
                "Look at {} once now and start what is found? {}",
                clean(&w.repository),
                queue::warning(&names)?
            ))?;
            let action = Action::WatchNow {
                watch: w.id,
                confirmed: true,
            };
            let code = queue::launch(term, action, line.has("follow"))?;
            // Why something it found did not start.
            let now = Now::read()?;
            let held = now.watches().iter();
            for w in held.filter(|found| found.id == w.id && !found.note.is_empty()) {
                show(term, w);
            }
            return Ok(code);
        }
        Some("end") => {
            let now = Now::read()?;
            let watch = chosen(ctx, &now)?.id;
            let now = Now::of(worker::ask(Action::EndWatch { watch })?)?;
            term.mark("✓", "It starts nothing more. Work already started goes on.");
            report(term, now);
            return Ok(0);
        }
        Some("issues") => Source::Issues {
            label: line.get("label").unwrap_or(wb::LABEL).into(),
        },
        Some("checks") => Source::Checks {
            branch: line.get("branch").unwrap_or("").into(),
        },
        Some(other) => {
            return Err(Fail::usage(format!(
                "Say issues, checks, now or end, not {other:?}. See 'formation help watch'."
            )));
        }
    };
    if line.words.len() > 1 {
        return Err(Fail::usage(
            "Name a label with --label and a branch with --branch.",
        ));
    }
    let wrong = match &source {
        Source::Issues { .. } => line.has("branch"),
        Source::Checks { .. } => line.has("label"),
    };
    if wrong {
        return Err(Fail::usage(
            "--label goes with issues, and --branch goes with checks.",
        ));
    }
    if !source.valid() {
        return Err(Fail::usage("That label or branch name cannot be used."));
    }
    let p = runs::chosen(ctx)?;
    let team = runs::Team::of(line, None)?;
    let reviewer = team.reviews.clone().ok_or(Fail::usage(
        "Name who reviews with --reviews. Work that GitHub starts needs a second opinion.",
    ))?;
    let policy = runs::policy(ctx, wb::Policy::default())?;
    let daily = line.number("daily")?.unwrap_or(4);
    let what = match &source {
        Source::Issues { label } => {
            let found = read(p.project, label, None)?;
            let waiting = match found.issues.len() {
                0 => "No open issue has it now.".into(),
                n => format!(
                    "{}{} now, and only those you labelled yourself start.",
                    count(n, "open issue has it", "open issues have it"),
                    if found.more { " or more" } else { "" }
                ),
            };
            format!(
                "Start work in {} on each issue of {} that you label {}? Only a label you put on yourself counts. {waiting} The issue's words go to the models, and others may have written them.",
                clean(&p.name),
                clean(&found.repository),
                clean(label)
            )
        }
        Source::Checks { .. } => format!(
            "Start work in {} when {} fail on GitHub? The names of the checks and the end of their records go to the models.",
            clean(&p.name),
            clean(&source.say())
        ),
    };
    term.confirm(&format!(
        "{what} Up to {} a day. Nothing is posted on GitHub. {}",
        count(daily as usize, "goal", "goals"),
        team.says(policy.consults, &policy)?
    ))?;
    let now = Now::of(worker::ask(Action::Watch {
        project: p.project,
        source,
        policy,
        advisor: team.answers,
        reviewer,
        daily,
    })?)?;
    report(term, now);
    Ok(0)
}
