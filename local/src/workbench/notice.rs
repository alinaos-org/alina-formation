//! One notice on this computer's desktop when queued work is done. The owner
//! turns it on. It holds counts and no goal, project or model, because a
//! locked screen and a paired phone can show it.
use super::background;
use crate::{Result, bench::RunState};

/// What one stretch of work came to.
#[derive(Default)]
pub(super) struct Tally {
    ready: usize,
    waiting: usize,
    /// Ended with nothing to keep, or never started.
    nothing: usize,
}

impl Tally {
    pub fn add(&mut self, state: Option<RunState>) {
        match state {
            Some(RunState::Verified) => self.ready += 1,
            Some(RunState::Waiting | RunState::Working) => self.waiting += 1,
            _ => self.nothing += 1,
        }
    }

    fn say(&self) -> Option<String> {
        let many = |n: usize, one: &str, more: &str| match n {
            0 => None,
            1 => Some(format!("1 {one}.")),
            n => Some(format!("{n} {more}.")),
        };
        let lines: Vec<String> = [
            many(self.ready, "result is ready", "results are ready"),
            many(self.waiting, "run needs you", "runs need you"),
            many(
                self.nothing,
                "run ended without a result",
                "runs ended without a result",
            ),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!lines.is_empty()).then(|| lines.join(" "))
    }

    /// Nobody waits for this, so a desktop that shows no notices is no fault.
    pub fn tell(&self) {
        if let Some(text) = self.say() {
            let _ = show("Formation is done for now", &text);
        }
    }
}

/// Formation could not go on for an hour. Nothing else would say so.
pub(super) fn trouble() {
    let _ = show(
        "Formation needs you",
        "It could not go on by itself. Read its health to learn why.",
    );
}

/// Said once for each version, and only to an owner who asked for both.
pub(super) fn newer(version: &str) {
    let _ = show(
        "A new version of Formation",
        &format!("{version} is out. Nothing was installed."),
    );
}

/// Show one notice, so that whoever turns this on sees that it works.
pub(super) fn sample() -> Result<()> {
    show(
        "Formation will tell you here",
        "You get one notice when queued work is done.",
    )
    .map_err(|_| "This desktop showed no notice, so this stays off.".into())
}

fn show(title: &str, text: &str) -> Result<()> {
    background::desktop(&[
        "--user",
        "--timeout=5",
        // The last value below starts with a dash and is not an option.
        "--",
        "call",
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "Notify",
        "susssasa{sv}i",
        "Formation",
        "0",
        "",
        title,
        text,
        "0",
        "0",
        "-1",
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notice_counts_and_names_nothing() {
        let mut tally = Tally::default();
        assert_eq!(tally.say(), None);
        for state in [
            Some(RunState::Verified),
            Some(RunState::Waiting),
            Some(RunState::Verified),
            Some(RunState::Unverified),
            None,
        ] {
            tally.add(state);
        }
        assert_eq!(
            tally.say().unwrap(),
            "2 results are ready. 1 run needs you. 2 runs ended without a result."
        );
    }
}
