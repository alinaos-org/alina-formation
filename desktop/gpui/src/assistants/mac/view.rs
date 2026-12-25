use super::*;
use crate::environment::Outcome;
use Control::*;
use Phase::{Cancelled, Issued, Linked, Prepared, Reconciled, StopRequested, Transferred};

const AMBER: u32 = 0xffc488;

fn stage(run: Option<&Run>) -> (&'static str, &'static str, usize) {
    match run.map(|r| r.phase) {
        None => (
            "Prepare a Mac trial",
            "Start with a local plan for Pocket Check. Check your subscription before you open a cloud environment.",
            0,
        ),
        Some(Prepared) => (
            "Check subscription",
            "Use the Grok CLI’s personal sign-in to read weekly allowance and paid fallback. No prompt is sent.",
            0,
        ),
        Some(Issued) => (
            "Link your Mac",
            "The setup brief was issued once. Check Grok first if delivery is uncertain. Never repeat a start.",
            1,
        ),
        Some(Linked) => (
            "Check the linked Mac",
            "Verify the empty Mac in Grok. Recheck usage before copying the one-time simulator command.",
            2,
        ),
        Some(Transferred) if run.is_some_and(|r| r.receipt.is_some()) => (
            "Review the test result",
            "Receipt recorded. Inspect the original test output and cleanup in Grok, then stop the agent and Mac. Do not repeat the command.",
            2,
        ),
        Some(Transferred) => (
            "Collect the test result",
            "The command was issued once. Run it in the linked Mac’s shared terminal only. Inspect the existing run if interrupted.",
            2,
        ),
        Some(StopRequested) => (
            "Stop requested",
            "Work or billing could still be active. Confirm that both the agent and Mac stopped in Grok.",
            3,
        ),
        Some(Phase::Stopped) => (
            "Review final usage",
            "You confirmed shutdown. Check final usage, credits and invoices before closing this trial.",
            3,
        ),
        Some(Reconciled) => (
            "Trial closed",
            "You confirmed shutdown and included usage. Formation did not independently audit billing.",
            4,
        ),
        Some(Phase::Unused) => (
            "No agent started",
            "You checked Grok and confirmed the brief was unused.",
            4,
        ),
        Some(Cancelled) => (
            "Trial cancelled",
            "The local plan was cancelled before the first handoff.",
            4,
        ),
    }
}

fn short(s: &str) -> String {
    s.chars().take(10).collect()
}
fn when(seconds: i64) -> String {
    match unix().saturating_sub(seconds) {
        ..0 => "time unconfirmed".into(),
        0..=59 => "just now".into(),
        s @ 60..=3599 => format!("{} min ago", s / 60),
        s @ 3600..=86399 => format!("{} h ago", s / 3600),
        s => format!("{} d ago", s / 86400),
    }
}
fn status(r: &Run) -> &'static str {
    match r.status {
        Some(AgentStatus::Active) => "Last seen active",
        Some(AgentStatus::Creating) => "Creating",
        Some(AgentStatus::Inactive) => "Last seen inactive",
        Some(AgentStatus::Mismatch) => "Details conflict",
        _ => "Unverified",
    }
}
fn usage_note(run: &Run) -> String {
    let Some(c) = &run.check else {
        return "No current reading".into();
    };
    let mut text = match (c.plan, c.remaining_percent) {
        (Some(plan), Some(remaining)) => {
            let amount = match c.remaining_basis_points {
                Some(0) if c.state != State::Quota => "<0.01%".to_owned(),
                Some(10_000) if remaining < 100 => ">99.99%".to_owned(),
                Some(bp) if bp % 100 != 0 => format!("≈{:.2}%", f32::from(bp) / 100.),
                _ if remaining == 0 && c.state != State::Quota => "<1%".to_owned(),
                _ => format!("{remaining}%"),
            };
            format!("{plan:?}  ·  {amount} weekly remaining")
        }
        _ => "Allowance unknown".into(),
    };
    if let Some(end) = c.reset_at.filter(|&t| t > unix()) {
        let left = (end - unix()).max(0);
        text.push_str(&format!(
            "  ·  reset in {}h {}m",
            left / 3600,
            left % 3600 / 60
        ));
    }
    format!("{text}  ·  {}", when(c.at))
}
fn extra_note(run: &Run) -> Option<String> {
    let check = run.check.as_ref()?;
    let extra = check.extras?;
    if check.state == State::NeedsOwner {
        return None;
    }
    let usage = if extra.paid_use { "reported" } else { "$0" };
    let credits = match extra.credit_balance {
        Some(true) => "available",
        Some(false) => "$0",
        None => "unknown",
    };
    let top_up = match extra.auto_top_up {
        Some(true) => "on",
        Some(false) => "off",
        None => "unknown",
    };
    Some(format!(
        "Paid use {usage}  ·  Credit balance {credits}  ·  Auto Top-up {top_up}"
    ))
}
fn reason(run: &Run) -> &'static str {
    match &run.check {
        Some(c) if c.state == State::NeedsOwner && !c.fresh(unix()) => State::Expired.label(),
        Some(c) => c.state.label(),
        None => "Billing unverified. No release allowed.",
    }
}

impl Desktop {
    pub(crate) fn mac_page(&self, window: &Window, cx: &Context<Self>) -> Div {
        let a = &self.assistants;
        let l = &a.lab;
        let available = window.viewport_size().width
            - if self.show_sidebar(window) {
                px(232.)
            } else {
                px(0.)
            };
        let wide = available >= px(890.);
        let button =
            |id: &str, title: &str, cmd: Control| self.button(cx, id, title, false, action(cmd));
        let current = l.current();
        let (title, description, index) = stage(current);
        let subtitle = if l.pending.is_some() {
            "Checking…"
        } else {
            title
        };
        let mut progress = row().w_full().flex_wrap().gap_2();
        for (i, name) in ["Subscription", "Link Mac", "Simulator", "Close"]
            .iter()
            .enumerate()
        {
            // A later phase never implies that every earlier action succeeded.
            let active = i == index.min(3);
            let color = if active { MINT } else { MUTED };
            let number = (i + 1).to_string();
            let name = if index == 4 && active {
                "Closed"
            } else {
                *name
            };
            progress = progress.child(
                row()
                    .rounded_md()
                    .px_3()
                    .py_2()
                    .when(active, |d| d.bg(rgb(GREEN)))
                    .child(heading(number, 13.).text_color(rgb(color)))
                    .child(label(name, 13., color)),
            );
        }
        let modal = l
            .confirmation
            .zip(current)
            .map(|(c, r)| c.question(r.phase));
        let preview = current
            .filter(|r| l.confirmation == Some(Review) && r.phase == Prepared)
            .map(crate::environment::brief);
        let speech = if let Some((q, body, _)) = modal {
            format!("{q} {body} {}", preview.as_deref().unwrap_or_default())
        } else {
            let extra = current
                .filter(|r| matches!(r.phase, Prepared | Linked))
                .map_or_else(String::new, |r| {
                    format!(
                        "{}. {} {}",
                        usage_note(r),
                        reason(r),
                        extra_note(r).unwrap_or_default()
                    )
                });
            format!(
                "{subtitle}. {description} {extra} {}",
                l.error.unwrap_or("")
            )
        };
        let mut work = card()
            .min_w_0()
            .p_5()
            .gap_3()
            .when(wide, |d| d.flex_1())
            .when(!wide, |d| d.w_full())
            .child(
                heading(modal.map_or(subtitle, |m| m.0), 19.)
                    .id(&a.detail)
                    .track_focus(&a.detail)
                    .role(Role::Group)
                    .aria_keyshortcuts("F6")
                    .aria_label(speech)
                    .focus_visible(|d| d.bg(rgb(GREEN))),
            );
        if let Some((_, body, confirm)) = modal {
            work = work
                .child(label(body, 14., INK))
                .when_some(preview, |d, text| {
                    d.child(
                        col()
                            .rounded_md()
                            .bg(rgb(BG))
                            .p_3()
                            .child(label(text, 13., INK).min_w_0().w_full()),
                    )
                })
                .child(
                    row()
                        .flex_wrap()
                        .child(button("mac-dismiss", "Go back", Dismiss))
                        .child(spacer())
                        .child(self.primary(cx, "mac-confirm", confirm, action(Confirm))),
                );
        } else if let Some(note) = l.pending {
            work = work.child(label(note, 14., MUTED));
        } else {
            if let Some(error) = l.error {
                work = work.child(label(error, 14., AMBER))
            }
            if l.data.is_some() {
                work = work.child(label(description, 14., MUTED));
                if let Some(r) = current {
                    work = self.mac_steps(work, r, window, cx);
                }
                if current.is_none_or(|r| r.phase.closed()) {
                    work = work.child(
                        row()
                            .flex_wrap()
                            .child(self.primary(
                                cx,
                                "mac-prepare",
                                "Prepare trial",
                                action(Prepare),
                            ))
                            .when(current.is_some(), |d| {
                                d.child(button("mac-delete", "Delete local record…", Delete))
                            }),
                    );
                }
            }
            work = work.child(separator()).child(
                row()
                    .flex_wrap()
                    .child(button("mac-reload", "Reload record", Reload))
                    .child(spacer())
                    .child(button("mac-billing", "Billing dashboard  ↗", Billing)),
            );
        }
        let mut summary = card()
            .p_4()
            .gap_3()
            .min_w_0()
            .when(wide, |d| d.w(px(315.)).flex_shrink_0())
            .when(!wide, |d| d.w_full())
            .child(label("SWIFTUI SAMPLE", 11., MINT).font_weight(FontWeight::SEMIBOLD))
            .child(
                row()
                    .child(
                        col()
                            .items_center()
                            .justify_center()
                            .w(px(31.))
                            .h(px(42.))
                            .border_2()
                            .border_color(rgb(MINT))
                            .rounded_md()
                            .child(heading("✓", 17.).text_color(rgb(MINT))),
                    )
                    .child(col().child(heading("Pocket Check", 18.)).child(label(
                        "iPhone Simulator  ·  iOS 17+",
                        13.,
                        MUTED,
                    ))),
            )
            .child(label(
                "Add a task, complete it, relaunch and delete it. Verify the saved list again.",
                14.,
                INK,
            ))
            .child(separator())
            .child(label("One Mac  ·  Grok 4.7  ·  Xcode", 13., INK))
            .child(label(
                "No repository, signing, publishing, paid extras or automatic submission.",
                13.,
                MUTED,
            ));
        if let Some(data) = &l.data {
            let total = data.files.iter().map(|f| f.1).sum::<u32>();
            let source = current.map_or(&data.source, |r| &r.source);
            summary = summary
                .child(label(
                    format!(
                        "{} files  ·  {} KB  ·  {}",
                        data.files.len(),
                        total.div_ceil(1024),
                        short(source)
                    ),
                    13.,
                    MUTED,
                ))
                .child(
                    row()
                        .flex_wrap()
                        .child(button(
                            "mac-more",
                            if l.expanded {
                                "Hide files"
                            } else {
                                "Inspect files"
                            },
                            More,
                        ))
                        .when(installed_project().is_some(), |d| {
                            d.child(button("mac-files", "Show folder", Files))
                        }),
                );
            if l.expanded {
                for (name, size) in &data.files {
                    let name = name.rsplit('/').next().unwrap_or(name);
                    summary = summary.child(
                        row()
                            .flex_wrap()
                            .child(label(name, 12., INK))
                            .child(spacer())
                            .child(label(format!("{size} B"), 12., MUTED)),
                    );
                }
                summary = summary.child(label("Package SHA-256", 12., MUTED));
                for chunk in data.source.as_bytes().chunks(24) {
                    summary = summary.child(label(String::from_utf8_lossy(chunk), 12., INK));
                }
            }
            if let Some(r) = current {
                summary = summary
                    .child(separator())
                    .child(label(
                        format!("Trial {}  ·  {}", short(&r.key.id), when(r.created)),
                        13.,
                        MUTED,
                    ))
                    .child(label(
                        if r.receipt.is_some() {
                            "External result recorded"
                        } else {
                            "No simulator result"
                        },
                        13.,
                        INK,
                    ));
                if r.receipt
                    .as_ref()
                    .is_some_and(|item| item.result == Outcome::Passed)
                {
                    let (msg, color) = match r.files_match {
                        None => (
                            "Check a local folder with receipt.json, summary.json and screen.png.",
                            MUTED,
                        ),
                        Some(true) => (
                            "File hashes and test count match the receipt. Origin remains unverified.",
                            MINT,
                        ),
                        Some(false) => (
                            "Files missing, unsafe or inconsistent with the receipt.",
                            AMBER,
                        ),
                    };
                    summary = summary.child(label(msg, 13., color)).child(
                        button("mac-evidence", "Check local files…", Evidence)
                            .aria_label(format!("Check local evidence files. {msg}")),
                    );
                }
            }
        }
        let links = row()
            .flex_wrap()
            .child(self.button(
                cx,
                "mac-guide",
                "Mac guide  ↗",
                false,
                Action::Assistant(Command::Product),
            ))
            .child(self.button(
                cx,
                "mac-pricing",
                "Plans  ↗",
                false,
                Action::Assistant(Command::Pricing),
            ));
        summary = summary.child(links);
        if installed(EDITOR) && l.pending.is_none() && modal.is_none() {
            summary = summary.child(self.button(
                cx,
                "mac-editor",
                "Open Grok Build…",
                false,
                Action::Assistant(Command::PrepareApp),
            ));
        }
        if let Some(data) = &l.data
            && !data.past.is_empty()
        {
            summary = summary
                .child(separator())
                .child(label("RECENT TRIALS", 11., MUTED));
            for r in &data.past {
                summary = summary.child(
                    row()
                        .flex_wrap()
                        .child(label(short(&r.key.id), 12., MUTED))
                        .child(spacer())
                        .child(label(stage(Some(r)).0, 12., INK)),
                );
            }
        }
        let section = if wide { row().items_start() } else { col() };
        col().w_full().max_w(px(1080.)).pt_2().gap_4()
            .child(row().flex_wrap().child(heading("Mac lab",26.).id(&a.directory).track_focus(&a.directory)
                .role(Role::Group).aria_keyshortcuts("F6")
                .aria_label("Mac lab. Grok Build, attended macOS development. F6 moves to the current step.")
                .focus_visible(|d|d.bg(rgb(GREEN))))
                .child(tag("Grok Build",MINT)).child(tag("macOS beta",MUTED))
                .child(spacer()).child(button("mac-exit","Back to assistants",Exit)))
            .child(progress)
            .child(section.w_full().gap_5().child(work).child(summary))
    }

    fn mac_steps(&self, mut panel: Div, r: &Run, window: &Window, cx: &Context<Self>) -> Div {
        let l = &self.assistants.lab;
        let b = |id: &str, title: &str, c: Control| self.button(cx, id, title, false, action(c));
        let primary = |id: &str, title: &str, c: Control| self.primary(cx, id, title, action(c));
        if let Some(agent) = &r.agent {
            panel=panel.child(row().flex_wrap().child(tag(format!("{}…",short(agent)),MUTED))
                .child(tag(status(r),MUTED))
                .when_some(r.observed_at,|d,at|d.child(label(when(at),12.,MUTED)))
                .when(!r.phase.closed(),|d|d.child(b("mac-refresh","Read agent",Refresh))))
                .child(label("Agent metadata alone cannot confirm a running Mac, test success or final usage.",13.,MUTED));
        }
        if matches!(r.phase, Prepared | Linked) {
            let ready = r.check.as_ref().is_some_and(|c| c.fresh(unix()));
            let stale = l.data.as_ref().is_none_or(|d| d.source != r.source);
            let banner = if ready {
                "Review required"
            } else {
                "Handoff blocked"
            };
            panel = panel.child(
                col()
                    .rounded_md()
                    .p_3()
                    .gap_2()
                    .bg(rgb(BG))
                    .child(
                        row()
                            .flex_wrap()
                            .child(tag(banner, AMBER))
                            .child(label(usage_note(r), 13., MUTED).min_w_0().flex_1()),
                    )
                    .child(label(
                        if stale {
                            "This package changed. Close this trial without sending more files."
                        } else {
                            reason(r)
                        },
                        14.,
                        INK,
                    )),
            );
            if let Some(note) = extra_note(r) {
                panel = panel.child(label(note, 13., MUTED));
            }
            if !stale {
                let label = if r.check.is_some() {
                    "Recheck subscription"
                } else {
                    "Check subscription"
                };
                panel = panel.child(
                    row()
                        .flex_wrap()
                        .child(if ready {
                            b("mac-check", label, Check)
                        } else {
                            primary("mac-check", label, Check)
                        })
                        .when(r.phase == Prepared, |d| {
                            d.child(b("mac-cancel", "Cancel trial…", Cancel))
                        }),
                );
            } else if r.phase == Prepared {
                panel = panel.child(row().child(b("mac-cancel", "Cancel trial…", Cancel)));
            }
            if r.check
                .as_ref()
                .is_some_and(|c| c.state == State::SignedOut)
            {
                panel=panel.child(label("In a private terminal, run grok login --device-auth. Use your existing personal plan. Keep codes private and skip any payment prompt.",13.,MUTED));
            }
            if ready && !stale {
                panel=panel.child(label("Confirm what you see in Grok. The CLI cannot verify the editor or every credit setting.",13.,AMBER));
                for (i, item) in SAFETY.iter().enumerate() {
                    let text = if l.checked[i] { "✓" } else { "○" };
                    panel = panel.child(
                        b(&format!("mac-toggle-{i}"), text, Toggle(i))
                            .aria_label(format!(
                                "{item} {}",
                                if l.checked[i] { "Checked" } else { "Unchecked" }
                            ))
                            .w_full()
                            .items_start()
                            .px_2()
                            .py_1()
                            .child(
                                label(*item, 13., if l.checked[i] { MINT } else { INK })
                                    .flex_1()
                                    .min_w_0(),
                            ),
                    );
                }
                if l.checked.iter().all(|a| *a) {
                    panel = panel.child(row().child(primary(
                        "mac-review",
                        if r.phase == Prepared {
                            "Review setup brief"
                        } else {
                            "Review test transfer"
                        },
                        Review,
                    )));
                }
            }
        }
        if l.expanded
            && let Some(agent) = &r.agent
        {
            panel = panel
                .child(label("Grok agent ID", 12., MUTED))
                .child(label(agent, 12., INK).min_w_0());
        }
        if r.phase == Issued {
            panel=panel
                .child(label("In the Agents Window, select Start from scratch → Cloud → macOS. Verify Grok 4.7 and the same subscription, then send the reviewed brief once.",14.,INK))
                .child(label("Paste only the agent ID (bc-…)",13.,MUTED))
                .child(views::field(&l.input,window,cx))
                .child(row().flex_wrap().child(primary("mac-link","Read & link agent",Link)).child(b("mac-unused","Didn’t start…",Unused)));
            if r.status.is_some() {
                panel = panel.child(label(
                    "No match. Verify the ID, account, empty Mac and active agent in Grok.",
                    13.,
                    AMBER,
                ))
            }
        }
        if let Some(receipt) = &r.receipt {
            let result = if receipt.result == Outcome::Passed {
                "Reported pass"
            } else {
                "Reported failure"
            };
            panel = panel
                .child(separator())
                .child(heading(
                    format!("{result}  ·  {}  ·  iOS {}", receipt.device, receipt.ios),
                    15.,
                ))
                .child(label(
                    format!(
                        "Xcode {}  ·  {}. Inspect the original artifacts independently.",
                        receipt.xcode,
                        if receipt.cleaned {
                            "Simulator removal reported"
                        } else {
                            "Simulator cleanup uncertain"
                        }
                    ),
                    13.,
                    AMBER,
                ));
        } else if r.transferred_at.is_some() && !r.phase.closed() {
            panel = panel
                .child(label(
                    "Paste receipt.json from the Mac. Results are external claims.",
                    13.,
                    MUTED,
                ))
                .child(views::field(&l.input, window, cx))
                .child(row().child(primary("mac-record", "Record receipt", Record)));
        }
        if matches!(r.phase, Issued | Linked | Transferred | StopRequested) {
            panel = panel
                .child(separator())
                .child(label(
                    "Stop in Grok Build first. These controls only record your observations.",
                    13.,
                    AMBER,
                ))
                .child(
                    row()
                        .flex_wrap()
                        .when(r.phase != StopRequested, |d| {
                            d.child(b("mac-stop", "Stop requested…", Stop))
                        })
                        .child(b("mac-stopped", "Confirm shutdown…", Stopped)),
                );
        }
        if r.phase == Phase::Stopped {
            panel =
                panel.child(row().child(primary("mac-settle", "Review final billing", Reconcile)));
        }
        panel
    }
}
