use super::*;

/// A page this wide shows the conversation and the change side by side.
const WIDE: f32 = 1040.;

fn hint(text: impl Into<String>) -> Div {
    label(text, 13., MUTED)
}

/// Plain text is not announced. A block that matters gets one spoken label.
fn spoken(block: Div, id: impl Into<gpui::ElementId>, text: String) -> Stateful<Div> {
    block.id(id).role(Role::Group).aria_label(text)
}

fn press(
    cx: &Context<Panel>,
    id: impl Into<gpui::ElementId>,
    text: impl Into<String>,
    look: Look,
    tap: Tap,
) -> Stateful<Div> {
    control(row().id(id), text, look)
        .on_click(cx.listener(move |this, _, w, cx| this.act(tap, w, cx)))
}

fn plain(cx: &Context<Panel>, id: &'static str, text: &str, tap: Tap) -> Stateful<Div> {
    press(cx, id, text, Look::usual(text, false), tap)
}

fn files(n: usize) -> String {
    format!("{n} {}", if n == 1 { "file" } else { "files" })
}

/// One of the owner's messages in a few of its own words.
fn named(i: &wb::TalkItem) -> String {
    let wb::Said::Ask { text, remarks } = &i.said else {
        return "your message".into();
    };
    let words = match (
        text.split_whitespace().collect::<Vec<_>>().join(" "),
        remarks.first(),
    ) {
        (text, Some(q)) if text.is_empty() => {
            return format!("your comment on {}", q.remark.place());
        }
        (text, _) => text,
    };
    let words = words.trim_end_matches('.');
    let mut short: String = words.chars().take(60).collect();
    if short.len() < words.len() {
        short.push('…');
    }
    format!("“{short}”")
}

impl Panel {
    fn status_line(&self) -> Stateful<Div> {
        let mut said = self.status.clone();
        if let Some((check, seconds)) = &self.checking {
            said = format!("Check {check} has been running for {seconds} s.");
        }
        label(&said, 14., INK)
            .id("talk-status")
            .track_focus(&self.status_at)
            .role(Role::Status)
            .aria_label(said.clone())
    }

    /// One line of the conversation.
    fn item(&self, talk: &wb::TalkView, i: &wb::TalkItem, cx: &Context<Self>) -> gpui::AnyElement {
        let by = talk.advisor.label();
        let idle = !self.active() && !self.busy();
        let id = gpui::SharedString::from(format!("talk-{}", i.seq));
        match &i.said {
            wb::Said::Ask { text, remarks } => {
                let stands = match i.fate {
                    wb::Fate::Waiting if talk.active => "It gets this between two steps.",
                    wb::Fate::Waiting => "This waits.",
                    wb::Fate::Sent => "On its way.",
                    wb::Fate::Unsent => "This was not sent.",
                    _ => "",
                };
                let mut aloud = format!("You: {text}").trim_end().to_owned();
                let mut body = card()
                    .bg(rgb(Tone::Raised))
                    .px_3()
                    .py_2()
                    .gap_2()
                    .when(!text.is_empty(), |c| c.child(label(text, 14., INK)));
                for q in remarks {
                    let at = q.remark.place();
                    aloud.push_str(&format!(" On {at}: {}", q.remark.text));
                    body = body.child(
                        col()
                            .border_l_1()
                            .border_color(rgb(EDGE))
                            .pl_2()
                            .child(hint(&at))
                            .child(label(&q.quote, 12., MUTED).font_family(theme::mono()))
                            .child(label(&q.remark.text, 14., INK)),
                    );
                }
                let unsent = i.fate == wb::Fate::Unsent;
                let mut foot = row()
                    .child(label(stands, 12., if unsent { Tone::Warn } else { MUTED }))
                    .child(spacer());
                if unsent && !text.is_empty() {
                    let button = press(
                        cx,
                        ("talk-again", i.seq as usize),
                        "Edit and send",
                        Look::Quiet,
                        Tap::Again(i.seq),
                    );
                    foot = foot.child(button);
                }
                if idle && self.sure != Some(Sure::Rewind(i.seq)) {
                    foot = foot.child(
                        press(
                            cx,
                            ("talk-back", i.seq as usize),
                            "Go back to here…",
                            Look::Quiet,
                            Tap::Rewind(i.seq),
                        )
                        .aria_label(format!("Go back to before {}", named(i))),
                    );
                }
                if idle || !stands.is_empty() {
                    body = body.child(foot);
                }
                if self.sure == Some(Sure::Rewind(i.seq)) {
                    body = body.child(self.question(cx));
                }
                spoken(body, id, format!("{aloud} {stands}").trim_end().to_owned())
                    .into_any_element()
            }
            wb::Said::Reply { text } => {
                let cut = i.fate == wb::Fate::Cut;
                spoken(
                    col()
                        .gap_1()
                        .child(caption(&by))
                        .child(label(text, 14., INK))
                        .when(cut, |c| c.child(hint("It was ended here."))),
                    id,
                    format!("{by}: {text}"),
                )
                .into_any_element()
            }
            wb::Said::Did { deed, what, note } => {
                let failed = i.fate == wb::Fate::Failed;
                let mut said = deed.doing().to_owned();
                if !what.is_empty() {
                    said.push_str(&format!(" {what}"));
                }
                if !note.is_empty() {
                    said.push_str(&format!(". {note}"));
                }
                let tone = match (deed, failed) {
                    (_, true) => Tone::Warn,
                    (wb::Deed::Check, _) => GOOD,
                    (d, _) if d.changes() => Tone::Info,
                    _ => MUTED,
                };
                spoken(
                    row()
                        .items_start()
                        .gap_2()
                        .child(dot(tone).mt(px(7.)))
                        .child(hint(&said).flex_1().min_w_0()),
                    id,
                    said.clone(),
                )
                .into_any_element()
            }
            wb::Said::Ended {
                by,
                served,
                millis,
                why,
                ..
            } => {
                let long = match millis / 1000 {
                    0..=119 => format!("{} s", millis / 1000),
                    _ => format!("{} min", millis / 60_000),
                };
                let (said, tone) = if why.is_empty() {
                    let model = if served.is_empty() { by } else { served };
                    (format!("Done in {long}. {model}."), MUTED)
                } else {
                    (format!("{by} did not finish. {why}"), Tone::Warn)
                };
                spoken(div().child(label(&said, 12., tone)), id, said.clone()).into_any_element()
            }
            wb::Said::Back { to, .. } => {
                let to = talk.items.iter().find(|i| i.seq == *to);
                let said = format!(
                    "You went back to before {}.",
                    to.map(named).unwrap_or_default()
                );
                spoken(
                    row().child(hint(&said)).when(talk.forward && idle, |r| {
                        let text = "Take it back   Ctrl Shift R";
                        r.child(
                            press(cx, "talk-forward", text, Look::Quiet, Tap::Forward)
                                .aria_keyshortcuts("Control+Shift+R"),
                        )
                    }),
                    id,
                    said.clone(),
                )
                .into_any_element()
            }
            wb::Said::Note { text } => spoken(hint(text), id, text.clone()).into_any_element(),
        }
    }

    /// What is asked before something is done.
    fn question(&self, cx: &Context<Self>) -> Div {
        let Some(sure) = self.sure else { return col() };
        let (says, yes) = match sure {
            Sure::Rewind(_) => (
                "The files go back to what they were before this message, and it no longer counts. You can take that back until you say more.".to_owned(),
                "Go back",
            ),
            Sure::Deliver => {
                let checked = self.talk.as_ref().is_some_and(|t| t.checked());
                let open = if checked {
                    "Every check has passed on these files."
                } else {
                    "Not every check has passed on these files."
                };
                (
                    format!("{open} This adds a branch to {}.{} Your files, current branch and other branches stay as they are, and nothing is pushed.",
                        self.talk.as_ref().map_or_else(|| "your repository".into(), |t| wb::whereabouts(t.lands.iter().map(String::as_str))),
                        wb::all_or_none(self.talk.as_ref().map_or(0, |t| t.lands.len()))),
                    if checked { "Add the branch" } else { "Add it anyway" },
                )
            }
            Sure::Undeliver => (
                "This removes the branch from your repository. The change is kept here.".to_owned(),
                "Remove the branch",
            ),
            Sure::Remove => (
                "This removes the conversation and its private copy. It cannot be taken back. A branch you made stays.".to_owned(),
                "Remove it",
            ),
        };
        col()
            .gap_2()
            .child(spoken(
                div().child(label(&says, 14., INK)),
                "talk-sure",
                says.clone(),
            ))
            .child(
                row()
                    .child(
                        press(
                            cx,
                            "talk-confirm",
                            format!("{yes}   Ctrl Enter"),
                            Look::Primary,
                            Tap::Confirm,
                        )
                        .aria_keyshortcuts("Control+Enter"),
                    )
                    .child(plain(cx, "talk-cancel", "Not now", Tap::Cancel)),
            )
    }

    fn conversation(&self, talk: &wb::TalkView, cx: &Context<Self>) -> Div {
        let mut body = col().w_full().gap_3();
        if talk.earlier > 0 {
            body = body.child(hint(format!(
                "{} earlier lines are not shown.",
                talk.earlier
            )));
        }
        for i in talk.items.iter().filter(|i| !i.undone) {
            body = body.child(self.item(talk, i, cx));
        }
        if !self.typing.trim().is_empty() {
            // It is read out when it is whole.
            body = body.child(
                col()
                    .gap_1()
                    .child(caption(talk.advisor.label()))
                    .child(label(&self.typing, 14., INK)),
            );
        } else if talk.active {
            body = body.child(hint(if talk.stopping {
                "Stopping…"
            } else {
                "Working…"
            }));
        }
        body
    }

    /// The change so far, its checks and its branch.
    fn outcome(&self, talk: &wb::TalkView, window: &Window, cx: &Context<Self>) -> Div {
        let idle = !self.active() && !self.busy();
        let about = match talk.files.len() {
            0 => "Nothing is changed yet.".to_owned(),
            n => format!("{} changed.", files(n)),
        };
        let mut body = col().w_full().gap_3().child(
            row()
                .flex_wrap()
                .child(heading("The change", 17.))
                .child(spoken(hint(&about), "talk-about", about.clone()))
                .child(spacer())
                .when(!talk.files.is_empty(), |r| {
                    let text = if self.since.is_some() {
                        "Show all of it   Ctrl L"
                    } else {
                        "Only since your last message   Ctrl L"
                    };
                    r.child(
                        press(cx, "talk-since", text, Look::Quiet, Tap::Since)
                            .aria_keyshortcuts("Control+L"),
                    )
                }),
        );
        if !talk.files.is_empty() && !talk.checks.is_empty() {
            let mut checks = row().flex_wrap().gap_2();
            for (n, c) in talk.checks.iter().enumerate() {
                let (how, tone) = match c.outcome {
                    Some(wb::Outcome::Passed) => ("passed", GOOD),
                    Some(_) => ("did not pass", Tone::Bad),
                    None => ("not run on these files", MUTED),
                };
                let said = format!("{} {how}", c.name);
                checks = checks.child(spoken(
                    div().child(tag(&said, tone)),
                    ("talk-check", n),
                    format!("Check {said}"),
                ));
            }
            body = body.child(checks);
        }
        if let Some(cut) = &talk.unfinished {
            let said = cut.said();
            body = body.child(spoken(
                div().child(label(&said, 14., Tone::Warn)),
                "talk-unfinished",
                said.clone(),
            ));
        }
        if let Some(there) = &talk.delivered {
            let said = if talk.current && there.places.len() > 1 {
                format!(
                    "These files are on branch {} in {}.",
                    there.branch,
                    there.whereabouts()
                )
            } else if talk.current {
                format!("These files are on branch {}.", there.branch)
            } else {
                format!("Branch {} holds an earlier state.", there.branch)
            };
            body = body.child(spoken(
                div().child(label(&said, 14., GOOD)),
                "talk-branch",
                said.clone(),
            ));
        }
        if self.sure == Some(Sure::Deliver) {
            body = body.child(
                card()
                    .p_3()
                    .gap_2()
                    .child(views::field(&self.branch, window, cx))
                    .child(self.question(cx)),
            );
        } else if self.sure == Some(Sure::Undeliver) {
            body = body.child(card().p_3().child(self.question(cx)));
        } else if idle && !talk.files.is_empty() {
            let mut next = row().flex_wrap();
            if !talk.current && !talk.checks.is_empty() && !talk.checked() {
                next = next.child(
                    plain(cx, "talk-run", "Run the checks   Ctrl Shift K", Tap::Check)
                        .aria_keyshortcuts("Control+Shift+K"),
                );
            }
            if !talk.current {
                next = next.child(
                    plain(
                        cx,
                        "talk-deliver",
                        "Put it on a branch…   Ctrl P",
                        Tap::Deliver,
                    )
                    .aria_keyshortcuts("Control+P"),
                );
            }
            if talk.delivered.is_some() || talk.unfinished.is_some() {
                next = next.child(
                    plain(
                        cx,
                        "talk-undeliver",
                        "Remove the branch…   Ctrl Shift P",
                        Tap::Undeliver,
                    )
                    .aria_keyshortcuts("Control+Shift+P"),
                );
            }
            body = body.child(next);
        }
        if self.behind() {
            let said = "The files have changed since. Your comments are about what you see here.";
            body = body.child(
                row()
                    .flex_wrap()
                    .child(spoken(hint(said), "talk-behind", said.into()))
                    .child(press(
                        cx,
                        "talk-newer",
                        "Drop them and show the files now",
                        Look::Quiet,
                        Tap::Newer,
                    )),
            );
        }
        if !self.review.files.is_empty() {
            body = body
                .child(hint(
                    "Press a line to comment on it, and Shift for more lines.",
                ))
                .child(self.review.show(true, window, cx));
        }
        body
    }

    fn composer(&self, window: &Window, cx: &Context<Self>) -> Div {
        let who = self.who().label();
        let remarks = self.review.remarks.len();
        let active = self.active();
        col()
            .w_full()
            .flex_shrink_0()
            .gap_2()
            .p_3()
            .border_t_1()
            .border_color(rgb(EDGE))
            .child(self.status_line())
            .when(self.nobody(), |c| {
                let said = "Nobody who can edit is signed in. Run formation connect claude, or formation connect codex, in a terminal.";
                c.child(spoken(
                    div().child(label(said, 13., Tone::Warn)),
                    "talk-nobody",
                    said.into(),
                ))
            })
            .when(remarks > 0, |c| {
                let said = match remarks {
                    1 => "1 comment goes along.".into(),
                    n => format!("{n} comments go along."),
                };
                c.child(spoken(
                    div().child(hint(&said)),
                    "talk-along",
                    said,
                ))
            })
            .child(views::field(&self.text, window, cx))
            .child(
                row()
                    .flex_wrap()
                    .child(
                        press(
                            cx,
                            "talk-who",
                            format!("{who} answers   Ctrl M"),
                            Look::Quiet,
                            Tap::Who,
                        )
                        .aria_keyshortcuts("Control+M"),
                    )
                    .child(spacer())
                    .when(active, |r| {
                        r.child(
                            plain(cx, "talk-stop", "Stop   Ctrl .", Tap::Stop)
                                .aria_keyshortcuts("Control+."),
                        )
                    })
                    .child(
                        press(
                            cx,
                            "talk-send",
                            if active {
                                "Say it now   Enter"
                            } else {
                                "Send   Enter"
                            },
                            Look::Primary,
                            Tap::Send,
                        )
                        .aria_keyshortcuts("Enter"),
                    ),
            )
    }

    /// Before a conversation is open: the project, and those it has.
    fn home(&self, cx: &Context<Self>) -> Div {
        let mut body = col().w_full().gap_4().child(
            col()
                .gap_1()
                .child(heading("Edit live", 20.))
                .child(hint("Talk with an agent while it edits a private copy. Steer it while it works, comment on lines, and go back to any message. Your own files change only when you take the branch.")),
        );
        if self.loaded && self.projects.is_empty() {
            return body.child(card().p_4().child(label(
                "Link a repository on the Runs page first. Then you can edit it here.",
                14.,
                INK,
            )));
        }
        let mut picker = row().flex_wrap();
        for (i, p) in self.projects.iter().enumerate() {
            let chosen = Some(p.project) == self.project;
            picker = picker.child(
                press(
                    cx,
                    ("talk-project", i),
                    p.name.clone(),
                    Look::usual(&p.name, chosen),
                    Tap::Project(i),
                )
                .aria_label(format!(
                    "Project {}{}",
                    p.name,
                    if chosen { ", selected" } else { "" }
                )),
            );
        }
        body = body.child(picker);
        if !self.talks.is_empty() {
            let mut list = col().gap_1().child(caption("Conversations"));
            for (i, t) in self.talks.iter().enumerate() {
                let state = match (t.active, t.branch.is_empty()) {
                    (true, _) => "Working".to_owned(),
                    (_, false) => format!("On {}", t.branch),
                    _ => String::new(),
                };
                let mut aloud = format!("{}. {}.", t.title.trim_end_matches('.'), t.by);
                if !state.is_empty() {
                    aloud.push_str(&format!(" {state}."));
                }
                list = list.child(
                    control(row().id(("talk-open", i)).w_full(), "", Look::Quiet)
                        .aria_label(aloud)
                        .on_click(cx.listener(move |this, _, w, cx| this.act(Tap::Open(i), w, cx)))
                        .child(div().flex_1().min_w_0().truncate().child(t.title.clone()))
                        .child(hint(&t.by))
                        .when(!state.is_empty(), |r| {
                            r.child(tag(&state, if t.active { Tone::Info } else { GOOD }))
                        }),
                );
            }
            body = body.child(list);
        }
        body
    }

    fn scrolled(&self, id: &'static str, area: &gpui::ScrollHandle, body: Div) -> Stateful<Div> {
        col()
            .id(id)
            .track_scroll(area)
            .overflow_y_scroll()
            .flex_1()
            .min_h_0()
            .items_center()
            .child(body.max_w(px(900.)).flex_shrink_0().p_4())
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wide = window.viewport_size().width >= px(WIDE) * theme::scale();
        let mut main = col().flex_1().min_w_0().h_full();
        let mut page = row().items_start().gap_0().flex_1().min_h_0().w_full();
        if let Some(talk) = &self.talk {
            let mut top = row()
                .flex_shrink_0()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(rgb(EDGE))
                .child(
                    press(cx, "talk-home", "‹", Look::Quiet, Tap::Back)
                        .aria_label("Back to every conversation"),
                )
                .child(heading(&talk.title, 14.).truncate().flex_1().min_w_0());
            if !wide {
                let text = match (self.change, talk.files.len()) {
                    (true, _) => "Conversation   Ctrl J".to_owned(),
                    (_, 0) => "Change   Ctrl J".into(),
                    (_, n) => format!("{}   Ctrl J", files(n)),
                };
                top = top.child(
                    press(cx, "talk-side", text, Look::Quiet, Tap::Side)
                        .aria_keyshortcuts("Control+J"),
                );
            }
            if !self.active() && !self.busy() {
                top = top.child(
                    press(cx, "talk-remove", "Remove…", Look::Quiet, Tap::Remove)
                        .aria_keyshortcuts("Control+Delete"),
                );
            }
            main = main.child(top);
            if self.sure == Some(Sure::Remove) {
                main = main.child(div().p_3().child(self.question(cx)));
            }
            if wide || !self.change {
                main = main.child(self.scrolled(
                    "talk-scroll",
                    &self.scroll,
                    self.conversation(talk, cx),
                ));
            } else {
                main = main.child(self.scrolled(
                    "talk-change",
                    &self.side,
                    self.outcome(talk, window, cx),
                ));
            }
            page = page.child(main.child(self.composer(window, cx)));
            if wide {
                page = page.child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .border_l_1()
                        .border_color(rgb(EDGE))
                        .child(self.scrolled(
                            "talk-change",
                            &self.side,
                            self.outcome(talk, window, cx),
                        )),
                );
            }
        } else {
            main = main.child(self.scrolled("talk-scroll", &self.scroll, self.home(cx)));
            if !self.projects.is_empty() {
                main = main.child(self.composer(window, cx));
            }
            page = page.child(main);
        }
        col()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(INK))
            .font_family(theme::sans())
            .id("live-edit")
            .role(Role::Group)
            .aria_label("Edit live with an agent")
            .track_focus(&self.root)
            .on_key_down(cx.listener(Self::key))
            .child(page)
    }
}
