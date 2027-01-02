//! `formation`: every step from a new project to a branch, from a terminal.
//! Each command is one or more requests to the headless worker, so this
//! program adds no rule of its own and holds no state.
mod agents;
mod ask;
mod chat;
mod computers;
mod generate;
mod issues;
mod mcp;
mod phone;
mod project;
mod queue;
mod rules;
mod runs;
mod spec;
mod term;
#[path = "../../local/workbench.rs"]
#[allow(dead_code)]
mod wb;
mod worker;

use spec::Line;
use std::process::ExitCode;
use term::Term;
use worker::{Fail, Res};

/// What a command was given, and where its answers go.
pub struct Ctx {
    pub term: Term,
    pub line: Line,
}

fn run(args: &[String]) -> Res<u8> {
    let term = |line: &Line| Term::new(line.has("json"), line.has("yes"));
    let Some(line) = spec::parse(args)? else {
        // Nothing was asked, so say what there is and what comes next.
        let json = args.iter().any(|a| a == "--json");
        return project::overview(&Term::new(json, false));
    };
    if line.has("help") {
        print(&generate::help(Some(line.cmd)));
        return Ok(0);
    }
    let ctx = Ctx {
        term: term(&line),
        line,
    };
    match ctx.line.cmd.name {
        "setup" => project::setup(&ctx),
        "connect" => project::connect(&ctx),
        "account" => project::account(&ctx),
        "agent" => agents::agent(&ctx),
        "mcp" => mcp::mcp(ctx),
        "limits" => project::limits(&ctx),
        "link" => project::link(&ctx),
        "repositories" => project::repositories(&ctx),
        "unlink" => project::unlink(&ctx),
        "checks" => project::checks(&ctx),
        "rules" => rules::rules(&ctx),
        "chat" => chat::chat(&ctx),
        "improve" => runs::improve(&ctx),
        "revise" => runs::revise(&ctx),
        "ask" => ask::ask(&ctx),
        "refresh" => runs::refresh(&ctx),
        "shift" => runs::shift(&ctx),
        "status" => runs::status(&ctx),
        "show" => runs::show(&ctx),
        "parts" => runs::parts(&ctx),
        "resume" => runs::resume(&ctx),
        "stop" => runs::stop(&ctx),
        "leave-out" => runs::leave_out(&ctx),
        "keep" => runs::keep(&ctx),
        "deliver" => runs::deliver(&ctx),
        "pull-request" => runs::pull_request(&ctx),
        "undo" => runs::undo(&ctx),
        "remove" => runs::remove(&ctx),
        "queue" => queue::queue(&ctx),
        "find" => runs::find(&ctx),
        "clean" => runs::clean(&ctx),
        "usage" => runs::usage(&ctx),
        "issues" => issues::issues(&ctx),
        "watch" => issues::watch(&ctx),
        "health" => queue::health(&ctx),
        "phone" => phone::phone(&ctx),
        "computer" => computers::computer(&ctx),
        "send" => computers::send(&ctx),
        "take-back" => computers::take_back(&ctx),
        "completion" => {
            print(&generate::completion(ctx.line.word().unwrap_or_default())?);
            Ok(0)
        }
        "man" => {
            print(&generate::manual());
            Ok(0)
        }
        _ => {
            let cmd = match ctx.line.word() {
                Some(name) => Some(spec::find(name).ok_or_else(|| {
                    Fail::usage(format!(
                        "There is no command {name:?}. 'formation help' lists them."
                    ))
                })?),
                None => None,
            };
            print(&generate::help(cmd));
            Ok(0)
        }
    }
}

fn print(text: &str) {
    use std::io::Write;
    let _ = std::io::stdout().lock().write_all(text.as_bytes());
}

fn main() -> ExitCode {
    let args: Option<Vec<String>> = std::env::args_os()
        .skip(1)
        .map(|a| a.into_string().ok())
        .collect();
    let Some(args) = args else {
        eprintln!("formation: Use plain text.");
        return ExitCode::from(2);
    };
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--version" | "-V"] => {
            print(&format!("formation {}\n", env!("CARGO_PKG_VERSION")));
            return ExitCode::SUCCESS;
        }
        // The half of this program that keeps going without a terminal.
        ["--drive"] => return ExitCode::from(runs::driven()),
        ["--words", kind] => {
            print(&generate::words(kind));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(fail) => {
            let json = args
                .iter()
                .take_while(|a| *a != "--")
                .any(|a| a == "--json");
            if json {
                Term::new(true, false).event(&wb::Event::Error {
                    message: fail.message,
                });
            } else {
                eprintln!("formation: {}", term::clean(&fail.message));
            }
            ExitCode::from(fail.code)
        }
    }
}
