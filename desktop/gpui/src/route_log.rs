//! Confirmed choices and their observed outcomes. The replay experiment lives
//! on a different screen and makes no assertions about prior user choices.
use super::*;
use protocol::{RouteEntry, RouteLog, RouteMode, RouteSummary};

const PAGE: usize = 6;

impl Dashboard {
    pub(in crate::local::reviews) fn open_routes(&mut self, page: usize) {
        if self.route_page.is_none() && self.details_open() {
            return;
        }
        let count = self.report.routes.as_ref().map_or(0, |l| l.recent.len());
        self.route_page = Some(page.min(count.saturating_sub(1) / PAGE));
        self.focus_pending = true;
    }
}

fn rate(r: &RateEstimate) -> String {
    match r.interval {
        None => "No data".into(),
        Some([a, b]) => format!("{}   ·   {a}–{b}%", fraction(r)),
    }
}

fn summary(d: &Desktop, r: &RouteSummary, cx: &Context<Desktop>) -> Div {
    let counts = format!(
        "{} started    ·    {} stopped    ·    {} unsent    ·    {} unknown",
        r.started, r.stopped, r.unsent, r.unknown
    );
    let method = match r.mode {
        RouteMode::Speed | RouteMode::Quality => format!(
            "History guided {} of {}    ·    {} {} from Balanced",
            r.used_history,
            r.choices,
            r.changed,
            if r.changed == 1 { "change" } else { "changes" }
        ),
        RouteMode::LocalOnly => "Local compute only".into(),
        RouteMode::Allowance => "Largest remaining allowance".into(),
        RouteMode::TaskFirst => "Task match first, then allowance".into(),
        RouteMode::Balanced => "Remaining allowance with a task bonus".into(),
    };
    let timing = format!("{}   ·   {} timed", time(r.median_ms), r.timings);
    let title = if r.choices == 1 {
        "1 selection".into()
    } else {
        format!("{} selections", r.choices)
    };
    let name = r.mode.name();
    let complete = rate(&r.completion);
    let useful = rate(&r.useful);
    let checked = rate(&r.arithmetic);
    let spoken = format!(
        "{name}. {title}. {method}. {counts}. {}. {}. {}. Median {timing}.",
        spoken_rate("Completed", &r.completion),
        spoken_rate("Rated useful", &r.useful),
        spoken_rate("Integer matches", &r.arithmetic)
    );
    card()
        .p_4()
        .gap_2()
        .child(
            row()
                .flex_wrap()
                .child(
                    d.review_surface(heading(name, 17.), format!("route-mode-{name}"), cx)
                        .role(Role::Group)
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(|v| v.bg(rgb(ACCENT_SOFT)))
                        .aria_label(spoken),
                )
                .child(spacer())
                .child(tag(title, MUTED)),
        )
        .child(label(method, 14., INK))
        .child(label(counts, 13., MUTED))
        .child(separator())
        .child(metric("Completed", complete))
        .child(metric("Rated useful", useful))
        .child(metric("Integer matches", checked))
        .child(metric("Median active time", timing))
}

fn observation(r: &RouteEntry) -> (String, String) {
    let t = &r.sample;
    let n = &r.note;
    let pairs = match n.paired {
        0 => "No matched questions".to_owned(),
        1 => "1 matched question".to_owned(),
        count => format!("{count} matched questions"),
    };
    let mut reason = match n.mode {
        RouteMode::Quality | RouteMode::Speed if !n.used_history => {
            format!("Kept Balanced   ·   {pairs}")
        }
        RouteMode::Quality | RouteMode::Speed if n.baseline != r.origin => {
            format!("Changed from {}   ·   {pairs}", n.baseline.label())
        }
        RouteMode::Quality | RouteMode::Speed => {
            format!("Agreed with Balanced   ·   {pairs}")
        }
        _ => n.mode.name().into(),
    };
    if n.manual_task {
        reason.push_str("   ·   Task set manually");
    }
    let mut result = match r.started {
        None => "Start unknown".into(),
        Some(false) => "Unsent".into(),
        Some(true) => format!("{}   ·   {}", t.state, time(t.elapsed_ms)),
    };
    if let Some(checked) = t.verified {
        result.push_str(if checked {
            "   ·   Integer match"
        } else {
            "   ·   Integer mismatch"
        });
    }
    match t.preference {
        Some(Preference::Useful) => result.push_str("   ·   Rated useful"),
        Some(Preference::Missed) => result.push_str("   ·   Rated missed"),
        _ => {}
    }
    if t.cited {
        result.push_str("   ·   Cited");
    }
    (reason, result)
}

impl Desktop {
    pub(super) fn route_log(
        &self,
        log: Option<&RouteLog>,
        page: usize,
        mut body: Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let Some(log) = log else {
            return body.child(card().p_5().gap_2().child(heading("No confirmed routes in this view",18.)).child(label("Try another task or period. Only new questions sent through Auto route have a record.",14.,MUTED)));
        };
        for pair in log.modes.chunks(2) {
            body = body
                .child(self.columns(window, pair.iter().map(|r| summary(self, r, cx)).collect()));
        }
        body=body.child(label("Counts include 95% intervals where available. Stops are excluded from completion. Different priorities can serve different tasks. These results cannot tell you how a model you skipped would have answered.",13.,MUTED));
        let pages = log.recent.len().div_ceil(PAGE);
        let mut controls = row()
            .flex_wrap()
            .child(heading("Recent selections", 17.))
            .child(spacer());
        if page > 0 {
            controls = controls.child(self.review_button(
                cx,
                "route-newer",
                "‹   Newer",
                false,
                action(A::RouteLog(page - 1)),
            ));
        }
        if pages > 1 {
            controls = controls.child(label(format!("Page {} of {pages}", page + 1), 13., MUTED));
        }
        if page + 1 < pages {
            controls = controls.child(self.review_button(
                cx,
                "route-older",
                "Older   ›",
                false,
                action(A::RouteLog(page + 1)),
            ));
        }
        body = body.child(controls);
        for r in log.recent.iter().skip(PAGE * page).take(PAGE) {
            let t = &r.sample;
            let (reason, result) = observation(r);
            let label_model = format!("{}   /   {}", r.origin.label(), r.model.version_label());
            let context = if matches!(r.note.mode, RouteMode::Quality | RouteMode::Speed) {
                format!(
                    "{}   ·   {}   ·   {reason}",
                    t.task.name(),
                    r.note.mode.name()
                )
            } else {
                format!("{}   ·   {reason}", t.task.name())
            };
            let open = self
                .review_button(
                    cx,
                    format!("route-answer-{}", t.turn),
                    "Open chat   ›",
                    false,
                    Chat(LocalAction::Open(t.chat)),
                )
                .aria_label(format!(
                    "Open chat {}. {} UTC. {label_model}. {context}. {result}.",
                    t.chat, t.date
                ));
            body = body.child(
                card()
                    .p_3()
                    .gap_1()
                    .child(
                        row()
                            .flex_wrap()
                            .child(
                                label(label_model, 15., color(r.origin))
                                    .min_w_0()
                                    .max_w_full(),
                            )
                            .child(spacer())
                            .child(label(format!("{} UTC", t.date), 13., MUTED))
                            .child(open),
                    )
                    .child(label(context, 14., INK))
                    .child(label(result, 13., MUTED)),
            );
        }
        body.child(label("Showing up to 24 recent selections. Counts above cover the full filter. Ratings and citations reflect the latest edits.",13.,MUTED))
    }
}
