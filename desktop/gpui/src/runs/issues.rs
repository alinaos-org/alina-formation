//! Open issues on GitHub. Choosing one fills the field with the goal it makes,
//! for the owner to read and change. Reading them starts nothing.
use super::{view::*, *};

/// As many as the page lists. The command line lists the rest.
const MOST: usize = 20;

#[derive(Default)]
pub(super) struct Issues {
    pub(super) open: bool,
    project: Option<i64>,
    repository: String,
    list: Vec<wb::Issue>,
    say: String,
    /// The issue the field was filled from, and its project.
    picked: Option<(i64, wb::Origin)>,
}

impl Issues {
    /// Where the goal in the field came from, for work in this project.
    pub(super) fn origin(&self, project: i64) -> Option<wb::Origin> {
        let (of, origin) = self.picked.as_ref()?;
        (*of == project).then(|| origin.clone())
    }

    /// The field holds other words now.
    pub(super) fn forget(&mut self) -> bool {
        self.picked.take().is_some()
    }

    /// Another project is on the page.
    pub(super) fn leave(&mut self) {
        *self = Self::default();
    }

    pub(super) fn listed(
        &mut self,
        project: i64,
        repository: String,
        list: Vec<wb::Issue>,
        say: String,
    ) {
        self.project = Some(project);
        self.repository = repository;
        self.list = list;
        self.say = say;
    }
}

impl Panel {
    pub(super) fn issue(&mut self, tap: Tap, window: &mut Window, cx: &mut Context<Self>) {
        match tap {
            Tap::Issues => {
                let Some(project) = self.project else {
                    self.status = "Link a project to a repository first.".into();
                    return;
                };
                self.issues.open = !self.issues.open;
                if self.issues.open {
                    self.status = "Reading the open issues on GitHub…".into();
                    self.ask(
                        wb::Action::Issues {
                            project,
                            label: String::new(),
                            number: None,
                        },
                        false,
                    );
                } else {
                    self.root.focus(window, cx);
                }
            }
            Tap::Issue(i) => {
                let Some(project) = self.issues.project.filter(|p| Some(*p) == self.project) else {
                    return;
                };
                let Some(issue) = self.issues.list.get(i) else {
                    return;
                };
                self.goal.update(cx, |e, cx| e.set(&issue.goal, cx));
                self.status = format!(
                    "Issue {} is in the field. Read it and change what you like.{}",
                    issue.number,
                    if issue.shortened {
                        " Its end is left out, because it is longer than a goal may be."
                    } else {
                        ""
                    }
                );
                let origin = wb::Origin::Issue {
                    repository: self.issues.repository.clone(),
                    number: issue.number,
                };
                self.issues.picked = Some((project, origin));
                self.issues.open = false;
                self.goal.read(cx).focus.clone().focus(window, cx);
            }
            Tap::NoIssue if self.issues.forget() => {
                self.status =
                    "The words stay. A pull request for them will not close the issue.".into();
                self.goal.read(cx).focus.clone().focus(window, cx);
            }
            _ => {}
        }
    }

    /// Where the words in the field came from.
    pub(super) fn origin_row(&self, cx: &Context<Self>) -> Option<Div> {
        let origin = self.issues.origin(self.project?)?;
        let say = format!(
            "From {}. Somebody else may have written these words, and they go to the models.",
            origin.say()
        );
        Some(
            row()
                .flex_wrap()
                .gap_2()
                .child(spoken(div().child(hint(&say)), "goal-origin", say.clone()))
                .child(quiet(
                    cx,
                    "goal-origin-drop",
                    "Not about this issue",
                    Tap::NoIssue,
                )),
        )
    }

    pub(super) fn issues_card(&self, cx: &Context<Self>) -> Option<Div> {
        if !self.issues.open {
            return None;
        }
        let mut body = card().p_4().gap_2().child(
            row()
                .child(heading("Issues on GitHub", 17.))
                .child(spacer())
                .child(hint("Ctrl 1–9 to use one")),
        );
        if self.issues.project != self.project {
            return Some(body.child(hint("Reading the open issues…")));
        }
        let mut say = self.issues.say.clone();
        if self.issues.list.len() > MOST {
            say +=
                &format!(" These are the newest {MOST}. The command formation issues lists more.");
        }
        body = body.child(spoken(div().child(hint(&say)), "issues-say", say.clone()));
        for (i, issue) in self.issues.list.iter().enumerate().take(MOST) {
            let by = if issue.by.is_empty() {
                String::new()
            } else {
                format!("By {}", issue.by)
            };
            let about: Vec<&str> = std::iter::once(by.as_str())
                .chain(issue.labels.iter().map(String::as_str))
                .filter(|t| !t.is_empty())
                .collect();
            let about = about.join(", ");
            let item = quiet(
                cx,
                gpui::SharedString::from(format!("issue-{}", issue.number)),
                "",
                Tap::Issue(i),
            )
            .aria_label(format!(
                "Use issue {}: {}. {about}",
                issue.number, issue.title
            ))
            .when(i < 9, |b| b.aria_keyshortcuts(format!("Control+{}", i + 1)));
            body = body.child(separator()).child(
                item.gap_3()
                    .py_2()
                    .w_full()
                    .font_weight(FontWeight::NORMAL)
                    .child(label(format!("{}", issue.number), 13., MUTED))
                    .child(
                        col()
                            .min_w_0()
                            .flex_1()
                            .child(heading(&issue.title, 14.).truncate())
                            .child(hint(about).truncate()),
                    ),
            );
        }
        Some(body)
    }
}
