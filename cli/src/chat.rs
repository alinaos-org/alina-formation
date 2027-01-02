//! `formation chat`: talk with an agent while it edits a private copy. In a
//! terminal the owner can go on typing while it works.
use crate::{
    Ctx, project, runs,
    term::{Term, brief, clean, count},
    wb::{self, Action, Advisor, Client, Event, Fate, Said, TalkItem, TalkView, View},
    worker::{self, Fail, Res},
};
use std::{
    collections::HashMap,
    io::{BufRead, Read},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};

const NONE: &str = "This project has no conversation yet. Start one with: formation chat \"...\"";

/// Read `PATH:LINE=COMMENT` or `PATH:LINE-LINE=COMMENT`.
pub fn remark(text: &str) -> Res<wb::Remark> {
    text.split_once('=')
        .and_then(|(place, said)| wb::Remark::at(place, said))
        .ok_or_else(|| {
            Fail::usage(
                "Write a comment as PATH:LINE=TEXT or PATH:FIRST-LAST=TEXT, for up to 40 lines. Put ~ before the number for a removed line.",
            )
        })
}

fn talk(action: Action) -> Res<(String, TalkView)> {
    match worker::ask(action)? {
        (say, View::Talk { talk }) => Ok((say, *talk)),
        _ => project::unexpected(),
    }
}

fn all(project: i64) -> Res<(String, Vec<wb::TalkBrief>)> {
    match worker::ask(Action::Talks { project })? {
        (say, View::Talks { talks, .. }) => Ok((say, talks)),
        _ => project::unexpected(),
    }
}

/// The conversation that was named, or else the newest.
fn pick(ctx: &Ctx) -> Res<String> {
    if let Some(name) = ctx.line.get("in") {
        if wb::hex(name, &[32]) {
            return Ok(name.into());
        }
        let mut found = vec![];
        for p in project::linked()?.1 {
            found.extend(all(p.project)?.1.into_iter().map(|t| t.id));
        }
        found.retain(|id| name.len() >= 4 && id.starts_with(name));
        return match found.len() {
            1 => Ok(found.remove(0)),
            0 => Err(Fail::new(
                "There is no such conversation. 'formation chat --list' shows them.",
            )),
            _ => Err(Fail::new(
                "More than one conversation begins like that. Give more of its name.",
            )),
        };
    }
    let p = choose(ctx)?;
    let first = all(p.project)?.1.into_iter().next();
    Ok(first.ok_or(Fail::new(NONE))?.id)
}

fn who(ctx: &Ctx) -> Res<Option<Advisor>> {
    let who = ctx.line.get("answers").map(runs::advisor).transpose()?;
    if who
        .as_ref()
        .is_some_and(|a| !matches!(a.client, Client::Claude | Client::Codex))
    {
        return Err(Fail::usage(
            "Claude Code and Codex can edit in a conversation. Use --answers claude or --answers codex.",
        ));
    }
    Ok(who)
}

fn ready() -> Res<Advisor> {
    let found = project::needs()?.1;
    let on = |key: &str| found.iter().any(|n| n.key == key && n.done);
    let client = if on("claude") {
        Client::Claude
    } else if on("codex") {
        Client::Codex
    } else {
        return Err(Fail::new(
            "No subscription that can edit is connected. Run 'formation connect claude' or 'formation connect codex'. Nothing was sent.",
        ));
    };
    Ok(Advisor {
        client,
        model: String::new(),
    })
}

/// A conversation needs no checks. Only a branch asks for them.
fn choose(ctx: &Ctx) -> Res<wb::Linked> {
    project::choose(ctx.line.get("project"))
}

/// What was already shown, so that nothing is printed twice.
struct Shown<'a> {
    term: &'a Term,
    by: String,
    seen: HashMap<i64, Fate>,
    /// The line being written, as far as it is known.
    typing: String,
}

impl<'a> Shown<'a> {
    fn new(term: &'a Term, by: String) -> Self {
        Self {
            term,
            by,
            seen: HashMap::new(),
            typing: String::new(),
        }
    }

    fn event(&mut self, event: &Event) {
        self.term.event(event);
        match event {
            Event::Said { item, .. } => self.item(item),
            Event::Typing { text, .. } => {
                self.typing.push_str(text);
                let line = self.typing.rsplit('\n').next().unwrap_or_default();
                let skip = line.chars().count().saturating_sub(70);
                self.term.live(&line.chars().skip(skip).collect::<String>());
            }
            _ => project::progress(self.term, event),
        }
    }

    fn item(&mut self, item: &TalkItem) {
        let before = self.seen.insert(item.seq, item.fate);
        if before == Some(item.fate) || item.undone {
            return;
        }
        let term = self.term;
        match &item.said {
            Said::Ask { text, remarks } => match (before, item.fate) {
                (None, _) => {
                    term.heading(&format!("You [{}]", item.seq));
                    if !text.is_empty() {
                        term.line(text);
                    }
                    for q in remarks {
                        term.mark("›", &format!("{}: {}", q.remark.place(), q.remark.text));
                    }
                    if item.fate == Fate::Unsent {
                        term.mark("!", "This was not sent.");
                    }
                }
                (_, Fate::Unsent) => term.mark("!", &format!("Message {} was not sent.", item.seq)),
                (Some(_), Fate::Read) => {
                    term.mark("·", &format!("{} has message {}.", self.by, item.seq));
                }
                _ => {}
            },
            Said::Reply { text } => {
                self.typing.clear();
                term.heading(&self.by);
                term.line(text);
                if item.fate == Fate::Cut {
                    term.mark("!", "It was ended here.");
                }
            }
            Said::Did { deed, what, note } => {
                let mark = if item.fate == Fate::Failed {
                    "✗"
                } else {
                    "·"
                };
                let note = match note.is_empty() {
                    true => String::new(),
                    false => format!(". {note}"),
                };
                term.mark(
                    mark,
                    &format!("{} {what}{note}", deed.doing()).replace(" .", "."),
                );
            }
            Said::Ended { why, .. } if !why.is_empty() => {
                term.mark("!", &format!("{} did not finish. {why}", self.by));
            }
            Said::Ended { .. } => {}
            Said::Back { to, .. } => {
                term.mark("·", &format!("You went back to before message {to}."));
            }
            Said::Note { text } => term.mark("·", text),
        }
    }

    fn view(&mut self, talk: &TalkView) {
        self.by = talk.advisor.label();
        for item in &talk.items {
            self.item(item);
        }
    }
}

/// How it stands, and what can be done next.
fn stands(term: &Term, say: &str, talk: TalkView) -> u8 {
    let code = if talk.broken() { 5 } else { 0 };
    if term.json {
        term.view(
            say,
            View::Talk {
                talk: Box::new(talk),
            },
        );
        return code;
    }
    term.line("");
    term.line(say);
    for file in &talk.files {
        let mark = match file.status.as_str() {
            "A" => "+",
            "D" => "-",
            _ => "~",
        };
        term.mark(mark, &file.path);
    }
    if let Some(cut) = &talk.unfinished {
        term.mark("!", &cut.said());
    }
    if let Some(there) = &talk.delivered {
        let text = match talk.current {
            true if there.places.len() > 1 => {
                format!("On branch {} in {}.", there.branch, there.whereabouts())
            }
            true => format!("On branch {}.", there.branch),
            false => format!("Branch {} holds an earlier state.", there.branch),
        };
        term.mark("✓", &text);
    }
    if talk.active {
        term.next("Say more:", "formation chat \"...\"");
        term.next("Stop it: ", "formation chat --stop");
    } else if !talk.files.is_empty() && !talk.current {
        term.next("See the change:", "formation chat --diff");
        if !talk.checked() && !talk.checks.is_empty() {
            term.next("Run the checks:", "formation chat --check");
        }
        term.next("Put it on a branch:", "formation chat --deliver");
    }
    code
}

enum Heard {
    Line(String),
    /// Nobody types any more.
    Quiet,
    Event(Box<Event>),
    Done(Box<Res<(String, View)>>),
}

fn send(action: Action, tx: &Sender<Heard>) {
    let tx = tx.clone();
    thread::spawn(move || {
        let done = worker::follow(action, &mut |event| {
            let _ = tx.send(Heard::Event(Box::new(event.clone())));
        });
        let _ = tx.send(Heard::Done(Box::new(done)));
    });
}

/// Look again until nobody works there, for work that something else started.
fn watch(shown: &mut Shown, id: &str) -> Res<(String, TalkView)> {
    loop {
        let (say, now) = talk(Action::Talk { talk: id.into() })?;
        shown.view(&now);
        if !now.active {
            return Ok((say, now));
        }
        thread::sleep(Duration::from_secs(1));
    }
}

/// Send one message and show what comes of it.
fn once(term: &Term, action: Action, by: String) -> Res<u8> {
    let mut shown = Shown::new(term, by);
    let (say, view) = worker::follow(action, &mut |event| shown.event(event))?;
    let View::Talk { talk } = view else {
        return project::unexpected();
    };
    let (say, talk) = if talk.active {
        // Someone else is with the agent. It gets the message from there.
        term.mark(
            "·",
            "It is working. Your message reaches it between two steps.",
        );
        watch(&mut shown, &talk.id)?
    } else {
        (say, *talk)
    };
    Ok(stands(term, &say, talk))
}

fn more(id: &str, text: String) -> Action {
    Action::TalkSay {
        talk: id.into(),
        text,
        remarks: vec![],
        seen: String::new(),
        since: None,
        advisor: None,
    }
}

const HELP: &str = "Type a message and press Enter, also while it works. /stop ends its work, /back N goes back to before message N, /forward takes that back, /diff shows the change, /check runs the checks and /quit leaves.";

/// A conversation in the terminal, until the owner leaves.
fn live(term: &Term, id: Option<String>, project: i64, advisor: Advisor) -> Res<u8> {
    let (tx, rx): (_, Receiver<Heard>) = mpsc::channel();
    let typed = tx.clone();
    thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if typed.send(Heard::Line(line)).is_err() {
                return;
            }
        }
        let _ = typed.send(Heard::Quiet);
    });
    let mut shown = Shown::new(term, advisor.label());
    let mut id = id;
    if let Some(id) = &id {
        let (_, now) = talk(Action::Talk { talk: id.clone() })?;
        term.heading(&now.title);
        shown.view(&now);
    }
    term.line(HELP);
    // Requests that have not been answered yet.
    let mut open = 0;
    let mut leaving = false;
    loop {
        if leaving && open == 0 {
            return Ok(0);
        }
        match rx.recv().map_err(|_| Fail::new("Nothing was done."))? {
            Heard::Line(line) => {
                let line = line.trim();
                let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
                let action = match (word, &id) {
                    ("", _) => continue,
                    ("/quit", _) => {
                        if open > 0 {
                            term.line("The work goes on. 'formation chat' shows it again.");
                        }
                        return Ok(0);
                    }
                    ("/stop", Some(id)) => Action::TalkStop { talk: id.clone() },
                    ("/back", Some(id)) => match rest.trim().parse() {
                        Ok(item) => Action::TalkRewind {
                            talk: id.clone(),
                            item,
                        },
                        Err(_) => {
                            term.line("Give the number beside one of your messages.");
                            continue;
                        }
                    },
                    ("/forward", Some(id)) => Action::TalkForward { talk: id.clone() },
                    ("/check", Some(id)) => Action::TalkCheck {
                        talk: id.clone(),
                        name: rest.trim().into(),
                    },
                    ("/diff", Some(id)) => Action::TalkPatch {
                        talk: id.clone(),
                        item: None,
                    },
                    (word, _) if word.starts_with('/') => {
                        term.line(HELP);
                        continue;
                    }
                    (_, Some(id)) => more(id, line.into()),
                    (_, None) if open > 0 => {
                        term.line("One moment. The conversation is being opened.");
                        continue;
                    }
                    (_, None) => Action::TalkStart {
                        project,
                        text: line.into(),
                        advisor: advisor.clone(),
                    },
                };
                open += 1;
                send(action, &tx);
            }
            Heard::Quiet => leaving = true,
            Heard::Event(event) => {
                if let Event::Said { talk, .. } = &*event {
                    id = Some(talk.clone());
                }
                shown.event(&event);
            }
            Heard::Done(done) => {
                open -= 1;
                match *done {
                    Ok((say, View::Talk { talk })) => {
                        shown.view(&talk);
                        if !talk.active {
                            term.mark("·", &say);
                        }
                        id = Some(talk.id);
                    }
                    Ok((_, View::Patch { patch, .. })) => term.raw(&patch),
                    Ok(_) => {}
                    Err(fail) => term.mark("!", &fail.message),
                }
            }
        }
    }
}

fn list(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let p = choose(ctx)?;
    let (say, talks) = all(p.project)?;
    if term.json {
        term.view(
            &say,
            View::Talks {
                project: p.project,
                talks,
            },
        );
        return Ok(0);
    }
    if talks.is_empty() {
        term.line(NONE);
    }
    for t in talks {
        let state = match (t.active, t.branch.is_empty()) {
            (true, _) => "working".into(),
            (_, false) => format!("on {}", t.branch),
            _ => runs::ago(t.updated),
        };
        term.mark(
            if t.active { "…" } else { "·" },
            &format!(
                "{}  {}  {}, {state}",
                runs::short(&t.id),
                brief(&t.title, 60),
                t.by
            ),
        );
    }
    Ok(0)
}

fn deliver(ctx: &Ctx, id: String) -> Res<u8> {
    let term = &ctx.term;
    let (_, now) = talk(Action::Talk { talk: id })?;
    let branch = ctx.line.get("branch").unwrap_or_default().to_owned();
    if !branch.is_empty() && !wb::valid_branch(&branch) {
        return Err(Fail::usage(
            "Name the branch with letters, digits, dots, dashes and slashes.",
        ));
    }
    let mut unchecked = ctx.line.has("unchecked");
    term.heading(&now.title);
    for c in &now.checks {
        match c.outcome {
            Some(wb::Outcome::Passed) => term.mark("✓", &format!("{} passed", c.name)),
            Some(_) => term.mark("✗", &format!("{} did not pass", c.name)),
            None => term.mark("·", &format!("{} has not run on these files", c.name)),
        }
    }
    if !now.checked() && !unchecked {
        if !term.asks() || term.yes {
            return Err(Fail::usage(
                "Not every check has passed on these files. Run 'formation chat --check', or add --unchecked. Nothing was done.",
            ));
        }
        term.confirm("Not every check has passed on these files. Put them on a branch anyway?")?;
        unchecked = true;
    }
    term.confirm(&format!(
        "Add branch {} to {}?{} Your files, current branch and other branches stay as they are, and nothing is pushed.",
        if branch.is_empty() { &now.branch } else { &branch },
        wb::whereabouts(now.lands.iter().map(String::as_str)),
        wb::all_or_none(now.lands.len())
    ))?;
    let (say, talk) = talk(Action::TalkDeliver {
        talk: now.id,
        branch,
        confirmed: true,
        unchecked,
    })?;
    Ok(stands(term, &say, talk))
}

pub fn chat(ctx: &Ctx) -> Res<u8> {
    let (term, line) = (&ctx.term, &ctx.line);
    const DEEDS: [&str; 10] = [
        "list", "show", "diff", "stop", "back", "forward", "check", "deliver", "undo", "remove",
    ];
    let asked: Vec<_> = DEEDS.into_iter().filter(|d| line.has(d)).collect();
    let on = line.all("on");
    if asked.len() > 1 {
        return Err(Fail::usage(format!(
            "--{} and --{} do not go together.",
            asked[0], asked[1]
        )));
    }
    if line.has("new") && line.has("in") {
        return Err(Fail::usage("--new and --in do not go together."));
    }
    if let Some(deed) = asked.first() {
        if line.word().is_some() || !on.is_empty() || line.has("new") {
            return Err(Fail::usage(format!("--{deed} takes no message.")));
        }
        if *deed == "list" {
            return list(ctx);
        }
        let id = pick(ctx)?;
        let action = match *deed {
            "diff" => {
                let item = line.number("since")?.map(i64::from);
                let (say, view) = worker::ask(Action::TalkPatch { talk: id, item })?;
                match view {
                    View::Patch { patch, .. } if !term.json => term.raw(&patch),
                    view => term.view(&say, view),
                }
                return Ok(0);
            }
            "deliver" => return deliver(ctx, id),
            "stop" => {
                let (say, now) = talk(Action::TalkStop { talk: id })?;
                let (say, now) = if now.active {
                    term.line("Asked it to stop.");
                    let mut shown = Shown::new(term, now.advisor.label());
                    for item in &now.items {
                        shown.seen.insert(item.seq, item.fate);
                    }
                    watch(&mut shown, &now.id)?
                } else {
                    (say, now)
                };
                stands(term, &say, now);
                return Ok(0);
            }
            "show" => {
                let mut shown = Shown::new(term, String::new());
                let (say, now) = talk(Action::Talk { talk: id })?;
                term.heading(&now.title);
                if now.earlier > 0 {
                    term.line(&format!(
                        "{} before these.",
                        count(now.earlier, "line", "lines")
                    ));
                }
                if !term.json {
                    shown.view(&now);
                }
                stands(term, &say, now);
                return Ok(0);
            }
            "back" => {
                let item = line.number("back")?.map_or(0, i64::from);
                term.confirm(&format!("Go back to before message {item}, with the files as they were then? You can take it back with --forward until you say more."))?;
                Action::TalkRewind { talk: id, item }
            }
            "forward" => Action::TalkForward { talk: id },
            "undo" => {
                term.confirm("Remove the branch from your repository? The change is kept here.")?;
                Action::TalkUndeliver {
                    talk: id,
                    confirmed: true,
                }
            }
            "remove" => {
                term.confirm("Remove this conversation and its private copy? This cannot be taken back. A branch you delivered stays.")?;
                let (say, view) = worker::ask(Action::TalkDiscard {
                    talk: id,
                    confirmed: true,
                })?;
                term.line("Removed.");
                term.view(&say, view);
                return Ok(0);
            }
            _ => Action::TalkCheck {
                talk: id,
                name: String::new(),
            },
        };
        let (say, view) = worker::follow(action, &mut |event| {
            term.event(event);
            project::progress(term, event);
        })?;
        let View::Talk { talk } = view else {
            return project::unexpected();
        };
        for c in &talk.checks {
            if let Some(outcome) = c.outcome.filter(|_| line.has("check")) {
                let passed = outcome == wb::Outcome::Passed;
                let (mark, how) = if passed {
                    ("✓", "passed")
                } else {
                    ("✗", "did not pass")
                };
                term.mark(mark, &format!("{} {how}", c.name));
            }
        }
        stands(term, &say, *talk);
        return Ok(0);
    }

    let text = match line.words.join(" ") {
        text if text == "-" => {
            let mut text = String::new();
            std::io::stdin()
                .lock()
                .take(wb::MAX_SAID as u64 + 1)
                .read_to_string(&mut text)
                .map_err(|_| Fail::new("The message could not be read."))?;
            text
        }
        text => text,
    };
    let remarks = on.iter().map(|r| remark(r)).collect::<Res<Vec<_>>>()?;
    let advisor = who(ctx)?;
    let silent = text.trim().is_empty() && remarks.is_empty();
    if silent && !term.asks() {
        return Err(Fail::usage(
            "Say what you want, such as: formation chat \"Refuse a negative amount\"",
        ));
    }
    let id = if line.has("new") {
        None
    } else {
        match pick(ctx) {
            Ok(id) => Some(id),
            Err(fail) if fail.message == NONE && remarks.is_empty() => None,
            Err(fail) => return Err(fail),
        }
    };
    if silent {
        let (project, by) = match &id {
            Some(id) => {
                let now = talk(Action::Talk { talk: id.clone() })?.1;
                (now.project, now.advisor)
            }
            None => (
                choose(ctx)?.project,
                match advisor {
                    Some(a) => a,
                    None => ready()?,
                },
            ),
        };
        return live(term, id, project, by);
    }
    let Some(id) = id else {
        let p = choose(ctx)?;
        let advisor = match advisor {
            Some(a) => a,
            None => ready()?,
        };
        let by = advisor.label();
        term.confirm(&format!(
            "Start a conversation with {by} about {}? It edits a private copy and can read the whole project. Each message counts toward your plan.",
            clean(&p.name)
        ))?;
        return once(
            term,
            Action::TalkStart {
                project: p.project,
                text,
                advisor,
            },
            by,
        );
    };
    let now = talk(Action::Talk { talk: id })?.1;
    let by = advisor.as_ref().unwrap_or(&now.advisor).label();
    once(
        term,
        Action::TalkSay {
            talk: now.id,
            text,
            remarks,
            seen: now.head,
            since: None,
            advisor,
        },
        by,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comment_names_its_lines() {
        let r = remark("src/a.py:10-12= Why = this?").unwrap();
        assert_eq!((r.path.as_str(), r.line, r.lines), ("src/a.py", 10, 3));
        assert_eq!((r.removed, r.text.as_str()), (false, "Why = this?"));
        let r = remark("a:b.py:~4=Keep it").unwrap();
        assert_eq!((r.path.as_str(), r.line, r.removed), ("a:b.py", 4, true));
        assert_eq!(r.spot(), "a:b.py:~4");
        for bad in [
            "src/a.py", "a:1", "a=x", "a:0=x", "a:5-4=x", "a:1-41=x", "a:x=y",
        ] {
            assert_eq!(remark(bad).err().map(|e| e.code), Some(2), "{bad}");
        }
    }
}
