//! Review the exact handoff per reply before opening a shared decision.
use super::*;

const LETTERS: [&str; 4] = ["A", "B", "C", "D"];

impl Desktop {
    pub(super) fn dev_recent(&self, cx: &Context<Self>) -> Div {
        let desk = &self.local.dev;
        let selections = &desk.replies;
        let replies = desk.entries(false);
        let pages = replies.len().div_ceil(PER_PAGE);
        let mut panel=col().gap_3()
            .child(row().flex_wrap().child(heading("Compare saved replies",23.)).when_some(selections.scope.as_ref(),|r,(id,_)|r.child(tag(format!("Task {id}"),BLUE)).child(self.dev_btn(cx,"all-items","All project replies",A::Recent))))
            .child(hint("Pick two to four completed replies in the order you want to read them. No tools run."))
            .child(row().flex_wrap().child(tag("Offline",MUTED))
                .child(small("Latest 30 replies    ·    Ctrl 1–9 to select on this page"))
                .child(spacer())
                .when(pages>1, |r|r.child(self.dev_btn(cx,"prev-page","‹",A::FlipReplies(false))
                    .aria_label("Previous replies").aria_keyshortcuts("Control+ArrowLeft"))
                    .child(small(format!("{} / {pages}",selections.page+1)))
                    .child(self.dev_btn(cx,"next-page","›",A::FlipReplies(true))
                    .aria_label("Next replies").aria_keyshortcuts("Control+ArrowRight"))));
        if !selections.turns.is_empty() {
            let mut strip = row().flex_wrap();
            for (n, entry) in selections
                .turns
                .iter()
                .filter_map(|t| replies.iter().find(|a| a.turn == *t))
                .enumerate()
            {
                strip = strip.child(
                    self.button(
                        cx,
                        format!("remove-saved-{}", entry.turn),
                        format!("{}   {}   ×", LETTERS[n], entry.model),
                        true,
                        action(A::SelectReply(entry.turn)),
                    )
                    .aria_label(format!(
                        "Remove column {}. {}. {}",
                        LETTERS[n], entry.title, entry.model
                    )),
                );
            }
            panel = panel.child(strip);
        }
        panel.child(rule()).child(self.dev_runs(cx, false))
    }

    pub(super) fn dev_recent_footer(&self, cx: &Context<Self>) -> Div {
        let count = self.local.dev.replies.turns.len();
        row()
            .flex_wrap()
            .child(self.dev_btn(cx, "recent-back", "Back to brief", A::Brief))
            .child(spacer())
            .child(hint(format!("{count} of 4 selected")))
            .when(count >= 2, |r| {
                r.child(
                    self.primary(
                        cx,
                        "preview-replies",
                        "Review inputs   Ctrl Enter",
                        action(A::PreviewReplies),
                    )
                    .aria_keyshortcuts("Control+Enter"),
                )
            })
    }

    pub(super) fn dev_review_replies(&self, cx: &Context<Self>) -> Div {
        let d = &self.local.dev.replies;
        let Some(review) = &d.preview else {
            return col();
        };
        let mut panel=col().gap_3()
            .child(row().flex_wrap().child(heading("Review inputs",23.))
                .child(spacer())
                .child(self.dev_btn(cx,"review-exact",if d.expanded{"Hide exact inputs   Ctrl I"}else{"Show exact inputs   Ctrl I"},A::ShowInputs)
                    .aria_keyshortcuts("Control+I")))
            .child(hint(if review.comparison.is_some(){"Select passages from the original answers. Your comparison stays unchanged. No tools run."}else{"A saved comparison keeps a copy of each input and answer in this project. It uses no allowance."}))
            .child(row().flex_wrap().child(if review.different {
                tag("Inputs differ",WARM)
            }else{tag("Identical inputs",GOOD)})
            .when(review.repeated,|r|r.child(tag("Repeated tool or model",WARM)))
            .child(small("Confirm the roles, instructions and evidence.")));
        for (i, entry) in review.items.iter().enumerate() {
            let manual = entry.source.origin == Origin::Manual;
            let mut block = card()
                .gap_2()
                .p_4()
                .child(
                    row()
                        .flex_wrap()
                        .child(tag(LETTERS[i], MUTED))
                        .child(heading(&entry.source.model.name, 15.))
                        .child(hint(&entry.role))
                        .child(spacer())
                        .child(if manual {
                            label("Unverified reply", 12., WARM)
                        } else {
                            small("Saved client reply")
                        }),
                )
                .child(label(&entry.objective, 15., INK));
            if d.expanded {
                block = block.child(rule()).child(label(&entry.prompt, 13., BLUE));
            }
            panel = panel.child(block.child(rule()).child(hint(&entry.excerpt)).child(small(
                format!(
                    "Turn {}    ·    Input {}    ·    Reply {}",
                    entry.source.turn,
                    entry.packet_hash.chars().take(10).collect::<String>(),
                    entry.reply_hash.chars().take(10).collect::<String>()
                ),
            )));
        }
        panel
    }

    pub(super) fn dev_compare_footer(&self, cx: &Context<Self>) -> Div {
        let d = &self.local.dev.replies;
        let Some(review) = &d.preview else {
            return row();
        };
        row()
            .flex_wrap()
            .child(self.dev_btn(
                cx,
                "change-inputs",
                if review.comparison.is_some() {
                    "Back to answers"
                } else {
                    "Change selection"
                },
                A::BackToAnswers,
            ))
            .child(spacer())
            .when(review.different, |r| {
                r.child(
                    self.button(
                        cx,
                        "accept-inputs",
                        if d.accepted {
                            "✓ Different inputs confirmed"
                        } else {
                            "Compare different inputs   Ctrl E"
                        },
                        d.accepted,
                        action(A::AcceptInputs),
                    )
                    .aria_keyshortcuts("Control+E"),
                )
            })
            .when(
                d.accepted == review.different && review.comparison.is_some(),
                |r| {
                    r.child(
                        self.primary(
                            cx,
                            "current-passages",
                            "Use passages   Ctrl J",
                            action(A::Passages(G::Open)),
                        )
                        .aria_keyshortcuts("Control+J"),
                    )
                },
            )
            .when(
                d.accepted == review.different && review.comparison.is_none(),
                |r| {
                    r.child(
                        self.dev_btn(
                            cx,
                            "group-passages",
                            "Use passages   Ctrl J",
                            A::Passages(G::Open),
                        )
                        .aria_keyshortcuts("Control+J"),
                    )
                    .child(
                        self.primary(
                            cx,
                            "save-replies",
                            "Save comparison   Ctrl S",
                            action(A::SaveReplies),
                        )
                        .aria_keyshortcuts("Control+S"),
                    )
                },
            )
    }
}

impl SavedReplies {
    pub(super) fn spoken(&self) -> Option<String> {
        let review = self.preview.as_ref()?;
        let mut text = String::from(if review.comparison.is_some() {
            "Review inputs. Original answers only. No tools run. "
        } else {
            "Review inputs. Saved copies only. No tools run. "
        });
        if review.different {
            text.push_str(if self.accepted {
                "Different inputs confirmed. "
            } else {
                "Inputs differ. Control E to confirm. "
            });
        }
        if review.repeated {
            text.push_str("Repeated tool or model. ");
        }
        text.push_str("Control I toggles exact inputs. Control J to choose passages. ");
        if review.comparison.is_none() {
            text.push_str("Control S to save comparison. ");
        }
        for (i, item) in review.items.iter().enumerate() {
            text.push_str(&format!(
                "Column {}. {}. {}. {}. {}. {}. ",
                LETTERS[i],
                item.source.model.name,
                item.role,
                if item.source.origin == Origin::Manual {
                    "Unverified pasted reply"
                } else {
                    "Saved client reply"
                },
                if self.expanded {
                    &item.prompt
                } else {
                    &item.objective
                },
                item.excerpt
            ));
        }
        Some(text)
    }
}
