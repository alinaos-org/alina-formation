//! The recognizer can supply one utterance. Never interpret quoted data,
//! confirmations, policy, device identity or a second embedded action.
use super::*;
use crate::protocol::develop::field;

fn number(value: &str) -> Answer<u8> {
    let words = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve",
    ];
    words
        .iter()
        .position(|word| *word == value)
        .map(|n| n as u8 + 1)
        .or_else(|| value.parse::<u8>().ok().filter(|n| (1..=12).contains(n)))
        .ok_or(Reason::Ambiguous)
}

fn recognize(text: String) -> Answer<Intent> {
    use Intent::*;
    if text.chars().any(char::is_control) {
        return Err(Reason::Incomplete);
    }
    let line = text.trim();
    safe(line, 935)?;
    let lower = line.to_ascii_lowercase();
    let command = lower.trim_end_matches(['?', '.', '!']).trim_end();
    let question = match command {
        "status" | "project status" | "goal status" => Status,
        "project" | "current project" | "which project" => Project,
        "projects" | "list projects" => Projects { page: 1 },
        "goals" | "list goals" => Goals { page: 1 },
        "goal" | "read goal" | "current goal" | "what is the goal" => Goal,
        "verify" | "read verification" | "how do we verify it" => Verify,
        "feedback" | "read feedback" => Feedback,
        "last change" | "last receipt" => LastChange,
        "pause guidance" | "pause goal" => Pause,
        "stop reading" | "dismiss" | "cancel" => StopReading,
        "stop work" | "stop current stream" => StopWork,
        // A development run has its own exact words. A bare "stop" or
        // "resume" names nothing and stays refused.
        "run status" | "development status" => RunStatus,
        "stop the run" | "stop development" => StopRun,
        "resume the run" | "resume development" => ResumeRun,
        "put the run on a branch" | "deliver the run" => DeliverRun,
        "bring the run up to date" | "refresh the run" => RefreshRun,
        "bring everything up to date" | "bring the results up to date" | "refresh the results" => {
            RefreshAll
        }
        "approve the parts" | "start the parts" => ApproveParts,
        "queue status" => QueueStatus,
        "project rules" | "rules status" | "which rules do we follow" => RulesStatus,
        "use" | "show use" | "how much was used" | "how much have i used" => Used,
        "results" | "list results" | "what is finished" => Results { page: 1 },
        "stop the queue" => StopQueue,
        "agent status" | "what is the agent doing" | "read the answer" => TalkStatus,
        "stop the agent" => TalkStop,
        "read the answer about the result"
        | "read the answer about the run"
        | "what was the answer" => ReadAnswer { page: 1 },
        "stop the question" | "stop answering" => StopAsking,
        "take back my last message" | "undo my last message" => TalkBack,
        "check the edit" => TalkCheck,
        "put the edit on a branch" | "deliver the edit" => TalkDeliver,
        "start the repeated work" | "repeat the work now" => RepeatNow,
        _ => {
            if let Some(name) = command.strip_prefix("read goal named ") {
                return Ok(GoalNamed {
                    name: name.to_owned(),
                });
            }
            if let Some(name) = command.strip_prefix("choose goal named ") {
                return Ok(ChooseNamed {
                    name: name.to_owned(),
                });
            }
            if let Some(s) = command.strip_prefix("goals page ") {
                return Ok(Goals { page: number(s)? });
            }
            if let Some(s) = command.strip_prefix("results page ") {
                return Ok(Results { page: number(s)? });
            }
            if let Some(s) = command.strip_prefix("answer page ") {
                return Ok(ReadAnswer { page: number(s)? });
            }
            if let Some(s) = command.strip_prefix("read result ") {
                return Ok(ReadResult { number: number(s)? });
            }
            let result = command.strip_prefix("deliver result ").or_else(|| {
                command
                    .strip_prefix("put result ")?
                    .strip_suffix(" on a branch")
            });
            if let Some(s) = result {
                return Ok(DeliverResult { number: number(s)? });
            }
            let result = command.strip_prefix("refresh result ").or_else(|| {
                command
                    .strip_prefix("bring result ")?
                    .strip_suffix(" up to date")
            });
            if let Some(s) = result {
                return Ok(RefreshResult { number: number(s)? });
            }
            // "leave out improvement 2 of result 1", or "leave improvement 2 out".
            let leave = command.strip_prefix("leave ").and_then(|s| {
                let (s, result) = match s.split_once(" of result ") {
                    Some((s, result)) => (s, Some(result)),
                    None => (s, None),
                };
                let one = s
                    .strip_prefix("out improvement ")
                    .or_else(|| s.strip_prefix("improvement ")?.strip_suffix(" out"))?;
                Some((one, result))
            });
            if let Some((one, result)) = leave {
                return Ok(LeaveOut {
                    improvement: number(one)?,
                    result: result.map(number).transpose()?,
                });
            }
            // "keep the change by model 2 of result 1", or "keep model 2".
            let keep = command.strip_prefix("keep ").and_then(|s| {
                let (s, result) = match s.split_once(" of result ") {
                    Some((s, result)) => (s, Some(result)),
                    None => (s, None),
                };
                let s = s.strip_prefix("the change by ").unwrap_or(s);
                Some((s.strip_prefix("model ")?, result))
            });
            if let Some((one, result)) = keep {
                return Ok(KeepChange {
                    model: number(one)?,
                    result: result.map(number).transpose()?,
                });
            }
            if let Some(s) = command.strip_prefix("read goal ") {
                return Ok(GoalAt { number: number(s)? });
            }
            if let Some(s) = command.strip_prefix("choose goal ") {
                return Ok(Choose { number: number(s)? });
            }
            if let Some(s) = command.strip_prefix("projects page ") {
                return Ok(Projects {
                    page: s.parse().or_else(|_| number(s).map(u16::from))?,
                });
            }
            if let Some(said) = lower.strip_prefix("start work at ") {
                let (time, _) = said.split_once(" on ").ok_or(Reason::Incomplete)?;
                let goal = line[line.len() - said.len() + time.len() + " on ".len()..].trim();
                return Ok(StartWork {
                    goal: goal.into(),
                    at: Some(clock(time)?),
                    attached: vec![],
                });
            }
            for prefix in [
                "find results about ",
                "find runs about ",
                "search results for ",
            ] {
                if let Some(text) = command.strip_prefix(prefix) {
                    return Ok(Find {
                        text: text.trim().into(),
                    });
                }
            }
            if lower.starts_with(CHANGES) {
                return changes(&line[CHANGES.len()..]);
            }
            if lower.starts_with(ABOUT) {
                return about(&line[ABOUT.len()..]);
            }
            if lower.starts_with(TELL) {
                let said = &line[TELL.len()..];
                if !pause(said) {
                    return Err(Reason::Ambiguous);
                }
                return match bare(said) {
                    text if text.is_empty() => Err(Reason::Incomplete),
                    text => Ok(TalkSay { text }),
                };
            }
            // ASCII prefix lengths are unchanged by to_ascii_lowercase. Preserve
            // capitalization, numbers and punctuation in the owner's exact value.
            for prefix in [
                "set feedback ",
                "set goal ",
                "set verification ",
                "new project ",
                "open project ",
                "rename project ",
                "new goal ",
                "start work on ",
            ] {
                if !lower.starts_with(prefix) {
                    continue;
                }
                let value = line[prefix.len()..].trim();
                return Ok(match prefix {
                    "set feedback " => SetFeedback { text: value.into() },
                    "set goal " => SetGoal { text: value.into() },
                    "set verification " => SetVerify { text: value.into() },
                    "new project " => Create { name: value.into() },
                    "open project " => Open { name: value.into() },
                    "rename project " => Rename { name: value.into() },
                    "start work on " => StartWork {
                        goal: value.into(),
                        at: None,
                        attached: vec![],
                    },
                    _ => {
                        let mut parts = value
                            .to_ascii_lowercase()
                            .match_indices(" verify with ")
                            .map(|x| x.0)
                            .collect::<Vec<_>>();
                        if parts.len() != 1 {
                            return Err(Reason::Ambiguous);
                        }
                        let split = parts.remove(0);
                        Add {
                            outcome: value[..split].trim().into(),
                            verify: value[split + " verify with ".len()..].trim().into(),
                        }
                    }
                });
            }
            return Err(Reason::Ambiguous);
        }
    };
    Ok(question)
}

/// A time of day as it is said or written down: "22:30", "10 30 pm", "ten pm",
/// "noon". An hour up to twelve without am or pm could be either one.
fn clock(said: &str) -> Answer<u16> {
    let said = said.trim().replace("a.m", "am").replace("p.m", "pm");
    let said = said.trim_end_matches('.').trim_end();
    match said {
        "noon" => return Ok(12 * 60),
        "midnight" => return Ok(0),
        _ => {}
    }
    let half = [("am", 0), ("pm", 12)];
    let found = half
        .iter()
        .find_map(|(end, add)| Some((said.strip_suffix(end)?.trim_end(), *add)));
    let (time, half) = match found {
        Some((time, add)) => (time, Some(add)),
        None => (said, None),
    };
    let (hours, minutes) = match time.split_once([':', ' ']) {
        Some((h, m)) if m.len() == 2 => (h, Some(m)),
        Some(_) => return Err(Reason::Ambiguous),
        None => (time, None),
    };
    // A number may have a sign, and a time has none.
    if time.contains('+') {
        return Err(Reason::Ambiguous);
    }
    let digits = |t: &str| t.parse::<u16>().ok();
    let hours = digits(hours)
        .or_else(|| number(hours).ok().map(u16::from))
        .ok_or(Reason::Ambiguous)?;
    let whole = minutes.is_none();
    let minutes = match minutes {
        Some(m) => digits(m).filter(|m| *m < 60).ok_or(Reason::Ambiguous)?,
        None => 0,
    };
    let hours = match half {
        Some(add) if (1..=12).contains(&hours) => hours % 12 + add,
        None if hours < 24 && !(whole && (1..=12).contains(&hours)) => hours,
        _ => return Err(Reason::Ambiguous),
    };
    Ok(hours * 60 + minutes)
}

const CHANGES: &str = "ask for changes";
const ABOUT: &str = "ask about";
const TELL: &str = "tell the agent";

/// Whoever writes the words down may put one of these between a command and
/// what is asked.
fn pause(s: &str) -> bool {
    s.starts_with([' ', ',', ':']) || s.starts_with(". ")
}

fn bare(mut s: &str) -> String {
    while pause(s) {
        s = &s[1..];
    }
    s.trim_end().to_owned()
}

/// "ask for changes to result 2: WHAT", or without a number for the latest
/// run.
fn changes(said: &str) -> Answer<Intent> {
    if !pause(said) {
        return Err(Reason::Ambiguous);
    }
    let rest = bare(said);
    const RESULT: &str = "to result ";
    let (note, result) = if rest.to_ascii_lowercase().starts_with(RESULT) {
        let rest = &rest[RESULT.len()..];
        let end = rest
            .char_indices()
            .map(|(i, _)| i)
            .find(|&i| pause(&rest[i..]))
            .ok_or(Reason::Incomplete)?;
        (
            bare(&rest[end..]),
            Some(number(&rest[..end].to_ascii_lowercase())?),
        )
    } else {
        (rest, None)
    };
    if note.is_empty() {
        return Err(Reason::Incomplete);
    }
    Ok(Intent::AskChanges { note, result })
}

/// "ask about the result: WHAT" for the latest run, or "ask about result 2,
/// WHAT".
fn about(said: &str) -> Answer<Intent> {
    if !pause(said) {
        return Err(Reason::Ambiguous);
    }
    let rest = bare(said);
    let lower = rest.to_ascii_lowercase();
    let latest = ["the result", "the run", "the change"]
        .into_iter()
        .find(|name| lower.starts_with(name));
    let (said, result) = if let Some(name) = latest {
        (&rest[name.len()..], None)
    } else if lower.starts_with("result ") {
        let rest = &rest["result ".len()..];
        let end = rest
            .char_indices()
            .map(|(i, _)| i)
            .find(|&i| pause(&rest[i..]))
            .ok_or(Reason::Incomplete)?;
        (
            &rest[end..],
            Some(number(&rest[..end].to_ascii_lowercase())?),
        )
    } else {
        return Err(Reason::Ambiguous);
    };
    if said.trim_matches(['.', '?', '!', ' ']).is_empty() {
        return Err(Reason::Incomplete);
    }
    if !pause(said) {
        return Err(Reason::Ambiguous);
    }
    match bare(said) {
        question if question.is_empty() => Err(Reason::Incomplete),
        question => Ok(Intent::AskAbout { question, result }),
    }
}

pub(super) fn safe(value: &str, limit: usize) -> Answer<()> {
    plain(value, limit, true)
}

/// Stored goals also support multi-line notes from the desktop. Keep their
/// exact lines for review, but do not allow an isolated carriage return.
pub(super) fn plain(value: &str, limit: usize, single_line: bool) -> Answer<()> {
    field(value, limit, single_line, true).map_err(|_| Reason::Incomplete)?;
    if value.replace("\r\n", "").contains('\r') {
        return Err(Reason::Incomplete);
    }
    if value.chars().any(|c| matches!(c, '\u{061c}'|'\u{200b}'..='\u{200f}'|'\u{2028}'|'\u{2029}'|'\u{2060}'..='\u{206f}'|'\u{feff}')) {
        return Err(Reason::Incomplete);
    }
    Ok(())
}

pub(super) fn validate(intent: Intent, access: Access) -> Answer<Intent> {
    use Intent::*;
    let action = if let Transcript { text } = intent {
        recognize(text)?
    } else {
        intent
    };
    match &action {
        Status
        | Project
        | Goal
        | Verify
        | Feedback
        | LastChange
        | StopReading
        | RunStatus
        | QueueStatus
        | RulesStatus
        | TalkStatus
        | ReadAnswer { .. }
        | Used
        | Find { .. }
        | Results { .. }
        | ReadResult { .. } => {}
        // Resuming continues work in a project, so it takes the widest grant.
        Projects { .. }
        | Create { .. }
        | Open { .. }
        | Rename { .. }
        | ResumeRun
        | DeliverRun
        | DeliverResult { .. }
        | RefreshRun
        | RefreshResult { .. }
        | RefreshAll
        | LeaveOut { .. }
        | KeepChange { .. }
        | ApproveParts
        | RepeatNow
        | StartWork { .. }
        | AskChanges { .. }
        | AskAbout { .. }
        | TalkSay { .. }
        | TalkBack
        | TalkCheck
        | TalkDeliver
            if access != Access::Projects =>
        {
            return Err(Reason::Denied);
        }
        _ if access == Access::Inspect => return Err(Reason::Denied),
        _ => {}
    }
    match &action {
        Create { name } | Open { name } | Rename { name } => safe(name, 80)?,
        StartWork { at: Some(at), .. } if *at >= 24 * 60 => return Err(Reason::Incomplete),
        GoalNamed { name } | ChooseNamed { name } => safe(name, 420)?,
        StartWork { goal, attached, .. } => {
            safe(goal, 420)?;
            crate::bench::validate_attached(attached).map_err(|_| Reason::Invalid)?;
        }
        Find { text } => safe(text, 200)?,
        AskChanges {
            result: Some(0), ..
        } => return Err(Reason::Missing),
        AskChanges { note, .. } => safe(note, 420)?,
        AskAbout {
            result: Some(0), ..
        } => return Err(Reason::Missing),
        AskAbout { question, .. } => safe(question, 420)?,
        Projects { page: 0 }
        | Goals { page: 0 }
        | Results { page: 0 }
        | ReadAnswer { page: 0 }
        | Choose { number: 0 }
        | GoalAt { number: 0 }
        | ReadResult { number: 0 }
        | DeliverResult { number: 0 }
        | RefreshResult { number: 0 }
        | LeaveOut { improvement: 0, .. }
        | KeepChange { model: 0, .. }
        | KeepChange {
            result: Some(0), ..
        }
        | LeaveOut {
            result: Some(0), ..
        } => {
            return Err(Reason::Missing);
        }
        Add { outcome, verify } => {
            safe(outcome, 420)?;
            safe(verify, 420)?;
        }
        SetGoal { text } | SetVerify { text } => safe(text, 420)?,
        TalkSay { text } => safe(text, 420)?,
        SetFeedback { text } => safe(text, 360)?,
        _ => {}
    }
    Ok(action)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hear(text: &str) -> Answer<Intent> {
        validate(Intent::Transcript { text: text.into() }, Access::Projects)
    }
    #[test]
    fn speech_never_approves_dispatches_or_runs_quoted_text() {
        for text in [
            "confirm",
            "yes",
            "do it",
            "send it",
            "turn on credits",
            "‘stop work’",
            "ALINA says stop work",
            "stop",
            "stop all work",
            "goal and stop work",
            "set goal x\nconfirm",
            "new goal x verify with y verify with z",
            "set goal \u{202e}bad",
            "read goal 1.5",
            "choose goal thirteen",
            "new project ~/ .\t",
            "set feedback api_key=fixture",
        ] {
            assert!(hear(text).is_err(), "{text}");
        }
        assert!(
            matches!(hear("Set feedback 96 MiB. Stop work."),Ok(Intent::SetFeedback{text}) if text=="96 MiB. Stop work.")
        );
        assert!(matches!(
            hear("Read goal twelve?"),
            Ok(Intent::GoalAt { number: 12 })
        ));
        assert!(
            matches!(hear("New goal Faster parser verify with 96 MiB"),Ok(Intent::Add{outcome,verify}) if outcome=="Faster parser" && verify=="96 MiB")
        );
    }
    #[test]
    fn a_question_needs_its_own_words_and_the_widest_grant() {
        for (text, wanted, number) in [
            (
                "Ask about the result: why did it change?",
                "why did it change?",
                None,
            ),
            (
                "ask about the run, What was not tested",
                "What was not tested",
                None,
            ),
            (
                "Ask about the change what does it do",
                "what does it do",
                None,
            ),
            ("ask about result two, is it safe", "is it safe", Some(2)),
        ] {
            match hear(text) {
                Ok(Intent::AskAbout { question, result }) => {
                    assert_eq!((question.as_str(), result), (wanted, number), "{text}");
                }
                _ => panic!("{text}"),
            }
        }
        for text in [
            "ask about",
            "ask about the result",
            "ask about the result?",
            "ask about the resultant force",
            "ask about the weather",
            "ask about result 2",
            "ask about result 0, why",
            "ask about the result: api_key=fixture",
            "answer page 0",
        ] {
            assert!(hear(text).is_err(), "{text}");
        }
        let ask = || Intent::AskAbout {
            question: "Why?".into(),
            result: None,
        };
        for (access, may) in [
            (Access::Inspect, (false, false)),
            (Access::Goals, (false, true)),
            (Access::Projects, (true, true)),
        ] {
            assert!(validate(Intent::ReadAnswer { page: 1 }, access).is_ok());
            assert_eq!(validate(ask(), access).is_ok(), may.0);
            assert_eq!(validate(Intent::StopAsking, access).is_ok(), may.1);
        }
        // The agent's own answer is another thing.
        assert!(matches!(hear("read the answer"), Ok(Intent::TalkStatus)));
        assert!(matches!(
            hear("read the answer about the result"),
            Ok(Intent::ReadAnswer { page: 1 })
        ));
    }
    #[test]
    fn a_time_of_day_is_heard_one_way_or_not_at_all() {
        for (said, minutes) in [
            ("22:30", 1350),
            ("22 30", 1350),
            ("07:05", 425),
            ("0:00", 0),
            ("10:30 pm", 1350),
            ("10 30 p.m.", 1350),
            ("twelve am", 0),
            ("12 pm", 720),
            ("noon", 720),
            ("midnight", 0),
            ("22", 1320),
        ] {
            assert_eq!(clock(said).ok(), Some(minutes), "{said}");
        }
        for said in [
            "", "7", "ten", "24:00", "7:5", "7:60 pm", "+7 pm", "0 am", "soon", "7:30:00",
        ] {
            assert!(clock(said).is_err(), "{said}");
        }
    }
    #[test]
    fn grants_are_not_a_preference() {
        assert!(matches!(
            validate(Intent::Pause, Access::Inspect),
            Err(Reason::Denied)
        ));
        assert!(matches!(
            validate(Intent::Projects { page: 1 }, Access::Goals),
            Err(Reason::Denied)
        ));
        assert!(matches!(
            validate(Intent::StopWork, Access::Inspect),
            Err(Reason::Denied)
        ));
    }
    #[test]
    fn run_controls_use_exact_words_and_separate_grants() {
        for (text, intent) in [
            ("run status", Intent::RunStatus),
            ("Development status?", Intent::RunStatus),
            ("Stop the run.", Intent::StopRun),
            ("stop development", Intent::StopRun),
            ("Resume the run!", Intent::ResumeRun),
            ("RESUME DEVELOPMENT", Intent::ResumeRun),
            ("Put the run on a branch.", Intent::DeliverRun),
            ("Bring the run up to date.", Intent::RefreshRun),
            (
                "bring result two up to date",
                Intent::RefreshResult { number: 2 },
            ),
            ("Bring everything up to date.", Intent::RefreshAll),
            ("refresh the results", Intent::RefreshAll),
            ("refresh result one", Intent::RefreshResult { number: 1 }),
            ("deliver the run", Intent::DeliverRun),
            ("Approve the parts.", Intent::ApproveParts),
            ("What is finished?", Intent::Results { page: 1 }),
            ("results page two", Intent::Results { page: 2 }),
            ("Read result three.", Intent::ReadResult { number: 3 }),
            (
                "Ask for changes: Name the value, please.",
                Intent::AskChanges {
                    note: "Name the value, please.".into(),
                    result: None,
                },
            ),
            (
                "ask for changes to Result Two, keep 3 lines",
                Intent::AskChanges {
                    note: "keep 3 lines".into(),
                    result: Some(2),
                },
            ),
            (
                "Put result 2 on a branch.",
                Intent::DeliverResult { number: 2 },
            ),
            ("deliver result one", Intent::DeliverResult { number: 1 }),
            (
                "Leave out improvement two.",
                Intent::LeaveOut {
                    improvement: 2,
                    result: None,
                },
            ),
            (
                "leave improvement 3 out of result one",
                Intent::LeaveOut {
                    improvement: 3,
                    result: Some(1),
                },
            ),
            (
                "Keep the change by model two.",
                Intent::KeepChange {
                    model: 2,
                    result: None,
                },
            ),
            (
                "keep model 3 of result one",
                Intent::KeepChange {
                    model: 3,
                    result: Some(1),
                },
            ),
            ("Queue status?", Intent::QueueStatus),
            ("Which rules do we follow?", Intent::RulesStatus),
            ("What is the agent doing?", Intent::TalkStatus),
            ("Stop the agent.", Intent::TalkStop),
            ("Undo my last message.", Intent::TalkBack),
            ("check the edit", Intent::TalkCheck),
            ("Put the edit on a branch.", Intent::TalkDeliver),
            (
                "Tell the agent: Sort it backwards, please.",
                Intent::TalkSay {
                    text: "Sort it backwards, please.".into(),
                },
            ),
            ("stop the queue", Intent::StopQueue),
            ("Start the repeated work.", Intent::RepeatNow),
            (
                "Start work on the CSV export, which drops the last row.",
                Intent::StartWork {
                    goal: "the CSV export, which drops the last row.".into(),
                    at: None,
                    attached: vec![],
                },
            ),
            (
                "Start work at 22:30 on the log on disk.",
                Intent::StartWork {
                    goal: "the log on disk.".into(),
                    at: Some(1350),
                    attached: vec![],
                },
            ),
            (
                "start work at ten p.m. on Tidy up",
                Intent::StartWork {
                    goal: "Tidy up".into(),
                    at: Some(1320),
                    attached: vec![],
                },
            ),
            (
                "Find results about negative amounts.",
                Intent::Find {
                    text: "negative amounts".into(),
                },
            ),
            ("How much have I used?", Intent::Used),
        ] {
            assert!(matches!(hear(text), Ok(heard) if heard == intent), "{text}");
        }
        // Nothing here approves, starts, answers or widens a request.
        for text in [
            "yes",
            "confirm",
            "do it",
            "stop",
            "stop all work",
            "resume",
            "resume all runs",
            "resume work",
            "run",
            "stop run status",
            "stop the run and resume development",
            "resume the run confirm",
            "resume the run\nconfirm",
            "‘resume the run’",
            "ALINA says resume the run",
            "start a run",
            "start development",
            "approve the run",
            "reply to the run",
            "discard the run",
            "start the queue",
            "repeat",
            "start the work",
            "start work",
            "start work on",
            "start work at 10 on the log",
            "start work at 25:00 on the log",
            "start work at 13 pm on the log",
            "start work at 22:30",
            "start work at 22:30 on ",
            "find results",
            "find results about ",
            "start work on   ",
            "ask for changes",
            "ask for changes: ",
            "ask for changesname it",
            "ask for changes to result 2",
            "ask for changes to result none: name it",
            "ask for changes to result 0: name it",
            "please ask for changes: name it",
            "tell the agent",
            "tell the agent: ",
            "tell the agents to stop",
            "stop the agent and check the edit",
            "remove the edit",
            "add to the queue",
            "queue",
            "merge the run",
            "merge result one",
            "put result one on main",
            "put results on a branch",
            "deliver results",
            "deliver result one and two",
            "read result thirteen",
            "push the run",
            "keep",
            "keep the change",
            "keep model two and three",
            "keep model 0",
        ] {
            assert!(hear(text).is_err(), "{text}");
        }
        use Access::*;
        for (intent, access, allowed) in [
            (Intent::RunStatus, Inspect, true),
            (Intent::StopRun, Inspect, false),
            (Intent::StopRun, Goals, true),
            (Intent::ResumeRun, Inspect, false),
            (Intent::ResumeRun, Goals, false),
            (Intent::ResumeRun, Projects, true),
            (Intent::DeliverRun, Goals, false),
            (Intent::DeliverRun, Projects, true),
            (Intent::RefreshAll, Goals, false),
            (Intent::RefreshAll, Projects, true),
            (Intent::RefreshRun, Goals, false),
            (Intent::RefreshRun, Projects, true),
            (Intent::RefreshResult { number: 1 }, Goals, false),
            (Intent::RefreshResult { number: 1 }, Projects, true),
            (Intent::Results { page: 1 }, Inspect, true),
            (Intent::ReadResult { number: 1 }, Inspect, true),
            (Intent::DeliverResult { number: 1 }, Goals, false),
            (Intent::DeliverResult { number: 1 }, Projects, true),
            (
                Intent::LeaveOut {
                    improvement: 1,
                    result: None,
                },
                Goals,
                false,
            ),
            (
                Intent::KeepChange {
                    model: 1,
                    result: None,
                },
                Goals,
                false,
            ),
            (Intent::ApproveParts, Goals, false),
            (Intent::ApproveParts, Projects, true),
            (Intent::QueueStatus, Inspect, true),
            (Intent::RulesStatus, Inspect, true),
            (Intent::TalkStatus, Inspect, true),
            (Intent::TalkStop, Inspect, false),
            (Intent::TalkStop, Goals, true),
            (Intent::TalkSay { text: "x".into() }, Goals, false),
            (Intent::TalkSay { text: "x".into() }, Projects, true),
            (Intent::TalkBack, Goals, false),
            (Intent::TalkCheck, Goals, false),
            (Intent::TalkDeliver, Goals, false),
            (Intent::TalkDeliver, Projects, true),
            (Intent::StopQueue, Inspect, false),
            (Intent::StopQueue, Goals, true),
            (Intent::RepeatNow, Goals, false),
            (Intent::RepeatNow, Projects, true),
            (Intent::Used, Inspect, true),
            (Intent::Find { text: "x".into() }, Inspect, true),
            (
                Intent::StartWork {
                    goal: "x".into(),
                    at: None,
                    attached: vec![],
                },
                Goals,
                false,
            ),
            (
                Intent::StartWork {
                    goal: "x".into(),
                    at: Some(60),
                    attached: vec![],
                },
                Projects,
                true,
            ),
            (
                Intent::AskChanges {
                    note: "x".into(),
                    result: None,
                },
                Goals,
                false,
            ),
        ] {
            let answer = validate(intent, access);
            assert_eq!(answer.is_ok(), allowed);
            assert!(allowed || matches!(answer, Err(Reason::Denied)));
        }
        // The same grants apply to the words as to a typed intent.
        for (text, access) in [
            ("stop the run", Inspect),
            ("resume the run", Inspect),
            ("resume development", Goals),
        ] {
            let heard = validate(Intent::Transcript { text: text.into() }, access);
            assert!(matches!(heard, Err(Reason::Denied)), "{text}");
        }
    }
}
