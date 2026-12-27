//! How the next run works: one change, a goal split into parts, or a shift in
//! which Formation finds the work itself. Also the checks its owner requires.
use super::{view::hint, *};

const MOST: [u32; 5] = [3, 6, 12, 18, 24];
const MINUTES: [u32; 5] = [60, 120, 240, 480, 0];
const LOOK_FOR: &str = "Find and fix what matters most in this project.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Plan {
    /// Split the goal into parts.
    pub split: bool,
    /// Formation finds the work.
    pub find: bool,
    most: u32,
    minutes: u32,
    /// It starts what it finds without asking first.
    alone: bool,
    /// The granted checks of the chosen project, and which the owner requires.
    must: Vec<(String, bool)>,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            split: false,
            find: false,
            most: 6,
            minutes: 120,
            alone: false,
            must: vec![],
        }
    }
}

fn next(options: &[u32], now: u32) -> u32 {
    let at = options.iter().position(|o| *o == now);
    options[at.map_or(0, |at| (at + 1) % options.len())]
}

fn hours(minutes: u32) -> String {
    match minutes {
        0 => "no limit".into(),
        60 => "1 hour".into(),
        n => format!("{} hours", n / 60),
    }
}

impl Plan {
    /// The policy a new run starts with. More work has more to ask about.
    pub(super) fn policy(&self) -> wb::Policy {
        let must = self.must.iter().filter(|(_, on)| *on);
        let policy = wb::Policy {
            must: must.map(|(name, _)| name.clone()).collect(),
            ..wb::Policy::default()
        };
        if self.find {
            wb::Policy {
                shift: Some(wb::Shift {
                    most: self.most,
                    minutes: self.minutes,
                }),
                consults: self.requests(),
                preapproved: self.alone,
                ..policy
            }
        } else if self.split {
            wb::Policy {
                parts: 6,
                consults: 48,
                ..policy
            }
        } else {
            policy
        }
    }

    /// Enough to look, make each improvement and correct some of them.
    fn requests(&self) -> u32 {
        (self.most * 8 + 8).min(wb::MAX_SHIFT_CONSULTS)
    }

    /// The goal to use when the owner wrote none.
    pub(super) fn aim(&self, written: &str) -> String {
        if self.find && written.is_empty() {
            LOOK_FOR.into()
        } else {
            written.into()
        }
    }

    /// Why this cannot start, if it cannot.
    pub(super) fn refuses(&self, reviewed: bool) -> Option<&'static str> {
        (self.find && self.alone && !reviewed).then_some(
            "Choose who reviews first. Work that starts by itself needs a second opinion.",
        )
    }

    /// Take the names of a project's granted checks. A choice stays with a
    /// check that is still there.
    pub(super) fn checks(&mut self, names: Vec<String>) {
        let before = std::mem::take(&mut self.must);
        self.must = names
            .into_iter()
            .map(|name| {
                let on = before.iter().any(|(n, on)| *on && *n == name);
                (name, on)
            })
            .collect();
    }

    pub(super) fn tap(&mut self, tap: Tap) -> String {
        match tap {
            Tap::Split => {
                self.split = !self.split;
                self.find = false;
                if self.split {
                    "The goal will be split into parts. You approve them before any starts.".into()
                } else {
                    "The goal will be one run.".into()
                }
            }
            Tap::Find => {
                self.find = !self.find;
                self.split = false;
                if self.find {
                    format!("Formation will look for the work itself. {}", self.said())
                } else {
                    "The goal will be one run.".into()
                }
            }
            Tap::Most => {
                self.most = next(&MOST, self.most);
                self.said()
            }
            Tap::Minutes => {
                self.minutes = next(&MINUTES, self.minutes);
                self.said()
            }
            Tap::Alone => {
                self.alone = !self.alone;
                self.said()
            }
            Tap::Must(i) => match self.must.get_mut(i) {
                Some((name, on)) => {
                    *on = !*on;
                    if *on {
                        format!("Check {name} must pass after every change.")
                    } else {
                        format!("Check {name} counts when the criteria name it.")
                    }
                }
                None => String::new(),
            },
            _ => String::new(),
        }
    }

    fn said(&self) -> String {
        format!(
            "It tries up to {} improvements{} and makes at most {} model requests. {}",
            self.most,
            match self.minutes {
                0 => String::new(),
                n => format!(", starts none after {}", hours(n)),
            },
            self.requests(),
            if self.alone {
                "It starts what it finds without asking you."
            } else {
                "You approve what it finds before anything is written."
            }
        )
    }
}

impl Panel {
    pub(super) fn plan_card(&self, cx: &Context<Self>) -> Div {
        let plan = &self.plan;
        let on = |on: bool| if on { "on" } else { "off" };
        let mut body = col().gap_2().child(
            row()
                .flex_wrap()
                .gap_3()
                .child(
                    view::button(
                        cx,
                        "find",
                        format!("Find the work itself: {}   Ctrl F", on(plan.find)),
                        Tap::Find,
                        plan.find,
                    )
                    .aria_keyshortcuts("Control+F"),
                )
                .child(
                    view::button(
                        cx,
                        "split",
                        format!("Split into parts: {}   Ctrl S", on(plan.split)),
                        Tap::Split,
                        plan.split,
                    )
                    .aria_keyshortcuts("Control+S"),
                )
                .child(hint(if plan.find {
                    "Formation looks for faults and gaps, makes one improvement at a time and leaves out what does not stand."
                } else if plan.split {
                    "For a larger goal. A model proposes up to 6 parts and you approve them."
                } else {
                    "One run, for a change that fits one step."
                })),
        );
        if plan.find {
            let said = plan.said();
            body = body.child(
                card()
                    .p_3()
                    .gap_2()
                    .child(hint(
                        "Say what to look for above, or leave it empty to let Formation judge.",
                    ))
                    .child(
                        row()
                            .flex_wrap()
                            .gap_2()
                            .child(view::button(
                                cx,
                                "most",
                                format!("Improvements: up to {}", plan.most),
                                Tap::Most,
                                false,
                            ))
                            .child(view::button(
                                cx,
                                "minutes",
                                format!("Time: {}", hours(plan.minutes)),
                                Tap::Minutes,
                                false,
                            ))
                            .child(view::button(
                                cx,
                                "alone",
                                format!("Start without asking me: {}", on(plan.alone)),
                                Tap::Alone,
                                plan.alone,
                            )),
                    )
                    .child(view::spoken(
                        div().child(label(&said, 13., MUTED)),
                        "runs-plan",
                        said.clone(),
                    )),
            );
        }
        if !plan.must.is_empty() {
            let mut names = row().flex_wrap().gap_2().child(hint(if plan.find {
                "A check that passes now must go on passing. Also require:"
            } else {
                "Must pass after the change, whatever else is measured:"
            }));
            for (i, (name, on)) in plan.must.iter().enumerate() {
                names = names.child(
                    view::button(
                        cx,
                        gpui::SharedString::from(format!("must-{i}")),
                        if *on {
                            format!("{name}: required")
                        } else {
                            name.clone()
                        },
                        Tap::Must(i),
                        *on,
                    )
                    .aria_label(format!(
                        "Require check {name}, {}",
                        if *on { "on" } else { "off" }
                    )),
                );
            }
            body = body.child(names);
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plan_the_window_can_make_is_one_the_worker_takes() {
        let mut plan = Plan::default();
        plan.checks(vec!["unit".into(), "style".into()]);
        assert_eq!(plan.policy(), wb::Policy::default());
        plan.tap(Tap::Must(1));
        assert_eq!(plan.policy().must, ["style"]);
        // The choice stays with the check when the grant changes.
        plan.checks(vec!["style".into(), "fresh".into()]);
        assert_eq!(plan.policy().must, ["style"]);
        plan.tap(Tap::Split);
        assert!(plan.policy().parts > 0 && plan.aim("").is_empty());
        plan.tap(Tap::Find);
        assert!(!plan.split && wb::valid_goal(&plan.aim("")) && plan.aim("Speed.") == "Speed.");
        for _ in MOST {
            for _ in MINUTES {
                for _ in 0..2 {
                    assert_eq!(wb::validate_policy(&plan.policy()), Ok(()));
                    assert_eq!(plan.refuses(false).is_some(), plan.alone);
                    assert_eq!(plan.refuses(true), None);
                    plan.tap(Tap::Alone);
                }
                plan.tap(Tap::Minutes);
            }
            plan.tap(Tap::Most);
        }
    }
}
