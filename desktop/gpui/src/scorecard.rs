//! A read-only view of the active project. Preference edits live beside answers.
use super::*;
use ReviewAction as A;
use protocol::{ModelScore, Preference, RateEstimate, ScorePeriod, ScoreReport, TaskKind};
#[path = "replay.rs"]
mod replay;
#[path = "route_log.rs"]
mod route_log;
pub use replay::ViewChange;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    Useful,
    Completed,
    ResponseTime,
    Checks,
    Citations,
    Retries,
}
impl Measure {
    const ALL: [Self; 6] = [
        Self::Useful,
        Self::Completed,
        Self::ResponseTime,
        Self::Checks,
        Self::Citations,
        Self::Retries,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Useful => "Rated useful",
            Self::Completed => "Completed",
            Self::ResponseTime => "Response time",
            Self::Checks => "Integer checks",
            Self::Citations => "Cited answers",
            Self::Retries => "Retries",
        }
    }
}

pub(super) struct Dashboard {
    pub(super) report: Box<ScoreReport>,
    detail: Option<usize>,
    matrix: Option<Measure>,
    route_page: Option<usize>,
    replay: Option<Box<replay::Panel>>,
    focus: FocusHandle,
    focus_pending: bool,
}

impl Dashboard {
    pub(super) fn select(&mut self, index: Option<usize>) {
        self.matrix = None;
        self.replay = None;
        self.route_page = None;
        self.detail = index.filter(|&i| i < self.report.rows.len());
        self.focus_pending = true;
    }
    pub(super) fn details_open(&self) -> bool {
        self.detail.is_some()
            || self.matrix.is_some()
            || self.replay.is_some()
            || self.route_page.is_some()
    }
    pub(super) fn compare(&mut self, measure: Measure) {
        if self.report.task.is_none()
            && self.detail.is_none()
            && self.replay.is_none()
            && self.route_page.is_none()
        {
            self.matrix = Some(measure);
            self.focus_pending = true;
        }
    }
}

impl Review {
    pub(in crate::local) fn show_scores(
        &mut self,
        report: Box<ScoreReport>,
        cx: &mut Context<Desktop>,
    ) {
        // Filters and refresh retain the exact model, even if sorting changed.
        let detail = match &self.screen {
            Screen::Scores(old) if old.report.project == report.project => {
                old.detail.and_then(|i| {
                    let selected = &old.report.rows[i];
                    report
                        .rows
                        .iter()
                        .position(|r| r.origin == selected.origin && r.model == selected.model)
                })
            }
            _ => None,
        };
        let matrix = match &self.screen {
            Screen::Scores(old)
                if report.task.is_none() && old.report.project == report.project =>
            {
                old.matrix
            }
            _ => None,
        };
        let route_page=matches!(&self.screen, Screen::Scores(old) if old.report.project==report.project && old.route_page.is_some()).then_some(0);
        self.screen = Screen::Scores(Box::new(Dashboard {
            report,
            detail,
            matrix,
            route_page,
            replay: None,
            focus: cx.focus_handle().tab_stop(true),
            focus_pending: true,
        }));
    }
    pub(in crate::local) fn focus_scores(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Desktop>,
    ) {
        if let Screen::Scores(d) = &mut self.screen
            && std::mem::take(&mut d.focus_pending)
        {
            d.focus.focus(window, cx);
        }
    }
}

fn action(a: A) -> Action {
    Chat(LocalAction::Review(a))
}
fn count(n: u32, noun: &str) -> String {
    let suffix = if n == 1 { "" } else { "s" };
    format!("{n} {noun}{suffix}")
}
// A tag can refer to different installed weights over a project's lifetime.
// Keep the version visible even if the name must be shortened to fit.
fn model_label(model: &Model, size: f32, ink: u32) -> Div {
    row()
        .min_w_0()
        .child(label(&model.name, size, ink).min_w_0().truncate())
        .when(!model.digest.is_empty(), |line| {
            line.child(label(model.short_digest(8), size - 1., MUTED).flex_shrink_0())
        })
}

fn column_count(items: usize, max: usize) -> usize {
    // Keep the minimum row count but balance it, e.g. five cards use 3 + 2.
    let items = items.max(1);
    items.div_ceil(items.div_ceil(max))
}

fn time(ms: Option<u64>) -> String {
    match ms {
        None => "—".into(),
        Some(n) if n < 1000 => format!("{n} ms"),
        Some(n) => format!("{:.1} s", n as f64 / 1000.),
    }
}
fn median_range(range: Option<[u64; 2]>) -> String {
    match range {
        // Round outward so the displayed interval never understates its range.
        Some([a, b]) if a >= 1000 => {
            let tenths = |n: u64| format!("{}.{:01}", n / 10, n % 10);
            format!(
                "95% interval   {}–{} s",
                tenths(a / 100),
                tenths(b.div_ceil(100))
            )
        }
        Some([a, b]) if b >= 1000 => {
            let hi = b.div_ceil(100);
            format!("95% interval   {a} ms to {}.{} s", hi / 10, hi % 10)
        }
        Some([a, b]) => format!("95% interval   {a}–{b} ms"),
        None => "Need 6 timings for an interval".to_owned(),
    }
}
fn fraction(r: &RateEstimate) -> String {
    if r.total == 0 {
        "No data".into()
    } else {
        format!("{} / {}", r.hits, r.total)
    }
}
fn percent(hits: u32, total: u32) -> String {
    if total == 0 {
        "—".into()
    } else {
        format!("{:.0}%", 100. * hits as f64 / total as f64)
    }
}
pub(super) fn bar(hits: u32, total: u32, color: u32) -> Div {
    div()
        .w_full()
        .h(px(5.))
        .bg(rgb(EDGE))
        .rounded_sm()
        .when(total > 0, |d| {
            d.child(
                div()
                    .h_full()
                    .rounded_sm()
                    .bg(rgb(color))
                    .w(gpui::relative(hits as f32 / total as f32)),
            )
        })
}
pub(super) fn color(origin: Origin) -> u32 {
    match origin {
        Origin::Ollama => MINT,
        Origin::Codex => 0x94bcff,
        Origin::ClaudeCode => 0xffbd92,
        _ => 0xc6acff,
    }
}
fn metric(name: &str, value: String) -> Div {
    row()
        .flex_wrap()
        .child(label(name, 13., MUTED))
        .child(spacer())
        .child(heading(value, 14.))
}
fn spoken_rate(title: &str, rate: &RateEstimate) -> String {
    let range = rate.interval.map_or_else(
        || "No interval".to_owned(),
        |[a, b]| format!("95 percent interval {a} to {b} percent"),
    );
    format!("{title}. {}. {range}", fraction(rate))
}

fn interval(title: &str, r: &RateEstimate, accent: u32) -> Div {
    card()
        .p_4()
        .gap_2()
        .child(label(title, 14., INK))
        .child(
            row()
                .flex_wrap()
                .child(heading(percent(r.hits, r.total), 24.))
                .child(spacer())
                .child(label(fraction(r), 14., accent)),
        )
        .child(bar(r.hits, r.total, accent))
        .child(label(
            r.interval.map_or_else(
                || "No scored samples".into(),
                |[lo, hi]| format!("95% interval   {lo}–{hi}%"),
            ),
            13.,
            MUTED,
        ))
}
fn coverage(report: &ScoreReport, o: Origin) -> String {
    let Some(i) = Local::plan_index(o) else {
        return "Local compute".into();
    };
    let p = &report.subscriptions;
    let starts = p.starts[i];
    let limit = p.settings.daily[i];
    if p.blocked[i] || limit == Some(0) {
        "Paused".into()
    } else if limit.is_some_and(|n| starts >= n) {
        "Daily cap reached".into()
    } else if let Some(n) = limit {
        format!("Today   {starts} / {n} starts")
    } else {
        format!("Today   {starts} starts")
    }
}

impl Desktop {
    pub(in crate::local) fn rating_buttons(
        &self,
        t: &Turn,
        name: &str,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let saved = self.local.ratings.get(&t.id)?;
        if t.state != "complete" {
            return None;
        }
        let mut r = row().flex_wrap().gap_1();
        for (value, text) in [
            (Preference::Useful, "Useful"),
            (Preference::Missed, "Missed"),
        ] {
            let active = saved.preference == Some(value);
            let verb = if active { "Clear" } else { "Mark" };
            r = r.child(
                self.button(
                    cx,
                    format!("rating-{}-{text}", t.id),
                    if active {
                        format!("✓ {text}")
                    } else {
                        text.into()
                    },
                    active,
                    Chat(LocalAction::Rate(t.id, value)),
                )
                .aria_label(format!("{verb} {text} rating for {name} answer {}", t.id)),
            );
        }
        Some(r)
    }

    pub(super) fn score_body(
        &self,
        d: &Dashboard,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        if let Some(panel) = &d.replay {
            return self.replay_body(panel, &d.focus, body, window, cx);
        }
        let report = &d.report;
        let n = report.rows.len();
        let attempts: u32 = report.rows.iter().map(|m| m.completion.total).sum();
        let votes: u32 = report.rows.iter().map(|m| m.useful.total).sum();
        let title = if d.route_page.is_some() {
            "Confirmed routes".to_owned()
        } else if d.matrix.is_some() {
            "Performance by task".to_owned()
        } else if let Some(i) = d.detail {
            format!(
                "{}   /   {}",
                report.rows[i].origin.label(),
                report.rows[i].model.version_label()
            )
        } else {
            "Model performance".to_owned()
        };
        let caption = if d.route_page.is_some() {
            let total = report
                .routes
                .as_ref()
                .map_or(0, |r| r.modes.iter().map(|m| m.choices).sum::<u32>());
            count(total, "selection")
        } else if let Some(i) = d.detail {
            let m = &report.rows[i];
            format!(
                "{}   ·   {}",
                count(m.completion.total, "attempt"),
                count(m.useful.total, "rating")
            )
        } else {
            format!(
                "{}   ·   {}   ·   {}",
                count(n as u32, "model"),
                count(attempts, "attempt"),
                count(votes, "rating")
            )
        };
        let spoken_time = d
            .detail
            .map(|i| {
                let m = &report.rows[i];
                format!(
                    " Median {} from {} timed completions. {}. P90 {}.",
                    time(m.median_ms),
                    m.timings,
                    median_range(m.median_interval_ms),
                    time(m.p90_ms)
                )
            })
            .unwrap_or_default();
        // The heading stays mounted across replay and ordinary score views.
        // Reopening the scorecard starts a distinct focus lifetime.
        body=body.child(row().flex_wrap()
            .child(heading(&title,24.).min_w_0().max_w_full().id(&d.focus).role(Role::Group)
                .track_focus(&d.focus)
                .aria_label(format!("{title}. {caption}. Active project only. Ratings reflect preferences.{spoken_time}"))
                .focus_visible(|d| d.bg(rgb(GREEN))))
            .child(spacer())
            .when(!d.details_open() && report.routes.is_some(), |bar| bar.child(self.review_button(
                cx,"show-route-log","Confirmed routes",false,action(A::RouteLog(0))
            ).aria_label("Confirmed routes. Inspect the priority and outcome of earlier Auto route selections.")))
            .child(tag(caption,MINT)))
            .child(label(if d.route_page.is_some() {
                "Auto route selections you confirmed in this project. Only the selected answer counts. Manual comparisons and unsent previews are excluded."
            } else {
                "Saved answers in this project. Ratings reflect your preferences. Citations can also record disagreement."
            },14.,MUTED));
        let mut filters = row().flex_wrap();
        if let Some(measure) = d.matrix {
            for metric in Measure::ALL {
                filters = filters.child(
                    self.review_button(
                        cx,
                        format!("measure-{}", metric.label()),
                        metric.label(),
                        metric == measure,
                        action(A::ScoreByTask(metric)),
                    )
                    .aria_label(format!(
                        "Compare {} by task{}",
                        metric.label(),
                        if metric == measure { ", selected" } else { "" }
                    )),
                );
            }
        } else {
            filters = filters.child(label("TASK", 11., MUTED));
            for task in std::iter::once(None).chain(TaskKind::ALL.into_iter().map(Some)) {
                let name = task.map_or("All tasks", TaskKind::name);
                let active = report.task == task;
                filters = filters.child(
                    self.review_button(
                        cx,
                        format!("score-filter-{}", task.map_or("all", TaskKind::key)),
                        name,
                        active,
                        action(A::Scores(task, report.period)),
                    )
                    .aria_label(format!(
                        "Filter by {name}{}",
                        if active { ", selected" } else { "" }
                    )),
                );
            }
        }
        let mut periods = row().flex_wrap().flex_shrink_0();
        for (period, name) in [
            (ScorePeriod::Month, "30 days"),
            (ScorePeriod::Quarter, "90 days"),
            (ScorePeriod::All, "All time"),
        ] {
            let active = period == report.period;
            periods = periods.child(
                self.review_button(
                    cx,
                    format!("score-window-{name}"),
                    name,
                    active,
                    action(A::Scores(report.task, period)),
                )
                .aria_label(format!(
                    "Period {name}{}",
                    if active { ", selected" } else { "" }
                )),
            );
        }
        body = body
            .child(filters.child(spacer()).child(periods))
            .child(separator());
        if let Some(page) = d.route_page {
            return self.route_log(report.routes.as_ref(), page, body, window, cx);
        }
        if let Some(i) = d.detail {
            return self.score_detail(&report.rows[i], report, body, window, cx);
        }
        if let Some(metric) = d.matrix
            && n > 0
        {
            return self.task_table(report, metric, body, window, cx);
        }
        if n == 0 {
            body=body.child(card().p_6().gap_3()
                .child(heading("No measured answers here yet",20.))
                .child(label("Try another filter or run a chat. Choose Useful or Missed under a completed answer to record a preference.",15.,INK))
                .child(label("Imports, snapshots and private follow-ups are excluded. No client is contacted by this view.",14.,MUTED)));
        }
        let width =
            window.viewport_size().width - px(if self.show_sidebar(window) { 232. } else { 0. });
        let limit = if width >= px(1000.) {
            4
        } else if width > px(830.) {
            3
        } else if width > px(580.) {
            2
        } else {
            1
        };
        let across = column_count(n, limit);
        for (part, group) in report.rows.chunks(across).enumerate() {
            let mut cards = vec![];
            for (offset, m) in group.iter().enumerate() {
                let index = part * across + offset;
                let accent = color(m.origin);
                let score = &m.completion;
                let provider = m.origin.label();
                let available = coverage(report, m.origin);
                let mut panel = card()
                    .gap_2()
                    .p_4()
                    .child(
                        row()
                            .flex_wrap()
                            .child(label(provider, 15., accent).font_weight(FontWeight::SEMIBOLD))
                            .child(spacer())
                            .child(tag(&available, MUTED)),
                    )
                    .child(model_label(&m.model, 14., INK))
                    .child(separator().my_1())
                    .child(
                        row()
                            .flex_wrap()
                            .child(heading(percent(score.hits, score.total), 28.))
                            .child(label("complete", 13., MUTED)),
                    )
                    .child(bar(score.hits, score.total, accent))
                    .child(label(format!("{} attempts", fraction(score)), 13., MUTED))
                    .child(separator().my_1())
                    .child(metric("Median response", time(m.median_ms)))
                    .child(metric("Rated useful", fraction(&m.useful)))
                    .child(metric("Integer checks", fraction(&m.arithmetic)))
                    .child(metric("Cited answers", m.cited.to_string()))
                    .child(metric("Retry attempts", m.retries.to_string()))
                    .child(spacer());
                let description = format!(
                    "{provider} {}. {}. {} completed. {} timed, median {}. Useful {}. Arithmetic {}. Cited {}. Retries {}. Open details.",
                    m.model.version_label(),
                    available,
                    fraction(score),
                    m.timings,
                    time(m.median_ms),
                    fraction(&m.useful),
                    fraction(&m.arithmetic),
                    m.cited,
                    m.retries
                );
                panel = panel.child(
                    self.review_button(
                        cx,
                        format!("model-score-{index}"),
                        "Details & trends   ›",
                        false,
                        action(A::ScoreDetail(Some(index))),
                    )
                    .bg(rgb(0x242b33))
                    .aria_label(description),
                );
                cards.push(panel);
            }
            // Flex sizing accounts for the border and padding of every cell.
            cards.resize_with(across, || card().p_4().invisible());
            body = body.child(self.columns(window, cards));
        }
        body.child(label(format!("{} unsent   ·   {} with unknown dispatch   ·   Subscription starts are profile-wide for today (UTC).",report.not_sent, report.unknown),13.,MUTED))
            .child(label("One original attempt per answer. Stopped attempts are separate. Only comparable active times enter the response median. No paid fallback.",13.,MUTED))
    }

    fn score_detail(
        &self,
        m: &ModelScore,
        report: &ScoreReport,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let accent = color(m.origin);
        let mut summary = row()
            .flex_wrap()
            .child(tag(coverage(report, m.origin), accent))
            .child(tag(format!("{} interrupted", m.interrupted), MUTED))
            .child(tag(format!("{} truncated", m.truncated), MUTED))
            .child(tag(format!("{} stopped", m.stopped), MUTED))
            .child(tag(format!("{} retries", m.retries), MUTED))
            .child(tag(format!("{} cited", m.cited), MUTED));
        if !m.model.digest.is_empty() {
            summary = summary.child(label(
                format!("Digest {}", m.model.short_digest(16)),
                13.,
                MUTED,
            ));
        }
        let mut measures = div().flex().flex_wrap().gap_3();
        for (i, (title, rate)) in [
            ("Completed", &m.completion),
            ("Rated useful", &m.useful),
            ("Integer checks passed", &m.arithmetic),
        ]
        .into_iter()
        .enumerate()
        {
            measures = measures.child(
                self.review_surface(interval(title, rate, accent), format!("score-rate-{i}"), cx)
                    .flex_1()
                    .min_w(px(218.))
                    .role(Role::Group)
                    .focusable()
                    .tab_stop(true)
                    .aria_label(spoken_rate(title, rate))
                    .focus_visible(|v| v.bg(rgb(GREEN))),
            );
        }
        body=body.child(summary).child(measures)
            .child(label("Intervals express sample uncertainty. Only a single integer answer to a supported arithmetic question can be checked here.",13.,MUTED))
            .child(row().flex_wrap().child(heading("Recent performance",16.)).child(spacer()).child(tag(format!("Median   {}",time(m.median_ms)),accent))
                .child(label(median_range(m.median_interval_ms),13.,MUTED)).child(tag(format!("P90   {}",time(m.p90_ms)),INK)).child(label(format!("{} timed",m.timings),13.,MUTED)));
        if m.serial_attempts > 0 {
            body=body.child(label(format!("One at a time   ·   {} starts   ·   Median wait for queued completions   {}   ·   Queue wait excluded from active time. Serial timings are excluded from speed advice.",m.serial_attempts,time(m.queue_median_ms)),13.,MUTED));
        }
        if m.legacy_timings > 0 {
            body=body.child(label(format!("Earlier provider timing   {} median over {} answers. Excluded from speed comparisons.",time(m.legacy_median_ms),m.legacy_timings),13.,MUTED));
        }
        let mut trend = vec![];
        for (i, b) in m.trend.iter().enumerate() {
            if report.period == ScorePeriod::Month && i < 2 {
                continue;
            }
            let title = ["61–90 days ago", "31–60 days ago", "Last 30 days"][i];
            let detail = format!(
                "{} / {} complete    ·    {} / {} useful",
                b.complete, b.attempts, b.useful, b.ratings
            );
            trend.push(
                col().child(
                    self.review_surface(card(), format!("score-trend-{i}"), cx)
                        .p_3()
                        .gap_2()
                        .child(
                            row()
                                .flex_wrap()
                                .child(heading(title, 14.))
                                .child(spacer())
                                .child(label(
                                    format!("{} · {} timed", time(b.median_ms), b.timings),
                                    14.,
                                    accent,
                                )),
                        )
                        .child(bar(b.complete, b.attempts, accent))
                        .child(label(&detail, 13., MUTED))
                        .role(Role::Group)
                        .focusable()
                        .tab_stop(true)
                        .aria_label(format!(
                            "{title}. {detail}. Median {} from {} timed answers",
                            time(b.median_ms),
                            b.timings
                        ))
                        .focus_visible(|v| v.bg(rgb(GREEN))),
                ),
            );
        }
        body = body
            .child(self.columns(window, trend))
            .child(heading("Recent attempts   ·   UTC", 17.));
        for s in &m.recent {
            let rating = match s.preference {
                Some(Preference::Useful) => "Useful",
                Some(Preference::Missed) => "Missed",
                _ => "Unrated",
            };
            let mut name = format!(
                "{} UTC   ·   {}   ·   {}   ·   {}   ·   {}",
                s.date,
                s.task.name(),
                s.state,
                time(s.elapsed_ms),
                rating
            );
            if s.serial {
                name.push_str("   ·   Serial");
            }
            if s.retry {
                name.push_str("   ·   Retry");
            }
            if s.cited {
                name.push_str("   ·   Cited");
            }
            if let Some(passed) = s.verified {
                name.push_str(if passed {
                    "   ·   Integer match"
                } else {
                    "   ·   Integer mismatch"
                });
            }
            body = body.child(
                self.review_button(
                    cx,
                    format!("score-chat-{}", s.turn),
                    "",
                    false,
                    Chat(LocalAction::Open(s.chat)),
                )
                .aria_label(format!("{name}. Open chat {}, answer {}", s.chat, s.turn))
                .child(label(name, 14., INK).min_w_0())
                .child(spacer())
                .child(label("Open   ›", 13., accent)),
            );
        }
        body
    }
}

fn task_value(metric: Measure, stats: Option<&protocol::TaskScore>, accent: u32) -> (Div, String) {
    let no_data = |text: &str| (label(text, 13., MUTED), text.to_owned());
    let Some(s) = stats else {
        return no_data("No attempts");
    };
    let rate = match metric {
        Measure::Completed => &s.completion,
        Measure::Useful => &s.useful,
        Measure::Checks => &s.arithmetic,
        Measure::ResponseTime => {
            if s.timings == 0 {
                return no_data("No timings");
            }
            let text = format!("{} timed   ·   P90 {}", s.timings, time(s.p90_ms));
            let range = median_range(s.median_interval_ms);
            return (
                col()
                    .gap_1()
                    .child(heading(time(s.median_ms), 17.))
                    .child(label(&text, 13., MUTED))
                    .child(label(&range, 12., MUTED)),
                format!("Median {}. {text}. {range}", time(s.median_ms)),
            );
        }
        Measure::Citations | Measure::Retries => {
            let (n, unit) = if metric == Measure::Citations {
                (s.cited, "cited")
            } else {
                (s.retries, "retries")
            };
            let base = format!("{} completed", s.completion.hits);
            return (
                col()
                    .gap_1()
                    .child(heading(n.to_string(), 17.))
                    .child(label(&base, 13., MUTED)),
                format!("{n} {unit}. {base}"),
            );
        }
    };
    let Some([lo, hi]) = rate.interval else {
        return no_data(match metric {
            Measure::Useful => "Unrated",
            Measure::Checks => "No checks",
            _ => "No attempts",
        });
    };
    let percent = percent(rate.hits, rate.total);
    let count = fraction(rate);
    let visible = col()
        .gap_1()
        .child(
            row()
                .flex_wrap()
                .child(heading(&percent, 17.))
                .child(label(&count, 13., INK)),
        )
        .child(bar(rate.hits, rate.total, accent))
        .child(label(format!("95% interval   {lo}–{hi}%"), 12., MUTED));
    (
        visible,
        format!("{percent}. {count}. 95 percent interval {lo} to {hi} percent"),
    )
}

impl Desktop {
    fn task_table(
        &self,
        report: &ScoreReport,
        metric: Measure,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let width =
            window.viewport_size().width - px(if self.show_sidebar(window) { 232. } else { 0. });
        let count = if width >= px(945.) {
            4
        } else if width >= px(765.) {
            3
        } else if width >= px(575.) {
            2
        } else {
            1
        };
        let count = column_count(report.rows.len(), count);
        let key = match metric {
            Measure::Useful => {
                "Useful ratings out of all ratings. Different models may have answered different questions."
            }
            Measure::Completed => {
                "Completed out of all starts, excluding explicit stops. An answer can be complete and still be wrong."
            }
            Measure::Checks => {
                "Exact matches out of scorable integer answers. Other questions and responses are unscored."
            }
            Measure::ResponseTime => {
                "Median active time with a 95% interval and 90th percentile for timed completions. Queue wait is excluded."
            }
            Measure::Citations => {
                "Original answers cited by a decision. Citations can also record disagreement."
            }
            Measure::Retries => {
                "Regenerated answers in this period, including interrupted attempts. A retry carries no penalty."
            }
        };
        body = body.child(label(key, 14., INK));
        for (group, models) in report.rows.chunks(count).enumerate() {
            let mut header = row().px_3().gap_3().child(heading("Task", 14.).w(px(112.)));
            for m in models {
                header = header.child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            label(m.origin.label(), 15., color(m.origin))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(model_label(&m.model, 13., MUTED)),
                );
            }
            let mut grid = card().p_3().gap_1().child(header);
            for task in TaskKind::ALL {
                if !models
                    .iter()
                    .any(|m| m.by_task.iter().any(|s| s.task == task))
                {
                    continue;
                }
                let mut line = row()
                    .w_full()
                    .gap_3()
                    .child(label(format!("{}  ›", task.name()), 14., MINT).w(px(112.)));
                let mut spoken = format!("{} by task. {}.", metric.label(), task.name());
                for m in models {
                    let stats = m.by_task.iter().find(|s| s.task == task);
                    let (value, description) = task_value(metric, stats, color(m.origin));
                    line = line.child(col().flex_1().min_w_0().child(value));
                    spoken.push_str(&format!(
                        " {} {}. {description}.",
                        m.origin.label(),
                        m.model.version_label()
                    ));
                }
                spoken.push_str(" Open model cards for this task.");
                grid = grid.child(separator()).child(
                    self.review_button(
                        cx,
                        format!("compare-{group}-{}", task.key()),
                        "",
                        false,
                        action(A::Scores(Some(task), report.period)),
                    )
                    .gap_0()
                    .w_full()
                    .aria_label(spoken)
                    .child(line),
                );
            }
            body = body.child(grid);
        }
        body.child(label(
            "Choose a task row to see model cards. Escape returns to all models.",
            13.,
            MUTED,
        ))
    }
}

#[cfg(test)]
mod interval_tests {
    use super::*;
    #[test]
    fn installed_version_is_visible_and_the_raw_tag_is_unchanged() {
        let model = Model {
            name: "same:latest".into(),
            digest: format!("sha256:{}", "abcd".repeat(16)),
        };
        assert_eq!(model.short_digest(8), "abcdabcd");
        assert_eq!(model.version_label(), "same:latest · abcdabcd");
        assert!(model.digest.starts_with("sha256:"));
        assert_eq!(
            Model {
                digest: String::new(),
                ..model
            }
            .version_label(),
            "same:latest"
        );
    }

    #[test]
    fn balanced_rows_preserve_the_minimum_number_of_rows() {
        assert_eq!(column_count(5, 4), 3);
        assert_eq!(column_count(4, 3), 2);
        for max in 1..=4 {
            for n in 0..=100 {
                let cols = column_count(n, max);
                assert!((1..=max).contains(&cols));
                assert_eq!(n.div_ceil(cols), n.div_ceil(max));
            }
        }
    }
    #[test]
    fn read_times_in_seconds_without_narrowing_the_range() {
        assert_eq!(median_range(Some([33, 701])), "95% interval   33–701 ms");
        assert_eq!(
            median_range(Some([670, 1392])),
            "95% interval   670 ms to 1.4 s"
        );
        assert_eq!(
            median_range(Some([7755, 16751])),
            "95% interval   7.7–16.8 s"
        );
        assert_eq!(median_range(Some([1000, 2000])), "95% interval   1.0–2.0 s");
    }
}
