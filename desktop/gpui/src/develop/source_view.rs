use super::*;

fn go(b: B) -> A {
    A::Files(b)
}
fn size_label(size: u64) -> String {
    if size < 1024 {
        format!("{size} B")
    } else {
        format!("{:.1} KiB", size as f64 / 1024.)
    }
}
fn state_tag(status: &str) -> Div {
    let (name, color) = match status {
        "??" => ("New", GOOD),
        " A" | "A " => ("Added", GOOD),
        "M " => ("Staged", BLUE),
        " M" => ("Modified", WARM),
        "MM" => ("Staged + modified", VIOLET),
        _ => ("Changed", WARM),
    };
    tag(name, color)
}

impl Desktop {
    pub(super) fn dev_files_footer(&self, cx: &Context<Self>, small_screen: bool) -> Div {
        let b = &self.local.dev.browser;
        let mut controls = row().flex_wrap().child(self.dev_btn(
            cx,
            "files-back",
            if b.page.is_some() {
                "‹  Files"
            } else {
                "Back to task"
            },
            go(if b.page.is_some() { B::Back } else { B::Close }),
        ));
        if let Some(p) = &b.page {
            controls = controls
                .when(!p.query.changes, |r| {
                    r.child(
                        self.dev_btn(
                            cx,
                            "start-edit",
                            if self.local.dev.scratch.is_some() {
                                "Resume patch"
                            } else {
                                "Edit a copy"
                            },
                            A::Patch(P::Open),
                        )
                        .aria_keyshortcuts("Control+P"),
                    )
                })
                .when(p.query.first > 1, |r| {
                    r.child(self.dev_btn(cx, "file-prev", "Previous", go(B::Move(false))))
                })
                .when(p.last < p.total, |r| {
                    r.child(self.dev_btn(cx, "file-next", "Next", go(B::Move(true))))
                })
                .child(spacer())
                .when(!small_screen, |r| {
                    r.child(hint(if p.query.changes {
                        "Selected diff lines"
                    } else {
                        "Selected lines"
                    }))
                    .child(tag(value(&b.lines, cx), MUTED))
                })
                .child(
                    self.primary(
                        cx,
                        "attach-selection",
                        "Use lines   Ctrl ↵",
                        action(go(B::Use)),
                    )
                    .aria_keyshortcuts("Control+Enter"),
                );
        } else if let Some(l) = &b.listing {
            controls = controls
                .child(spacer())
                .when(l.at.offset > 0, |r| {
                    r.child(self.dev_btn(cx, "dir-prev", "Previous", go(B::Move(false))))
                })
                .when(l.at.offset + l.entries.len() < l.total, |r| {
                    r.child(self.dev_btn(cx, "dir-next", "Next", go(B::Move(true))))
                })
                .child(
                    self.dev_btn(cx, "forget-folder", "Close folder", go(B::Forget))
                        .aria_label("Close this folder and remove the task file selection"),
                );
        } else {
            controls = controls.child(spacer()).child(
                self.primary(
                    cx,
                    "browse-project",
                    "Open folder   Ctrl ↵",
                    action(go(B::Refresh)),
                )
                .aria_keyshortcuts("Control+Enter"),
            );
        }
        controls
    }

    pub(super) fn dev_files(&self, w: &Window, cx: &Context<Self>, compact: bool) -> Div {
        let f = &self.local.dev.browser;
        if let Some(p) = &f.page {
            return self.dev_code(p, w, cx, compact);
        }
        let changes = f.listing.as_ref().is_some_and(|l| l.at.changes);
        let mut page = col()
            .gap_4()
            .child(
                row()
                    .flex_wrap()
                    .child(heading("Project files", 23.))
                    .child(tag("Local · Read only", MUTED))
                    .child(spacer())
                    .child(self.dev_btn(cx, "folder-picker", "Choose folder…", go(B::Pick))),
            )
            .child(self.dev_input("Project folder", &f.root, w, cx));
        let Some(l) = &f.listing else {
            return page.child(card().p_5().gap_3()
                .child(heading("Bring code into this task",18.))
                .child(hint("Open a project folder to read source or inspect Git changes. Choose lines from one file or diff, then review the exact text with your task."))
                .child(rule())
                .child(hint("Browsing stays on this computer. Formation keeps this folder open for the current session and never adds it to a model’s instructions.")));
        };
        let at = &l.at;
        let title = if changes {
            "Working tree".into()
        } else if at.relative.is_empty() {
            "Project root".into()
        } else {
            at.relative.clone()
        };
        page = page
            .child(
                row()
                    .items_end()
                    .flex_wrap()
                    .child(
                        self.dev_input("Filter file names", &f.filter, w, cx)
                            .flex_1()
                            .min_w(px(120.)),
                    )
                    .child(
                        self.dev_btn(cx, "apply-filter", "Open   Ctrl ↵", go(B::Refresh))
                            .aria_label("Open folder or apply name filter")
                            .aria_keyshortcuts("Control+Enter"),
                    )
                    .child(
                        self.button(
                            cx,
                            "show-tree",
                            if changes { "All files" } else { "Git changes" },
                            changes,
                            action(go(B::Changes)),
                        )
                        .aria_keyshortcuts("Control+G"),
                    ),
            )
            .child(
                row()
                    .flex_wrap()
                    .when(!at.relative.is_empty(), |r| {
                        r.child(self.dev_btn(cx, "up-folder", "‹  Up", go(B::Parent)))
                    })
                    .child(heading(title, 16.).min_w_0().truncate())
                    .child(spacer())
                    .child(small(if l.total > l.entries.len() {
                        format!(
                            "{}–{} of {}",
                            at.offset + 1,
                            at.offset + l.entries.len(),
                            l.total
                        )
                    } else {
                        format!("{} items", l.total)
                    })),
            );
        let mut items = card().p_2().gap_1();
        if l.entries.is_empty() {
            items = items.child(
                hint(if changes {
                    "No matching current files with changes."
                } else {
                    "No matching entries in this folder."
                })
                .p_4(),
            )
        }
        for (i, e) in l.entries.iter().enumerate() {
            let name = if changes {
                e.relative.as_str()
            } else {
                e.relative.rsplit('/').next().unwrap_or(&e.relative)
            };
            let label_name = if e.directory {
                format!("Open folder {}", e.relative)
            } else {
                format!("Open file {}", e.relative)
            };
            let active = self
                .button(
                    cx,
                    format!("entry-{i}"),
                    "",
                    false,
                    action(go(B::Select(i))),
                )
                .w_full()
                .min_w_0()
                .aria_label(label_name)
                .when(i < 9, |r| r.aria_keyshortcuts(format!("Control+{}", i + 1)))
                .child(
                    label(
                        if e.directory { "▸" } else { "·" },
                        16.,
                        if e.directory { BLUE } else { MUTED },
                    )
                    .w(px(14.)),
                )
                .child(
                    label(name, 14., if e.directory { BLUE } else { INK })
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                )
                .when_some(e.status.as_deref(), |r, s| r.child(state_tag(s)))
                .when(!compact, |r| {
                    r.child(
                        small(if e.directory {
                            "Folder".into()
                        } else {
                            size_label(e.bytes)
                        })
                        .w(px(78.)),
                    )
                })
                .when(i < 9, |r| r.child(small(format!("Ctrl {}", i + 1))));
            items = items.child(active);
        }
        page.child(items)
            .child(hint(if changes{"Changes are read locally. Open a tracked file to see its combined diff from HEAD. New files open as text. Deleted and unavailable files are omitted."}else{"Choose a file to see its contents. Ctrl + 1–9 opens an item on this page. Hidden and private entries are excluded."}))
            .when(l.skipped>0,|p|p.child(small(format!("{} entries omitted by local file checks.",l.skipped))))
    }
    fn dev_code(&self, p: &SourcePage, w: &Window, cx: &Context<Self>, compact: bool) -> Div {
        let f = &self.local.dev.browser;
        let range = browser::range(&value(&f.lines, cx)).ok();
        let diff = p.query.changes;
        let mut code = col()
            .rounded(theme::corner(1.3))
            .bg(rgb(Tone::Field))
            .border_1()
            .border_color(rgb(EDGE))
            .py_2()
            .min_w_0();
        let mut selected = 0;
        for (n, line) in p.text.lines().enumerate() {
            let i = p.query.first + n;
            let chosen = range.is_some_and(|[a, b]| (a..=b).contains(&i));
            if chosen {
                selected += 1;
            }
            let (fg, bg) = if !diff {
                (INK, Tone::Field)
            } else {
                match line.chars().next() {
                    Some('+') => (GOOD, Tone::GoodSoft),
                    Some('-') => (Tone::Bad, Tone::BadSoft),
                    Some('@') => (BLUE, Tone::InfoSoft),
                    _ => (INK, Tone::Field),
                }
            };
            code = code.child(
                row()
                    .items_start()
                    .min_w_0()
                    .gap_3()
                    .pr_2()
                    .bg(rgb(if chosen && !diff {
                        Tone::AccentSoft
                    } else {
                        bg
                    }))
                    .child(
                        self.button(
                            cx,
                            format!("select-line-{i}"),
                            i.to_string(),
                            chosen,
                            action(go(B::Line(i))),
                        )
                        .font_family(theme::mono())
                        .text_size(theme::text(12.))
                        .w(px(72.))
                        .justify_end()
                        .py_0()
                        .h(px(23.))
                        .aria_label(format!(
                            "{} line {i}. {}",
                            if chosen { "Selected" } else { "Select" },
                            line
                        )),
                    )
                    .child(
                        label(line.replace('\t', "    "), 13., fg)
                            .font_family(theme::mono())
                            .line_height(px(23.))
                            .flex_1()
                            .min_w_0(),
                    ),
            );
        }
        let controls = row()
            .items_end()
            .flex_wrap()
            .child(
                self.dev_input(
                    if diff { "Diff lines" } else { "File lines" },
                    &f.lines,
                    w,
                    cx,
                )
                .w(px(132.)),
            )
            .child(
                self.dev_input("Find in this view", &f.find, w, cx)
                    .flex_1()
                    .min_w(px(98.)),
            )
            .child(
                self.dev_btn(
                    cx,
                    "source-find",
                    if value(&f.find, cx).is_empty() {
                        "Go to line"
                    } else {
                        "Find next"
                    },
                    go(B::Find),
                )
                .aria_keyshortcuts("Control+J"),
            )
            .when(!compact, |r| {
                r.child(self.dev_btn(cx, "reload-source", "Refresh", go(B::Refresh)))
            });
        col().gap_3().child(row().flex_wrap().child(heading(&p.query.relative,20.).min_w_0().flex_1().truncate())
            .child(self.dev_btn(cx,"source-diff",if diff{"View file"}else{"Git diff"},go(B::Diff)).aria_keyshortcuts("Control+I")))
            .child(row().flex_wrap().child(tag(if diff{"Diff against HEAD"}else{"Working file"},if diff{BLUE}else{ACCENT}))
                .child(hint(format!("{}–{} of {} lines",p.query.first,p.last,p.total)))
                .child(spacer()).child(small(format!("File · {}",p.proof.sha256.chars().take(10).collect::<String>())).font_family(theme::mono())))
            .child(controls)
            .child(small(if selected==0{"Enter a valid range. Only selected lines can enter the task."}else{"Select the first and last line numbers or type a range. You can check the exact text before sharing."}))
            .child(code)
    }
}
