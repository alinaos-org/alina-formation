//! What a paired device may ask for. Each request is one of these and never
//! a worker request of its own making, so a phone cannot allow a check, link
//! a folder, choose a model, reach an account or remove work.
use crate::{
    Res,
    board::{self, Queue, go_on},
    watch::Watch,
    wb::{self, Action, RunView},
    worker::{self, Began},
};
use serde::Deserialize;

const STALE: &str = "This changed since you read it. Look at it again, then decide.";

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Act {
    Start {
        project: i64,
        goal: String,
        mark: String,
        /// What `/api/attach` gave back.
        #[serde(default)]
        attached: Vec<wb::Attached>,
        /// Such as 22:30, on the computer's clock. Without it, now.
        #[serde(default)]
        at: Option<String>,
    },
    Revise {
        run: String,
        goal: String,
        mark: String,
    },
    Approve {
        run: String,
        mark: String,
        /// The parts as their owner left them. Without it they stand.
        #[serde(default)]
        parts: Option<Vec<String>>,
        #[serde(default)]
        again: bool,
    },
    Resume {
        run: String,
        mark: String,
        /// The owner knows that an earlier request may have been counted.
        #[serde(default)]
        again: bool,
    },
    Stop {
        run: String,
    },
    Deliver {
        run: String,
        mark: String,
    },
    Undo {
        run: String,
        mark: String,
    },
    Refresh {
        run: String,
        mark: String,
    },
    LeaveOut {
        run: String,
        mark: String,
        number: u32,
    },
    StopQueue,
    StartQueue {
        mark: String,
    },
    RepeatNow {
        repeat: i64,
        mark: String,
    },
}

fn say(began: Began, going: &str, ended: &str) -> String {
    match began {
        Began::Going => going.into(),
        Began::Ended => ended.into(),
        Began::Unknown => {
            "It was asked for, and has not begun yet. Look at the list before you ask again.".into()
        }
    }
}

/// The run as it is now, if this act still fits what its owner read.
fn read(act: &str, id: &str, mark: &str, late: bool) -> Res<(RunView, Queue, String)> {
    let run = board::run(id)?.1;
    let queue = Queue::read()?;
    let offered = board::can(&run, &queue, late);
    let found = offered
        .into_iter()
        .find(|c| c.act == act && c.mark == mark)
        .ok_or(STALE)?;
    Ok((run, queue, found.unsure))
}

fn goal(text: &str) -> Res<String> {
    let goal = text.trim().to_owned();
    if wb::valid_goal(&goal) {
        Ok(goal)
    } else {
        Err("Describe the goal in 1 to 4000 plain characters.".into())
    }
}

/// Do one thing its owner confirmed, and say what came of it.
pub fn act(act: Act, watch: &Watch) -> Res<String> {
    const WORKS: &str = "Started. It goes on if you close this page.";
    const DONE: &str = "Done.";
    Ok(match act {
        Act::Start {
            project,
            goal: text,
            mark,
            attached,
            at,
        } => {
            let goal = goal(&text)?;
            wb::validate_attached(&attached)?;
            let start = (at.as_deref())
                .map(|at| {
                    wb::Start::parse(at)
                        .filter(|s| s.days == 0)
                        .ok_or("Name a time of day, such as 22:30.")
                })
                .transpose()?;
            let queue = Queue::read()?;
            let a = queue.allowed(project).ok_or(
                "This project does not take goals from a phone. Allow it on the computer.",
            )?;
            if board::arranged(a, queue.policy.paused, None) != mark {
                return Err(STALE.into());
            }
            let begun = worker::launch(Action::Spoken {
                project,
                goal,
                seen: a.seen.clone(),
                confirmed: true,
                revises: None,
                attached,
                start,
            })?;
            match start {
                Some(start) => {
                    let going = format!(
                        "It starts by itself {} on the computer's clock, if the computer is on.",
                        start.say()
                    );
                    say(begun, &going, &going)
                }
                None => say(begun, WORKS, "It is in the queue."),
            }
        }
        Act::Revise {
            run,
            goal: text,
            mark,
        } => {
            let goal = goal(&text)?;
            let (run, queue, _) = read("revise", &run, &mark, false)?;
            let a = queue.allowed(run.project).ok_or(STALE)?;
            let begun = worker::launch(Action::Spoken {
                project: run.project,
                goal,
                seen: a.seen.clone(),
                confirmed: true,
                revises: Some(run.id),
                attached: vec![],
                start: None,
            })?;
            say(begun, WORKS, "It is in the queue.")
        }
        Act::Approve {
            run,
            mark,
            parts,
            again,
        } => {
            let parts = parts.map(|all| {
                let all = all.iter().map(|p| p.trim().to_owned());
                all.filter(|p| !p.is_empty()).collect::<Vec<_>>()
            });
            if let Some(parts) = &parts {
                if parts.is_empty() {
                    return Err(
                        "Keep at least one part. Ending without any is for the computer.".into(),
                    );
                }
                wb::validate_parts(parts, wb::MAX_PARTS)?;
            }
            let (run, queue, unsure) = read("approve", &run, &mark, false)?;
            if !unsure.is_empty() && !again {
                return Err(unsure);
            }
            let work = go_on(&run, &queue, parts).ok_or(STALE)?;
            say(worker::drive(&work)?, WORKS, DONE)
        }
        Act::Resume { run, mark, again } => {
            let (run, queue, unsure) = read("resume", &run, &mark, false)?;
            if !unsure.is_empty() && !again {
                return Err(unsure);
            }
            let work = go_on(&run, &queue, None).ok_or(STALE)?;
            say(worker::drive(&work)?, WORKS, DONE)
        }
        Act::Stop { run } => {
            let run = board::run(&run)?.1;
            worker::ask(Action::Halt { run: run.id })?;
            "Asked to stop. This page says when it has ended.".into()
        }
        Act::Deliver { run, mark } => {
            let (run, ..) = read("deliver", &run, &mark, false)?;
            let view = worker::ask(Action::Deliver {
                run: run.id,
                branch: String::new(),
                confirmed: true,
            })?
            .1;
            match view {
                wb::View::Run { run } => match run.delivered {
                    Some(d) => format!("It is on branch {}. Nothing was pushed.", d.branch),
                    None => DONE.into(),
                },
                _ => DONE.into(),
            }
        }
        Act::Undo { run, mark } => {
            let (run, ..) = read("undo", &run, &mark, false)?;
            worker::ask(Action::Undeliver {
                run: run.id,
                confirmed: true,
            })?;
            "The branch is gone. The change is kept.".into()
        }
        Act::Refresh { run, mark } => {
            let (run, ..) = read("refresh", &run, &mark, watch.late(&run))?;
            let begun = worker::launch(Action::Refresh {
                run: run.id,
                redo: false,
                policy: None,
                script: None,
            })?;
            say(begun, WORKS, DONE)
        }
        Act::LeaveOut { run, mark, number } => {
            let (run, ..) = read("leave_out", &run, &mark, false)?;
            let begun = worker::launch(Action::LeaveOut {
                run: run.id,
                numbers: vec![number],
                confirmed: true,
            })?;
            say(begun, WORKS, DONE)
        }
        Act::StopQueue => {
            worker::ask(Action::StopQueue)?;
            "The queue is paused, and its runs were asked to stop.".into()
        }
        Act::StartQueue { mark } => {
            let queue = Queue::read()?;
            if queue.mark() != mark || queue.busy() {
                return Err(STALE.into());
            }
            if queue.policy.paused {
                worker::ask(Action::SetQueue {
                    previous: queue.policy.revision,
                    paused: false,
                    slots: queue.policy.slots,
                })?;
            }
            say(worker::launch(Action::WorkQueue)?, WORKS, DONE)
        }
        Act::RepeatNow { repeat, mark } => {
            let queue = Queue::read()?;
            let r = queue.repeats.iter().find(|r| r.id == repeat).ok_or(STALE)?;
            if board::repeat_now(r).mark != mark {
                return Err(STALE.into());
            }
            let begun = worker::launch(Action::RepeatNow {
                repeat,
                confirmed: true,
            })?;
            say(begun, WORKS, "It is in the queue.")
        }
    })
}

/// One file as the phone sends it. It has a name and never a path, so a phone
/// cannot have a file of this computer read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Given {
    name: String,
    data: String,
}

/// Clean it and keep it until a goal takes it. Nothing is sent to a model.
pub fn attach(given: Given) -> Res<Vec<wb::Attached>> {
    if given.data.is_empty() {
        return Err("The file is empty.".into());
    }
    let (_, view) = worker::ask(Action::Attach {
        files: vec![wb::Handed {
            name: given.name,
            data: given.data,
            ..wb::Handed::default()
        }],
    })?;
    match view {
        wb::View::Attached { files } => Ok(files),
        _ => Err("The file could not be prepared.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_can_send_only_these_requests() {
        let read = |text: &str| serde_json::from_str::<Act>(text).is_ok();
        assert!(read(r#"{"do":"stop","run":"a"}"#));
        for bad in [
            r#"{"do":"save_runner","project":1}"#,
            r#"{"do":"discard","run":"a","confirmed":true}"#,
            r#"{"action":"discard","run":"a","confirmed":true}"#,
            r#"{"do":"start","project":1,"goal":"x","mark":"m","advisor":{"client":"openai_api"}}"#,
            r#"{"do":"deliver","run":"a"}"#,
            r#"{"do":"deliver","run":"a","mark":"m","branch":"main"}"#,
        ] {
            assert!(!read(bad), "{bad}");
        }
        // A file comes as its content and never as a path on this computer.
        assert!(serde_json::from_str::<Given>(r#"{"name":"a","data":"eA=="}"#).is_ok());
        let path = r#"{"name":"a","data":"","path":"/etc/passwd"}"#;
        assert!(serde_json::from_str::<Given>(path).is_err());
        assert!(goal(" \n").is_err() && goal("a\u{202e}b").is_err());
        assert_eq!(goal(" Add triple. ").unwrap(), "Add triple.");
    }
}
