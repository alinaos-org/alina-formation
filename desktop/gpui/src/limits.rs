//! Only the explicit account check leaves the device.
use super::*;
use crate::protocol::{Caps, Usage};

pub(super) struct Limits {
    revision: i64,
    comparison: Entity<Editor>,
    project: Entity<Editor>,
    profile: Entity<Editor>,
    lanes: [Entity<Editor>; 2],
    project_usage: Usage,
    profile_usage: Usage,
}

impl Review {
    pub(in crate::local) fn load_limits(
        &mut self,
        revision: i64,
        caps: Caps,
        profile: Usage,
        project: Usage,
        cx: &mut Context<Desktop>,
    ) {
        let mut amount = |s: &str| editor(cx, "USD", 1, 32, s);
        let lanes = if let Screen::Limits(d) = &self.screen {
            d.lanes.clone()
        } else {
            [amount("0.00"), amount("0.00")]
        };
        self.screen = Screen::Limits(Box::new(Limits {
            revision,
            comparison: amount(&caps.comparison),
            project: amount(&caps.project),
            profile: amount(&caps.profile),
            lanes,
            project_usage: project,
            profile_usage: profile,
        }));
    }
}

impl Limits {
    pub(super) fn save(&self, project: i64, cx: &App) -> Command {
        let value = |field: &Entity<Editor>| field.read(cx).value().to_owned();
        Command::SetLimits {
            project,
            revision: self.revision,
            caps: Caps {
                comparison: value(&self.comparison),
                project: value(&self.project),
                profile: value(&self.profile),
            },
        }
    }
    pub(super) fn preview(&self, project: i64, cx: &App) -> Command {
        Command::PreviewCost {
            project,
            revision: self.revision,
            lanes: self.lanes.each_ref().map(|f| f.read(cx).value().to_owned()),
        }
    }
}

impl Desktop {
    pub(super) fn limits_body(
        &self,
        d: &Limits,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let action = |a| Chat(LocalAction::Review(a));
        let usage = |u: &Usage| {
            format!(
                "Spent ${}   ·   Held ${}   ·   Left ${}",
                u.spent, u.held, u.remaining
            )
        };
        let amount = |e: &Entity<Editor>| div().w(px(176.)).child(views::field(e, window, cx));
        body=body.child(heading(self.local.project_name(),23.))
            .child(label("USD   /   Daily limits reset at 00:00 UTC. Local models use $0. Saving limits does not enable paid requests.",14.,MUTED));
        for (title, detail, field) in [
            (
                "One comparison",
                "Both answers combined in this project".into(),
                &d.comparison,
            ),
            ("Project per day", usage(&d.project_usage), &d.project),
            ("All projects per day", usage(&d.profile_usage), &d.profile),
        ] {
            body = body.child(
                row()
                    .flex_wrap()
                    .child(
                        col()
                            .gap_1()
                            .child(heading(title, 15.))
                            .child(label(detail, 13., MUTED)),
                    )
                    .child(spacer())
                    .child(amount(field)),
            )
        }
        body.child(separator())
            .child(heading("Test a comparison",17.))
            .child(label("Enter each answer’s maximum cost. This checks saved limits without making a request or saving a charge.",14.,MUTED))
            .child(row().flex_wrap().child(label("A",14.,MINT)).child(amount(&d.lanes[0]))
                .child(label("B",14.,MINT)).child(amount(&d.lanes[1]))
                .child(self.button(cx,"test-cost","Test saved limits",false,action(ReviewAction::PreviewCost))))
            .child(separator())
            .child(row().flex_wrap().child(heading("Codex   /   ChatGPT",17.)).child(spacer())
                .child(self.button(cx,"check-codex","Check Codex online",false,action(ReviewAction::CheckCodex))))
            .child(label("Sign in with scripts/codex_profile.sh login. The check reads account and quota only. Automatic sending is off because credits may apply. Separate client usage is outside these limits.",14.,MUTED))
            .child(separator())
            .child(row().flex_wrap().child(heading("Claude Code",17.)).child(spacer())
                .child(self.button(cx,"check-claude","Check Claude Code login",false,action(ReviewAction::CheckClaude))))
            .child(label("Use scripts/claude_profile.sh login in a separate terminal after setup. The offline check confirms the login type. Review plan and extra usage in Claude Code before asking.",14.,MUTED))
    }
}
