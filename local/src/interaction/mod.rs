//! One local, opt-in session. No dispatch, shell, client credentials, budget,
//! remote input, arbitrary queries or access to the general worker protocol.
//! A development run can be read, asked to stop, resumed and put on a branch.
//! The queue can be read and asked to stop. See `runs`. A conversation with an
//! editing agent can be read and steered. See `talks`. A finished change can be
//! asked about. See `asks`.
mod asks;
mod intent;
#[cfg(test)]
mod intent_tests;
mod library;
mod prepare;
mod runs;
pub(crate) mod stop;
mod talks;
mod transport;

use crate::{control::*, control_socket as wire};
use library::{Available, Library};

type Answer<T> = std::result::Result<T, Reason>;
fn nonce() -> Answer<String> {
    crate::protocol::nonce().available()
}

enum Item {
    Text(Intent),
    Stop(stop::Target),
    Run(runs::Control),
    Queue { stop: bool },
    Rules,
    Results { page: u8 },
    Find { text: String },
    Used,
    Repeat,
    Refresh(Vec<String>),
    Work(runs::Work),
    Talk(talks::Control),
    Ask(asks::Control),
}
struct Pending {
    ticket: String,
    item: Item,
    review: Option<Review>,
    until: u64,
}
struct Review {
    seal: String,
    binding: String,
}
struct Session {
    library: Library,
    access: Access,
    surface: Surface,
    pending: Option<Pending>,
    idle: u64,
    expires: u64,
    maximum: u64,
    displayed_until: Option<u64>,
    /// The finished changes this session numbered, so that a new one never
    /// changes which one "result two" is.
    results: runs::Listed,
}

fn now() -> Answer<u64> {
    wire::millis().available()
}

fn remaining(until: u64) -> Answer<()> {
    if now()? >= until {
        Err(Reason::Expired)
    } else {
        Ok(())
    }
}

impl Session {
    fn open(cmd: Host) -> Answer<Self> {
        let Host::Open {
            access,
            surface,
            private_output: true,
            house: House::Personal,
            idle_seconds,
        } = cmd
        else {
            return Err(Reason::Denied);
        };
        if !(1..=MAX_IDLE_SECONDS).contains(&idle_seconds) {
            return Err(Reason::Denied);
        }
        let start = now()?;
        let idle = idle_seconds * 1000;
        let library = Library::bind()?;
        remaining(start + idle)?;
        Ok(Self {
            access,
            surface,
            library,
            pending: None,
            idle,
            expires: start + idle,
            maximum: start + LIFE_SECONDS * 1000,
            displayed_until: None,
            results: runs::Listed::default(),
        })
    }
    fn clear(&mut self) {
        self.pending = None;
        self.displayed_until = None;
    }
    fn deadline(&self) -> u64 {
        self.expires.min(self.maximum)
    }
    fn due(&self) -> Option<u64> {
        self.pending
            .as_ref()
            .map(|p| p.until)
            .or(self.displayed_until)
    }
    fn input(&mut self, input: Input) -> Answer<Reply> {
        self.clear();
        if input.scope != self.library.state.scope {
            return Err(Reason::Stale);
        }
        let intent = intent::validate(input.intent, self.access)?;
        let item = match intent {
            Intent::StopReading => return Ok(Reply::Cleared),
            Intent::StopWork => {
                let Some(target) = self.stop_target()? else {
                    return Ok(Reply::NoRun);
                };
                Item::Stop(target)
            }
            // Nothing is read or changed for a run until the host presents.
            Intent::RunStatus => Item::Run(runs::Control::new(runs::Kind::Status)),
            Intent::StopRun => Item::Run(runs::Control::new(runs::Kind::Stop)),
            Intent::ResumeRun => Item::Run(runs::Control::new(runs::Kind::Resume)),
            Intent::DeliverRun => Item::Run(runs::Control::new(runs::Kind::Deliver)),
            Intent::RefreshRun => Item::Run(runs::Control::new(runs::Kind::Refresh)),
            Intent::RefreshResult { number } => {
                Item::Run(runs::Control::numbered(runs::Kind::Refresh, number))
            }
            Intent::ApproveParts => Item::Run(runs::Control::new(runs::Kind::Approve)),
            Intent::ReadResult { number } => {
                Item::Run(runs::Control::numbered(runs::Kind::Read, number))
            }
            Intent::DeliverResult { number } => {
                Item::Run(runs::Control::numbered(runs::Kind::Deliver, number))
            }
            Intent::LeaveOut {
                improvement,
                result,
            } => {
                let kind = runs::Kind::Leave(improvement);
                Item::Run(match result {
                    Some(number) => runs::Control::numbered(kind, number),
                    None => runs::Control::new(kind),
                })
            }
            Intent::KeepChange { model, result } => {
                let kind = runs::Kind::Keep(model);
                Item::Run(match result {
                    Some(number) => runs::Control::numbered(kind, number),
                    None => runs::Control::new(kind),
                })
            }
            Intent::Results { page } => Item::Results { page },
            Intent::Find { text } => Item::Find { text },
            Intent::Used => Item::Used,
            Intent::QueueStatus => Item::Queue { stop: false },
            Intent::RulesStatus => Item::Rules,
            Intent::StopQueue => Item::Queue { stop: true },
            Intent::RepeatNow => Item::Repeat,
            Intent::RefreshAll => Item::Refresh(vec![]),
            Intent::StartWork { goal, at, attached } => {
                Item::Work(runs::Work::new(goal, at, attached))
            }
            Intent::AskChanges { note, result } => Item::Work(runs::Work::changing(note, result)),
            Intent::AskAbout { question, result } => {
                Item::Ask(asks::Control::new(asks::Kind::Ask {
                    question,
                    number: result,
                }))
            }
            Intent::ReadAnswer { page } => Item::Ask(asks::Control::new(asks::Kind::Read { page })),
            Intent::StopAsking => Item::Ask(asks::Control::new(asks::Kind::Stop)),
            Intent::TalkStatus => Item::Talk(talks::Control::new(talks::Kind::Status)),
            Intent::TalkSay { text } => Item::Talk(talks::Control::new(talks::Kind::Say(text))),
            Intent::TalkStop => Item::Talk(talks::Control::new(talks::Kind::Stop)),
            Intent::TalkBack => Item::Talk(talks::Control::new(talks::Kind::Back)),
            Intent::TalkCheck => Item::Talk(talks::Control::new(talks::Kind::Check)),
            Intent::TalkDeliver => Item::Talk(talks::Control::new(talks::Kind::Deliver)),
            _ => Item::Text(intent),
        };
        let ticket = nonce()?;
        self.pending = Some(Pending {
            ticket: ticket.clone(),
            item,
            review: None,
            until: now()? + PREVIEW_SECONDS * 1000,
        });
        Ok(Reply::Ready { ticket })
    }
    fn stop_target(&self) -> Answer<Option<stop::Target>> {
        if self.access == Access::Inspect {
            return Err(Reason::Denied);
        }
        stop::Target::attach(self.library.target()?)
    }
    fn host(&mut self, cmd: Host, live: impl Fn() -> Answer<()>) -> Answer<Reply> {
        let mut pending = self.pending.take();
        self.displayed_until = None;
        match cmd {
            Host::Open { .. } => Err(Reason::Denied),
            Host::Revoke => Ok(Reply::Closed {
                reason: Reason::Revoked,
            }),
            Host::Lock => Ok(Reply::Closed {
                reason: Reason::Locked,
            }),
            Host::OutputLost => Ok(Reply::Closed {
                reason: Reason::OutputLost,
            }),
            Host::Cancel => Ok(Reply::Cleared),
            Host::StopWork => {
                let Some(target) = self.stop_target()? else {
                    return Ok(Reply::NoRun);
                };
                remaining(self.deadline())?;
                live()?;
                target.request()
            }
            Host::Present { ticket } => {
                let mut p = pending.take().ok_or(Reason::Stale)?;
                if p.ticket != ticket || p.review.is_some() {
                    return Err(Reason::Stale);
                }
                let (card, binding) = match &mut p.item {
                    Item::Text(action) => self.library.view(action)?,
                    Item::Stop(_) => {
                        self.library.target()?;
                        (Card{title:"Interrupt this project’s current stream?".into(),fields:vec![],
                            note:"Only this stream. Remote shutdown and final usage remain unconfirmed.".into()},Some("stop".into()))
                    }
                    Item::Run(control) => {
                        let Some(shown) = control.present(
                            self.library.target()?,
                            &mut self.results,
                            self.access == Access::Projects,
                        )?
                        else {
                            return Ok(Reply::NoRun);
                        };
                        shown
                    }
                    Item::Results { page } => {
                        let widest = self.access == Access::Projects;
                        let target = self.library.target()?;
                        (self.results.show(target, *page, widest)?, None)
                    }
                    Item::Find { text } => {
                        let target = self.library.target()?;
                        (self.results.find(target, text)?, None)
                    }
                    Item::Used => (runs::used(self.library.target()?)?, None),
                    Item::Queue { stop } => {
                        let Some(shown) = runs::queue(self.library.target()?, *stop)? else {
                            return Ok(Reply::NoRun);
                        };
                        shown
                    }
                    Item::Rules => (runs::rules(self.library.target()?)?, None),
                    Item::Repeat => {
                        let Some(shown) = runs::repeat(self.library.target()?)? else {
                            return Ok(Reply::NoRun);
                        };
                        shown
                    }
                    Item::Refresh(seen) => {
                        let (card, runs) = runs::follow(self.library.target()?)?;
                        let binding = runs.join(" ");
                        *seen = runs;
                        (card, Some(binding))
                    }
                    Item::Work(work) => {
                        let Some(shown) =
                            work.present(self.library.target()?, &mut self.results)?
                        else {
                            return Ok(Reply::NoRun);
                        };
                        shown
                    }
                    Item::Talk(control) => {
                        let Some(shown) = control.present(self.library.target()?)? else {
                            return Ok(Reply::NoRun);
                        };
                        shown
                    }
                    Item::Ask(control) => {
                        let Some(shown) =
                            control.present(self.library.target()?, &mut self.results)?
                        else {
                            return Ok(Reply::NoRun);
                        };
                        shown
                    }
                };
                remaining(self.deadline().min(p.until))?;
                live()?;
                let expires_at_ms = p.until.min(self.deadline());
                p.until = expires_at_ms;
                self.displayed_until = Some(expires_at_ms);
                let seal = if let Some(binding) = binding {
                    let seal = nonce()?;
                    p.review = Some(Review {
                        seal: seal.clone(),
                        binding,
                    });
                    self.pending = Some(p);
                    Some(seal)
                } else {
                    None
                };
                Ok(Reply::View {
                    card,
                    seal,
                    expires_at_ms,
                })
            }
            Host::Confirm { seal } => {
                let p = pending.take().ok_or(Reason::Stale)?;
                let reviewed = p.review.filter(|r| r.seal == seal).ok_or(Reason::Stale)?;
                let until = self.deadline().min(p.until);
                let guard = || {
                    remaining(until)?;
                    live()
                };
                guard()?;
                match p.item {
                    Item::Text(action) => {
                        self.library
                            .apply(&action, &reviewed.binding, self.surface, guard)
                    }
                    Item::Stop(target) => {
                        self.library.target()?;
                        guard()?;
                        target.request()
                    }
                    Item::Run(control) => control.confirm(self.library.target()?, guard),
                    Item::Repeat => {
                        runs::repeat_now(self.library.target()?, &reviewed.binding, guard)
                    }
                    Item::Refresh(seen) => runs::follow_now(self.library.target()?, seen, guard),
                    Item::Work(work) => {
                        work.confirm(self.library.target()?, &reviewed.binding, guard)
                    }
                    Item::Talk(control) => {
                        control.confirm(self.library.target()?, &reviewed.binding, guard)
                    }
                    Item::Ask(control) => {
                        control.confirm(self.library.target()?, &reviewed.binding, guard)
                    }
                    // A list asks for nothing, so there is nothing to confirm.
                    Item::Results { .. } | Item::Rules | Item::Find { .. } | Item::Used => {
                        Err(Reason::Stale)
                    }
                    Item::Queue { .. } => {
                        self.library.target()?;
                        guard()?;
                        if crate::workbench::stop_queue().available()? {
                            Ok(Reply::StopRequested)
                        } else {
                            Ok(Reply::NoRun)
                        }
                    }
                }
            }
        }
    }
}

fn fail(reason: Reason) -> Reply {
    match reason {
        Reason::Unavailable
        | Reason::Expired
        | Reason::Stale
        | Reason::Unknown
        | Reason::OutputLost
        | Reason::Revoked
        | Reason::Invalid => Reply::Closed { reason },
        _ => Reply::Rejected { reason },
    }
}

pub fn serve() -> std::io::Result<()> {
    transport::run()
}
