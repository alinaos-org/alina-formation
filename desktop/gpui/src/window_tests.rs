//! Every page of the main window, opened without a display while a screen
//! reader is connected. A debug build stops when two controls share a name
//! path, because the reader would lose one of them.
use super::*;
use gpui::TestAppContext;

fn visit(pages: &[(bool, Page, Option<Panel>)], cx: &mut TestAppContext) {
    // The first page would ask the worker what is ready. It is told instead.
    let (desktop, cx) =
        cx.add_window_view(|window, cx| Desktop::new(Page::Look, false, false, None, window, cx));
    desktop.update(cx, |desktop, _| {
        desktop.start.needs = [
            "computer",
            "repository",
            "checks",
            "model",
            "claude",
            "codex",
            "api",
        ]
        .map(|key| bench::Need {
            key: key.into(),
            title: key.into(),
            detail: "Not yet.".into(),
            command: format!("formation-{key} connect"),
            done: false,
        })
        .to_vec();
    });
    cx.simulate_accessibility_activation();
    for wide in [1440., 480.] {
        cx.simulate_resize(size(px(wide), px(900.)));
        for (at, (example, page, panel)) in pages.iter().enumerate() {
            // Shown only when the page fails.
            println!("page {at} at {wide}");
            desktop.update_in(cx, |desktop, _, cx| {
                desktop.example = *example;
                desktop.page = *page;
                desktop.panel = *panel;
                cx.notify();
            });
            cx.run_until_parked();
        }
    }
}

#[gpui::test]
fn a_screen_reader_gets_every_control_of_the_real_pages(cx: &mut TestAppContext) {
    let pages = [Page::Start, Page::Look, Page::Local, Page::Assistants];
    visit(&pages.map(|page| (false, page, None)), cx);
}

#[gpui::test]
fn a_screen_reader_gets_every_control_of_the_example(cx: &mut TestAppContext) {
    let mut pages = [
        Page::Home,
        Page::Workspace,
        Page::Apps,
        Page::Search,
        Page::Models(0),
        Page::Models(1),
        Page::Decisions,
        Page::About,
    ]
    .map(|page| (true, page, None))
    .to_vec();
    for panel in [Panel::Context, Panel::Draft] {
        pages.push((true, Page::Workspace, Some(panel)));
    }
    visit(&pages, cx);
}

#[gpui::test]
fn a_screen_reader_gets_every_control_of_each_example_task(cx: &mut TestAppContext) {
    let (desktop, cx) = cx
        .add_window_view(|window, cx| Desktop::new(Page::Workspace, true, false, None, window, cx));
    cx.simulate_accessibility_activation();
    for task in 0..NAMES.len() {
        for count in 1..=3 {
            desktop.update_in(cx, |desktop, window, cx| {
                desktop.act(Action::Open(task), window, cx);
                desktop.act(Action::Mode(count), window, cx);
            });
            cx.run_until_parked();
        }
    }
    desktop.update_in(cx, |desktop, window, cx| {
        desktop.act(Action::New, window, cx)
    });
    cx.run_until_parked();
}
