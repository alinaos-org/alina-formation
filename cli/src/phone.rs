//! `formation phone`: the page for a phone or a browser. `formation-phone`
//! serves it and keeps who is paired. This command asks its owner first and
//! shows what came of it.
use crate::{
    Ctx, project, runs,
    term::{Term, clean, count},
    wb::{self, Action, View},
    worker::{self, Fail, Res},
};
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

const MISSING: &str = "formation-phone is not installed beside this command.";

/// One request to the program that serves the page.
fn ask(request: &Value) -> Res<Value> {
    let mut child = Command::new(worker::beside("formation-phone")?)
        .arg("--ask")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Fail::new(MISSING))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(request.to_string().as_bytes());
    }
    let out = child.wait_with_output().map_err(|_| Fail::new(MISSING))?;
    let answer: Value = serde_json::from_slice(&out.stdout).map_err(|_| Fail::new(MISSING))?;
    match answer["error"].as_str() {
        Some(why) => Err(Fail::new(why)),
        None => Ok(answer),
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

/// One JSON line with the whole answer, for a program that asked.
fn event(term: &Term, mut answer: Value) {
    answer["event"] = "phone".into();
    term.event(&answer);
}

pub fn phone(ctx: &Ctx) -> Res<u8> {
    let words: Vec<&str> = ctx.line.words.iter().map(String::as_str).collect();
    match words[..] {
        [] => status(ctx),
        ["on"] => on(ctx),
        ["off"] => off(ctx),
        ["pair"] => pair(ctx),
        ["forget", name] => forget(ctx, name),
        ["goals"] => goals(ctx, None),
        ["goals", "on"] => goals(ctx, Some(true)),
        ["goals", "off"] => goals(ctx, Some(false)),
        _ => Err(Fail::usage(
            "Use formation phone with on, off, pair, forget DEVICE, or goals [on|off].",
        )),
    }
}

fn devices(answer: &Value) -> &[Value] {
    answer["devices"].as_array().map_or(&[], Vec::as_slice)
}

fn status(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let now = ask(&json!({"do": "status"}))?;
    if term.json {
        event(term, now);
        return Ok(0);
    }
    if !text(&now, "note").is_empty() {
        term.mark("!", text(&now, "note"));
    }
    if now["on"] != true {
        term.line("The page for your phone and browser is off.");
        term.next("Turn it on with", "formation phone on");
        return Ok(0);
    }
    let port = &now["port"];
    let runs = now["running"] == true;
    term.mark(
        if runs { "✓" } else { "!" },
        &if runs {
            format!("The page is on, at http://localhost:{port} on this computer.")
        } else {
            "The page is on and does not answer. 'journalctl --user -u formation-phone' says why."
                .into()
        },
    );
    match text(&now, "address") {
        "" => term.mark("·", "No other device can reach it yet."),
        address => term.mark("✓", &format!("Your other devices reach it at {address}")),
    }
    let all = devices(&now);
    if !all.is_empty() {
        term.heading("Paired devices");
    }
    for d in all {
        term.mark(
            "·",
            &format!(
                "{}  {}{}{}, last seen {}",
                text(d, "id"),
                text(d, "name"),
                if d["read_only"] == true {
                    ", only looks"
                } else {
                    ""
                },
                if d["alerts"] == true {
                    ", with alerts"
                } else {
                    ""
                },
                runs::ago(d["seen"].as_i64().unwrap_or_default())
            ),
        );
    }
    term.next("Pair a device with", "formation phone pair");
    Ok(0)
}

fn on(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let port = ctx.line.number("port")?;
    let before = ask(&json!({"do": "status"}))?;
    if before["on"] != true {
        term.confirm("Start a page for your phone and browser? It listens on this computer only, answers only devices that you pair, and starts with every sign-in.")?;
    }
    // Also takes up a newer program after an upgrade.
    let mut now = ask(&json!({"do": "on", "port": port}))?;
    term.mark(
        "✓",
        &format!(
            "The page is on, at http://localhost:{} on this computer.",
            now["port"]
        ),
    );
    if let Some(address) = ctx.line.get("address") {
        now = ask(&json!({"do": "address", "address": address}))?;
    } else if !ctx.line.has("local") {
        now = reach(term, now)?;
    }
    let address = text(&now, "address").to_owned();
    if !address.is_empty() {
        term.mark("✓", &format!("Your other devices reach it at {address}"));
    }
    let fresh = devices(&now).is_empty();
    event(term, now);
    if term.asks() && fresh && !address.is_empty() {
        return pair(ctx);
    }
    term.next("Pair a device with", "formation phone pair");
    Ok(0)
}

/// Offer the way in that Tailscale has, if it has one.
fn reach(term: &Term, now: Value) -> Res<Value> {
    let found = match ask(&json!({"do": "tailscale"})) {
        Ok(found) => found["offer"].clone(),
        // An address of the owner's own stays as it is.
        Err(_) if !text(&now, "address").is_empty() => return Ok(now),
        Err(why) => {
            term.mark(
                "·",
                &format!("No other device can reach it yet. {}", why.message),
            );
            term.next(
                "With your own HTTPS address that leads here",
                "formation phone on --address https://NAME",
            );
            return Ok(now);
        }
    };
    let (address, command) = (text(&found, "address"), text(&found, "command"));
    let own = text(&now, "address");
    if own == address || !own.is_empty() && now["tailscale"] != true {
        return Ok(now);
    }
    if found["open"] != true
        && !term.agreed(&format!(
            "Let the devices in your own tailnet open it at {address}? Formation runs: {command}"
        ))?
    {
        return Ok(now);
    }
    ask(&json!({"do": "open_tailscale"})).or_else(|why| {
        term.mark("!", &why.message);
        term.next("You can run this yourself", &format!("sudo {command}"));
        term.next("Then", "formation phone on");
        Ok(now)
    })
}

fn off(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    term.confirm(
        "Turn the page off? Every paired device is forgotten. Work that is going on continues.",
    )?;
    let now = ask(&json!({"do": "off"}))?;
    term.mark("✓", "The page is off, and no device is paired.");
    event(term, now);
    Ok(0)
}

fn pair(ctx: &Ctx) -> Res<u8> {
    let term = &ctx.term;
    let read_only = ctx.line.has("read-only");
    let now = ask(&json!({"do": "status"}))?;
    if now["running"] != true {
        return Err(Fail::new(if now["on"] == true {
            "The page is on and does not answer. 'journalctl --user -u formation-phone' says why."
        } else {
            "The page is not on. Run 'formation phone on' first."
        }));
    }
    let now = ask(&json!({"do": "pair", "read_only": read_only}))?;
    let pair = &now["pair"];
    let away = !text(&now, "address").is_empty();
    if term.json {
        event(term, now);
        return Ok(0);
    }
    if away {
        let rows = pair["qr"].as_array().into_iter().flatten();
        term.code(&rows.filter_map(Value::as_str).collect::<Vec<_>>());
        term.line("Scan this with your phone, or open the address and type the code.");
    } else {
        term.line("Open this in a browser on this computer, or through an SSH tunnel.");
    }
    term.next(
        "Address",
        text(pair, "link").split("/#").next().unwrap_or_default(),
    );
    term.next("Code   ", text(pair, "code"));
    term.line(&format!(
        "The code works once, for {}.{}",
        count(
            pair["minutes"].as_u64().unwrap_or(0) as usize,
            "minute",
            "minutes"
        ),
        if read_only {
            " The device can look and change nothing."
        } else {
            " The device can start, approve and stop runs as you can."
        }
    ));
    if away {
        term.line("On an iPhone, choose Share, then Add to Home Screen, and pair in that app. Alerts reach only the app.");
    }
    if !read_only && allowed()?.is_empty() {
        term.next(
            "Let a project take new goals from a phone with",
            "formation phone goals on",
        );
    }
    Ok(0)
}

fn forget(ctx: &Ctx, name: &str) -> Res<u8> {
    let term = &ctx.term;
    let now = ask(&json!({"do": "status"}))?;
    let mut found = devices(&now).iter().filter(|d| {
        text(d, "name").eq_ignore_ascii_case(name)
            || name.len() >= 4 && text(d, "id").starts_with(name)
    });
    let (Some(device), None) = (found.next(), found.next()) else {
        return Err(Fail::new(
            "Name one paired device by the number 'formation phone' shows.",
        ));
    };
    term.confirm(&format!(
        "Forget {}? It needs a new code to come back.",
        text(device, "name")
    ))?;
    let now = ask(&json!({"do": "forget", "device": text(device, "id")}))?;
    term.mark("✓", "Forgotten. It can see and do nothing here any more.");
    event(term, now);
    Ok(0)
}

fn allowed() -> Res<Vec<wb::Allowed>> {
    match worker::ask(Action::Queue)? {
        (_, View::Queue { allowed, .. }) => Ok(allowed),
        _ => project::unexpected(),
    }
}

/// Which projects take new goals, and who answers them.
fn goals(ctx: &Ctx, on: Option<bool>) -> Res<u8> {
    let term = &ctx.term;
    let Some(on) = on else {
        let (say, view) = worker::ask(Action::Queue)?;
        if let View::Queue { allowed, .. } = &view {
            for a in allowed {
                term.mark(
                    "✓",
                    &format!(
                        "{}: {} answers and {} reviews, with up to {} for each goal. {} of {} used today.",
                        a.name,
                        a.advisor.label(),
                        a.reviewer.label(),
                        count(a.policy.consults as usize, "model request", "model requests"),
                        a.used,
                        count(a.daily as usize, "goal", "goals")
                    ),
                );
            }
            if allowed.is_empty() {
                term.line("No project takes new goals from a phone.");
                term.next("Allow it with", "formation phone goals on --project NAME");
            }
        }
        term.view(&say, view);
        return Ok(0);
    };
    if !on {
        let p = project::choose(ctx.line.get("project"))?;
        let (say, view) = worker::ask(Action::EndSpoken { project: p.project })?;
        term.mark(
            "✓",
            &format!(
                "{} takes no new goals from a phone. Work already started goes on.",
                p.name
            ),
        );
        term.view(&say, view);
        return Ok(0);
    }
    let p = runs::chosen(ctx)?;
    let team = runs::Team::of(&ctx.line, None)?;
    let reviewer = team.reviews.clone().ok_or(Fail::usage(
        "Name who reviews with --reviews. Work that starts away from this screen needs a second opinion.",
    ))?;
    let base = wb::Policy::default();
    let policy = wb::Policy {
        consults: ctx.line.number("requests")?.unwrap_or(base.consults),
        ..base
    };
    wb::validate_policy(&policy).map_err(Fail::usage)?;
    let daily = ctx.line.number("daily")?.unwrap_or(4);
    term.confirm(&format!(
        "Let your paired phones start up to {} a day in {}? So can your private voice and glasses sessions. {}",
        count(daily as usize, "goal", "goals"),
        clean(&p.name),
        team.says(policy.consults, &policy)?
    ))?;
    let (say, view) = worker::ask(Action::AllowSpoken {
        project: p.project,
        policy,
        advisor: team.answers,
        reviewer,
        daily,
    })?;
    term.mark("✓", &format!("{} takes new goals from a phone.", p.name));
    term.view(&say, view);
    Ok(0)
}
