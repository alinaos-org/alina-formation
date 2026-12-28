//! Preview the complete portable report separately from the brief decision.
use super::*;
use ReviewAction as A;

pub(super) struct Export {
    pub(super) preview: Box<protocol::ReportPreview>,
    pub(super) filename: Entity<Editor>,
    title: FocusHandle,
    focus_pending: bool,
    valid_until: std::time::Instant,
}

impl Review {
    pub(in crate::local) fn show_report(
        &mut self,
        preview: Box<protocol::ReportPreview>,
        cx: &mut Context<Desktop>,
    ) {
        if self
            .saved
            .as_ref()
            .is_none_or(|r| r.revision != preview.ticket.options.revision)
        {
            return;
        }
        let filename = match &self.screen {
            Screen::Read => {
                let name = editor(cx, "Report filename", 1, 97, &preview.name);
                name.update(cx, |e, cx| {
                    e.accessible_name =
                        Some("Report filename in Downloads. Extension added automatically.".into());
                    cx.notify();
                });
                name
            }
            Screen::Report(p) => p.filename.clone(),
            _ => return,
        };
        let ttl = std::time::Duration::from_secs(protocol::REPORT_SECONDS);
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(ttl).await;
            let _ = view.update(cx, |_, cx| cx.notify());
        })
        .detach();
        self.screen = Screen::Report(Box::new(Export {
            valid_until: std::time::Instant::now() + ttl,
            preview,
            filename,
            title: cx.focus_handle().tab_stop(true),
            focus_pending: true,
        }));
    }
    pub(in crate::local) fn focus_report(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) {
        if let Screen::Report(p) = &mut self.screen
            && std::mem::take(&mut p.focus_pending)
        {
            p.title.focus(window, cx);
        }
    }
    pub(in crate::local) fn report_saved(&mut self) {
        if matches!(self.screen, Screen::Report(_)) {
            self.screen = Screen::Read;
        }
    }
}

impl Desktop {
    pub(super) fn report_body(&self, export: &Export, window: &Window, cx: &Context<Self>) -> Div {
        let p = &export.preview;
        let options = p.ticket.options;
        let json = matches!(options.format, Format::Json);
        let action = |f, q| {
            Chat(LocalAction::Review(A::PreviewReport(
                f,
                q,
                options.include_details,
            )))
        };
        let warning = "Check all excerpts, questions and hashes before saving. Files in Downloads survive history removal. This preview expires in 5 minutes.";
        let mut controls = row().flex_wrap();
        for (id, name, f, active) in [
            ("report-json", "JSON", Format::Json, json),
            ("report-md", "Markdown", Format::Markdown, !json),
        ] {
            controls = controls.child(
                self.review_button(cx, id, name, active, action(f, options.questions))
                    .aria_label(format!(
                        "Preview {name}{}",
                        if active { ", selected" } else { "" }
                    )),
            );
        }
        let toggle = if options.questions {
            "Omit questions"
        } else {
            "Include local questions"
        };
        controls = controls.child(self.review_button(
            cx,
            "report-questions",
            toggle,
            false,
            action(options.format, !options.questions),
        ));
        if self
            .local
            .review
            .saved
            .as_ref()
            .is_some_and(|r| r.details.is_some())
        {
            controls = controls.child(self.review_button(
                cx,
                "report-details",
                if options.include_details {
                    "Omit decision details"
                } else {
                    "Include decision details"
                },
                options.include_details,
                Chat(LocalAction::Review(A::PreviewReport(
                    options.format,
                    options.questions,
                    !options.include_details,
                ))),
            ));
        }
        controls = controls.child(spacer()).child(self.review_button(
            cx,
            "report-refresh",
            "Refresh",
            false,
            action(options.format, options.questions),
        ));
        let question = if options.questions {
            "Only local questions with a clear boundary can appear. Read the preview for omissions."
        } else {
            "Questions are omitted. You can include eligible local questions above."
        };
        let name = export.filename.read(cx).value();
        let extension = options.format.extension();
        let mut path = row()
            .flex_wrap()
            .child(label("Downloads   /", 14., MUTED))
            .child(
                views::field(&export.filename, window, cx)
                    .min_w(px(160.))
                    .flex_1(),
            )
            .child(label(format!(".{extension}"), 14., INK));
        if std::time::Instant::now() >= export.valid_until {
            path = path.child(label("Expired. Refresh to review again.", 14., Tone::Warm));
        } else if !name.is_empty()
            && name.len() <= 96
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        {
            path = path.child(
                self.review_primary(
                    cx,
                    "save-report",
                    "Save exact copy",
                    Chat(LocalAction::Review(A::SaveReport)),
                )
                .aria_label(format!(
                    "Save reviewed copy in Downloads as {name}.{extension}"
                )),
            );
        }
        let detail = if options.include_details {
            "Decision details included."
        } else {
            "Decision details omitted."
        };
        let description = format!("Detailed decision export. {warning} {question} {detail}");
        col().gap_3()
            .child(heading("Review detailed export",24.).id("report-title").role(Role::Group)
                .track_focus(&export.title).aria_label(description).focus_visible(|v|v.bg(rgb(ACCENT_SOFT))))
            .child(label(warning,14.,MUTED))
            .child(controls)
            .child(label(question,13.,MUTED))
            .child(card().p_3().gap_2()
                .child(label("New filename   ·   Letters, numbers, dashes and underscores   ·   Existing files are protected",13.,MUTED))
                .child(path))
            .child(label(format!("{} bytes   ·   SHA-256   {}",p.text.len(),p.sha256),12.,MUTED))
            .child(card().p_4().id("report-text").role(Role::Group).focusable().tab_stop(true)
                .aria_label(format!("Full report. {}",p.text)).focus_visible(|v|v.bg(rgb(ACCENT_SOFT)))
                .child(label(&p.text,14.,INK).font_family(theme::mono())))
    }
}
