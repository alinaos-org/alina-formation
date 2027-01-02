//! How the next run works: one change, a goal split into parts, or a shift in
//! which Formation finds the work itself. Also the checks its owner requires.
use super::{
    view::{WARN, hint},
    *,
};

const MOST: [u32; 5] = [3, 6, 12, 18, 24];
const MINUTES: [u32; 5] = [60, 120, 240, 480, 0];
/// Days between repeats. 0 does not repeat.
const EVERY: [u32; 3] = [0, 1, 7];
const HOURS: [u32; 6] = [2, 6, 9, 12, 18, 22];
const LOOK_FOR: &str = "Find and fix what matters most in this project.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Plan {
    /// Split the goal into parts.
    pub split: bool,
    /// Formation finds the work.
    pub find: bool,
    /// Give the goal to several models at once, and to which.
    pub race: bool,
    racers: Vec<wb::Advisor>,
    most: u32,
    minutes: u32,
    /// It starts what it finds without asking first.
    alone: bool,
    days: u32,
    hour: u32,
    /// The granted checks of the chosen project, and which the owner requires.
    must: Vec<(String, bool)>,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            split: false,
            find: false,
            race: false,
            racers: vec![],
            most: 6,
            minutes: 120,
            alone: false,
            days: 0,
            hour: HOURS[0],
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
    pub(super) fn splits(&self) -> bool {
        self.split && !self.find
    }

    pub(super) fn finds(&self) -> bool {
        self.find
    }

    /// The policy a new run starts with, before who may be asked. More work has more to ask about.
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
        } else if self.race {
            wb::Policy {
                consults: policy.race_wants(self.racers.len()),
                race: self.racers.clone(),
                ..policy
            }
        } else {
            policy
        }
    }

    /// The limits of one goal from a private session. It is one run, whatever
    /// this window would start next.
    pub(super) fn spoken(&self) -> wb::Policy {
        wb::Policy {
            must: self.policy().must,
            ..wb::Policy::default()
        }
    }

    /// When it repeats, if it does.
    pub(super) fn every(&self) -> Option<wb::Every> {
        (self.find && self.days > 0).then_some(wb::Every {
            days: self.days,
            at: self.hour * 60,
        })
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
        if self.race && !(2..=wb::MAX_RACE).contains(&self.racers.len()) {
            return Some("Choose 2 to 4 models for the race first.");
        }
        (self.find && self.alone && !reviewed).then_some(
            "Choose who reviews first. Work that starts by itself needs a second opinion.",
        )
    }

    /// Turn a race on or off, or take a model into it or out of it.
    pub(super) fn enter(&mut self, tap: Tap, team: setup::Team) -> String {
        let offered = team.racers();
        match tap {
            Tap::Race => {
                self.race = !self.race;
                (self.find, self.split) = (false, false);
                self.only(team);
                if self.race && self.racers.len() < 2 {
                    // Who answers and who reviews are a fair first pair.
                    let named = [Some(team.answers()), team.reviews()];
                    let named = named.into_iter().flatten();
                    for a in named.chain(offered.iter().map(|(_, a)| a.clone())) {
                        if self.racers.len() < 2
                            && a.client != wb::Client::Auto
                            && !self.racers.contains(&a)
                        {
                            self.racers.push(a);
                        }
                    }
                }
            }
            Tap::Racer(i) => {
                let Some((_, one)) = offered.into_iter().find(|(at, _)| *at == i) else {
                    return String::new();
                };
                if let Some(at) = self.racers.iter().position(|a| *a == one) {
                    self.racers.remove(at);
                } else if self.racers.len() == wb::MAX_RACE {
                    return "At most 4 models can race. Take one out first.".into();
                } else {
                    self.racers.push(one);
                }
            }
            _ => {}
        }
        if self.race {
            self.entered()
        } else {
            "The goal will be one run.".into()
        }
    }

    /// Keep only models that can still be offered, so that an account that
    /// was turned off takes its models along.
    pub(super) fn only(&mut self, team: setup::Team) {
        let offered = team.racers();
        self.racers.retain(|a| offered.iter().any(|(_, o)| o == a));
    }

    fn entered(&self) -> String {
        if let Some(why) = self.refuses(true) {
            return why.into();
        }
        let policy = self.policy();
        format!(
            "{} each make the change in a copy of their own. Formation runs the same checks on each and keeps the best one that passes. It makes at most {} model requests in all.",
            policy.racing(),
            policy.consults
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
                (self.find, self.race) = (false, false);
                if self.split {
                    "The goal will be split into parts. You approve them before any starts.".into()
                } else {
                    "The goal will be one run.".into()
                }
            }
            Tap::Find => {
                self.find = !self.find;
                (self.split, self.race) = (false, false);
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
            Tap::Every => {
                self.days = next(&EVERY, self.days);
                self.said()
            }
            Tap::Hour => {
                self.hour = next(&HOURS, self.hour);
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
            "It tries up to {} improvements{} and makes at most {} model requests. {}{}",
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
            },
            self.every().map_or_else(String::new, |e| format!(
                " It repeats {}, once the project has a new commit.",
                e.say()
            ))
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
                .child(
                    view::button(
                        cx,
                        "race",
                        format!("Race several models: {}   Ctrl Y", on(plan.race)),
                        Tap::Race,
                        plan.race,
                    )
                    .aria_keyshortcuts("Control+Y"),
                )
                .child(hint(if plan.race {
                    "Each model makes the whole change in its own copy, and the best tested one is kept."
                } else if plan.find {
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
                            ))
                            .child(
                                view::button(
                                    cx,
                                    "every",
                                    match plan.days {
                                        0 => "Repeat: no   Ctrl Shift F",
                                        1 => "Repeat: every day   Ctrl Shift F",
                                        _ => "Repeat: every week   Ctrl Shift F",
                                    },
                                    Tap::Every,
                                    plan.days > 0,
                                )
                                .aria_keyshortcuts("Control+Shift+F"),
                            )
                            .children((plan.days > 0).then(|| {
                                view::button(
                                    cx,
                                    "hour",
                                    format!("At {:02}:00", plan.hour),
                                    Tap::Hour,
                                    false,
                                )
                            })),
                    )
                    .child(view::spoken(
                        div().child(label(&said, 13., MUTED)),
                        "runs-plan",
                        said.clone(),
                    )),
            );
        }
        if plan.race {
            let mut models = row().flex_wrap().gap_2();
            for (i, one) in self.setup.team.racers() {
                let place = plan.racers.iter().position(|a| *a == one);
                let paid = one.client.metered().is_some();
                models = models.child(
                    view::button(
                        cx,
                        gpui::SharedString::from(format!("racer-{i}")),
                        if paid {
                            format!("{} · costs money", one.label())
                        } else {
                            one.label()
                        },
                        Tap::Racer(i),
                        place.is_some(),
                    )
                    .aria_label(format!(
                        "Race {}{}{}",
                        one.label(),
                        if paid { ", costs money" } else { "" },
                        if place.is_some() { ", chosen" } else { "" }
                    )),
                );
            }
            let said = plan.entered();
            let paid = plan.racers.iter().any(|a| a.client.metered().is_some());
            body = body.child(
                card()
                    .p_3()
                    .gap_2()
                    .child(hint("Choose 2 to 4 models:"))
                    .child(models)
                    .child(view::spoken(
                        div().child(label(&said, 13., if paid { WARN } else { MUTED })),
                        "runs-race-plan",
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
        assert_eq!(plan.every(), None);
        plan.tap(Tap::Every);
        for _ in HOURS {
            assert!(plan.every().unwrap().valid());
            plan.tap(Tap::Hour);
        }
        // Only a shift repeats from here.
        plan.tap(Tap::Find);
        assert_eq!(plan.every(), None);
    }

    #[test]
    fn a_race_names_two_to_four_models_that_can_be_asked() {
        let team = setup::Team::complete();
        let mut plan = Plan::default();
        plan.enter(Tap::Race, team);
        // The two the owner already named come first.
        let policy = plan.policy();
        assert_eq!(policy.race, [team.answers(), team.reviews().unwrap()]);
        assert_eq!(wb::validate_policy(&policy), Ok(()));
        assert!(plan.refuses(false).is_none());
        plan.enter(Tap::Racer(1), team);
        assert!(plan.refuses(true).is_some());
        for i in [1, 3, 5, 0] {
            plan.enter(Tap::Racer(i), team);
        }
        assert_eq!(plan.policy().race.len(), wb::MAX_RACE);
        assert_eq!(wb::validate_policy(&plan.policy()), Ok(()));
        // An account that is off offers nobody, and takes its models along.
        let mut paid = team;
        paid.allow(wb::Provider::ALL.map(|p| p == wb::Provider::Anthropic));
        plan.enter(Tap::Racer(5), paid);
        plan.enter(Tap::Racer(7), paid);
        assert!(plan.entered().contains("costs money"));
        plan.only(team);
        assert_eq!(plan.policy().race.len(), 3);
        plan.enter(Tap::Racer(7), team);
        assert_eq!(plan.policy().race.len(), 3);
        // It is one change, so the other ways to work end it.
        plan.tap(Tap::Split);
        assert!(!plan.race && plan.policy().race.is_empty());
        assert!(plan.spoken().race.is_empty());
    }

    #[test]
    fn the_read_after_a_refusal_leaves_the_status_line_alone() {
        assert!(Then::after(true) == Then::Keep);
        assert!(Then::after(false) == Then::Hush);
        assert!(!Then::Keep.shows_run());
        assert!(Then::Say.shows_run() && Then::Hush.shows_run());
    }

    #[test]
    fn a_driver_advances_only_its_own_run_or_the_part_at_work() {
        assert!(drives(Some("a"), "a", None));
        assert!(drives(Some("a"), "a", Some("b")));
        assert!(drives(Some("b"), "a", Some("b")));
        assert!(!drives(Some("c"), "a", Some("b")));
        assert!(!drives(Some("c"), "a", None));
        assert!(!drives(None, "a", None));
        assert!(!drives(None, "a", Some("b")));
    }

    #[test]
    fn another_run_shows_none_of_the_drivers_progress() {
        let doing = ["Testing the change.".to_owned()];
        let checking = ("unit".to_owned(), 7);
        let plain = [format!("Formation is {}.", wb::Stage::Test.doing())];
        let other = progress(false, &doing, Some(&checking), wb::Stage::Test);
        assert_eq!(other, plain);
        let own = progress(true, &doing, Some(&checking), wb::Stage::Test);
        let check = "Check unit has been running for 7 s.";
        assert_eq!(own, ["Testing the change.", check]);
        assert_eq!(progress(true, &[], None, wb::Stage::Test), plain);
        assert_eq!(progress(false, &doing, None, wb::Stage::Test), plain);
    }

    #[test]
    fn a_begun_run_is_opened_by_its_stages_only_until_it_has_been_shown() {
        let mut unshown = Unshown::default();
        // Resume, Consult and Approve begin nothing, so their stages open nothing.
        assert!(!unshown.wants("a"));
        unshown.made("a");
        assert!(unshown.wants("a") && !unshown.wants("b"));
        // Another run on screen does not count. A read that failed is asked again.
        unshown.seen("b");
        assert!(unshown.wants("a"));
        // Once shown, going back to the list stays there.
        unshown.seen("a");
        assert!(!unshown.wants("a"));
    }

    #[test]
    fn only_the_run_this_window_started_is_offered_a_client_and_only_once() {
        let mut unasked = Unasked::default();
        // A refused Begin names no run, so no run is offered anything.
        assert!(!unasked.take("a"));
        unasked.made("a");
        // Another run opened meanwhile neither gets the offer nor uses it up.
        assert!(!unasked.take("b"));
        assert!(unasked.take("a"));
        assert!(!unasked.take("a"));
    }
}
