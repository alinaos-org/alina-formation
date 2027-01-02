//! Controls for the selected project's newest conversation with an agent that
//! edits a private copy: read where it stands, say something more, ask it to
//! stop, go back one message, run the checks and put the result on a branch.
//! Its owner began it and chose who answers on a trusted screen. Everything
//! but reading is read out first and confirmed by the host, and everything but
//! a stop is one separate worker that this session starts and never waits for.
use super::{
    intent::plain,
    library::Available,
    prepare::{cut, part},
    runs::{one, send},
    *,
};
use crate::{
    bench::{Action, Said, TalkView},
    workbench,
};

pub(super) enum Kind {
    Status,
    Say(String),
    Stop,
    Back,
    Check,
    Deliver,
}

pub(super) struct Control {
    kind: Kind,
    /// The conversation its owner was shown.
    talk: Option<String>,
}

/// The owner's last message that still counts.
fn last(talk: &TalkView) -> Option<(i64, String)> {
    talk.items.iter().rev().find_map(|i| match &i.said {
        Said::Ask { text, remarks } if !i.undone => Some((
            i.seq,
            if text.is_empty() {
                format!("{} comments on lines", remarks.len())
            } else {
                text.clone()
            },
        )),
        _ => None,
    })
}

/// What a confirmation is bound to. A message may reach an agent that moved on
/// since. Everything else is about the files exactly as they were.
fn mark(kind: &Kind, talk: &TalkView) -> String {
    match kind {
        Kind::Status | Kind::Stop => talk.id.clone(),
        Kind::Say(_) => format!("{} {}", talk.id, talk.advisor.label()),
        Kind::Back => {
            let seq = last(talk).map_or(0, |(seq, _)| seq);
            format!("{} {} {seq}", talk.id, talk.head)
        }
        Kind::Check | Kind::Deliver => format!("{} {} {}", talk.id, talk.head, talk.branch),
    }
}

/// Whether it can be done to this conversation as it stands.
fn fits(kind: &Kind, talk: &TalkView) -> bool {
    match kind {
        Kind::Status | Kind::Say(_) => true,
        Kind::Stop => talk.active && !talk.stopping,
        Kind::Back => !talk.active && last(talk).is_some(),
        Kind::Check => !talk.active && !talk.files.is_empty() && !talk.checks.is_empty(),
        Kind::Deliver => !talk.active && !talk.current && talk.checked(),
    }
}

/// The sentences on a card count files and checks. They never name one.
fn card(kind: &Kind, talk: &TalkView, say: &str) -> Card {
    let by = talk.advisor.label();
    let about = part("Conversation", &cut(&talk.title, 420));
    let (title, mut fields, note) = match kind {
        Kind::Status => {
            let mut fields = vec![];
            if let Some(words) = talk.reply() {
                fields.push(part("Answer", &cut(words, 420)));
            }
            let note = "To say more, say Tell the agent, and then what.";
            ("Edit live".to_owned(), fields, note.to_owned())
        }
        Kind::Say(text) => (
            "Send this message?".into(),
            vec![part("Message", text)],
            format!(
                "Sends this, the conversation and what {by} reads of the project to {by}. It edits only the private copy.{}",
                if talk.active { " It is working now and gets this between two steps." } else { "" }
            ),
        ),
        Kind::Stop => (
            format!("Ask {by} to stop?"),
            vec![],
            "What it changed so far is kept. Final usage stays unconfirmed.".into(),
        ),
        Kind::Back => (
            "Go back to before this message?".into(),
            vec![part("Message", &cut(&last(talk).unwrap_or_default().1, 420))],
            "The files of the private copy go back with it. You can take this back on your computer until you say more.".into(),
        ),
        Kind::Check => (
            "Run the checks on this edit?".into(),
            vec![],
            "They run in the private copy with no network. No model is asked.".into(),
        ),
        Kind::Deliver => (
            "Put this edit on a new branch?".into(),
            vec![part("Branch", &talk.branch)],
            match talk.lands.len() {
                0 | 1 => "Adds only this branch to your linked repository. Your files and other branches stay as they are, and nothing is pushed.".into(),
                n => format!("Adds only this branch, to the {n} repositories this edit touches, in all of them or in none. Your files and other branches stay as they are, and nothing is pushed."),
            },
        ),
    };
    fields.insert(0, about);
    fields.push(part("State", &cut(say, 420)));
    Card {
        title,
        fields,
        note,
    }
}

impl Control {
    pub fn new(kind: Kind) -> Self {
        Self { kind, talk: None }
    }

    /// The card, and a binding when it asks for a confirmation. `None` when
    /// the project has no conversation to act on.
    pub fn present(&mut self, project: i64) -> Answer<Option<(Card, Option<String>)>> {
        let Some((talk, say)) = workbench::conversation(project, None).available()? else {
            return Ok(matches!(self.kind, Kind::Status | Kind::Say(_)).then(|| {
                let card = Card {
                    title: "No conversation yet".into(),
                    fields: vec![],
                    note: "Begin one on your computer: open Edit live, or use formation chat. Then you can go on with it here.".into(),
                };
                (card, None)
            }));
        };
        if !fits(&self.kind, &talk) {
            return Err(Reason::Unchanged);
        }
        let card = card(&self.kind, &talk, &say);
        let texts = card.fields.iter().map(|part| part.text.as_str());
        for text in texts.chain([card.note.as_str(), card.title.as_str()]) {
            plain(text, 420, false)?;
        }
        let binding = (!matches!(self.kind, Kind::Status)).then(|| mark(&self.kind, &talk));
        self.talk = Some(talk.id);
        Ok(Some((card, binding)))
    }

    /// Act on exactly the conversation that was read out.
    pub fn confirm(self, project: i64, seen: &str, live: impl Fn() -> Answer<()>) -> Answer<Reply> {
        let id = self.talk.ok_or(Reason::Stale)?;
        if let Kind::Stop = self.kind {
            live()?;
            return Ok(if workbench::halt_talk(project, &id).available()? {
                Reply::StopRequested
            } else {
                Reply::NoRun
            });
        }
        let (now, _) = workbench::conversation(project, Some(&id))
            .available()?
            .ok_or(Reason::Stale)?;
        if !fits(&self.kind, &now) || mark(&self.kind, &now) != seen {
            return Err(Reason::Stale);
        }
        let action = match self.kind {
            Kind::Status | Kind::Stop => return Err(Reason::Denied),
            Kind::Say(text) => Action::TalkSay {
                talk: id,
                text,
                remarks: vec![],
                seen: String::new(),
                since: None,
                advisor: None,
            },
            Kind::Back => Action::TalkRewind {
                talk: id,
                item: last(&now).ok_or(Reason::Stale)?.0,
            },
            Kind::Check => Action::TalkCheck {
                talk: id,
                name: String::new(),
            },
            Kind::Deliver => Action::TalkDeliver {
                talk: id,
                branch: now.branch,
                confirmed: true,
                unchecked: false,
            },
        };
        let line = one(action)?;
        live()?;
        send(&line)?;
        Ok(Reply::TalkRequested)
    }
}
