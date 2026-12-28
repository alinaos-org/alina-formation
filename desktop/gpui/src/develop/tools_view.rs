use super::*;

impl Desktop {
    pub(super) fn dev_tools(&self, window: &Window, cx: &Context<Self>) -> Div {
        let d = &self.local.dev;
        let chosen = d.current(cx).provider;
        let tools = &d.tools;
        let short = window.viewport_size().width < px(760.);
        let mut page=col().gap_3()
            .child(row().flex_wrap().child(heading("Choose a tool",23.)).child(spacer())
                .child(tag(format!("Role   {}",d.current(cx).role),MUTED)))
            .child(hint("Choose where this role will work. Checking command names starts no programs. Check account and allowance separately before sending."))
            .child(self.dev_input("Filter tools",&tools.query,window,cx));
        let rows = tools.matches(cx);
        let mut group = None;
        if rows.is_empty() {
            return page.child(card().p_4().child(hint(
                "No matches. Clear the filter or use Other tool for a manual handoff.",
            )));
        }
        for (i, r) in rows.into_iter().enumerate() {
            let manual = r.manual();
            if group != Some(manual) {
                group = Some(manual);
                page = page.child(
                    small(if manual {
                        "Copy and paste, external usage unknown"
                    } else {
                        "In Formation, text only"
                    })
                    .pt_2(),
                );
            }
            let selected = chosen == r;
            let (status, color) = match r.command_name() {
                None => ("Manual only", MUTED),
                Some(_) if !tools.loaded => ("Checking…", MUTED),
                Some(_) if tools.found.contains(&r) => ("Command found", GOOD),
                _ => ("No command found", WARM),
            };
            let detail = match r {
                Recipient::Gemini => "Subscription · Gemini Medium via agy",
                Recipient::Codex => "Subscription · ChatGPT sign-in",
                Recipient::ClaudeCode => "Subscription · dedicated Claude profile",
                Recipient::Ollama => "Local · choose an installed model",
                Recipient::GrokBuild => "External · Mac lab in Assistants",
                Recipient::Unharnessed => "External · text or alina-task result",
                _ => "External · paste the reply here",
            };
            let button = self
                .dev_btn(cx, format!("use-tool-{i}"), "", A::Recipient(r))
                .w_full()
                .min_w_0()
                .gap_3()
                .py_2()
                .border_1()
                .rounded(theme::corner(1.))
                .border_color(rgb(if selected { Tone::AccentEdge } else { EDGE }))
                .bg(rgb(if selected { Tone::AccentSoft } else { PANEL }))
                .aria_label(format!(
                    "Use {} for {}. {}. {}. {}",
                    r.label(),
                    d.current(cx).role,
                    detail,
                    status,
                    if selected { "Selected" } else { "" }
                ))
                .when(i < 9, |x| x.aria_keyshortcuts(format!("Control+{}", i + 1)))
                .when(!short, |x| {
                    x.child(
                        small(if i < 9 {
                            format!("Ctrl {}", i + 1)
                        } else {
                            String::new()
                        })
                        .w(px(40.)),
                    )
                })
                .child(
                    col()
                        .gap_1()
                        .w(px(if short { 132. } else { 167. }))
                        .child(heading(r.label(), 14.))
                        .when(short, |x| x.child(label(status, 12., color))),
                )
                .when(!short, |x| x.child(hint(detail).min_w_0().flex_1()))
                .child(spacer())
                .when(!short, |x| x.child(label(status, 12., color)))
                .child(label(
                    if selected {
                        "✓  Selected"
                    } else {
                        "Use  ›"
                    },
                    13.,
                    if selected { ACCENT } else { INK },
                ));
            page = page.child(button);
        }
        page.child(hint("A matching name on PATH does not establish identity or support. External tools receive text only if you paste it there. No API fallback."))
    }

    pub(super) fn dev_return(&self, cx: &Context<Self>) -> Div {
        let d = &self.local.dev;
        let Some(t) = &d.tools.transfer else {
            return col();
        };
        let r = &t.reviewed;
        let name = r.draft.member.provider.label();
        let mut view=col().gap_4()
            .child(row().flex_wrap().child(heading(format!("Bring back a reply from {name}"),22.)).child(spacer())
                .child(tag("Manual transfer",WARM)))
            .child(card().p_4().gap_2()
                .child(row().flex_wrap().child(heading(&r.draft.member.role,15.)).child(spacer())
                    .child(small(format!("Handoff   {}",&r.packet.digest[..12]))))
                .child(label(&r.draft.brief.objective,15.,INK)))
            .child(hint(format!("Use only included access in {name}. Formation cannot check external billing or tools.")))
            .when(r.draft.member.provider==Recipient::Unharnessed, |v| v.child(hint("Paste answer text or a completed alina-task result. Only the answer is kept. No transcript or task identifier is needed.")))
            .child(row().flex_wrap().child(heading("Reply",16.)).child(spacer())
                .when(!t.reply.is_empty(),|b|b.child(small(format!("{} bytes   ·   Unverified",t.reply.len()))))
                .child(self.dev_btn(cx,"paste-external","Paste reply   Ctrl V",A::PasteTransfer).aria_keyshortcuts("Control+V")
                    .border_1().border_color(rgb(EDGE))));
        if t.reply.is_empty() {
            view=view.child(card().p_6().gap_3().child(heading("Copy the answer in your other tool",16.))
                .child(hint("Paste plain text here to review it. Remove secrets, credentials and private paths first. Limit 64 KiB. Pasting runs no code.")));
        } else {
            view = view.child(
                card()
                    .p_4()
                    .child(label(t.reply.replace('\t', "    "), 15., INK)),
            );
        }
        view.child(hint("Save keeps the exact handoff and pasted reply in this project. Provider, account, model and cost remain unverified. Only saved replies survive closing the app."))
    }

    pub(super) fn dev_return_footer(&self, cx: &Context<Self>) -> Div {
        let pending = self.local.dev.tools.transfer.as_ref();
        let mut buttons = row()
            .flex_wrap()
            .child(self.dev_btn(cx, "external-back", "Back to brief", A::Brief))
            .child(self.dev_btn(
                cx,
                "external-discard",
                "Discard transfer",
                A::DiscardTransfer,
            ))
            .child(spacer());
        if pending.is_some_and(|t| !t.reply.is_empty()) {
            buttons = buttons.child(
                self.primary(
                    cx,
                    "record-external",
                    "Save pasted reply    Ctrl S",
                    action(A::RecordTransfer),
                )
                .aria_keyshortcuts("Control+S"),
            );
        }
        buttons
    }
}
