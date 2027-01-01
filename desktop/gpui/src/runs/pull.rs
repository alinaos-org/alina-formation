//! A finished result as a pull request: what it would send, how it stands and
//! what people said there.
use super::{
    view::{WARN, button, hint, primary, quiet, spoken},
    *,
};

#[derive(Default)]
pub(super) struct Pulls {
    /// What would be sent, once the owner asked to see it.
    offer: Option<Box<wb::PullOffer>>,
    /// How the open run's pull request stands, as last read.
    status: Option<Box<wb::PullStatus>>,
}

impl Pulls {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
    pub(super) fn asking(&self) -> bool {
        self.offer.is_some()
    }
    /// Keep what was read only while it is about the open run.
    pub(super) fn offered(&mut self, open: Option<&str>, offer: Box<wb::PullOffer>) -> bool {
        let fits = open == Some(offer.run.as_str());
        if fits {
            self.offer = Some(offer);
        }
        fits
    }
    pub(super) fn read(&mut self, open: Option<&wb::Pull>, status: Box<wb::PullStatus>) -> bool {
        let fits = open == Some(&status.pull);
        if fits {
            self.status = Some(status);
        }
        fits
    }
}

impl Panel {
    /// Show what would be sent, close that again, or read how it stands.
    pub(super) fn pull(&mut self, run: String) {
        self.delivering = false;
        self.removing = false;
        if self.pulls.asking() {
            self.pulls.clear();
            self.status = "Nothing was sent.".into();
            return;
        }
        self.status = "Asking GitHub…".into();
        let there = self.run.as_ref().is_some_and(|r| r.pull.is_some());
        self.ask(
            if there {
                wb::Action::PullStatus { run }
            } else {
                wb::Action::PullRequest {
                    run,
                    base: String::new(),
                    draft: false,
                    seal: String::new(),
                    confirmed: false,
                }
            },
            false,
        );
    }

    /// Send exactly what was read, or answer what was said there.
    pub(super) fn confirm_pull(
        &mut self,
        run: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(offer) = self.pulls.offer.take() {
            self.status = "Sending it to GitHub…".into();
            self.ask(
                wb::Action::PullRequest {
                    run,
                    base: offer.base,
                    draft: offer.draft,
                    seal: offer.seal,
                    confirmed: true,
                },
                false,
            );
        } else if let Some(note) = self.pulls.status.as_ref().and_then(|s| s.note.clone()) {
            if !self.revising {
                self.act(Tap::Revise, window, cx);
            }
            if self.revising {
                self.note.update(cx, |e, cx| e.set(&note, cx));
                self.status =
                    "Read and change the request. Nothing starts until you start it.".into();
            }
        }
    }

    pub(super) fn pull_card(&self, run: &wb::RunView, cx: &Context<Self>) -> Div {
        if let Some(offer) = &self.pulls.offer {
            return self.pull_offer(offer, cx);
        }
        let Some(pull) = &run.pull else {
            return row().child(
                button(
                    cx,
                    "pull",
                    "Open a pull request…   Ctrl H",
                    Tap::Pull,
                    false,
                )
                .aria_keyshortcuts("Control+H"),
            );
        };
        let mut body = card()
            .p_4()
            .gap_3()
            .child(heading(&format!("Pull request {}", pull.number), 17.));
        let status = self.pulls.status.as_ref().filter(|s| s.pull == *pull);
        let said = match status {
            None => format!("{} on GitHub holds this result.", pull.repository),
            Some(s) => stands(s),
        };
        body = body.child(spoken(
            div().child(label(&said, 14., INK)),
            "runs-pull",
            said.clone(),
        ));
        for (i, check) in status.iter().flat_map(|s| &s.checks).enumerate() {
            let (word, tone) = match check.result {
                wb::PullResult::Passed => ("passed", GOOD),
                wb::PullResult::Failed => ("failed", Tone::Bad),
                wb::PullResult::Running => ("running", MUTED),
            };
            let line = format!("{}: {word}", check.name);
            body = body.child(spoken(
                div().child(label(&line, 13., tone)),
                ("runs-pull-check", i),
                line.clone(),
            ));
        }
        for (i, r) in status.iter().flat_map(|s| &s.remarks).enumerate() {
            let place = if r.place.is_empty() {
                String::new()
            } else {
                format!(" on {}", r.place)
            };
            let outside = if r.inside { "" } else { ", from outside" };
            let who = format!("{} {}{place}{outside}", r.by, r.verdict);
            body = body.child(spoken(
                col()
                    .gap_1()
                    .child(label(&who, 13., MUTED))
                    .child(label(&r.text, 14., INK)),
                ("runs-pull-remark", i),
                format!("{who}. {}", r.text),
            ));
        }
        let answers = status.is_some_and(|s| {
            matches!(s.state, wb::PullState::Open | wb::PullState::Draft) && s.note.is_some()
        });
        body.child(
            row()
                .flex_wrap()
                .child(
                    button(cx, "pull", "See how it stands   Ctrl H", Tap::Pull, false)
                        .aria_keyshortcuts("Control+H"),
                )
                .when(answers, |r| {
                    r.child(
                        button(
                            cx,
                            "answer-pull",
                            "Answer with a change…   Ctrl Shift H",
                            Tap::ConfirmPull,
                            false,
                        )
                        .aria_keyshortcuts("Control+Shift+H"),
                    )
                })
                .child(quiet(cx, "copy-pull", "Copy the link", Tap::CopyPull)),
        )
    }

    fn pull_offer(&self, offer: &wb::PullOffer, cx: &Context<Self>) -> Div {
        let who = if offer.public {
            "The repository is public, so anyone can read the change."
        } else {
            "People with access to the repository can read the change."
        };
        let what = match offer.updates {
            Some(n) => format!("Move pull request {n} on to this result"),
            None => format!("Open a pull request into {}", offer.base),
        };
        let said = format!(
            "{what}? It sends branch {} with {} to {} on GitHub, with the account that gh is signed in to. {who} Your project's own Git hooks do not run. Nothing is merged. Esc cancels.",
            offer.branch,
            match offer.commits {
                1 => "1 commit".to_owned(),
                n => format!("{n} commits"),
            },
            offer.repository
        );
        let mut body = card().p_4().gap_3().child(spoken(
            div().child(label(&said, 14., WARN)),
            "runs-pull-warning",
            said.clone(),
        ));
        if offer.updates.is_none() {
            body = body.child(hint("Its title and text:")).child(spoken(
                col()
                    .gap_2()
                    .child(heading(&offer.title, 15.))
                    .child(label(&offer.body, 13., INK)),
                "runs-pull-text",
                format!("{}. {}", offer.title, offer.body),
            ));
        }
        body.child(
            row().child(
                primary(
                    cx,
                    "confirm-pull",
                    "Send it to GitHub   Ctrl Shift H",
                    Tap::ConfirmPull,
                )
                .aria_keyshortcuts("Control+Shift+H"),
            ),
        )
    }
}

fn stands(s: &wb::PullStatus) -> String {
    let mut said = match s.state {
        wb::PullState::Draft => "It is open as a draft.",
        wb::PullState::Open => "It is open.",
        wb::PullState::Merged => "It is merged.",
        wb::PullState::Closed => "It was closed without a merge.",
    }
    .to_owned();
    if s.conflicts {
        said.push_str(" It conflicts with its base.");
    }
    if s.moved {
        said.push_str(" It holds commits that Formation did not put there.");
    }
    if s.checks.is_empty() {
        said.push_str(" No check has reported yet.");
    }
    if s.remarks.is_empty() {
        said.push_str(" Nobody has said anything yet.");
    }
    said
}
