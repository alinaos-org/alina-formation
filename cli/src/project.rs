//! Getting ready: who answers, which repository and which checks.
use crate::{
    Ctx, computers, rules, runs,
    term::{Term, clean, count},
    wb::{self, Action, View},
    worker::{self, Fail, Res},
};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

const UNEXPECTED: &str = "The worker gave an unexpected answer.";

pub fn unexpected<T>() -> Res<T> {
    Err(Fail::new(UNEXPECTED))
}

/// The top folder of the Git repository a folder is in.
fn top(from: &Path) -> Option<PathBuf> {
    let from = from.canonicalize().ok()?;
    from.ancestors()
        .find(|p| p.join(".git").exists())
        .map(Path::to_path_buf)
}

fn here() -> Option<PathBuf> {
    top(&std::env::current_dir().ok()?)
}

/// The repository somebody named, or the one this folder belongs to.
fn repository(named: Option<&str>) -> Res<String> {
    let root = match named {
        Some(folder) => top(Path::new(folder)).ok_or_else(|| {
            Fail::new(format!(
                "{folder} is not in a Git repository. Run git init there and commit first."
            ))
        })?,
        None => here().ok_or(Fail::new(
            "This folder is not in a Git repository. Name the folder of one.",
        ))?,
    };
    root.into_os_string()
        .into_string()
        .map_err(|_| Fail::new("Use a folder with a plain text name."))
}

pub fn linked() -> Res<(String, Vec<wb::Linked>, Vec<wb::Unlinked>)> {
    match worker::ask(Action::Projects)? {
        (say, View::Projects { projects, unlinked }) => Ok((say, projects, unlinked)),
        _ => unexpected(),
    }
}

/// The folders of every repository of a project, its first one first.
fn roots_of(project: i64) -> Res<Vec<String>> {
    match worker::ask(Action::Desk { project })? {
        (
            _,
            View::Desk {
                repository,
                companions,
                ..
            },
        ) => Ok(repository
            .map(|r| r.root)
            .into_iter()
            .chain(companions.into_iter().map(|c| c.root))
            .collect()),
        _ => unexpected(),
    }
}

/// The linked project a root belongs to. A project that starts there comes
/// before one that has it beside its first repository. A root that is beside
/// several belongs to none of them in particular.
fn at(projects: &[wb::Linked], root: &Path) -> Res<Option<wb::Linked>> {
    let mut beside = vec![];
    for p in projects {
        let roots = roots_of(p.project)?;
        match roots.iter().position(|r| Path::new(r) == root) {
            Some(0) => return Ok(Some(p.clone())),
            Some(_) => beside.push(p),
            None => {}
        }
    }
    match beside[..] {
        [] => Ok(None),
        [only] => Ok(Some(only.clone())),
        _ => Err(Fail::new(format!(
            "This repository belongs to more than one project. Name one with --project: {}.",
            beside
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

/// The project a command is about: the one that was named, the one this
/// folder belongs to, or the only one there is. Work never starts in a
/// project the owner may not have meant.
pub fn choose(named: Option<&str>) -> Res<wb::Linked> {
    let (_, projects, _) = linked()?;
    let names = || {
        let all: Vec<_> = projects.iter().map(|p| p.name.as_str()).collect();
        all.join(", ")
    };
    if projects.is_empty() {
        return Err(Fail::new(
            "No project is linked yet. Run 'formation setup' in a Git repository.",
        ));
    }
    if let Some(name) = named {
        let mut found = projects.iter().filter(|p| {
            p.name.eq_ignore_ascii_case(name) || name.parse::<i64>().is_ok_and(|n| n == p.project)
        });
        return match (found.next(), found.next()) {
            (Some(p), None) => Ok(p.clone()),
            (Some(_), Some(_)) => Err(Fail::new(format!(
                "More than one project is called {name}. Use its number from 'formation status'."
            ))),
            _ => Err(Fail::new(format!(
                "No linked project is called {name}. There is {}.",
                names()
            ))),
        };
    }
    if let Some(root) = here() {
        return at(&projects, &root)?.ok_or_else(|| {
            Fail::new(format!(
                "This repository is not linked. Run 'formation link' here, or name a project with --project. There is {}.",
                names()
            ))
        });
    }
    match &projects[..] {
        [only] => Ok(only.clone()),
        _ => Err(Fail::new(format!(
            "Name the project with --project. There is {}.",
            names()
        ))),
    }
}

pub fn needs() -> Res<(String, Vec<wb::Need>, Option<String>)> {
    match worker::ask(Action::Ready)? {
        (say, View::Ready { needs, next }) => Ok((say, needs, next)),
        _ => unexpected(),
    }
}

pub fn accounts() -> Res<(String, Vec<wb::Account>, String)> {
    match worker::ask(Action::Accounts)? {
        (say, View::Accounts { accounts, priced }) => Ok((say, accounts, priced)),
        _ => unexpected(),
    }
}

/// `formation` alone: what is missing, or what is going on.
pub fn overview(term: &Term) -> Res<u8> {
    let (say, needs, next) = needs()?;
    if term.json {
        term.view(&say, View::Ready { needs, next });
        return Ok(0);
    }
    if next.is_none() {
        return runs::overview(term, None);
    }
    list(term, &needs);
    term.line(&say);
    term.next("Go on with", "formation setup");
    term.next("Every command", "formation help");
    Ok(0)
}

fn list(term: &Term, needs: &[wb::Need]) {
    for need in needs {
        term.mark(
            if need.done { "✓" } else { "·" },
            &format!("{}. {}", need.title, need.detail),
        );
    }
}

fn done(needs: &[wb::Need], key: &str) -> bool {
    needs.iter().any(|n| n.key == key && n.done)
}

pub fn setup(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let (say, found, next) = needs()?;
    if term.json && !term.yes {
        term.view(&say, View::Ready { needs: found, next });
        return Ok(0);
    }
    term.heading("1  This computer");
    let computer = found.iter().find(|n| n.key == "computer");
    let computer = computer.ok_or(Fail::new(UNEXPECTED))?;
    term.mark(if computer.done { "✓" } else { "✗" }, &computer.detail);
    if !computer.done {
        if !computer.command.is_empty() {
            term.next("Settle it once with", &computer.command);
            term.next("Then go on with", "formation setup");
        }
        return Err(Fail::new("Checks cannot run here yet, so no run could."));
    }

    term.heading("2  Someone to answer");
    if done(&found, "model") {
        for need in &found {
            if ["claude", "codex", "api", "ollama", "agent"].contains(&need.key.as_str())
                && need.done
            {
                term.mark("✓", &format!("{}. {}", need.title, need.detail));
            }
        }
    } else if term.asks() && !term.yes {
        term.line("  Formation asks a model you already have. It includes none.");
        term.line("  1  Claude Code, with your Claude subscription");
        term.line("  2  Codex, with your ChatGPT subscription");
        term.line("  3  An API account, which costs money for each request");
        term.line("  4  Later");
        match term.answer("  Which one? [1] ")?.as_str() {
            "" | "1" => sign_in("claude")?,
            "2" => sign_in("codex")?,
            "3" => term.next(
                "Give the key and a ceiling with",
                "formation account anthropic --key FILE --monthly USD",
            ),
            _ => {}
        }
        if !done(&needs()?.1, "model") {
            term.mark("·", "Nobody is connected yet. The rest can be done now.");
        }
    } else {
        term.mark("·", "Nobody is connected yet.");
        term.next("Connect Claude Code with", "formation connect claude");
    }

    term.heading("3  A repository");
    let root = repository(ctx.line.word())?;
    let (_, projects, _) = linked()?;
    let project = match at(&projects, Path::new(&root))? {
        Some(p) => {
            term.mark("✓", &format!("{} is linked to {root}.", p.name));
            p.project
        }
        None => {
            term.confirm(&format!(
                "Link {root}? Formation reads it and never changes its files."
            ))?;
            let (say, view) = worker::ask(Action::Adopt { root })?;
            let View::Desk { project, .. } = &view else {
                return unexpected();
            };
            let project = *project;
            term.mark("✓", &say);
            uncommitted(term, &view);
            term.view(&say, view);
            project
        }
    };

    term.heading("4  Checks that prove a change works");
    let (revision, runner) = granted(project)?;
    match runner {
        Some(runner) => {
            for check in &runner.checks {
                term.mark("✓", &spelled(check));
            }
        }
        None => offer(ctx, project, revision, (false, false), "")?,
    }

    rules::step(term, project)?;

    let (say, found, next) = needs()?;
    let ready = next.is_none();
    if term.json {
        term.view(&say, View::Ready { needs: found, next });
        return Ok(0);
    }
    term.line("");
    term.line(&say);
    if ready {
        term.next(
            "Describe one improvement with",
            "formation improve \"What should be true afterwards\"",
        );
        term.next("Or let Formation look for one with", "formation shift");
    } else {
        term.next("When that is done, run", "formation setup");
    }
    Ok(0)
}

/// Run the client's own sign-in here, in this terminal.
fn sign_in(client: &str) -> Res<()> {
    let (program, word) = match client {
        "claude" => ("formation-claude", "connect"),
        "grok" => ("formation-grok", "connect"),
        _ => ("formation-codex", "login"),
    };
    let done = Command::new(worker::beside(program)?)
        .arg(word)
        .status()
        .map_err(|_| Fail::new(format!("{program} is not installed beside this command.")))?;
    if done.success() {
        Ok(())
    } else {
        Err(Fail::new("The sign-in did not finish."))
    }
}

pub fn connect(ctx: &Ctx) -> Res<u8> {
    let client = ctx.line.word().unwrap_or("claude");
    if !["claude", "codex", "grok"].contains(&client) {
        return Err(Fail::usage(
            "Connect claude, codex or grok. An API key goes to 'formation account'.",
        ));
    }
    if ctx.term.json {
        return Err(Fail::usage("A sign-in needs a person. Leave out --json."));
    }
    sign_in(client)?;
    let (say, found, _) = needs()?;
    if !done(&found, client) {
        return Err(Fail::new("Formation does not see that sign-in yet."));
    }
    ctx.term.line(&say);
    Ok(0)
}

const PROVIDERS: &str =
    "Name the account: anthropic, openai, xai, google, orcarouter, abliteration or explabs.";

pub fn account(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let (say, all, priced) = accounts()?;
    let changes = ["key", "monthly", "off"].iter().any(|o| ctx.line.has(o));
    let provider = ctx.line.word().map(|name| {
        wb::Provider::ALL
            .into_iter()
            .find(|p| p.code() == name)
            .ok_or(Fail::usage(PROVIDERS))
    });
    let provider = provider.transpose()?;
    if !changes {
        if term.json {
            term.view(
                &say,
                View::Accounts {
                    accounts: all,
                    priced,
                },
            );
            return Ok(0);
        }
        for a in all
            .iter()
            .filter(|a| provider.is_none_or(|p| p == a.provider))
        {
            standing(term, a);
        }
        term.line(&format!("Prices were read on {priced}."));
        return Ok(0);
    }
    let provider = provider.ok_or(Fail::usage(PROVIDERS))?;
    let now = all.iter().find(|a| a.provider == provider);
    let now = now.ok_or(Fail::new(UNEXPECTED))?;
    let enabled = !ctx.line.has("off");
    let key_file = match ctx.line.get("key") {
        Some(path) => absolute(path)?,
        None => now.key_file.clone(),
    };
    let monthly = ctx.line.get("monthly").unwrap_or(&now.monthly).to_owned();
    if enabled {
        if key_file.is_empty() {
            return Err(Fail::usage("Give the key file with --key FILE."));
        }
        term.confirm(&format!(
            "Turn on {}? Requests you send to it cost money, up to ${monthly} in a calendar month.{}{}",
            provider.name(),
            if provider.about().is_empty() { "" } else { " " },
            provider.about()
        ))?;
    }
    let (say, view) = worker::ask(Action::SaveAccount {
        provider,
        previous: now.revision,
        enabled,
        key_file,
        monthly,
    })?;
    if let View::Accounts { accounts, .. } = &view
        && let Some(a) = accounts.iter().find(|a| a.provider == provider)
    {
        standing(term, a);
    }
    term.view(&say, view);
    Ok(0)
}

fn models(a: &wb::Account) -> String {
    const SOME: usize = 12;
    if a.models.is_empty() {
        return "read when the account is first used".into();
    }
    let mut say = a.models[..a.models.len().min(SOME)].join(", ");
    if a.models.len() > SOME {
        say.push_str(&format!(" and {} more", a.models.len() - SOME));
    }
    say
}

fn standing(term: &Term, a: &wb::Account) {
    let state = if !a.blocked.is_empty() {
        format!("is paused. {}", a.blocked)
    } else if a.enabled {
        "is on.".into()
    } else {
        "is off.".into()
    };
    term.mark(
        if a.enabled && a.blocked.is_empty() {
            "✓"
        } else {
            "·"
        },
        &format!(
            "{} {state} Used ${} of ${} this month in {}, with ${} held.\nModels: {}",
            a.provider.name(),
            a.spent,
            a.monthly,
            count(a.requests.max(0) as usize, "request", "requests"),
            a.held,
            models(a)
        ),
    );
}

/// A path the worker can use, which runs in another folder.
pub fn absolute(path: &str) -> Res<String> {
    let full = std::path::absolute(path).map_err(|_| Fail::usage("Give the path of a file."))?;
    full.into_os_string()
        .into_string()
        .map_err(|_| Fail::usage("Use a path with a plain text name."))
}

pub fn limits(ctx: &Ctx) -> Res<u8> {
    // In the order the worker keeps them.
    const CLIENTS: [(&str, &str); 3] = [
        ("codex", "Codex"),
        ("claude", "Claude Code"),
        ("gemini", "Gemini"),
    ];
    let mut event = worker::library(serde_json::json!({"op": "subscriptions"}))?;
    let mut settings = event["policy"]["settings"].clone();
    let mut clear = [false; 3];
    let mut changed = false;
    for (i, (key, _)) in CLIENTS.iter().enumerate() {
        if let Some(n) = ctx.line.get(key) {
            settings["daily"][i] = match n {
                "none" => serde_json::Value::Null,
                n => n
                    .parse::<u32>()
                    .map_err(|_| Fail::usage(format!("--{key} takes a whole number or none.")))?
                    .into(),
            };
            changed = true;
        }
    }
    for name in ctx.line.all("unpause") {
        let i = CLIENTS.iter().position(|(k, _)| *k == name);
        clear[i.ok_or(Fail::usage("Unpause claude, codex or gemini."))?] = true;
        changed = true;
    }
    if clear.contains(&true) {
        ctx.term.confirm(
            "Let a paused client go on? Look at its own usage page first, because Formation paused it after a warning.",
        )?;
    }
    if changed {
        event = worker::library(serde_json::json!({
            "op": "set_subscriptions",
            "revision": event["policy"]["revision"],
            "settings": settings,
            "clear_blocks": clear,
        }))?;
    }
    ctx.term.event(&event);
    let policy = &event["policy"];
    for (i, (_, name)) in CLIENTS.iter().enumerate() {
        let sent = policy["starts"][i].as_u64().unwrap_or(0) as usize;
        let paused = policy["blocked"][i] == true;
        let most = match policy["settings"]["daily"][i].as_u64() {
            Some(n) => format!("At most {n} in a day."),
            None => "No daily limit.".into(),
        };
        ctx.term.mark(
            if paused { "!" } else { "·" },
            &format!(
                "{name}: {} sent today. {most}{}",
                count(sent, "request", "requests"),
                match policy["resumes"][i].as_i64() {
                    Some(at) if paused => format!(
                        " Its plan has no room left. Formation asks it again in {}.",
                        wb::wait(at)
                    ),
                    _ if paused =>
                        " Paused after a warning from the client. Check its billing.".into(),
                    _ => String::new(),
                }
            ),
        );
    }
    Ok(0)
}

fn uncommitted(term: &Term, desk: &View) {
    if let View::Desk {
        repository: Some(r),
        ..
    } = desk
        && let wb::Checkout::Ready { uncommitted, .. } = &r.checkout
        && *uncommitted > 0
    {
        term.mark(
            "!",
            "A run starts from the last commit, so commit what it should see.",
        );
    }
}

pub fn link(ctx: &Ctx) -> Res<u8> {
    let root = repository(ctx.line.word())?;
    let action = match ctx.line.get("project") {
        None => Action::Adopt { root },
        Some(name) => {
            let (_, _, unlinked) = linked()?;
            let found = unlinked.iter().find(|p| {
                p.name.eq_ignore_ascii_case(name)
                    || name.parse::<i64>().is_ok_and(|n| n == p.project)
            });
            let found = found.ok_or_else(|| {
                Fail::new(format!("No project without a repository is called {name}."))
            })?;
            Action::Link {
                project: found.project,
                root,
            }
        }
    };
    let (say, view) = worker::ask(action)?;
    ctx.term.line(&say);
    uncommitted(&ctx.term, &view);
    ctx.term.view(&say, view);
    ctx.term
        .next("Choose its checks with", "formation checks --suggest");
    Ok(0)
}

/// The repositories of a project and what a goal may do with each.
pub fn repositories(ctx: &Ctx) -> Res<u8> {
    let (term, line) = (&ctx.term, &ctx.line);
    let remove = line.get("remove");
    let changes = line.has("name") || line.has("read-only") || line.has("closed");
    if line.word().is_some() && remove.is_some() {
        return Err(Fail::usage("Add a repository or remove one, not both."));
    }
    if line.word().is_none() && changes {
        return Err(Fail::usage(
            "Name the folder of the repository these options are about.",
        ));
    }
    let named = line.get("project");
    let action = if let Some(at) = remove {
        let p = choose(named)?;
        term.confirm(&format!(
            "Take {at} out of {}? The repository stays as it is.",
            p.name
        ))?;
        Action::RemoveRepository {
            project: p.project,
            at: at.to_owned(),
            confirmed: true,
        }
    } else if line.word().is_some() {
        let root = repository(line.word())?;
        Action::AddRepository {
            project: choose(named)?.project,
            root,
            name: line.get("name").unwrap_or_default().to_owned(),
            read_only: line.has("read-only"),
            closed: line.all("closed"),
        }
    } else {
        Action::Desk {
            project: choose(named)?.project,
        }
    };
    let changed = !matches!(action, Action::Desk { .. });
    let (say, view) = worker::ask(action)?;
    term.line(&say);
    if let View::Desk {
        repository: Some(first),
        at,
        closed,
        companions,
        submodules,
        ..
    } = &view
    {
        let one = |at: &str, root: &str, closed: &[String], read_only: bool| {
            let name = if at.is_empty() { "the top" } else { at };
            let mut text = format!("{name}: {root}");
            if read_only {
                text.push_str("\nRead and tested, never changed");
            }
            if !closed.is_empty() {
                text.push_str(&format!("\nClosed to every goal: {}", closed.join(", ")));
            }
            term.mark("·", &text);
        };
        one(at, &first.root, closed, false);
        for c in companions {
            one(&c.at, &c.root, &c.closed, c.read_only);
        }
        for s in submodules {
            if s.reason.is_empty() {
                term.mark("·", &format!("{}: a submodule, read and tested", s.at));
            } else {
                term.mark("!", &s.reason);
            }
        }
    }
    term.view(&say, view);
    if changed {
        term.next("Look at its checks with", "formation checks --suggest");
    } else {
        term.next("Add another with", "formation repositories FOLDER");
    }
    Ok(0)
}

pub fn unlink(ctx: &Ctx) -> Res<u8> {
    let p = choose(ctx.line.get("project"))?;
    ctx.term.confirm(&format!(
        "Unlink {} from its repository? The repository stays as it is.",
        p.name
    ))?;
    let (say, view) = worker::ask(Action::Unlink {
        project: p.project,
        confirmed: true,
    })?;
    ctx.term.line(&say);
    ctx.term.view(&say, view);
    Ok(0)
}

fn granted(project: i64) -> Res<(i64, Option<Box<wb::Runner>>)> {
    match worker::ask(Action::Runner { project })? {
        (
            _,
            View::Runner {
                revision, runner, ..
            },
        ) => Ok((revision, runner)),
        _ => unexpected(),
    }
}

/// One check as its owner reads it before allowing it.
fn spelled(check: &wb::Check) -> String {
    let words: Vec<String> = check
        .argv
        .iter()
        .map(|a| {
            if a.is_empty() || a.chars().any(|c| c.is_whitespace() || wb::hidden(c)) {
                format!("{a:?}")
            } else {
                a.clone()
            }
        })
        .collect();
    let l = &check.limits;
    format!(
        "{}: {}{}\nAt most {} s, {} MiB of memory and {}",
        check.name,
        words.join(" "),
        if check.folder.is_empty() {
            String::new()
        } else {
            format!("  (in {})", check.folder)
        },
        l.seconds,
        l.memory_mib,
        count(l.cpus as usize, "processor", "processors"),
    ) + &check.look.as_ref().map_or_else(String::new, |look| {
        let mut text = format!("\nThen opens in {} at {}", look.browser, look.measured());
        for page in &look.pages {
            text.push_str(&format!("\n· {}", page.said()));
        }
        text
    })
}

/// What the owner asked a page check to open, if they asked for one.
fn pages(line: &crate::spec::Line, project: i64) -> Res<Option<Action>> {
    let (open, still) = (line.all("page"), line.all("still"));
    let more = !open.is_empty() || !still.is_empty();
    if !line.has("pages") {
        return if more || line.has("size") || line.has("port") {
            Err(Fail::usage(
                "--page, --still, --size and --port go with --pages.",
            ))
        } else {
            Ok(None)
        };
    }
    for other in ["suggest", "packages", "download", "set-aside", "file"] {
        if line.has(other) {
            return Err(Fail::usage(format!(
                "--pages and --{other} do not go together."
            )));
        }
    }
    let both = open.iter().map(|p| (p, false));
    let pages = both
        .chain(still.iter().map(|p| (p, true)))
        .map(|(path, still)| wb::Page {
            name: wb::page_name(path),
            path: path.clone(),
            steps: vec![],
            still,
        })
        .collect();
    let sizes = line
        .all("size")
        .iter()
        .map(|s| {
            let (w, h) = s.split_once('x')?;
            Some(wb::Size {
                width: w.trim().parse().ok()?,
                height: h.trim().parse().ok()?,
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| Fail::usage("Give a size as WIDTHxHEIGHT, such as 1280x800."))?;
    let port = match line.number("port")? {
        Some(n) => Some(
            n.try_into()
                .map_err(|_| Fail::usage("--port takes a number up to 65535."))?,
        ),
        None => None,
    };
    Ok(Some(Action::SuggestLook {
        project,
        command: line.get("command").unwrap_or_default().into(),
        port,
        pages,
        sizes,
    }))
}

pub fn checks(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let p = choose(ctx.line.get("project"))?;
    let (revision, runner) = granted(p.project)?;
    if let Some(action) = pages(&ctx.line, p.project)? {
        proposed(term, p.project, revision, worker::ask(action)?)?;
        return Ok(0);
    }
    if let Some(path) = ctx.line.get("file") {
        let text = std::fs::read(path).map_err(|_| Fail::new("That file could not be read."))?;
        let runner: wb::Runner = serde_json::from_slice(&text)
            .map_err(|_| Fail::new("That file is not a runner. Nothing was allowed."))?;
        wb::validate_runner(&runner).map_err(Fail::new)?;
        grant(term, p.project, revision, Box::new(runner))?;
        return Ok(0);
    }
    if ctx.line.has("set-aside") {
        term.line("Trying the allowed tests on the untouched code. This can take as long as they do, a few times over.");
        let answer = worker::follow(Action::SetAside { project: p.project }, &mut |e| {
            progress(term, e)
        })?;
        proposed(term, p.project, revision, answer)?;
        return Ok(0);
    }
    let command = ctx.line.get("command").unwrap_or_default();
    if ctx.line.get("command").is_some_and(|c| c.trim().is_empty()) {
        return Err(Fail::new("Give the command that tests the project."));
    }
    let download = ctx.line.has("download");
    let packages = ctx.line.has("packages") || download;
    if ctx.line.has("suggest") || packages || !command.is_empty() {
        offer(ctx, p.project, revision, (packages, download), command)?;
        return Ok(0);
    }
    if term.json {
        let (say, view) = worker::ask(Action::Runner { project: p.project })?;
        term.view(&say, view);
        return Ok(0);
    }
    match runner {
        Some(runner) => {
            term.heading(&format!("{} allows", p.name));
            for check in &runner.checks {
                term.mark("✓", &spelled(check));
            }
            if let Some(there) = computers::of(p.project)? {
                term.line(&format!("They run on {}.", clean(&there.reach.name)));
            }
            term.next("Read the project again with", "formation checks --suggest");
        }
        None => {
            term.line(&format!("{} allows no checks yet.", p.name));
            term.next(
                "Let Formation propose some with",
                "formation checks --suggest",
            );
        }
    }
    Ok(0)
}

/// Steps and running checks, for a person who waits.
pub fn progress(term: &Term, event: &wb::Event) {
    match event {
        wb::Event::Progress { check, seconds, .. } => {
            term.live(&format!("Check {check} is running, {seconds} s"));
        }
        wb::Event::Stage { say, .. } => term.mark("·", say),
        _ => {}
    }
    term.event(event);
}

/// Let Formation propose checks, with outside packages if the owner agrees.
/// A general yes does not cover a download. That has its own option.
fn offer(
    ctx: &Ctx,
    project: i64,
    revision: i64,
    (packages, download): (bool, bool),
    command: &str,
) -> Res<()> {
    let term = &ctx.term;
    let suggest = |prepare| {
        term.live(if prepare {
            "Copying what the checks need. Nothing is downloaded"
        } else {
            "Reading the project's build files"
        });
        worker::ask(Action::Suggest {
            project,
            prepare,
            command: command.into(),
        })
    };
    let mut answer = suggest(packages)?;
    if let View::Suggested {
        notes,
        prepare: true,
        ..
    } = &answer.1
        && !packages
        && !term.json
    {
        for note in notes {
            term.mark("·", note);
        }
        if (term.asks() || term.yes)
            && term.agreed("Copy what is needed, to the place named above?")?
        {
            answer = suggest(true)?;
        }
    }
    // What one download makes readable can show that another is needed.
    for _ in 0..4 {
        let View::Suggested { notes, fetch, .. } = &answer.1 else {
            break;
        };
        if fetch.is_empty() || (term.json && !download) {
            break;
        }
        let fetch = fetch.clone();
        let what: Vec<String> = fetch.iter().map(wb::Fetch::label).collect();
        let what = clean(&what.join(", and "));
        for note in notes {
            term.mark("·", note);
        }
        let agreed =
            download || (term.asks() && !term.yes && term.agreed(&format!("Download {what}?"))?);
        if agreed {
            answer = worker::follow(
                Action::Fetch {
                    project,
                    fetch,
                    command: command.into(),
                },
                &mut |e| {
                    if let wb::Event::Progress {
                        seconds,
                        output_bytes,
                        ..
                    } = e
                    {
                        term.live(&format!(
                            "Downloading {what}, {seconds} s, {} MiB on disk",
                            output_bytes >> 20
                        ));
                    }
                    term.event(e);
                },
            )?;
        } else if !term.asks() || term.yes {
            term.next("Download them with", "formation checks --download");
            break;
        } else {
            break;
        }
    }
    proposed(term, project, revision, answer)
}

/// Show a proposal and allow it once its owner agrees.
fn proposed(term: &Term, project: i64, revision: i64, (say, view): (String, View)) -> Res<()> {
    let View::Suggested { notes, runner, .. } = &view else {
        return unexpected();
    };
    for note in notes {
        term.mark("·", note);
    }
    let Some(runner) = runner.clone() else {
        term.next(
            "Or give your own test command with",
            "formation checks --command \"make test\"",
        );
        term.view(&say, view);
        return Err(Fail::new(
            "There are no checks to allow, so nothing changed.",
        ));
    };
    if term.json && !term.yes {
        term.view(&say, view);
        return Ok(());
    }
    grant(term, project, revision, runner)
}

fn grant(term: &Term, project: i64, previous: i64, runner: Box<wb::Runner>) -> Res<()> {
    for check in &runner.checks {
        term.mark("·", &spelled(check));
    }
    term.mark("·", &clean(&runner.reads()));
    term.confirm("Allow these checks? They run the project's code in a sandbox with no network.")?;
    let (say, view) = worker::ask(Action::SaveRunner {
        project,
        previous,
        runner,
    })?;
    term.mark("✓", &clean(&say));
    term.view(&say, view);
    Ok(())
}
