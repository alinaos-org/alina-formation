//! Inspect each quoted passage independently of the prepared message.
use super::super::passages::LABELS;
use super::*;

impl PassageSelection {
    pub(super) fn spoken(&self, cx: &App) -> String {
        let item = &self.preview.items[self.current];
        let section = &self.entries[self.current];
        let mut summary = format!(
            "Select reply passages. {} replies. {} bytes. ",
            self.entries.len(),
            self.bytes(cx)
        );
        if self.preview.different {
            summary.push_str("Inputs differ. ");
        }
        if self.preview.repeated {
            summary.push_str("Repeated tool or model. ");
        }
        if item.source.origin == Origin::Manual {
            summary.push_str("Unverified manual reply. ");
        }
        summary.push_str(&format!("Reply {} from {}. Section {} of {}. {}. Control 1 through {} to focus a passage. Control Page Down or Page Up to replace with another section. Control R to reset. Control Enter to attach locally. Escape to go back.",LABELS[self.current],item.source.model.name,section.page+1,section.ranges.len(),section.editor.read(cx).value(),self.entries.len()));
        summary
    }
}

impl Desktop {
    pub(super) fn dev_attached(&self, cx: &Context<Self>, g: &Attached) -> Div {
        let choices = &g.choice.quotes;
        let mut view = col().gap_2().child(
            row()
                .flex_wrap()
                .child(heading(format!("{} reply passages", choices.len()), 15.))
                .child(spacer())
                .child(
                    self.dev_btn(
                        cx,
                        "edit-group",
                        "Edit passages   Ctrl J",
                        A::Passages(G::Edit),
                    )
                    .aria_keyshortcuts("Control+J"),
                )
                .child(
                    self.dev_btn(
                        cx,
                        "remove-group",
                        "Remove passages",
                        A::Passages(G::Remove),
                    )
                    .aria_keyshortcuts("Control+Shift+J"),
                ),
        );
        for (i, (item, p)) in g.preview.items.iter().zip(choices).enumerate() {
            view = view.child(
                row()
                    .child(tag(LABELS[i], MUTED))
                    .child(
                        label(
                            &item.source.model.name,
                            13.,
                            if item.source.origin == Origin::Manual {
                                WARM
                            } else {
                                BLUE
                            },
                        )
                        .truncate(),
                    )
                    .child(hint(&p.quote).flex_1().min_w_0().truncate()),
            );
        }
        view.child(small("Only selected passages and evidence labels enter the message. Tool names here stay local unless quoted."))
    }

    pub(super) fn dev_passages(&self, window: &Window, cx: &Context<Self>) -> Div {
        let d = &self.local.dev;
        let Some(s) = &d.selection else {
            return col();
        };
        let mut choices = row().flex_wrap();
        let mut invalid = Vec::new();
        for (i, item) in s.preview.items.iter().enumerate() {
            let key = LABELS[i];
            let state = match s.quote(i, cx) {
                Ok(q) if q == item.answer => "Whole reply",
                Ok(_) => "Excerpt",
                Err(_) => {
                    invalid.push(key);
                    "Check text"
                }
            };
            let manual = item.source.origin == Origin::Manual;
            choices = choices.child(
                self.button(
                    cx,
                    format!("source-passage-{i}"),
                    "",
                    i == s.current,
                    action(A::Passages(G::Focus(i))),
                )
                .aria_keyshortcuts(format!("Control+{}", i + 1))
                .aria_label(format!(
                    "Reply {key}. {}. {state}. {}",
                    item.source.model.name,
                    if manual {
                        "Unverified"
                    } else {
                        "Saved client reply"
                    }
                ))
                .border_1()
                .border_color(rgb(EDGE))
                .py_3()
                .child(tag(key, MUTED))
                .child(
                    col()
                        .gap_1()
                        .min_w_0()
                        .child(
                            label(
                                &item.source.model.name,
                                14.,
                                if manual { WARM } else { INK },
                            )
                            .truncate(),
                        )
                        .child(small(format!("Ctrl {}   ·   {state}", i + 1))),
                ),
            );
        }
        let index = s.current;
        let item = &s.preview.items[index];
        let section = &s.entries[index];
        let pages = section.ranges.len();
        let active = &d.team.members[s.role];
        let mut body=col().gap_3()
            .child(row().flex_wrap().child(heading("Select reply passages",23.)).child(spacer()).child(tag("Local selection",MUTED)))
            .child(label("Keep one exact passage from each reply. The reviewer sees the letters and warnings. Original prompts and tool names stay here unless quoted.",14.,INK))
            .child(choices)
            .child(row().flex_wrap()
                .when(s.preview.different,|r|r.child(tag("Different inputs",WARM)))
                .when(s.preview.repeated,|r|r.child(tag("Repeated tool or model",WARM)))
                .when(s.preview.items.iter().any(|x|x.source.origin==Origin::Manual),|r|r.child(tag("Includes a pasted reply",WARM)))
                .child(spacer()).child(small(format!("{} bytes of excerpts",s.bytes(cx)))))
            .child(card().gap_3().p_4()
                .child(row().flex_wrap().child(tag(LABELS[index],MUTED))
                    .child(heading(&item.role,16.)).child(hint(&item.source.model.name))
                    .child(spacer()).child(if item.source.origin==Origin::Manual {label("Unverified",13.,WARM)} else {small("Saved client reply")}))
                .child(hint(&item.objective))
                .child(self.dev_input("Passage to include",&section.editor,window,cx))
                .child(row().flex_wrap()
                    .when(pages>1,|b|b.child(hint(format!("Section {} of {pages}",section.page+1)))
                        .when(section.page>0,|b|b.child(self.dev_btn(cx,"previous-section","Use previous",A::Passages(G::Page(false))).aria_keyshortcuts("Control+PageUp")))
                        .when(section.page+1<pages,|b|b.child(self.dev_btn(cx,"next-section","Use next",A::Passages(G::Page(true))).aria_keyshortcuts("Control+PageDown"))))
                    .child(spacer()).child(self.dev_btn(cx,"reset-section","Restore section   Ctrl R",A::Passages(G::Reset)).aria_keyshortcuts("Control+R")))
                .when(pages>1,|b|b.child(small("Ctrl Page Up or Page Down replaces the current passage. You can also paste any exact excerpt.")))
                .when_some(s.quote(index,cx).err(),|b,issue|b.child(label(issue,14.,WARM))))
            .child(row().flex_wrap().child(heading("Next role",15.)).child(tag(&active.role,BLUE)).child(hint(active.provider.label())))
            .child(hint("Attach to your brief, then check the objective, role and recipient. The final message including instructions must fit in 6,144 bytes."));
        if !invalid.is_empty() {
            body = body.child(label(
                format!(
                    "Check the text for {} before attaching.",
                    invalid.join(", ")
                ),
                14.,
                WARM,
            ));
        }
        if !s.editing
            && (d.records.selected.is_some()
                || d.file.is_some()
                || d.prior.is_some()
                || d.passages.is_some()
                || !d.also.is_empty())
        {
            body=body.child(label("Attaching replaces earlier evidence and clears extra recipients. Your written fields stay in place.",14.,WARM));
        }
        body
    }

    pub(super) fn dev_passages_footer(&self, cx: &Context<Self>) -> Div {
        let Some(s) = &self.local.dev.selection else {
            return row();
        };
        row()
            .flex_wrap()
            .child(
                self.dev_btn(
                    cx,
                    "cancel-passages",
                    if s.editing {
                        "Back to brief"
                    } else {
                        "Back to inputs"
                    },
                    A::Passages(G::Back),
                )
                .aria_keyshortcuts("Escape"),
            )
            .child(spacer())
            .child(
                self.primary(
                    cx,
                    "use-passages",
                    if s.editing {
                        "Update passages   Ctrl Enter"
                    } else {
                        "Attach to brief   Ctrl Enter"
                    },
                    action(A::Passages(G::Attach)),
                )
                .aria_keyshortcuts("Control+Enter"),
            )
    }
}
