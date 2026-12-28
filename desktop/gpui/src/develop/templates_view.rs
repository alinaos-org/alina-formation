//! Inspect the actual role text and destinations before replacing a team.
use super::*;

impl Gallery {
    pub(super) fn spoken(&self, unsaved: bool) -> String {
        let t = self.selected();
        let mut s = format!(
            "Team templates. {}. {} roles. {} {} Control 1 through {} to preview. Control Enter to load a copy. Escape to cancel.",
            t.team.name,
            t.team.members.len(),
            t.purpose,
            t.scope,
            self.templates.len()
        );
        if unsaved {
            s.push_str(if self.replace {
                " Replacement of the unsaved team confirmed."
            } else {
                " The current team is unsaved. Control E to allow replacement."
            });
        }
        for m in &t.team.members {
            s.push_str(&format!(
                " {}. {}. {} {}",
                m.role,
                m.provider.label(),
                m.instructions,
                m.deliverable
            ));
        }
        s
    }
}

impl Desktop {
    pub(super) fn dev_templates(&self, cx: &Context<Self>) -> Div {
        let d = &self.local.dev;
        let Some(view) = d.gallery.as_ref() else {
            return col();
        };
        let item = view.selected();
        let mut choices = row().flex_wrap();
        for (i, t) in view.templates.iter().enumerate() {
            let n = i + 1;
            let chosen = view.index == i;
            choices = choices.child(
                self.button(
                    cx,
                    format!("template-{i}"),
                    format!("{n}    {}", t.team.name),
                    chosen,
                    action(A::Template(K::Inspect(i))),
                )
                .aria_label(format!(
                    "Preview {}{}",
                    t.team.name,
                    if chosen { ". Selected" } else { "" }
                ))
                .aria_keyshortcuts(format!("Control+{n}"))
                .border_1()
                .border_color(rgb(if chosen { Tone::AccentEdge } else { EDGE })),
            );
        }
        let mut page = col().gap_4()
            .child(row().flex_wrap().child(heading("Team templates",24.)).child(spacer()).child(tag("Local preview",MUTED)))
            .child(hint(format!("Preview with Ctrl 1–{}. Loading a copy changes the roles in this window. It keeps the brief and attachments, clears extra recipients and starts no tools.",view.templates.len())))
            .child(choices)
            .child(row().flex_wrap().child(heading(item.team.name.clone(),19.)).child(spacer()).child(small(format!("{} roles",item.team.members.len()))))
            .child(label(item.purpose,15.,INK))
            .child(label(item.scope,14.,if item.team.members.iter().any(|m|m.provider.manual()){WARM}else{MUTED}));
        if d.unsaved_team(cx) {
            page = page.child(
                row()
                    .flex_wrap()
                    .child(label("This will replace your unsaved team.", 14., WARM))
                    .child(spacer())
                    .child(
                        self.button(
                            cx,
                            "allow-team-replacement",
                            if view.replace {
                                "Replacement confirmed   Ctrl E"
                            } else {
                                "Allow replacement   Ctrl E"
                            },
                            view.replace,
                            action(A::Template(K::Replace)),
                        )
                        .aria_keyshortcuts("Control+E"),
                    ),
            );
        }
        for (i, m) in item.team.members.iter().enumerate() {
            let color = if m.provider.manual() {
                WARM
            } else {
                accent(m.provider)
            };
            let mut title = row()
                .flex_wrap()
                .child(small((i + 1).to_string()))
                .child(heading(m.role.clone(), 16.))
                .child(spacer())
                .child(tag(m.provider.label(), color));
            if m.provider.manual() {
                title = title.child(small("Manual copy"));
            }
            page = page.child(
                card()
                    .p_4()
                    .gap_2()
                    .child(title)
                    .child(label(m.instructions.clone(), 14., INK))
                    .child(hint(format!("Output  ·  {}", m.deliverable))),
            );
        }
        page
    }

    pub(super) fn dev_templates_footer(&self, cx: &Context<Self>) -> Div {
        let d = &self.local.dev;
        let Some(view) = d.gallery.as_ref() else {
            return row();
        };
        let ready = !d.unsaved_team(cx) || view.replace;
        row()
            .flex_wrap()
            .child(self.dev_btn(cx, "template-back", "Cancel   Esc", A::Template(K::Cancel)))
            .child(spacer())
            .when(!ready, |b| {
                b.child(label("Confirm replacement first   Ctrl E", 14., WARM))
            })
            .when(ready, |b| {
                b.child(
                    self.primary(
                        cx,
                        "template-apply",
                        "Use team   Ctrl Enter",
                        action(A::Template(K::Apply)),
                    )
                    .aria_keyshortcuts("Control+Enter"),
                )
            })
    }
}
