//! The page itself, opened without a display, with a stand-in for the worker.
use super::*;
use gpui::{TestAppContext, VisualTestContext, size};
use runs::window_tests::{Sent, sent};

const T: &str = "0123456789abcdef0123456789abcdef";
const S: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const PATCH: &str = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1,2 @@\n-a\n+b\n+c\n";

struct Desk<'a> {
    panel: gpui::Entity<Panel>,
    cx: &'a mut VisualTestContext,
}

fn item(seq: i64, said: serde_json::Value, fate: &str) -> wb::TalkItem {
    serde_json::from_value(serde_json::json!({
        "seq": seq, "said": said, "fate": fate, "checkpoint": "", "at": 0,
    }))
    .unwrap()
}

fn ask(seq: i64, text: &str, fate: &str) -> wb::TalkItem {
    item(seq, serde_json::json!({"kind": "ask", "text": text}), fate)
}

fn talk(items: &[wb::TalkItem], active: bool, head: &str) -> wb::Event {
    let talk = serde_json::json!({
        "id": T, "project": 1, "space": S, "title": "Sort the list",
        "advisor": {"client": "claude"}, "active": active, "items": items, "head": head,
        "files": [{"path": "x", "status": "modified"}],
        "checks": [{"name": "unit"}], "branch": "formation/sort", "forward": true,
        "created": 0, "updated": 0,
    });
    view(wb::View::Talk {
        talk: serde_json::from_value(talk).unwrap(),
    })
}

fn view(view: wb::View) -> wb::Event {
    let (say, view) = ("Here.".into(), Box::new(view));
    wb::Event::View { v: 1, say, view }
}

fn said(item: wb::TalkItem) -> wb::Event {
    let (talk, item) = (T.into(), Box::new(item));
    wb::Event::Said { v: 1, talk, item }
}

impl<'a> Desk<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        sent(Vec::clear);
        let (panel, cx) = cx.add_window_view(|window, cx| Panel::new(Some(1), window, cx));
        cx.simulate_accessibility_activation();
        let mut desk = Self { panel, cx };
        desk.with(|panel, _, _| {
            panel.loaded = true;
            panel.ready = Some((true, false));
            let linked = serde_json::json!({"project": 1, "name": "One", "runs": 0, "open": 0});
            panel.projects = vec![serde_json::from_value(linked).unwrap()];
        });
        desk
    }
    fn with<R>(&mut self, f: impl FnOnce(&mut Panel, &mut Window, &mut Context<Panel>) -> R) -> R {
        let out = self
            .panel
            .update_in(self.cx, |panel, window, cx| f(panel, window, cx));
        self.cx.run_until_parked();
        out
    }
    fn tick(&mut self) {
        self.with(|panel, _, cx| {
            panel.tick(cx);
            cx.notify();
        });
    }
    #[track_caller]
    fn take(&mut self, wanted: impl Fn(&wb::Action) -> bool) -> Sent {
        self.tick();
        let at = |all: &mut Vec<Sent>| {
            let i = all.iter().position(|s| wanted(&s.action))?;
            Some(all.remove(i))
        };
        let all = sent(|all| {
            all.iter()
                .map(|s| serde_json::json!(s.action))
                .collect::<Vec<_>>()
        });
        sent(at).unwrap_or_else(|| panic!("the request was not sent, only {all:?}"))
    }
    /// Answer the newest read of the conversation.
    fn look(&mut self, event: wb::Event) {
        let asked = self.take(|a| matches!(a, wb::Action::Talk { .. }));
        asked.say.send(event).unwrap();
        drop(asked);
        self.tick();
    }
    /// The same, when its files changed, so their change is read too.
    fn read(&mut self, event: wb::Event, head: &str) {
        self.look(event);
        let asked = self.take(|a| matches!(a, wb::Action::TalkPatch { .. }));
        let patch = wb::View::Patch {
            space: S.into(),
            base: String::new(),
            head: head.into(),
            files: vec![],
            patch: PATCH.into(),
            sha256: String::new(),
        };
        asked.say.send(view(patch)).unwrap();
        drop(asked);
        self.tick();
    }
    fn say(&mut self, text: &str) {
        self.with(|panel, window, cx| panel.focus(window, cx));
        self.cx.simulate_input(text);
        self.cx.simulate_keystrokes("enter");
    }
    fn typed(&mut self) -> String {
        self.with(|panel, _, cx| panel.text.read(cx).value().to_owned())
    }
}

#[gpui::test]
fn a_message_is_kept_until_the_ledger_has_it(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.cx.simulate_keystrokes("enter");
    desk.with(|panel, _, _| assert!(panel.status.contains("Write a message")));
    desk.say("Sort the list");
    let first = desk.take(|a| matches!(a, wb::Action::TalkStart { .. }));
    assert!(matches!(
        &first.action,
        wb::Action::TalkStart { project: 1, text, advisor }
            if text == "Sort the list" && advisor.client == wb::Client::Claude
    ));
    // Pressed twice, it is sent once.
    desk.cx.simulate_keystrokes("enter");
    assert!(!sent(|all| all
        .iter()
        .any(|s| matches!(s.action, wb::Action::TalkStart { .. }))));
    // A refusal loses nothing.
    let message = "This project has no checks.".into();
    first.say.send(wb::Event::Error { message }).unwrap();
    drop(first);
    desk.tick();
    assert_eq!(desk.typed(), "Sort the list");
    desk.with(|panel, _, _| assert!(panel.status.contains("no checks") && panel.open.is_none()));
    desk.cx.simulate_keystrokes("enter");
    let first = desk.take(|a| matches!(a, wb::Action::TalkStart { .. }));
    first
        .say
        .send(said(ask(1, "Sort the list", "sent")))
        .unwrap();
    desk.tick();
    assert_eq!(desk.typed(), "");
    desk.with(|panel, _, _| assert_eq!(panel.open.as_deref(), Some(T)));
}

#[gpui::test]
fn the_owner_steers_comments_and_goes_back(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.with(|panel, _, _| {
        panel.open = Some(T.into());
        panel.look();
    });
    for wide in [1440., 480.] {
        desk.cx.simulate_resize(size(px(wide), px(900.)));
    }
    let items = [
        ask(1, "Sort the list", "read"),
        item(
            2,
            serde_json::json!({"kind": "did", "deed": "edit", "what": "x"}),
            "done",
        ),
        item(
            3,
            serde_json::json!({"kind": "reply", "text": "Done."}),
            "done",
        ),
        ask(4, "Backwards", "unsent"),
    ];
    desk.read(talk(&items, true, "h1"), "h1");
    // Words sent while it works go beside the work.
    desk.say("Use the faster way");
    let more = desk.take(|a| matches!(a, wb::Action::TalkSay { .. }));
    assert!(matches!(
        &more.action,
        wb::Action::TalkSay { text, seen, remarks, .. }
            if text == "Use the faster way" && seen == "h1" && remarks.is_empty()
    ));
    desk.cx.simulate_keystrokes("ctrl-.");
    desk.take(|a| matches!(a, wb::Action::TalkStop { .. }));
    // Nothing is taken back under a working agent.
    desk.cx.simulate_keystrokes("ctrl-r");
    desk.with(|panel, _, _| assert!(panel.sure.is_none()));
    let heard = said(ask(5, "Use the faster way", "read"));
    more.say.send(heard).unwrap();
    drop(more);
    desk.tick();
    desk.look(talk(&items, false, "h1"));

    // A comment keeps the change it is about, and goes with the message.
    desk.cx.simulate_keystrokes("ctrl-j");
    desk.with(|panel, window, cx| {
        change::mark(panel, Mark::Line(0, 0, 2, false), window, cx);
    });
    desk.cx.simulate_input("Why");
    // The keys stay on the page when the form leaves the screen.
    desk.cx.simulate_keystrokes("ctrl-j ctrl-j");
    desk.with(|panel, window, cx| {
        assert!(panel.change && panel.review.writing);
        change::mark(panel, Mark::Line(0, 0, 2, false), window, cx);
    });
    desk.cx.simulate_keystrokes("ctrl-enter");
    desk.with(|panel, _, _| {
        assert_eq!(panel.review.remarks[0].spot(), "x:2");
        panel.look();
    });
    let asked = desk.take(|a| matches!(a, wb::Action::Talk { .. }));
    asked.say.send(talk(&items, false, "h2")).unwrap();
    drop(asked);
    desk.tick();
    desk.with(|panel, _, _| assert!(panel.behind() && panel.review.remarks.len() == 1));
    desk.cx.simulate_keystrokes("enter");
    let more = desk.take(|a| matches!(a, wb::Action::TalkSay { .. }));
    assert!(matches!(
        &more.action,
        wb::Action::TalkSay { text, seen, remarks, .. }
            if text.is_empty() && seen == "h1" && remarks.len() == 1
    ));
    more.say.send(said(ask(6, "", "read"))).unwrap();
    drop(more);
    desk.tick();
    desk.with(|panel, _, _| assert!(panel.review.remarks.is_empty()));
    desk.read(talk(&items, false, "h2"), "h2");

    // Going back takes a second press, and Escape leaves it alone.
    desk.cx.simulate_keystrokes("ctrl-r");
    desk.with(|panel, _, _| assert!(panel.sure == Some(Sure::Rewind(4))));
    desk.cx.simulate_keystrokes("escape");
    desk.with(|panel, _, _| assert!(panel.sure.is_none() && panel.open.is_some()));
    desk.cx.simulate_keystrokes("ctrl-r ctrl-enter");
    let back = desk.take(|a| matches!(a, wb::Action::TalkRewind { .. }));
    assert!(matches!(
        &back.action,
        wb::Action::TalkRewind { item: 4, .. }
    ));
    drop(back);
    desk.tick();
    desk.look(talk(&items, false, "h2"));

    // No check passed, so the branch is asked for as unchecked.
    desk.cx.simulate_keystrokes("ctrl-p");
    desk.with(|panel, _, cx| {
        assert!(panel.change);
        assert_eq!(panel.branch.read(cx).value(), "formation/sort");
    });
    desk.cx.simulate_keystrokes("ctrl-enter");
    let put = desk.take(|a| matches!(a, wb::Action::TalkDeliver { .. }));
    assert!(matches!(
        &put.action,
        wb::Action::TalkDeliver { branch, confirmed: true, unchecked: true, .. }
            if branch == "formation/sort"
    ));
}
