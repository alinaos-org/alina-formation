//! Coding agents the owner adds: any program that speaks the Agent Client
//! Protocol.
use crate::{
    Ctx, project,
    term::{Term, clean, count},
    wb::{self, Action, Added, Advisor, Agent, Known, Looked, Pays, View},
    worker::{self, Fail, Res},
};
use std::process::Command;

struct Now {
    say: String,
    agents: Vec<Added>,
    known: Vec<Known>,
    looked: Option<Looked>,
}

impl Now {
    fn of((say, view): (String, View)) -> Res<Self> {
        match view {
            View::Agents {
                agents,
                known,
                looked,
            } => Ok(Self {
                say,
                agents,
                known,
                looked,
            }),
            _ => project::unexpected(),
        }
    }
    fn ask(action: Action) -> Res<Self> {
        Self::of(worker::ask(action)?)
    }
    fn view(self) -> (String, View) {
        (
            self.say,
            View::Agents {
                agents: self.agents,
                known: self.known,
                looked: self.looked,
            },
        )
    }
    fn added(&self, name: &str) -> Res<&Added> {
        self.agents
            .iter()
            .find(|a| a.agent.name == name)
            .ok_or_else(|| {
                Fail::new(format!(
                    "No agent is called {name}. 'formation agent' lists them."
                ))
            })
    }
}

pub fn all() -> Res<Vec<Added>> {
    Ok(Now::ask(Action::Agents)?.agents)
}

/// The same advisor with the model its owner said the agent uses, when none
/// was named. What is confirmed and who may review then go by that model.
pub fn full(advisor: Advisor) -> Res<Advisor> {
    let Some((name, model)) = advisor.agent() else {
        return Ok(advisor);
    };
    let now = Now::ask(Action::Agents)?;
    let agent = &now.added(name)?.agent;
    if !model.is_empty() || agent.model.is_empty() {
        return Ok(advisor);
    }
    Ok(Advisor {
        model: format!("{name}:{}", agent.model),
        ..advisor
    })
}

/// What asking these agents costs, in their owner's words.
pub fn price(names: &[Advisor]) -> Res<String> {
    let mut wanted: Vec<&str> = names
        .iter()
        .filter_map(|a| a.agent().map(|(name, _)| name))
        .collect();
    wanted.dedup();
    if wanted.is_empty() {
        return Ok(String::new());
    }
    Ok(all()?
        .iter()
        .filter(|a| wanted.contains(&&a.agent.name[..]))
        .map(|a| {
            format!(
                " {} runs in a sandbox with a copy of the project and the network. It has had {} of its {} requests in a day. {}",
                a.agent.name,
                a.used,
                a.agent.daily,
                a.agent.pays.says()
            )
        })
        .collect())
}

fn show(term: &Term, a: &Added) {
    let model = match &a.agent.model[..] {
        "" => "Its model is not known, so it cannot review.".into(),
        model => format!("It uses {model}."),
    };
    let here = if a.here {
        ""
    } else {
        " Its program is no longer there."
    };
    term.mark(
        if a.here { "✓" } else { "✗" },
        &format!(
            "{}: {} of {} requests in a day. {model} {}{here}",
            a.agent.name,
            a.used,
            a.agent.daily,
            a.agent.pays.says()
        ),
    );
}

fn told(term: &Term, l: &Looked) {
    let who = match (&l.title[..], &l.version[..]) {
        ("", _) => l.name.clone(),
        (title, "") => title.into(),
        (title, version) => format!("{title} {version}"),
    };
    if l.ready {
        term.mark("✓", &format!("{who} is ready."));
    } else {
        term.mark("✗", &format!("{} is not ready. {}", l.name, l.note));
        return;
    }
    if !l.note.is_empty() {
        term.mark("!", &l.note);
    }
    if !l.model.is_empty() {
        term.line(&format!("  Model: {}", l.model));
    }
    if !l.models.is_empty() {
        const MOST: usize = 30;
        let more = l.models.len().saturating_sub(MOST);
        let shown: Vec<&str> = l.models.iter().take(MOST).map(String::as_str).collect();
        term.line(&format!("  It offers: {}", shown.join(", ")));
        if more > 0 {
            term.line(&format!("  and {more} more, with --json."));
        }
    }
}

fn end(term: &Term, now: Now) -> u8 {
    let (say, view) = now.view();
    term.view(&say, view);
    0
}

pub fn agent(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let line = &ctx.line;
    let what = line.word();
    let name = line.words.get(1).map(String::as_str);
    let settings = [
        "program", "arg", "sign-in", "folder", "model", "pays", "daily",
    ];
    if what != Some("add") && settings.iter().any(|o| line.has(o)) {
        return Err(Fail::usage("Settings go with 'formation agent add NAME'."));
    }
    let name = |now: &Now| -> Res<String> {
        let name = name.ok_or(Fail::usage("Name the agent."))?;
        now.added(name)?;
        Ok(name.into())
    };
    match what {
        None | Some("list") => {
            let now = Now::ask(Action::Agents)?;
            for a in &now.agents {
                show(term, a);
            }
            let found: Vec<&Known> = (now.known.iter())
                .filter(|k| !k.program.is_empty())
                .filter(|k| now.agents.iter().all(|a| a.agent.name != k.name))
                .collect();
            if !found.is_empty() {
                term.heading("Installed here and not added");
                for k in &found {
                    term.mark("·", &format!("{}  {}", k.name, k.title));
                }
            }
            term.line(&now.say);
            match (now.agents.first(), found.first()) {
                (Some(a), _) => term.next(
                    "Have one write a change with",
                    &format!("formation improve --answers agent:{} GOAL", a.agent.name),
                ),
                (None, Some(k)) => {
                    term.next("Add one with", &format!("formation agent add {}", k.name));
                }
                _ => term.next(
                    "Add any program that speaks the Agent Client Protocol with",
                    "formation agent add NAME --program PATH --arg acp",
                ),
            }
            Ok(end(term, now))
        }
        Some("add") => add(ctx),
        Some("test") => {
            let name = name(&Now::ask(Action::Agents)?)?;
            look(term, &name)
        }
        Some("sign-in") => {
            let name = name(&Now::ask(Action::Agents)?)?;
            if !term.asks() {
                return Err(Fail::usage("A sign-in needs a person at a terminal."));
            }
            term.line(&format!(
                "This is {name}'s own sign-in. Formation does not read what you type. A page it opens may have to be opened by hand."
            ));
            let done = Command::new(worker::beside("formation-local")?)
                .args(["--agent-sign-in", &name])
                .status()
                .map_err(|_| Fail::new("The local worker is unavailable."))?;
            if !done.success() {
                return Err(Fail::new("The sign-in did not finish."));
            }
            look(term, &name)
        }
        Some("remove") => {
            let name = name(&Now::ask(Action::Agents)?)?;
            term.confirm(&format!(
                "Remove {name} with its private folder? Its own sign-in and settings there are deleted. Its account and its finished runs stay."
            ))?;
            let now = Now::ask(Action::RemoveAgent {
                name,
                confirmed: true,
            })?;
            term.line(&now.say);
            Ok(end(term, now))
        }
        Some(other) => Err(Fail::usage(format!(
            "There is no {:?} here. Use add, test, sign-in or remove.",
            clean(other)
        ))),
    }
}

fn look(term: &Term, name: &str) -> Res<u8> {
    let now = Now::ask(Action::LookAgent { name: name.into() })?;
    let ready = now.looked.as_ref().is_some_and(|l| l.ready);
    if let Some(l) = &now.looked {
        told(term, l);
    }
    end(term, now);
    Ok(u8::from(!ready))
}

fn add(ctx: &Ctx) -> Res<u8> {
    let (term, line) = (&ctx.term, &ctx.line);
    let name = line.words.get(1).ok_or(Fail::usage(
        "Name the agent, such as: formation agent add opencode",
    ))?;
    let now = Now::ask(Action::Agents)?;
    let before = now.agents.iter().find(|a| a.agent.name == *name);
    let known = now.known.iter().find(|k| k.name == *name);
    let old = before.map(|b| &b.agent);
    let program = match (line.get("program"), old, known) {
        (Some(path), ..) => project::absolute(path)?,
        (_, Some(old), _) => old.program.clone(),
        (_, _, Some(k)) if !k.program.is_empty() => k.program.clone(),
        (_, _, Some(k)) => {
            return Err(Fail::new(format!(
                "{} was not found. Install it first, or say where it is with --program PATH.",
                k.title
            )));
        }
        _ => {
            return Err(Fail::usage(
                "Formation does not know this agent. Give --program PATH, and --arg for what makes it speak the Agent Client Protocol.",
            ));
        }
    };
    let list = |option: &str, old: Option<&Vec<String>>, known: Option<&Vec<String>>| {
        let given = line.all(option);
        if given.is_empty() {
            old.or(known).cloned().unwrap_or_default()
        } else {
            given
        }
    };
    let pays = match line.get("pays") {
        Some(text) => Pays::ALL
            .into_iter()
            .find(|p| p.code() == text)
            .ok_or(Fail::usage("--pays is plan, metered or free."))?,
        None => match old {
            Some(old) => old.pays,
            // Without an answer, warn as if each request cost money.
            None => Pays::Metered,
        },
    };
    let agent = Agent {
        name: name.clone(),
        program,
        args: list("arg", old.map(|o| &o.args), known.map(|k| &k.args)),
        sign_in: list(
            "sign-in",
            old.map(|o| &o.sign_in),
            known.map(|k| &k.sign_in),
        ),
        folders: if line.has("folder") {
            line.all("folder")
                .iter()
                .map(|f| project::absolute(f))
                .collect::<Res<_>>()?
        } else {
            old.map(|o| o.folders.clone()).unwrap_or_default()
        },
        model: line
            .get("model")
            .map(str::to_owned)
            .or(old.map(|o| o.model.clone()))
            .unwrap_or_default(),
        pays,
        daily: line.number("daily")?.unwrap_or(old.map_or(40, |o| o.daily)),
    };
    wb::validate_agent(&agent).map_err(Fail::usage)?;
    term.heading(&format!("{}: {}", agent.name, agent.program));
    let folders = if agent.folders.is_empty() {
        String::new()
    } else {
        format!(" It can also read {}.", agent.folders.join(" and "))
    };
    term.confirm(&format!(
        "Add this program as an agent? It runs in a sandbox with a private folder for its own sign-in and sees none of your other files.{folders} When you name it for a run, it gets a copy of that project and sends what it likes of it to its own provider. It can reach the internet and services on this computer, and has no limit on memory. {} It may be asked up to {} a day.",
        agent.pays.says(),
        count(agent.daily as usize, "time", "times")
    ))?;
    let mut saved = Now::ask(Action::SaveAgent {
        agent: Box::new(agent.clone()),
        previous: before.map_or(0, |b| b.revision),
        confirmed: true,
    })?;
    term.mark("✓", &format!("{} is added.", agent.name));
    saved.looked = Now::ask(Action::LookAgent { name: name.clone() })?.looked;
    if let Some(l) = &saved.looked {
        told(term, l);
        // Knowing the model lets another one review its work, and it another's.
        if l.ready
            && agent.model.is_empty()
            && !l.model.is_empty()
            && wb::valid_agent_model(&l.model)
        {
            let revision = saved.added(name)?.revision;
            let looked = saved.looked.clone();
            saved = Now::ask(Action::SaveAgent {
                agent: Box::new(Agent {
                    model: looked.as_ref().map(|l| l.model.clone()).unwrap_or_default(),
                    ..agent.clone()
                }),
                previous: revision,
                confirmed: true,
            })?;
            saved.looked = looked;
            term.line("  It keeps to that model until you name another with --model.");
        }
        if saved.looked.as_ref().is_some_and(|l| !l.ready) {
            term.next(
                "If it only needs its own sign-in, run",
                &format!("formation agent sign-in {name}"),
            );
        } else {
            term.next(
                "Have it write a change with",
                &format!("formation improve --answers agent:{name} GOAL"),
            );
        }
    }
    Ok(end(term, saved))
}
