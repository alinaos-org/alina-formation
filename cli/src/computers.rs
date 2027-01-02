//! The owner's other computers: name one, compare its key, and choose what
//! runs there.
use crate::{
    Ctx, project, runs,
    term::{Term, brief, count},
    wb::{self, Action, Ask, Machine, RunState, View},
    worker::{self, Fail, Res},
};

struct Now {
    say: String,
    machines: Vec<Machine>,
    about: Option<i64>,
    note: String,
}

impl Now {
    fn of(action: Action) -> Res<Self> {
        match worker::ask(action)? {
            (
                say,
                View::Machines {
                    machines,
                    about,
                    note,
                },
            ) => Ok(Self {
                say,
                machines,
                about,
                note,
            }),
            _ => project::unexpected(),
        }
    }

    /// The one the request was about.
    fn one(&self) -> Res<&Machine> {
        let found = self.machines.iter().find(|m| Some(m.id) == self.about);
        found.map_or_else(project::unexpected, Ok)
    }

    /// Say what came of it, and end with the whole answer for a script.
    fn end(self, term: &Term) -> u8 {
        term.line(&self.note);
        self.view(term);
        0
    }

    fn view(self, term: &Term) {
        let view = View::Machines {
            machines: self.machines,
            about: self.about,
            note: self.note,
        };
        term.view(&self.say, view);
    }
}

pub fn all() -> Res<Vec<Machine>> {
    Ok(Now::of(Action::Machines)?.machines)
}

/// Where a project's checks run, if that is not here.
pub fn of(project: i64) -> Res<Option<Machine>> {
    let mut all = all()?.into_iter();
    Ok(all.find(|m| m.projects.contains(&project)))
}

/// A computer by its name or number.
pub fn named(name: &str) -> Res<Machine> {
    let all = all()?;
    let found = all
        .iter()
        .find(|m| m.reach.name.eq_ignore_ascii_case(name))
        .or_else(|| all.iter().find(|m| m.id.to_string() == name));
    found.cloned().ok_or_else(|| {
        let names: Vec<_> = all.iter().map(|m| m.reach.name.as_str()).collect();
        Fail::new(if names.is_empty() {
            "No other computer is set up. 'formation help computer' says how to add one.".into()
        } else {
            format!(
                "No computer is called {name}. There is {}.",
                names.join(", ")
            )
        })
    })
}

/// A name as a shell takes it.
fn typed(name: &str) -> String {
    if name.contains(' ') {
        format!("'{name}'")
    } else {
        name.into()
    }
}

/// `[USER@]HOST[:PORT]`, with brackets around an IPv6 address.
fn place(text: &str) -> Res<(String, String, u16)> {
    let (user, rest) = match text.rsplit_once('@') {
        Some((user, rest)) => (user.to_owned(), rest),
        None => (std::env::var("USER").unwrap_or_default(), text),
    };
    let (host, port) = match rest.strip_prefix('[') {
        Some(rest) => rest
            .split_once(']')
            .map(|(host, port)| {
                (
                    host,
                    port.strip_prefix(':').or((port.is_empty()).then_some("22")),
                )
            })
            .unwrap_or((rest, None)),
        // More than one colon is an address without a port.
        None if rest.matches(':').count() > 1 => (rest, Some("22")),
        None => match rest.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (rest, Some("22")),
        },
    };
    let port = port.and_then(|p| p.parse().ok()).filter(|p| *p > 0);
    let port = port.ok_or(Fail::usage(
        "Say where the computer is, such as --at me@tower.lan or --at me@tower.lan:2222.",
    ))?;
    Ok((user, host.to_owned(), port))
}

fn add(ctx: &Ctx, name: &str) -> Res<u8> {
    let (term, line) = (&ctx.term, &ctx.line);
    let need = |long: &str, why: &str| {
        line.get(long)
            .ok_or_else(|| Fail::usage(format!("Add --{long} {why}")))
    };
    let (user, host, port) = place(need(
        "at",
        "with where the computer is, such as me@tower.lan.",
    )?)?;
    let program = need(
        "program",
        "with the full path of formation-local on that computer. 'command -v formation-local' prints it there.",
    )?;
    let reach = wb::Reach {
        name: name.into(),
        host,
        user,
        port,
        key_file: match line.get("key") {
            Some(path) => project::absolute(path)?,
            None => String::new(),
        },
        program: program.into(),
    };
    wb::validate_reach(&reach).map_err(Fail::usage)?;
    let now = Now::of(Action::AddMachine {
        machine: Box::new(reach),
    })?;
    let there = now.one()?.clone();
    if there.trusted {
        return Ok(now.end(term));
    }
    let print = &there.fingerprint;
    match line.get("fingerprint") {
        Some(read) if read == print => {}
        Some(_) => {
            return Err(Fail::new(format!(
                "{name} presented {print}, which is not the fingerprint you gave. It was not confirmed, and nothing is sent to it."
            )));
        }
        // Whoever only says yes has not compared anything.
        None if term.yes || !term.asks() => {
            return Err(Fail::usage(format!(
                "{} Then add it again with --fingerprint and what you read there.",
                now.note
            )));
        }
        None => {
            term.line(&now.note);
            if !term.agreed("Does that computer show the same text?")? {
                return Err(Fail::new(
                    "It was not confirmed, and nothing is sent to it.",
                ));
            }
        }
    }
    let now = Now::of(Action::TrustMachine {
        machine: there.id,
        fingerprint: print.clone(),
        confirmed: true,
    })?;
    term.line(&now.note);
    term.next(
        "Bring the tools a project's checks use with",
        &format!("formation computer prepare {}", typed(name)),
    );
    term.next(
        "Then run its checks there with",
        &format!("formation computer use {}", typed(name)),
    );
    now.view(term);
    Ok(0)
}

fn list(term: &Term) -> Res<u8> {
    let now = Now::of(Action::Machines)?;
    if !term.json {
        let projects = if now.machines.iter().any(|m| !m.projects.is_empty()) {
            project::linked()?.1
        } else {
            vec![]
        };
        for m in &now.machines {
            let needs = m.facts.as_ref().map_or(&[][..], |f| &f.needs);
            let mut text = format!(
                "{}  {}, {}@{}",
                m.id, m.reach.name, m.reach.user, m.reach.host
            );
            text.push_str(match (m.trusted, m.seen) {
                (false, _) => ". Its key is not confirmed",
                (true, None) => ". It has not answered yet",
                (true, Some(_)) => ". Last answered ",
            });
            if let Some(at) = m.seen.filter(|_| m.trusted) {
                text.push_str(&runs::ago(at));
            }
            text.push('.');
            for need in needs {
                text.push_str(&format!("\n{need}"));
            }
            for id in &m.projects {
                let name = projects.iter().find(|p| p.project == *id);
                let name = name.map_or("a project", |p| p.name.as_str());
                text.push_str(&format!("\nThe checks of {name} run there."));
            }
            for run in &m.runs {
                text.push_str(&format!("\nRun {} is there now.", runs::short(run)));
            }
            let ready = m.trusted && needs.is_empty();
            term.mark(if ready { "✓" } else { "!" }, &text);
        }
        term.line(&now.say);
        if now.machines.is_empty() {
            term.next("See how to add one with", "formation help computer");
        }
    }
    now.view(term);
    Ok(0)
}

pub fn computer(ctx: &Ctx) -> Res<u8> {
    let (term, line) = (&ctx.term, &ctx.line);
    let Some(action) = line.word() else {
        return list(term);
    };
    if !["add", "look", "prepare", "use", "remove"].contains(&action) {
        return Err(Fail::usage(format!(
            "There is no action {action:?} for a computer. See 'formation help computer'."
        )));
    }
    let name = line.words.get(1).map(String::as_str);
    let name = name.ok_or(Fail::usage("Name the computer."))?;
    let chosen = || project::choose(line.get("project"));
    match action {
        "add" => return add(ctx, name),
        "use" if name == "here" => {
            let now = Now::of(Action::UseMachine {
                project: chosen()?.project,
                machine: None,
                confirmed: true,
            })?;
            return Ok(now.end(term));
        }
        _ => {}
    }
    let there = named(name)?;
    let (machine, name) = (there.id, &there.reach.name);
    let action = match action {
        "look" => Action::ProbeMachine {
            machine,
            // Without a project it still says what it can do.
            project: match line.get("project") {
                Some(_) => Some(chosen()?.project),
                None => chosen().ok().filter(|p| p.checks > 0).map(|p| p.project),
            },
        },
        "prepare" => {
            let p = chosen()?;
            term.confirm(&format!(
                "Add the tools that the checks of {} use to the Nix store of {name}? Every account there can read them.",
                p.name
            ))?;
            term.line("Copying what it lacks. This can take a while.");
            Action::PrepareMachine {
                machine,
                project: p.project,
                confirmed: true,
            }
        }
        "use" => {
            let p = chosen()?;
            term.confirm(&format!(
                "Run the checks of {} on {name} from now on? It receives the project's files and check settings each time.",
                p.name
            ))?;
            Action::UseMachine {
                project: p.project,
                machine: Some(machine),
                confirmed: true,
            }
        }
        _ => {
            term.confirm(&format!(
                "Forget {name}? It is asked to remove what it kept for you."
            ))?;
            Action::RemoveMachine {
                machine,
                confirmed: true,
            }
        }
    };
    Ok(Now::of(action)?.end(term))
}

pub fn send(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let name = ctx.line.word().ok_or(Fail::usage(
        "Name the computer, such as: formation send Tower",
    ))?;
    let there = named(name)?;
    let name = &there.reach.name;
    let ended = |r: &wb::RunView| matches!(r.state, RunState::Verified | RunState::Unverified);
    let run = runs::pick(
        ctx,
        ctx.line.words.get(1).map(String::as_str),
        "has no unfinished run that could be sent.",
        &|r| r.away.is_none() && !ended(r),
    )?;
    let id = runs::short(&run.id).to_owned();
    if let Some(away) = &run.away {
        return Err(Fail::new(format!("This run is on {} already.", away.name)));
    }
    if ended(&run) {
        return Err(Fail::new("This run has finished."));
    }
    if runs::busy(&run) {
        return Err(Fail::new(format!(
            "The run is being worked on here. Run 'formation stop {id}' first."
        )));
    }
    if run.state == RunState::Waiting && matches!(run.ask.as_deref(), Some(Ask::Approve { .. })) {
        return Err(Fail {
            code: 3,
            message: format!(
                "It waits for you to read the proposed parts. Run 'formation parts {id}'."
            ),
        });
    }
    let again = runs::certain(ctx, &run)?;
    let most = run.policy.consults.saturating_sub(run.consults);
    let team = if run.simulated || most == 0 {
        None
    } else {
        Some(runs::Team::there(ctx)?)
    };
    term.heading(&format!("Run {id}: {}", brief(&run.goal, 100)));
    let who = team.as_ref().map_or(String::new(), |t| {
        let of = |a: &wb::Advisor| match a.client {
            wb::Client::Auto => format!("a subscription signed in on {name}"),
            wb::Client::Ollama => format!("{} on {name}", a.label()),
            wb::Client::Agent => a.label(),
            _ => format!("{} as signed in on {name}", a.label()),
        };
        let review = match &t.reviews {
            Some(r) => format!("reviews come from {}", of(r)),
            None => "nobody reviews it".into(),
        };
        let mut asked = std::iter::once(&t.answers).chain(&t.reviews);
        let sends = if asked.any(|a| a.client.subscribed()) {
            " Each request to a subscription sends project text to its provider and counts toward it."
        } else {
            ""
        };
        format!(
            " Answers come from {} and {review}, with up to {}.{sends}",
            of(&t.answers),
            count(most as usize, "model request", "model requests")
        )
    });
    term.confirm(&format!(
        "Move this run to {name}? Its project files, goal and records go there. No sign-in or key is sent.{who}"
    ))?;
    term.line(&format!(
        "It goes on there if you leave. 'formation status {id} --follow' brings it back."
    ));
    let (advisor, reviewer) = team.map_or((None, None), |t| (Some(t.answers), t.reviews));
    runs::drive(
        term,
        runs::Drive {
            first: vec![Action::SendRun {
                run: run.id.clone(),
                machine: there.id,
                advisor,
                reviewer,
                confirmed: true,
            }],
            run: Some(run.id),
            team: None,
            again,
        },
    )
}

pub fn take_back(ctx: &Ctx) -> Res<u8> {
    let run = runs::pick(
        ctx,
        ctx.line.word(),
        "has no run on another computer.",
        &|r| r.away.is_some(),
    )?;
    let Some(away) = &run.away else {
        return Err(Fail::new("This run is on this computer."));
    };
    ctx.term.confirm(&format!(
        "Go on here with run {} as it was when it left, without what {} did? To bring that back, use 'formation status {0} --follow' instead.",
        runs::short(&run.id),
        away.name
    ))?;
    runs::settled(
        &ctx.term,
        Action::ReclaimRun {
            run: run.id,
            confirmed: true,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_read_as_ssh_users_write_it() {
        let at = |text: &str| place(text).ok();
        let is = |user: &str, host: &str, port| Some((user.to_owned(), host.to_owned(), port));
        assert_eq!(at("me@tower.lan"), is("me", "tower.lan", 22));
        assert_eq!(at("me@tower.lan:2222"), is("me", "tower.lan", 2222));
        assert_eq!(at("me@[::1]:2222"), is("me", "::1", 2222));
        assert_eq!(at("me@[::1]"), is("me", "::1", 22));
        assert_eq!(at("me@fe80::1"), is("me", "fe80::1", 22));
        for bad in [
            "me@h:",
            "me@h:0",
            "me@h:x",
            "me@h:70000",
            "me@[::1",
            "me@[::1]22",
        ] {
            assert_eq!(at(bad), None, "{bad}");
        }
    }
}
