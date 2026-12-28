//! Manual project cleanup. Opening this view never authorizes a removal.
use super::*;
use protocol::{CleanupPlan, CleanupScope as Scope};

pub(super) struct Cleanup {
    plan: Box<CleanupPlan>,
    confirmation: Entity<Editor>,
    title: FocusHandle,
    focus_pending: bool,
    valid_until: Option<std::time::Instant>,
}

impl Cleanup {
    fn current(&self) -> bool {
        self.valid_until
            .is_some_and(|end| std::time::Instant::now() < end)
    }
}

impl Review {
    pub(in crate::local) fn show_cleanup(
        &mut self,
        plan: Box<CleanupPlan>,
        cx: &mut Context<Desktop>,
    ) {
        let confirmation = editor(cx, "Enter the exact confirmation text", 1, 48, "");
        let label = format!("Enter {} to enable removal", plan.phrase());
        confirmation.update(cx, |e, cx| {
            e.accessible_name = Some(label);
            cx.notify();
        });
        // Let the worker check wall time and content in its transaction. A UI
        // timeout can only disable a button, never extend that authorization.
        let ttl = std::time::Duration::from_secs(protocol::CLEANUP_SECONDS);
        self.screen = Screen::Cleanup(Box::new(Cleanup {
            plan,
            confirmation,
            title: cx.focus_handle().tab_stop(true),
            focus_pending: true,
            valid_until: Some(std::time::Instant::now() + ttl),
        }));
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(ttl).await;
            let _ = view.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }
    pub(in crate::local) fn invalidate_cleanup(&mut self) {
        if let Screen::Cleanup(c) = &mut self.screen {
            c.valid_until = None;
            c.focus_pending = true;
        }
    }
    pub(in crate::local) fn focus_cleanup(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) {
        if let Screen::Cleanup(c) = &mut self.screen
            && std::mem::take(&mut c.focus_pending)
        {
            c.title.focus(window, cx);
        }
    }
    pub(super) fn cleanup_request(&self, cx: &App) -> Option<Command> {
        let Screen::Cleanup(c) = &self.screen else {
            return None;
        };
        let text = c.confirmation.read(cx).value().to_owned();
        (c.current() && c.plan.count() > 0 && c.plan.phrase() == text).then(|| {
            Command::ApplyCleanup {
                ticket: c.plan.ticket.clone(),
                confirmation: text,
            }
        })
    }
}

fn describe(scope: Scope) -> (&'static str, &'static str) {
    match scope {
        Scope::Ratings => (
            "Ratings only",
            "Clear all Useful and Missed ratings in this project. Keep the answers, timing records, notes, decisions and integer checks.",
        ),
        Scope::Older30 => (
            "Older than 30 days",
            "Remove eligible chats with no new turn in the last 30 days.",
        ),
        Scope::Older90 => (
            "Older than 90 days",
            "Remove eligible chats with no new turn in the last 90 days.",
        ),
        Scope::Older365 => (
            "Older than 1 year",
            "Remove eligible chats with no new turn in the last 365 days.",
        ),
        Scope::Source { .. } => (
            "Linked history",
            "Delete entire chats linked to this file version in the current project, including branches, comparison copies, other messages and saved decisions. The original file stays on disk.",
        ),
        Scope::AllHistory => (
            "All history",
            "Delete every saved chat, branch, import, private follow-up, comparison, rating, review and decision in this project. Keep the project and its settings.",
        ),
    }
}

impl Desktop {
    pub(super) fn cleanup_body(
        &self,
        c: &Cleanup,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let p = &c.plan;
        let scope = p.ticket.scope;
        let only_ratings = scope == Scope::Ratings;
        let (name, why) = describe(scope);
        let count = |n: i64, singular: &str, plural: &str| {
            format!("{n} {}", if n == 1 { singular } else { plural })
        };
        let chats = count(p.chats, "chat", "chats");
        let ratings = count(p.ratings, "rating", "ratings");
        let total = if only_ratings {
            format!("{ratings} in {chats}")
        } else {
            [
                chats,
                count(p.turns, "turn", "turns"),
                ratings,
                count(p.decisions, "decision", "decisions"),
                count(p.reviews, "synthesis", "syntheses"),
            ]
            .join("   ·   ")
        };
        let mut options = row().flex_wrap();
        let choices = if matches!(scope, Scope::Source { .. }) {
            vec![scope]
        } else {
            vec![
                Scope::Ratings,
                Scope::Older30,
                Scope::Older90,
                Scope::Older365,
                Scope::AllHistory,
            ]
        };
        for (index, choice) in choices.into_iter().enumerate() {
            let label = describe(choice).0;
            options = options.child(
                self.review_button(
                    cx,
                    format!("cleanup-scope-{index}"),
                    label,
                    choice == scope,
                    Chat(LocalAction::Review(ReviewAction::PreviewCleanup(choice))),
                )
                .aria_label(format!(
                    "Preview {label}{}",
                    if choice == scope { ", selected" } else { "" }
                )),
            );
        }
        let project = self.local.project_name();
        if !c.current() {
            let message = format!("Review {name} again. The previous preview is no longer valid.");
            return body
                .child(
                    heading("Refresh the preview", 24.)
                        .id("cleanup-heading")
                        .role(Role::Group)
                        .track_focus(&c.title)
                        .aria_label(message.clone())
                        .focus_visible(|v| v.bg(rgb(ACCENT_SOFT))),
                )
                .child(label(message, 14., Tone::Warm))
                .child(options);
        }
        body=body.child(heading("Review local history",24.).id("cleanup-heading").role(Role::Group)
                .track_focus(&c.title).aria_label(format!("History cleanup preview for {project}. {name}. {why} {total}. No change yet."))
                .focus_visible(|v|v.bg(rgb(ACCENT_SOFT))))
            .child(label(format!("Project   /   {project}    ·    Preview only. Select a scope to see what would change."),14.,MUTED))
            .child(options);
        let mut preview = card()
            .p_4()
            .gap_2()
            .child(heading(total, 18.))
            .child(label(why, 14., INK));
        if let Some(id) = &p.source_hash {
            preview=preview.child(label(format!("File SHA-256   {id}"),13.,MUTED))
                .child(label("Includes other selections from this exact file version. Manually pasted text, older unlinked copies and other file versions may remain.",13.,Tone::Warm));
        } else if !matches!(scope, Scope::AllHistory | Scope::Ratings) {
            preview=preview.child(label("Keep imports, file selections, linked chats, interrupted attempts and conversations with ratings, decisions, working notes or reviews.",14.,MUTED));
        }
        if !p.examples.is_empty() {
            preview = preview.child(separator()).child(label(
                format!(
                    "Affected chats   ·   showing {} of {}",
                    p.examples.len(),
                    p.chats
                ),
                13.,
                MUTED,
            ));
            for title in &p.examples {
                preview = preview.child(label(title, 14., INK).truncate());
            }
        }
        body=body.child(preview)
            .child(label("Backups, exported files and provider copies remain. Usage counters and replay protection stay in place. Disk erasure cannot be guaranteed.",14.,MUTED));
        if p.count() == 0 {
            return body.child(tag("Nothing to remove in this scope", GOOD));
        }
        let text = p.phrase();
        let mut bar = row()
            .flex_wrap()
            .child(label(
                "This change cannot be undone. The preview expires in 5 minutes.",
                13.,
                Tone::Warm,
            ))
            .child(spacer());
        if self.local.review.cleanup_request(cx).is_some() && !self.local.busy() {
            let name = if only_ratings {
                "Clear ratings"
            } else {
                "Delete selected history"
            };
            bar = bar.child(
                self.review_button(
                    cx,
                    "apply-cleanup",
                    name,
                    false,
                    Chat(LocalAction::Review(ReviewAction::ApplyCleanup)),
                )
                .bg(rgb(Tone::BadSoft))
                .text_color(rgb(Tone::Bad))
                .aria_label(format!("{name} in {project}. Confirm {text}")),
            );
        }
        body.child(heading(format!("Type {text} to enable removal"), 16.))
            .child(views::field(&c.confirmation, window, cx))
            .child(bar)
    }
}
