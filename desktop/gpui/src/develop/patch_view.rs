use super::*;

fn patch_button(p: P) -> A {
    A::Patch(p)
}
impl Desktop {
    pub(super) fn dev_patch(&self, w: &Window, cx: &Context<Self>) -> Div {
        let Some(s) = &self.local.dev.scratch else {
            return col();
        };
        let [first, last] = s.request.edit.lines;
        let mut view = col()
            .gap_4()
            .child(
                row()
                    .flex_wrap()
                    .child(heading(
                        if s.preview.is_some() {
                            "Review patch"
                        } else {
                            "Edit a copy"
                        },
                        23.,
                    ))
                    .child(spacer())
                    .child(tag("Working file unchanged", MINT)),
            )
            .child(
                row()
                    .flex_wrap()
                    .child(heading(&s.file, 16.).min_w_0().truncate())
                    .child(hint(format!("Lines {first}–{last}")))
                    .child(spacer())
                    .child(small(format!(
                        "Base   {}",
                        s.request.sha256.chars().take(10).collect::<String>()
                    ))),
            );
        if let Some(p) = &s.preview {
            let mut diff = card().py_2();
            for (i, line) in p.diff.lines().enumerate() {
                // A line of source can itself start with two plus or minus signs.
                let (fg, bg) = if i < 3 {
                    (BLUE, 0x192a3d)
                } else if line.starts_with('+') {
                    (MINT, 0x16342e)
                } else if line.starts_with('-') {
                    (0xf6aaa2, 0x3d2429)
                } else {
                    (INK, PANEL)
                };
                diff = diff.child(
                    label(line.replace('\t', "    "), 14., fg)
                        .bg(rgb(bg))
                        .px_3()
                        .font_family("DejaVu Sans Mono")
                        .py_1(),
                );
            }
            view=view.child(card().p_4().gap_2().child(row().flex_wrap()
                .child(tag("Git check passed",MINT))
                .child(label(format!("+{}   −{}",p.added,p.removed),14.,INK))
                .child(spacer()).child(small(format!("Result   {}",p.result_sha256.chars().take(10).collect::<String>()))))
                .child(hint("The patch applies to the frozen file in isolation. No project code or tests ran.")))
                .child(diff)
                .child(hint("Copy or save includes the relative file name. Attach change replaces earlier excerpts with just these diff lines. Editing again removes the attachment."));
        } else {
            view=view.child(card().p_4().gap_2().child(heading("Original",14.))
                .child(label(s.original.replace('\t',"    "),13.,MUTED).font_family("DejaVu Sans Mono")))
                .child(row().flex_wrap().child(heading("Replacement",16.)).child(spacer())
                    .when(s.suggestion.is_some(),|r|r.child(self.dev_btn(cx,"scratch-suggestion","Use reply code",patch_button(P::Suggestion)).aria_keyshortcuts("Control+U")))
                    .child(self.dev_btn(cx,"scratch-original","Reset",patch_button(P::Reset))))
                .child(self.dev_input("Replace the selected lines",&s.editor,w,cx).font_family("DejaVu Sans Mono"))
                .child(hint("This scratch edit stays in this window. Check the resulting diff against the original file before you copy or save a patch."));
        }
        view
    }
    pub(super) fn dev_patch_footer(&self, cx: &Context<Self>) -> Div {
        let mut bar = row().flex_wrap();
        let Some(s) = &self.local.dev.scratch else {
            return bar;
        };
        if s.preview.is_some() {
            bar = bar
                .child(self.dev_btn(cx, "patch-edit", "‹  Edit", patch_button(P::Edit)))
                .child(spacer())
                .child(
                    self.dev_btn(cx, "copy-change", "Copy patch", patch_button(P::Copy))
                        .aria_keyshortcuts("Control+B"),
                )
                .child(
                    self.dev_btn(
                        cx,
                        "save-change",
                        "Save to Downloads",
                        patch_button(P::Save),
                    )
                    .aria_keyshortcuts("Control+S"),
                )
                .child(
                    self.primary(
                        cx,
                        "use-change",
                        "Attach change",
                        action(patch_button(P::Attach)),
                    )
                    .aria_keyshortcuts("Control+J"),
                );
        } else {
            bar = bar
                .child(self.dev_btn(cx, "patch-back", "Back", patch_button(P::Back)))
                .child(self.dev_btn(
                    cx,
                    "discard-change",
                    "Discard edit",
                    patch_button(P::Discard),
                ))
                .child(spacer())
                .child(
                    self.primary(
                        cx,
                        "check-change",
                        "Check patch   Ctrl ↵",
                        action(patch_button(P::Check)),
                    )
                    .aria_keyshortcuts("Control+Enter"),
                );
        }
        bar
    }
}
