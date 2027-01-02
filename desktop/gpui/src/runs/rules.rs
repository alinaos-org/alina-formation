//! The rules every run in a project follows. The owner reads a rules file here
//! in full before its exact words count, closes folders to every change and
//! requires checks. Every step is a headless workbench request.
use super::{view::*, *};

/// Lines shown in one block, so a screen reader can go through a long file.
const BLOCK: usize = 30;

pub(super) struct Rules {
    /// How they stand, with the worker's own sentence about it.
    now: Option<(String, Box<wb::Standards>)>,
    pub(super) open: bool,
    /// The file on screen, and the content it had when it was opened. Only
    /// that content can be approved.
    reading: Option<(String, String)>,
    folder: Entity<Editor>,
    /// A change was sent and the worker has not answered yet.
    sent: bool,
}

impl Rules {
    pub(super) fn new(cx: &mut Context<Panel>) -> Self {
        let folder = cx.new(|cx| {
            let mut e = Editor::new("Such as migrations…", 1, 4096, cx);
            e.entry(1, "Folder or file to close");
            e
        });
        cx.observe(&folder, |_, _, cx| cx.notify()).detach();
        Self {
            now: None,
            open: false,
            reading: None,
            folder,
            sent: false,
        }
    }

    fn of(&self, project: Option<i64>) -> Option<&(String, Box<wb::Standards>)> {
        self.now
            .as_ref()
            .filter(|(_, r)| Some(r.project) == project)
    }

    /// The file on screen, while it is still what the owner sees.
    fn read(&self, project: Option<i64>) -> Option<&wb::RulesFile> {
        let (path, sha256) = self.reading.as_ref()?;
        let (_, now) = self.of(project)?;
        now.files
            .iter()
            .find(|f| f.path == *path && f.sha256 == *sha256)
    }
}

/// One file in a sentence.
fn standing(file: &wb::RulesFile) -> String {
    let scope = if file.folder.is_empty() {
        String::new()
    } else {
        format!(" for {}", file.folder)
    };
    match file.state {
        wb::RulesState::Followed => format!("{}. Followed{scope}.", file.path),
        wb::RulesState::Changed => format!(
            "{}. Changed since you approved it. Runs follow the words you approved.",
            file.path
        ),
        wb::RulesState::Gone => format!(
            "{}. Followed, and it cannot be read in the last commit any more.",
            file.path
        ),
        wb::RulesState::Waiting => format!(
            "{}. Not followed.{}",
            file.path,
            if file.proposed {
                " The project proposes it."
            } else {
                ""
            }
        ),
    }
}

impl Panel {
    /// Read them again for the project on screen.
    pub(super) fn reread(&mut self) {
        if let Some(project) = self.project {
            self.ask(
                wb::Action::Rules {
                    project,
                    also: vec![],
                },
                true,
            );
        }
    }

    pub(super) fn ruled(&mut self, say: String, rules: Box<wb::Standards>) {
        if Some(rules.project) != self.project {
            return;
        }
        if std::mem::take(&mut self.rules.sent) {
            self.status.clone_from(&say);
        }
        self.rules.now = Some((say, rules));
        if self.rules.read(self.project).is_none() {
            self.rules.reading = None;
        }
    }

    /// A refused change is read again before it can be tried again.
    pub(super) fn unruled(&mut self) {
        if std::mem::take(&mut self.rules.sent) {
            self.reread();
        }
    }

    fn settle_rules(&mut self, change: impl FnOnce(&wb::Standards, &mut wb::Rules)) {
        let Some((_, now)) = self.rules.of(self.project).filter(|_| !self.rules.sent) else {
            self.status = "Formation is still working on the last request.".into();
            return;
        };
        let mut rules = now.settled();
        change(now, &mut rules);
        if rules == now.settled() {
            self.status = "That is settled already.".into();
            return;
        }
        if let Err(why) = wb::validate_rules(&rules) {
            self.status = why.into();
            return;
        }
        let (project, previous) = (now.project, now.revision);
        self.rules.sent = true;
        self.ask(
            wb::Action::SaveRules {
                project,
                previous,
                rules,
            },
            false,
        );
    }

    /// Handle a control of this card. Anything else is ignored.
    pub(super) fn rule(&mut self, tap: Tap, window: &mut Window, cx: &mut Context<Self>) {
        let sent = self.rules.sent;
        // These controls leave the page once they have done their work.
        let leaves = matches!(
            tap,
            Tap::RulesFollow | Tap::RulesDrop(_) | Tap::RulesOpen(_) | Tap::RulesTake
        );
        match tap {
            Tap::Rules => {
                self.rules.open = !self.rules.open && self.project.is_some();
                self.rules.reading = None;
                if self.rules.open {
                    self.setup.grant = None;
                    self.setup.linking = false;
                    self.reread();
                    if let Some((say, _)) = self.rules.of(self.project) {
                        self.status.clone_from(say);
                    }
                } else {
                    self.root.focus(window, cx);
                }
            }
            Tap::RulesRead(i) => {
                let file = self
                    .rules
                    .of(self.project)
                    .and_then(|(_, r)| r.files.get(i));
                let next = file.map(|f| (f.path.clone(), f.sha256.clone()));
                self.rules.reading = next.filter(|n| self.rules.reading.as_ref() != Some(n));
            }
            // The same keys open the next file that waits, then approve it.
            Tap::RulesFollow => match self.rules.read(self.project).cloned() {
                Some(file) if file.sha256 != file.approved && !file.sha256.is_empty() => self
                    .settle_rules(|now, rules| {
                        now.with(rules, &file.path);
                    }),
                _ => {
                    let waits = self.rules.of(self.project).and_then(|(_, r)| {
                        let file = r.waiting().next()?;
                        Some((file.path.clone(), file.sha256.clone()))
                    });
                    self.status = match &waits {
                        Some((path, _)) => {
                            format!("Read {path}. The same keys approve exactly these words.")
                        }
                        None => "No rules file waits for you.".into(),
                    };
                    self.rules.reading = waits;
                }
            },
            Tap::RulesDrop(i) => self.settle_rules(|now, rules| {
                if let Some(file) = now.files.get(i) {
                    rules.files.retain(|f| f.path != file.path);
                }
            }),
            Tap::RulesMust(i) => self.settle_rules(|now, rules| {
                let all = named(now);
                if let Some(name) = all.get(i) {
                    if rules.must.contains(name) {
                        rules.must.retain(|m| m != name);
                    } else {
                        rules.must.push(name.clone());
                    }
                }
            }),
            Tap::RulesOpen(i) => self.settle_rules(|_, rules| {
                if i < rules.closed.len() {
                    rules.closed.remove(i);
                }
            }),
            Tap::RulesClose => {
                let path = self.rules.folder.read(cx).value().trim().to_owned();
                let path = path.trim_end_matches('/').to_owned();
                if path.is_empty() {
                    self.status = "Write the folder or file to close.".into();
                    self.rules.folder.read(cx).focus.clone().focus(window, cx);
                } else {
                    self.settle_rules(|_, rules| {
                        if !rules.closed.contains(&path) {
                            rules.closed.push(path);
                        }
                    });
                    if self.rules.sent {
                        self.rules.folder.update(cx, |e, cx| e.set("", cx));
                    }
                }
            }
            Tap::RulesTake => self.settle_rules(|now, rules| {
                let (closed, must) = now.news();
                rules.closed.extend(closed);
                rules.must.extend(must);
            }),
            _ => {}
        }
        if leaves && self.rules.sent && !sent {
            self.unfocused = true;
        }
    }

    /// How they stand, and the way in, while the card is closed.
    pub(super) fn rules_row(&self, cx: &Context<Self>) -> Option<Div> {
        let (say, now) = self.rules.of(self.project)?;
        let (closed, must) = now.news();
        let waits = now.waiting().next().is_some() || !closed.is_empty() || !must.is_empty();
        Some(
            row()
                .flex_wrap()
                .gap_3()
                .child(spoken(
                    div().child(label(say, 14., if waits { WARN } else { MUTED })),
                    "rules-standing",
                    say.clone(),
                ))
                .child(
                    button(
                        cx,
                        "rules",
                        if waits {
                            "Read the rules   Ctrl O"
                        } else {
                            "Change rules…   Ctrl O"
                        },
                        Tap::Rules,
                        false,
                    )
                    .aria_keyshortcuts("Control+O"),
                ),
        )
    }

    pub(super) fn rules_card(&self, window: &Window, cx: &Context<Self>) -> Option<Div> {
        if !self.rules.open {
            return None;
        }
        const ABOUT: &str = "Every request in this project carries the rules files you approve, in the exact words you read. A file that changes later waits for you again. Rules can only narrow what a run may do.";
        let mut body = card()
            .p_4()
            .gap_3()
            .child(heading("Rules every run follows", 17.))
            .child(spoken(
                div().child(hint(ABOUT)),
                "rules-about",
                ABOUT.into(),
            ));
        let close = row().child(
            button(
                cx,
                "rules-done",
                "Close the rules   Ctrl O",
                Tap::Rules,
                false,
            )
            .aria_keyshortcuts("Control+O"),
        );
        let Some((_, now)) = self.rules.of(self.project) else {
            return Some(
                body.child(hint("Reading the project's last commit…"))
                    .child(close),
            );
        };
        for (i, note) in now.notes.iter().enumerate() {
            body = body.child(spoken(
                div().child(label(note, 14., WARN)),
                gpui::SharedString::from(format!("rules-note-{i}")),
                note.clone(),
            ));
        }
        if now.files.is_empty() {
            body = body.child(hint("This project has no rules file, such as AGENTS.md."));
        }
        let read = self.rules.read(self.project).map(|f| f.path.as_str());
        for (i, file) in now.files.iter().enumerate() {
            let text = standing(file);
            let open = read == Some(file.path.as_str());
            let mut line = row().flex_wrap().gap_3().child(spoken(
                div().child(label(
                    &text,
                    14.,
                    if file.state == wb::RulesState::Followed {
                        INK
                    } else {
                        WARN
                    },
                )),
                gpui::SharedString::from(format!("rules-file-{i}")),
                text.clone(),
            ));
            if !file.sha256.is_empty() {
                let what = match (open, file.state) {
                    (true, _) => "Hide it",
                    (_, wb::RulesState::Changed) => "See what changed",
                    _ => "Read it",
                };
                line = line.child(
                    button(
                        cx,
                        gpui::SharedString::from(format!("rules-read-{i}")),
                        what,
                        Tap::RulesRead(i),
                        open,
                    )
                    .aria_label(format!("{what}: {}", file.path)),
                );
            }
            if !file.approved.is_empty() {
                line = line.child(
                    quiet(
                        cx,
                        gpui::SharedString::from(format!("rules-drop-{i}")),
                        "Stop following",
                        Tap::RulesDrop(i),
                    )
                    .aria_label(format!("Stop following {}", file.path)),
                );
            }
            body = body.child(line);
            if open {
                body = body.child(self.rules_text(file, cx));
            }
        }
        if read.is_none() && now.waiting().next().is_some() {
            body = body.child(
                row().child(
                    primary(
                        cx,
                        "rules-next",
                        "Read the next one   Ctrl Shift O",
                        Tap::RulesFollow,
                    )
                    .aria_keyshortcuts("Control+Shift+O"),
                ),
            );
        }
        let (closed, must) = now.news();
        if !closed.is_empty() || !must.is_empty() {
            let mut text = format!("{} in this project proposes", wb::PROJECT_FILE);
            if !closed.is_empty() {
                text.push_str(&format!(" to close {}", closed.join(", ")));
            }
            if !must.is_empty() {
                text.push_str(&format!(
                    "{} to require {}",
                    if closed.is_empty() { "" } else { " and" },
                    must.join(", ")
                ));
            }
            text.push('.');
            body = body.child(
                row()
                    .flex_wrap()
                    .gap_3()
                    .child(spoken(
                        div().child(label(&text, 14., WARN)),
                        "rules-proposal",
                        text.clone(),
                    ))
                    .child(
                        button(cx, "rules-take", "Take it", Tap::RulesTake, false)
                            .aria_label("Take what the project proposes"),
                    ),
            );
        }
        body = body.child(heading("Closed to every change", 15.));
        for (i, path) in now.closed.iter().enumerate() {
            body = body.child(
                row()
                    .flex_wrap()
                    .gap_3()
                    .child(spoken(
                        div().child(label(path, 14., INK)),
                        gpui::SharedString::from(format!("rules-closed-{i}")),
                        format!("{path} is closed to every change"),
                    ))
                    .child(
                        quiet(
                            cx,
                            gpui::SharedString::from(format!("rules-open-{i}")),
                            "Open it again",
                            Tap::RulesOpen(i),
                        )
                        .aria_label(format!("Open {path} again")),
                    ),
            );
        }
        body = body
            .child(views::field(&self.rules.folder, window, cx))
            .child(row().child(button(
                cx,
                "rules-close",
                "Close this folder",
                Tap::RulesClose,
                false,
            )));
        let all = named(now);
        if !all.is_empty() {
            body = body.child(heading("Must pass after every change", 15.));
            let mut line = row().flex_wrap().gap_2();
            for (i, name) in all.iter().enumerate() {
                let on = now.must.contains(name);
                line = line.child(
                    button(
                        cx,
                        gpui::SharedString::from(format!("rules-must-{i}")),
                        name.clone(),
                        Tap::RulesMust(i),
                        on,
                    )
                    .aria_label(format!(
                        "Require the check {name}{}",
                        if on { ", selected" } else { "" }
                    )),
                );
            }
            body = body.child(line);
        }
        Some(body.child(close))
    }

    /// The whole file, or what changed in it, and the control that approves
    /// exactly that below its last line.
    fn rules_text(&self, file: &wb::RulesFile, cx: &Context<Self>) -> Div {
        let changed = file.state == wb::RulesState::Changed;
        let lines: Vec<&str> = if changed {
            file.change.iter().map(String::as_str).collect()
        } else {
            file.text.lines().collect()
        };
        let mut body = card().bg(rgb(Tone::Field)).p_3().gap_1();
        if lines.is_empty() {
            body = body.child(hint(if changed {
                "Only its line endings changed."
            } else {
                "The file is empty."
            }));
        }
        for (i, block) in lines.chunks(BLOCK).enumerate() {
            let text = block.join("\n");
            body = body.child(spoken(
                div().child(label(&text, 13., INK)),
                gpui::SharedString::from(format!("rules-text-{i}")),
                text.clone(),
            ));
        }
        if file.sha256 != file.approved && !self.rules.sent {
            body = body.child(
                row().pt_2().child(
                    primary(
                        cx,
                        "rules-follow",
                        "Follow exactly these words   Ctrl Shift O",
                        Tap::RulesFollow,
                    )
                    .aria_label(format!(
                        "Follow exactly these words of {}. They go to every model you ask",
                        file.path
                    ))
                    .aria_keyshortcuts("Control+Shift+O"),
                ),
            );
        }
        body
    }
}

/// The checks that can be required, with any that lost its grant, which the
/// owner has to be able to let go.
fn named(now: &wb::Standards) -> Vec<String> {
    let lost = now.must.iter().filter(|m| !now.checks.contains(m));
    now.checks.iter().chain(lost).cloned().collect()
}
