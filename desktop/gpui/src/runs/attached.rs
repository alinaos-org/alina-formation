//! Pictures and text files that go with a goal.
//!
//! The worker cleans and keeps each one before this window lists it, so what
//! is shown here is exactly what a request will carry.
use super::*;
use base64::{Engine, prelude::BASE64_STANDARD};
use std::path::PathBuf;

/// What went with a run's goal, for its page.
pub(super) fn line(policy: &wb::Policy) -> Option<Stateful<Div>> {
    let files = policy.files();
    (!files.is_empty()).then(|| {
        let text = format!("With {files}");
        view::spoken(
            div().child(label(&text, 13., MUTED)),
            "runs-attached",
            text.clone(),
        )
    })
}

impl Panel {
    pub(super) fn attaching(&mut self, tap: Tap, cx: &mut Context<Self>) {
        match tap {
            Tap::Attach => self.choose_files(cx),
            Tap::Paste => self.paste_file(cx),
            Tap::LeaveOut(i) if i < self.attached.len() => {
                let gone = self.attached.remove(i);
                self.status = format!("{} stays here.", gone.name);
            }
            _ => {}
        }
    }

    fn choose_files(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach to the goal".into()),
        });
        cx.spawn(async move |view, cx| {
            let chosen = picker.await;
            let _ = view.update(cx, |this, cx| {
                match chosen {
                    Ok(Ok(Some(paths))) => this.hand_over(&paths, cx),
                    Ok(Ok(None)) => {}
                    _ => {
                        this.status =
                            "No file could be chosen here. Copy it, then press Ctrl Shift V.".into()
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A copied picture, or copied files from a file manager.
    fn paste_file(&mut self, cx: &mut Context<Self>) {
        let entries = cx.read_from_clipboard().map(|c| c.into_entries());
        for entry in entries.into_iter().flatten() {
            match entry {
                gpui::ClipboardEntry::Image(picture) => {
                    return self.prepare_files(vec![wb::Handed {
                        name: "copied picture".into(),
                        data: BASE64_STANDARD.encode(&picture.bytes),
                        ..wb::Handed::default()
                    }]);
                }
                gpui::ClipboardEntry::ExternalPaths(paths) => {
                    return self.hand_over(paths.paths(), cx);
                }
                gpui::ClipboardEntry::String(_) => {}
            }
        }
        self.status = "Copy a picture first. Text belongs in the goal itself.".into();
    }

    pub(super) fn hand_over(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let files: Option<Vec<_>> = (paths.iter())
            .map(|p| {
                Some(wb::Handed {
                    path: p.to_str()?.into(),
                    ..wb::Handed::default()
                })
            })
            .collect();
        match files {
            Some(files) if !files.is_empty() => self.prepare_files(files),
            _ => self.status = "That file has a name Formation cannot read.".into(),
        }
        cx.notify();
    }

    fn prepare_files(&mut self, files: Vec<wb::Handed>) {
        self.status = "Reading the files. Nothing is sent…".into();
        self.ask(wb::Action::Attach { files }, false);
    }

    /// Take what the worker prepared, unless the goal would have too much.
    pub(super) fn attach(&mut self, say: String, files: Vec<wb::Attached>) {
        let mut all = self.attached.clone();
        for file in files {
            if all.iter().all(|f| f.sha256 != file.sha256) {
                all.push(file);
            }
        }
        match wb::validate_attached(&all) {
            Ok(()) => {
                self.attached = all;
                self.status = say;
            }
            Err(why) => self.status = why.into(),
        }
    }

    /// The open result's limits with what was attached to its changes. None
    /// when nothing was, and then the run keeps what it had.
    pub(super) fn changed_policy(&self) -> Option<wb::Policy> {
        let run = self.run.as_ref().filter(|_| !self.attached.is_empty())?;
        let mut policy = run.policy.single();
        for file in &self.attached {
            if policy.attached.iter().all(|f| f.sha256 != file.sha256) {
                policy.attached.push(file.clone());
            }
        }
        Some(policy)
    }

    /// The controls and everything that will go along, by name.
    pub(super) fn attached_row(&self, kept: &[wb::Attached], cx: &Context<Self>) -> Div {
        let mut all = col().gap_2();
        if !kept.is_empty() {
            let names: Vec<&str> = kept.iter().map(|f| f.name.as_str()).collect();
            let text = format!("From the earlier goal: {}", names.join(", "));
            all = all.child(view::spoken(
                div().child(view::hint(&text)),
                "attached-before",
                text.clone(),
            ));
        }
        for (i, file) in self.attached.iter().enumerate() {
            let text = format!("{}, {}", file.name, file.told());
            all = all.child(
                row()
                    .gap_2()
                    .child(view::spoken(
                        div().child(label(&text, 13., INK)),
                        gpui::SharedString::from(format!("attached-{i}")),
                        text.clone(),
                    ))
                    .child(
                        view::quiet(
                            cx,
                            gpui::SharedString::from(format!("detach-{i}")),
                            "Leave out",
                            Tap::LeaveOut(i),
                        )
                        .aria_label(format!("Leave out {}", file.name)),
                    ),
            );
        }
        if !self.attached.is_empty() {
            all = all.child(view::hint(
                "These go to every model that answers or reviews this goal.",
            ));
        }
        all.child(
            row()
                .flex_wrap()
                .gap_1()
                // The words line up with the text above them.
                .ml(gpui::rems(-0.625))
                .child(
                    view::quiet(cx, "attach", "Attach files…   Ctrl Shift A", Tap::Attach)
                        .aria_keyshortcuts("Control+Shift+A"),
                )
                .child(
                    view::quiet(
                        cx,
                        "attach-copied",
                        "Paste picture   Ctrl Shift V",
                        Tap::Paste,
                    )
                    .aria_keyshortcuts("Control+Shift+V"),
                ),
        )
    }
}
