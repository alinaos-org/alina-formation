//! `formation ask`: a question about a result, answered from its recorded
//! evidence, for someone who cannot or does not want to read the patch.
use crate::{
    Ctx, project, runs,
    term::{Term, brief, clean, count},
    wb::{self, Action, InquiryState, RunState, View},
    worker::{self, Fail, Res},
};
use std::{
    io::Write,
    process::{Command, Stdio},
};

/// Exit code when the evidence does not say, or there is no answer.
const NO_ANSWER: u8 = 3;

fn questions(action: Action) -> Res<(String, View, Vec<wb::Inquiry>)> {
    let (say, view) = worker::ask(action)?;
    match &view {
        View::Questions { questions, .. } => {
            let all = questions.clone();
            Ok((say, view, all))
        }
        _ => project::unexpected(),
    }
}

fn tell(term: &Term, q: &wb::Inquiry) {
    term.heading(&clean(&q.question));
    if !q.short.is_empty() {
        term.line(&format!("  {}", clean(&q.short)));
    }
    for line in &q.more {
        term.line(&format!("  {}", clean(line)));
    }
    if !q.files.is_empty() {
        let files: Vec<_> = q.files.iter().map(|f| clean(f)).collect();
        term.line(&format!("  Based on {}", files.join(", ")));
    }
    let mark = match q.state {
        InquiryState::Answered | InquiryState::Asking => "›",
        _ => "!",
    };
    term.mark(mark, &clean(&q.stands()));
    let caution = q.caution();
    if !caution.is_empty() {
        term.mark("!", &clean(&caution));
    }
}

/// What is read aloud: the answer, then whose opinion it is.
fn spoken(q: &wb::Inquiry) -> String {
    let mut say = vec![];
    if !q.short.is_empty() {
        say.push(q.short.clone());
        // A sentence that was cut comes again whole.
        say.extend(q.more.iter().cloned());
    }
    say.push(q.stands());
    say.push(q.caution());
    say.retain(|s| !s.is_empty());
    say.join(" ")
}

/// Read a text with the local voice of the optional package. It is sent to
/// no service.
fn speak(text: &str) -> Res<()> {
    let none = || {
        Fail::new(
            "This Formation has no local voice. Install its voice package. The answer itself is above.",
        )
    };
    let mut child = Command::new(worker::beside("formation-desktop")?)
        .arg("--speak")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| none())?;
    if let Some(mut input) = child.stdin.take() {
        // One that refuses says so with its exit code.
        let _ = input.write_all(text.as_bytes());
    }
    let done = child.wait().map_err(|_| none())?;
    match done.code() {
        Some(0) => Ok(()),
        Some(2) => Err(none()),
        _ => Err(Fail::new(
            "The local voice failed. The answer itself is above.",
        )),
    }
}

fn allow(ctx: &Ctx, daily: u32) -> Res<u8> {
    let term = &ctx.term;
    let p = project::choose(ctx.line.get("project"))?;
    if daily > wb::MAX_QUESTIONS {
        return Err(Fail::usage(format!(
            "Allow up to {} questions a day.",
            wb::MAX_QUESTIONS
        )));
    }
    if daily > 0 {
        let (_, view) = worker::ask(Action::Queue)?;
        let View::Queue { allowed, .. } = view else {
            return project::unexpected();
        };
        let a = allowed
            .iter()
            .find(|a| a.project == p.project)
            .ok_or(Fail::new(
                "First let this project take goals away from this screen, with 'formation phone goals on'. Its reviewer also answers questions.",
            ))?;
        term.confirm(&format!(
            "Let your private voice and glasses sessions ask up to {} a day about results in {}? {} answers and gets the change and its recorded results.{}",
            count(daily as usize, "question", "questions"),
            clean(&p.name),
            a.policy.asks(&a.reviewer),
            runs::price(&a.policy.reach(&a.reviewer))?
        ))?;
    }
    let (say, view) = worker::ask(Action::AllowQuestions {
        project: p.project,
        daily,
    })?;
    term.mark(
        "✓",
        &if daily == 0 {
            format!("Sessions ask no questions in {}.", clean(&p.name))
        } else {
            format!(
                "Sessions may ask {} a day in {}.",
                count(daily as usize, "question", "questions"),
                clean(&p.name)
            )
        },
    );
    term.view(&say, view);
    Ok(0)
}

pub fn ask(ctx: &Ctx) -> Res<u8> {
    let (term, line) = (&ctx.term, &ctx.line);
    if let Some(daily) = line.number("daily")? {
        if !line.words.is_empty() {
            return Err(Fail::usage("--daily takes no question."));
        }
        return allow(ctx, daily);
    }
    let question = line.words.join(" ");
    let run = runs::pick(ctx, line.get("run"), "has no run to ask about.", &|r| {
        r.state != RunState::Working
    })?;
    if line.has("stop") {
        if !question.is_empty() {
            return Err(Fail::usage("--stop takes no question."));
        }
        let (say, view, _) = questions(Action::QuestionStop { run: run.id })?;
        term.mark("✓", "Asked it to stop. What was sent stays counted.");
        term.view(&say, view);
        return Ok(0);
    }
    let (say, view, all) = if question.is_empty() {
        let found = questions(Action::Questions {
            run: run.id.clone(),
        })?;
        if found.2.is_empty() {
            term.line("Nobody has asked about this run.");
            term.next("Ask with", "formation ask \"What was not tested?\"");
        }
        found
    } else {
        if !wb::valid_question(&question) {
            return Err(Fail::usage(format!(
                "Ask one question in up to {} plain characters.",
                wb::MAX_QUESTION
            )));
        }
        let advisor = runs::advisor(line.get("answers").unwrap_or("auto"))?;
        let who = run.policy.asks(&advisor);
        let names = run.policy.reach(&advisor);
        term.heading(&format!(
            "About run {}: {}",
            runs::short(&run.id),
            brief(&run.goal, 100)
        ));
        term.confirm(&format!(
            "Send this question, the change and its recorded results to {who}?{}{} Nothing in the run changes.",
            if names.iter().any(|a| a.client.subscribed()) {
                " It counts toward that subscription."
            } else {
                ""
            },
            runs::price(&names)?
        ))?;
        term.live("Waiting for the answer. 'formation ask --stop' ends it.");
        questions(Action::Question {
            run: run.id.clone(),
            question: question.clone(),
            advisor,
        })?
    };
    if question.is_empty() {
        for q in &all {
            tell(term, q);
        }
    } else if let Some(q) = all.last() {
        tell(term, q);
    }
    term.view(&say, view);
    let Some(last) = all.last() else {
        return Ok(0);
    };
    if line.has("aloud") {
        speak(&spoken(last))?;
    }
    Ok(match last.state {
        _ if question.is_empty() => 0,
        InquiryState::Answered => 0,
        _ => NO_ANSWER,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_read_aloud_says_whose_opinion_it_is() {
        let mut q: wb::Inquiry = serde_json::from_value(serde_json::json!({
            "number":1,"question":"What was not tested?","by":"Codex","state":"answered",
            "short":"No test covers a negative amount.","more":["The tests only add."],
            "wrote":true,"at":0
        }))
        .unwrap();
        assert_eq!(
            spoken(&q),
            "No test covers a negative amount. The tests only add. The opinion of Codex, which wrote part of this change."
        );
        q.state = InquiryState::Lost;
        (q.short, q.why) = (String::new(), "The worker was lost.".into());
        assert_eq!(spoken(&q), "The worker was lost.");
    }
}
