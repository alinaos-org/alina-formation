//! Read-only evaluation of earlier paired advice on later, unseen questions.
use super::*;
use protocol::{ReplayComparison, ReplayReport, ReplayRow};

const PAGE_SIZE: usize = 4;

#[derive(Clone, Copy)]
pub enum ViewChange {
    Speed(bool),
    Earlier(u8),
    Task(Option<TaskKind>),
    Page(usize),
}

pub(super) struct Panel {
    report: ReplayReport,
    speed: bool,
    limit: u8,
    task: Option<TaskKind>,
    page: usize,
}

impl Panel {
    fn supports(&self, limit: u8) -> bool {
        limit == 0
            || self
                .report
                .rows
                .iter()
                .any(|r| r.windows.iter().any(|w| w.limit == limit))
    }

    fn rows(&self) -> impl Iterator<Item = &ReplayRow> {
        self.report
            .rows
            .iter()
            .filter(|r| self.task.is_none_or(|t| r.task == t))
    }
    fn pages(&self) -> usize {
        self.rows().count().div_ceil(PAGE_SIZE).max(1)
    }
}

impl Dashboard {
    pub(in crate::local::reviews) fn replaying(&self) -> bool {
        self.replay.is_some()
    }
    pub(in crate::local::reviews) fn change_view(&mut self, change: ViewChange) {
        if let Some(p) = &mut self.replay {
            match change {
                ViewChange::Speed(s) => p.speed = s,
                ViewChange::Earlier(n) => p.limit = if p.supports(n) { n } else { 0 },
                ViewChange::Task(t) => {
                    p.task = t;
                    p.page = 0;
                }
                ViewChange::Page(i) => p.page = i.min(p.pages() - 1),
            }
            self.focus_pending = true;
        }
    }
}

impl Review {
    pub(in crate::local) fn show_replay(&mut self, report: ReplayReport) {
        if let Screen::Scores(d) = &mut self.screen
            && d.report.project == report.project
            && d.matrix.is_none()
            && d.detail.is_none()
        {
            if let Some(p) = &mut d.replay {
                p.report = report;
                if !p.supports(p.limit) {
                    p.limit = 0;
                }
                p.page = p.page.min(p.pages() - 1);
            } else {
                d.replay = Some(Box::new(Panel {
                    report,
                    speed: false,
                    limit: 0,
                    page: 0,
                    task: d
                        .report
                        .task
                        .filter(|t| !matches!(t, TaskKind::General | TaskKind::Mixed)),
                }));
            }
            d.focus_pending = true;
        }
    }
}

fn results(name: &str, r: &ReplayComparison, total: u32) -> Div {
    let seen = r.wins + r.losses + r.ties;
    let detail = if seen == 0 {
        label("Unmeasured", 13., MUTED)
    } else {
        row()
            .gap_2()
            .child(
                label(r.wins.to_string(), 14., ACCENT)
                    .w(px(38.))
                    .text_right(),
            )
            .child(
                label(r.losses.to_string(), 14., Tone::Warm)
                    .w(px(38.))
                    .text_right(),
            )
            .child(label(r.ties.to_string(), 14., INK).w(px(38.)).text_right())
            .child(
                label((total - seen).to_string(), 14., MUTED)
                    .w(px(48.))
                    .text_right(),
            )
    };
    row()
        .flex_wrap()
        .child(label(name, 14., INK))
        .child(spacer())
        .child(detail)
}

impl Desktop {
    pub(super) fn replay_body(
        &self,
        p: &Panel,
        focus: &FocusHandle,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let report = &p.report;
        let count = p.rows().count();
        let pages = p.pages();
        let title = if p.speed { "Speed" } else { "Quality" };
        let scope = if report.truncated { "latest " } else { "" };
        let task = p.task.map_or("All tasks", TaskKind::name);
        let update = |change| action(A::ReplayView(change));
        let caption = format!("{scope}{} chats   ·   90 days", report.chats);
        let limit = if p.limit == 0 {
            "All earlier questions".to_owned()
        } else {
            format!("At most {} earlier questions", p.limit)
        };
        body=body.child(row().flex_wrap()
            .child(heading("Replay history",24.).id(focus).role(Role::Group)
                .track_focus(focus).focus_visible(|d|d.bg(rgb(ACCENT_SOFT)))
                .aria_label(format!("Replay history. {title}. {task}. {caption}. {limit}. {count} comparisons. Page {} of {pages}. Only prior questions and ratings available then inform each prediction. Current ratings score the result. No provider contact.", p.page+1)))
            .child(spacer()).child(tag(caption,MUTED)))
            .child(label("After 8 distinct questions, predict the next one using ratings available then. Current ratings score the result. Each chat can appear in several pairs.",14.,MUTED));
        let mut pick = row().flex_wrap();
        for (name, speed) in [("Quality", false), ("Speed", true)] {
            pick = pick.child(
                self.review_button(
                    cx,
                    format!("replay-{name}"),
                    name,
                    p.speed == speed,
                    update(ViewChange::Speed(speed)),
                )
                .aria_label(format!(
                    "Review {name} suggestions{}",
                    if p.speed == speed { ", selected" } else { "" }
                )),
            );
        }
        pick = pick.child(spacer());
        for filter in std::iter::once(None).chain(
            TaskKind::ALL
                .into_iter()
                .filter(|t| !matches!(t, TaskKind::General | TaskKind::Mixed))
                .map(Some),
        ) {
            let name = filter.map_or("All tasks", TaskKind::name);
            let active = p.task == filter;
            pick = pick.child(
                self.review_button(
                    cx,
                    format!("replay-task-{name}"),
                    name,
                    active,
                    update(ViewChange::Task(filter)),
                )
                .aria_label(format!(
                    "Replay {name}{}",
                    if active { ", selected" } else { "" }
                )),
            );
        }
        body = body.child(pick);
        if p.supports(16) {
            let mut controls = row().flex_wrap().child(heading("Earlier questions", 14.));
            for (n, name) in [(0, "All"), (32, "Last 32"), (16, "Last 16")] {
                if p.supports(n) {
                    controls = controls.child(
                        self.review_button(
                            cx,
                            format!("replay-window-{n}"),
                            name,
                            p.limit == n,
                            update(ViewChange::Earlier(n)),
                        )
                        .aria_label(format!(
                            "Use {name} earlier questions per pair for replay only. {}",
                            if p.limit == n { "Selected." } else { "" }
                        )),
                    );
                }
            }
            body = body.child(controls.child(label(
                "Same test questions. Routing stays unchanged.",
                13.,
                MUTED,
            )));
        }
        body = body.child(separator());
        let context = if p.speed {
            "Speed uses a 20% margin. Smaller differences tie."
        } else {
            "Quality uses personal ratings or exact integer checks."
        };
        let mut nav = row()
            .flex_wrap()
            .child(label(context, 14., INK))
            .child(spacer());
        if p.page > 0 {
            nav = nav.child(self.review_button(
                cx,
                "replay-prev",
                "‹ Previous",
                false,
                update(ViewChange::Page(p.page - 1)),
            ));
        }
        if count > 0 {
            nav = nav.child(label(format!("Page {} of {pages}", p.page + 1), 13., MUTED));
        }
        if p.page + 1 < pages {
            nav = nav.child(self.review_button(
                cx,
                "replay-next",
                "Next ›",
                false,
                update(ViewChange::Page(p.page + 1)),
            ));
        }
        body = body.child(nav);
        if count == 0 {
            body=body.child(card().p_5().gap_2().child(heading("No later questions to test",18.))
                .child(label("Choose another task or compare the same two model versions on at least nine distinct questions of one task type. Start a fresh chat for each question.",14.,INK)));
        }
        let mut cards = vec![];
        for (i, r) in p
            .rows()
            .skip(p.page * PAGE_SIZE)
            .take(PAGE_SIZE)
            .enumerate()
        {
            cards.push(self.replay_card(i, r, p, cx));
            if cards.len() == 2 {
                body = body.child(self.columns(window, std::mem::take(&mut cards)));
            }
        }
        if !cards.is_empty() {
            body = body.child(self.columns(window, cards));
        }
        body.child(label(format!("{} pairs with eight or fewer questions are excluded. “Other alone” counts times only the alternative finished. Earlier quotas are unknown. No model calls.", report.cold_groups),13.,MUTED))
    }

    fn replay_card(&self, index: usize, r: &ReplayRow, p: &Panel, cx: &Context<Self>) -> Div {
        let speed = p.speed;
        let full = if speed { &r.speed } else { &r.quality };
        let window = r.windows.iter().find(|w| w.limit == p.limit);
        let (t, changed, withheld) = match window {
            Some(w) if speed => (&w.speed, w.speed_changed, w.withheld),
            Some(w) => (&w.quality, w.quality_changed, w.withheld),
            None => (full, 0, r.withheld),
        };
        let total = t.suggested.iter().sum::<u32>();
        let name = r.task.name();
        let mut content = card().p_4().gap_2().child(
            row()
                .flex_wrap()
                .child(heading(name, 17.))
                .child(spacer())
                .child(tag(format!("{} matched", r.matched), MUTED)),
        );
        let mut summary = format!("{name}. {} distinct questions.", r.matched);
        for (i, (origin, m)) in r.models.iter().enumerate() {
            let model = format!("{}   /   {}", origin.label(), m.version_label());
            let value = format!("Suggested {}×", t.suggested[i]);
            summary.push_str(&format!(" {model}, {value}."));
            content = content.child(
                row()
                    .child(label(origin.label(), 14., color(*origin)).flex_shrink_0())
                    .child(model_label(m, 14., color(*origin)))
                    .child(spacer())
                    .child(label(value, 13., INK).flex_shrink_0()),
            );
        }
        let text = format!(
            "Suggestions   {total}/{}   ·   Completed   {}   ·   Other alone   {}",
            r.opportunities, t.completed, t.missed_completion
        );
        summary.push_str(&format!(" {total} suggestions on {} new questions. {} completed. {} times only the alternative completed.",r.opportunities,t.completed,t.missed_completion));
        content = content.child(separator().my_1());
        if p.limit != 0 {
            let note = if window.is_none() {
                format!(
                    "At most {} earlier questions here. Same evidence as All.",
                    p.limit
                )
            } else {
                format!(
                    "{changed} of {} predictions changed from All, including abstentions.",
                    r.opportunities
                )
            };
            summary.push_str(&format!(" {note}"));
            content = content.child(label(note, 13., if changed > 0 { GOOD } else { MUTED }));
        }
        if !speed && withheld > 0 {
            let note = format!(
                "Later feedback excluded on {} of {} questions.",
                withheld, r.opportunities
            );
            summary.push(' ');
            summary.push_str(&note);
            content = content.child(label(note, 13., MUTED));
        }
        if total == 0 {
            content = content.child(heading("No clear lead", 16.)).child(label(
                format!(
                    "The evidence rules withheld a suggestion on all {} later questions.",
                    r.opportunities
                ),
                14.,
                MUTED,
            ));
        } else {
            content = content.child(label(text, 14., INK)).child(
                row()
                    .child(label("Outcome", 12., MUTED))
                    .child(spacer())
                    .children(
                        [("Win", 38.), ("Loss", 38.), ("Tie", 38.), ("No data", 48.)]
                            .into_iter()
                            .map(|(k, w)| label(k, 12., MUTED).w(px(w)).text_right()),
                    ),
            );
            for (name, measure) in [
                ("Rated useful", &t.ratings),
                ("Integer checks", &t.checks),
                ("20% faster", &t.timing),
            ] {
                content = content.child(results(name, measure, total));
                summary.push_str(&format!(
                    " {name}. {} wins, {} losses, {} ties, {} unmeasured.",
                    measure.wins,
                    measure.losses,
                    measure.ties,
                    total - measure.wins - measure.losses - measure.ties
                ));
            }
        }
        // A good quality recommendation can still be slower. Keep the last
        // loss on each measure reachable, with the selected priority first.
        let mut losses = [
            (t.ratings.last_loss, "rating loss"),
            (t.checks.last_loss, "integer mismatch"),
            (t.latest_missed, "missed completion"),
            (t.timing.last_loss, "slower response"),
        ];
        if speed {
            losses.rotate_right(1);
        }
        let group = self
            .review_surface(div(), format!("replay-result-{index}"), cx)
            .role(Role::Group)
            .focusable()
            .tab_stop(true)
            .p_1()
            .rounded(theme::corner(1.6))
            .focus_visible(|s| s.bg(rgb(Tone::Focus)))
            .aria_label(summary)
            .child(content);
        let mut links = row().flex_wrap().gap_1();
        for (metric, (id, why)) in losses.into_iter().enumerate() {
            let Some(id) = id else { continue };
            links = links.child(
                self.review_button(
                    cx,
                    format!("replay-open-{index}-{metric}"),
                    format!("Open last {why}   ›"),
                    false,
                    Chat(LocalAction::Open(id)),
                )
                .aria_label(format!("Open question {id}, {why}."))
                .mt_1(),
            );
        }
        col().child(group).child(links)
    }
}
