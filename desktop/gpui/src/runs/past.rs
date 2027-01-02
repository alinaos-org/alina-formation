//! What was done before: find an earlier run again, read what the projects
//! asked of each model, and remove old results. Everything here is read from
//! Formation's own records.
use super::{view::*, *};

const DAYS: [u32; 3] = [7, 30, 90];
/// Results that fit on the page. The command lists them all.
const SHOWN: usize = 20;

/// What the card shows below its search field.
#[derive(Default)]
enum Shown {
    #[default]
    Nothing,
    /// Runs a search found.
    Found(Vec<wb::Hit>),
    /// Finished runs that can go, and whether the owner is asked about them.
    Old {
        days: u32,
        hits: Vec<wb::Hit>,
    },
    Used {
        days: u32,
        rows: Vec<wb::Use>,
    },
}

pub(super) struct Past {
    pub(super) open: bool,
    pub(super) words: Entity<Editor>,
    say: String,
    shown: Shown,
}

impl Past {
    pub(super) fn new(cx: &mut Context<Panel>) -> Self {
        let words = cx.new(|cx| {
            let mut e = Editor::new("Words of a goal, a file or a branch…", 1, 200, cx);
            e.entry(1, "Find an earlier run");
            e
        });
        cx.observe(&words, |_, _, cx| cx.notify()).detach();
        Self {
            open: false,
            words,
            say: String::new(),
            shown: Shown::default(),
        }
    }

    pub(super) fn found(&mut self, say: String, hits: Vec<wb::Hit>, clean: Option<(u32, bool)>) {
        self.say = say;
        self.shown = match clean {
            // What is gone cannot be opened.
            Some((_, true)) => Shown::Nothing,
            Some((days, false)) => Shown::Old { days, hits },
            None => Shown::Found(hits),
        };
    }

    pub(super) fn used(&mut self, say: String, days: u32, rows: Vec<wb::Use>) {
        self.say = say;
        self.shown = Shown::Used { days, rows };
    }

    fn hits(&self) -> &[wb::Hit] {
        match &self.shown {
            Shown::Found(hits) | Shown::Old { hits, .. } => hits,
            _ => &[],
        }
    }

    fn days(&self) -> u32 {
        match self.shown {
            Shown::Used { days, .. } => days,
            _ => DAYS[1],
        }
    }
}

fn sums(u: &wb::Use) -> String {
    let cost = match u.micros {
        0 => String::new(),
        n => format!(", {:.2} USD", n as f64 / 1e6),
    };
    format!(
        "{} {}, {} tokens in, {} out{cost}",
        u.requests,
        if u.requests == 1 {
            "request"
        } else {
            "requests"
        },
        wb::tokens(u.input_tokens),
        wb::tokens(u.output_tokens)
    )
}

/// Requests of each day that had any, oldest first, as bars.
fn bars(rows: &[wb::Use]) -> Stateful<Div> {
    let mut days = wb::sum_use(rows, |u| u.day.clone());
    days.sort_by(|a, b| a.0.cmp(&b.0));
    let most = days.iter().map(|(_, u)| u.requests).max().unwrap_or(1);
    let said: Vec<String> = days
        .iter()
        .map(|(day, u)| format!("{day}: {}", sums(u)))
        .collect();
    let mut chart = row().w_full().h(px(72.)).items_end().gap_1();
    for (_, u) in &days {
        let part = u.requests as f32 / most.max(1) as f32;
        chart = chart.child(
            div()
                .flex_1()
                .max_w(px(28.))
                .h(px(4. + 68. * part))
                .rounded(px(2.))
                .bg(rgb(Tone::Info)),
        );
    }
    let ends = match &days[..] {
        [] => String::new(),
        [(one, _)] => one.clone(),
        [(first, _), .., (last, _)] => format!("{first} to {last}. Only days with requests."),
    };
    spoken(
        col().gap_1().child(chart).child(hint(ends)),
        "past-days",
        format!("By day. {}.", said.join(". ")),
    )
}

impl Panel {
    /// Handle a control of this card. Anything else is ignored.
    pub(super) fn recall(&mut self, tap: Tap, window: &mut Window, cx: &mut Context<Self>) {
        match tap {
            Tap::Past => {
                self.past.open = !self.past.open;
                if self.past.open {
                    cx.on_next_frame(window, |this, window, cx| {
                        this.past.words.read(cx).focus.clone().focus(window, cx);
                    });
                } else {
                    self.root.focus(window, cx);
                }
            }
            Tap::Seek if self.past.open => {
                let text = self.past.words.read(cx).value().trim().to_owned();
                if text.is_empty() {
                    self.status = "Say what to look for first.".into();
                    return;
                }
                self.ask(
                    wb::Action::Find {
                        project: None,
                        text,
                    },
                    false,
                );
            }
            Tap::Hit(i) => {
                if let Some(hit) = self.past.hits().get(i) {
                    let run = hit.run.id.clone();
                    self.opening = Some(run.clone());
                    self.ask(wb::Action::Run { run }, false);
                }
            }
            Tap::Usage => {
                // Pressed again, it looks further back.
                let days = match self.past.shown {
                    Shown::Used { days, .. } => {
                        let at = DAYS.iter().position(|d| *d == days).unwrap_or(0);
                        DAYS[(at + 1) % DAYS.len()]
                    }
                    _ => self.past.days(),
                };
                self.past.open = true;
                self.ask(wb::Action::Used { days }, false);
            }
            Tap::Old if self.past.open => {
                let rule = self.lines.policy().map_or(0, |p| p.clean);
                self.ask(
                    wb::Action::Clean {
                        days: if rule > 0 { rule } else { wb::CLEAN_DAYS },
                        runs: vec![],
                        confirmed: false,
                    },
                    false,
                );
            }
            Tap::RemoveOld => {
                if let Shown::Old { days, hits } = &self.past.shown
                    && !hits.is_empty()
                {
                    let action = wb::Action::Clean {
                        days: *days,
                        runs: hits.iter().map(|h| h.run.id.clone()).collect(),
                        confirmed: true,
                    };
                    self.ask(action, false);
                    self.ask(wb::Action::Projects, true);
                }
            }
            Tap::CleanDaily => {
                let Some(p) = self.lines.policy() else {
                    return;
                };
                // It is turned on only below the list of what it would take.
                let days = match &self.past.shown {
                    _ if p.clean > 0 => 0,
                    Shown::Old { days, .. } => *days,
                    _ => return,
                };
                self.ask(
                    wb::Action::SetClean {
                        days,
                        confirmed: true,
                    },
                    true,
                );
                self.status = if days == 0 {
                    "Nothing is removed by itself any more.".into()
                } else {
                    format!(
                        "Finished runs older than {days} days now go by themselves, once a day."
                    )
                };
            }
            _ => {}
        }
    }

    pub(super) fn past_card(&self, window: &Window, cx: &Context<Self>) -> Div {
        let past = &self.past;
        let mut body = card()
            .p_4()
            .gap_3()
            .child(heading("Past work", 17.))
            .child(views::field(&past.words, window, cx))
            .child(
                row()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        primary(cx, "past-seek", "Find   Enter", Tap::Seek)
                            .aria_label("Find earlier runs in every project"),
                    )
                    .child(
                        button(
                            cx,
                            "past-usage",
                            match past.shown {
                                Shown::Used { days, .. } => {
                                    format!("Use in {days} days   Ctrl Shift Y")
                                }
                                _ => "Use over time   Ctrl Shift Y".into(),
                            },
                            Tap::Usage,
                            matches!(past.shown, Shown::Used { .. }),
                        )
                        .aria_keyshortcuts("Control+Shift+Y"),
                    )
                    .child(button(
                        cx,
                        "past-old",
                        "Old results to remove…",
                        Tap::Old,
                        matches!(past.shown, Shown::Old { .. }),
                    )),
            );
        if !past.say.is_empty() {
            body = body.child(spoken(
                div().child(label(&past.say, 14., INK)),
                "past-say",
                past.say.clone(),
            ));
        }
        for (i, h) in past.hits().iter().take(SHOWN).enumerate() {
            let (name, color) = state_name(h.run.state);
            let branch = if h.branch.is_empty() {
                String::new()
            } else {
                format!(" On branch {}.", h.branch)
            };
            let about = format!("{}. {}{branch}", h.name, h.why);
            body = body.child(
                quiet(
                    cx,
                    gpui::SharedString::from(format!("past-{i}")),
                    "",
                    Tap::Hit(i),
                )
                .aria_label(format!(
                    "Open the run {}. {name}. {about}",
                    h.run.goal.trim_end_matches('.')
                ))
                .gap_3()
                .py_2()
                .w_full()
                .font_weight(FontWeight::NORMAL)
                .child(dot(color))
                .child(
                    col()
                        .min_w_0()
                        .flex_1()
                        .child(heading(&h.run.goal, 14.).truncate())
                        .child(hint(&about).truncate()),
                )
                .child(label(name, 13., MUTED)),
            );
        }
        if past.hits().len() > SHOWN {
            body = body.child(hint(format!("And {} more.", past.hits().len() - SHOWN)));
        }
        if let Shown::Used { rows, .. } = &past.shown
            && !rows.is_empty()
        {
            body = body.child(bars(rows));
            for (project, all) in wb::sum_use(rows, |u| u.project) {
                let own: Vec<_> = (rows.iter().filter(|u| u.project == project))
                    .cloned()
                    .collect();
                let models: Vec<String> = wb::sum_use(&own, |u| u.by.clone())
                    .iter()
                    .map(|(by, u)| format!("{by}: {}.", sums(u)))
                    .collect();
                let mut block = col().gap_1().child(heading(&all.name, 14.));
                for line in &models {
                    block = block.child(hint(line));
                }
                body = body.child(spoken(
                    block,
                    gpui::SharedString::from(format!("past-used-{project}")),
                    format!("{}. {}", all.name, models.join(" ")),
                ));
            }
            body = body.child(hint(
                "From Formation's own records of development work. What you ask in a client's own window is not in them.",
            ));
        }
        let rule = self.lines.policy().map_or(0, |p| p.clean);
        if let Shown::Old { days, hits } = &past.shown {
            const KEPT: &str = "A verified change goes only when it is on a branch of your repository now. The newest 3 runs of each project, stopped runs and conversations always stay.";
            body = body
                .child(spoken(div().child(hint(KEPT)), "past-kept", KEPT.into()))
                .child(
                    row()
                        .flex_wrap()
                        .gap_2()
                        .children((!hits.is_empty()).then(|| {
                            let n = hits.len();
                            button(
                                cx,
                                "past-remove",
                                format!(
                                    "Remove {} for good",
                                    if n == 1 {
                                        "this 1 run".into()
                                    } else {
                                        format!("these {n} runs")
                                    }
                                ),
                                Tap::RemoveOld,
                                false,
                            )
                        }))
                        .child(button(
                            cx,
                            "past-daily",
                            if rule > 0 {
                                format!("Remove after {rule} days by itself: on")
                            } else {
                                format!("Remove after {days} days by itself: off")
                            },
                            Tap::CleanDaily,
                            rule > 0,
                        )),
                );
        }
        body
    }
}
