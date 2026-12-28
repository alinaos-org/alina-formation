//! The private session's window, opened without a display. The worker's ends
//! of both sockets are held here, so each test sees exactly what was sent.
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use std::{cell::RefCell, os::fd::AsRawFd, os::fd::OwnedFd};

const SESSION: &str = "0123456789abcdef0123456789abcdef";
const SEAL: &str = "the exact change that was shown";

/// The worker's side of one session.
struct Worker {
    owner: OwnedFd,
    device: OwnedFd,
}

thread_local! {
    static WORKERS: RefCell<Vec<Worker>> = const { RefCell::new(Vec::new()) };
}

/// Take the place of the worker. No test starts the real one.
pub(super) fn stand_in() -> io::Result<Client> {
    let (client, owner, device) = Client::paired()?;
    WORKERS.with_borrow_mut(|all| all.push(Worker { owner, device }));
    Ok(client)
}

impl Worker {
    fn say(&self, channel: Channel, seq: u64, reply: Reply) {
        let event = Event {
            v: VERSION,
            session: SESSION.into(),
            channel,
            seq,
            reply,
        };
        wire::send(&self.owner, &event).unwrap();
    }

    /// The device lane carries input only. The real worker closes the other way.
    fn close_device_output(&self) {
        // SAFETY: the descriptor is owned here and stays valid.
        unsafe { libc::shutdown(self.device.as_raw_fd(), libc::SHUT_WR) };
    }

    /// The next message from the owner's own actions, with its number.
    fn owner(&self) -> Option<(u64, Host)> {
        let raw = wire::receive(&self.owner).ok()??;
        let frame: Frame<Host> = serde_json::from_slice(&raw).unwrap();
        Some((frame.seq, frame.op))
    }

    fn input(&self) -> Option<(u64, Intent)> {
        let raw = wire::receive(&self.device).ok()??;
        let frame: Frame<Input> = serde_json::from_slice(&raw).unwrap();
        Some((frame.seq, frame.op.intent))
    }
}

struct Desk<'a> {
    panel: Entity<Panel>,
    worker: Worker,
    cx: &'a mut VisualTestContext,
}

fn window(cx: &mut TestAppContext) -> (Entity<Panel>, &mut VisualTestContext) {
    WORKERS.with_borrow_mut(Vec::clear);
    let (panel, cx) = cx.add_window_view(|window, cx| Panel::new(None, window, cx));
    // Two controls with one name path would hide one of them from a screen
    // reader. With a reader connected, a debug build stops on that.
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (panel, cx)
}

impl<'a> Desk<'a> {
    /// An open session, started with the keys an owner presses.
    fn new(access: &str, cx: &'a mut TestAppContext) -> Self {
        let (panel, cx) = window(cx);
        cx.simulate_keystrokes(access);
        cx.simulate_keystrokes("ctrl-enter");
        let worker = WORKERS.with_borrow_mut(Vec::pop).expect("a session");
        let mut desk = Self { panel, worker, cx };
        desk.worker.close_device_output();
        desk.worker.say(Channel::Host, 0, Reply::Hello);
        desk.wait();
        let (seq, op) = desk.worker.owner().expect("a request to open");
        assert!(matches!(op, Host::Open { .. }));
        desk.worker
            .say(Channel::Host, seq, Reply::Opened { state: state() });
        desk.wait();
        assert_eq!(desk.status(), "Private session open.");
        desk
    }

    /// Let the window read what the worker said.
    fn wait(&mut self) {
        for _ in 0..4 {
            self.cx.executor().advance_clock(Duration::from_millis(120));
            self.cx.run_until_parked();
        }
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
    }

    fn with<R>(&mut self, f: impl FnOnce(&mut Panel, &mut Context<Panel>) -> R) -> R {
        self.panel.update(self.cx, f)
    }

    fn status(&mut self) -> String {
        self.with(|panel, _| panel.status.clone())
    }

    fn text(&mut self) -> String {
        self.with(|panel, cx| panel.editor.read(cx).value().to_owned())
    }

    fn open(&mut self) -> bool {
        self.with(|panel, _| panel.connection.is_some())
    }

    fn shown(&mut self) -> bool {
        self.with(|panel, _| panel.view.is_some())
    }

    /// Type a command, send it and answer with a card for `ms` milliseconds.
    fn ask(&mut self, text: &str, seal: Option<&str>, ms: u64) {
        self.with(|panel, cx| panel.editor.update(cx, |e, cx| e.set(text, cx)));
        self.keys("ctrl-enter");
        let (seq, intent) = self.worker.input().expect("the command");
        assert!(matches!(intent, Intent::Transcript { text: t } if t == text));
        let reply = Reply::View {
            card: card_of(text),
            seal: seal.map(str::to_owned),
            expires_at_ms: wire::millis().unwrap() + ms,
        };
        self.worker.say(Channel::Input, seq, reply);
        self.wait();
    }
}

fn state() -> State {
    State {
        scope: "scope".into(),
        revision: 1,
        goals: 1,
        selected: Some(1),
    }
}

fn card_of(text: &str) -> Card {
    Card {
        title: "Set goal".into(),
        fields: vec![Part {
            label: "New".into(),
            text: text.into(),
            pick: None,
        }],
        note: "Nothing is saved yet.".into(),
    }
}

#[gpui::test]
fn a_reviewed_change_is_confirmed_once(cx: &mut TestAppContext) {
    let mut desk = Desk::new("ctrl-2", cx);
    desk.ask("Set goal Ship it", Some(SEAL), 30_000);
    assert!(desk.shown());
    // Neither Enter nor sending again is a yes.
    desk.keys("enter");
    desk.keys("ctrl-enter");
    assert!(desk.worker.owner().is_none());
    assert!(desk.worker.input().is_none());

    desk.keys("ctrl-y");
    let (seq, op) = desk.worker.owner().expect("the confirmation");
    assert!(matches!(op, Host::Confirm { seal } if seal == SEAL));
    desk.keys("ctrl-y");
    assert!(desk.worker.owner().is_none(), "one yes was sent twice");

    let reply = Reply::Saved {
        state: state(),
        receipt: "r".into(),
        operation: "set_goal".into(),
        replay: false,
    };
    desk.worker.say(Channel::Host, seq, reply);
    desk.wait();
    assert!(!desk.shown());
    desk.keys("ctrl-y");
    assert!(
        desk.worker.owner().is_none(),
        "a saved change was sent again"
    );
}

#[gpui::test]
fn a_result_without_a_review_cannot_be_confirmed(cx: &mut TestAppContext) {
    let mut desk = Desk::new("ctrl-2", cx);
    desk.ask("read goal", None, 30_000);
    assert!(desk.shown());
    desk.keys("ctrl-y");
    assert!(desk.worker.owner().is_none());
}

#[gpui::test]
fn a_review_that_ran_out_cannot_be_confirmed(cx: &mut TestAppContext) {
    let mut desk = Desk::new("ctrl-2", cx);
    desk.ask("Set goal Ship it", Some(SEAL), 1_500);
    assert!(desk.shown());
    // The limit follows the computer's clock, which the test cannot turn.
    std::thread::sleep(Duration::from_millis(1_600));
    desk.keys("ctrl-y");
    assert!(desk.worker.owner().is_none(), "a late yes was sent");
    assert!(!desk.shown());
    assert_eq!(desk.status(), "Review expired. Start again.");
}

#[gpui::test]
fn switching_windows_locks_and_clears_everything(cx: &mut TestAppContext) {
    let mut desk = Desk::new("ctrl-2", cx);
    desk.ask("Set goal Ship it", Some(SEAL), 30_000);
    desk.cx.deactivate_window();
    desk.wait();
    assert!(!desk.open());
    assert!(!desk.shown());
    assert_eq!(desk.text(), "");
    assert_eq!(desk.status(), "Locked. Open a new private session.");
    assert!(matches!(desk.worker.owner(), Some((_, Host::Lock))));
    let left = desk.with(|panel, _| (panel.seal.clone(), panel.reviewed.clone(), panel.access));
    assert_eq!(left, (None, String::new(), Access::Inspect));
}

#[gpui::test]
fn a_save_that_was_cut_off_is_not_called_failed(cx: &mut TestAppContext) {
    let mut desk = Desk::new("ctrl-2", cx);
    desk.ask("Set goal Ship it", Some(SEAL), 30_000);
    desk.keys("ctrl-y");
    assert!(desk.worker.owner().is_some());
    let gone = std::mem::replace(&mut desk.worker, {
        let (_, owner, device) = Client::paired().unwrap();
        Worker { owner, device }
    });
    drop(gone);
    desk.wait();
    assert!(!desk.open());
    assert_eq!(desk.status(), Reason::Unknown.message());
}

#[gpui::test]
fn reading_does_not_allow_stopping_work(cx: &mut TestAppContext) {
    let mut desk = Desk::new("ctrl-1", cx);
    desk.keys("ctrl-.");
    assert!(desk.worker.owner().is_none());
    assert!(desk.open());
}

#[gpui::test]
fn editing_goals_allows_stopping_work(cx: &mut TestAppContext) {
    let mut desk = Desk::new("ctrl-2", cx);
    desk.keys("ctrl-.");
    let (seq, op) = desk.worker.owner().expect("the stop request");
    assert!(matches!(op, Host::StopWork));
    desk.worker.say(Channel::Host, seq, Reply::StopRequested);
    desk.wait();
    assert!(desk.status().starts_with("Stop requested."));
    assert!(desk.status().contains("unconfirmed"));
}

#[gpui::test]
fn a_correction_brings_the_words_back(cx: &mut TestAppContext) {
    let mut desk = Desk::new("ctrl-2", cx);
    desk.ask("Set goal Shipp it", Some(SEAL), 30_000);
    desk.keys("ctrl-e");
    let (seq, op) = desk.worker.owner().expect("the old review is given up");
    assert!(matches!(op, Host::Cancel));
    desk.worker.say(Channel::Host, seq, Reply::Cleared);
    desk.wait();
    assert_eq!(desk.text(), "Set goal Shipp it");
    desk.keys("ctrl-y");
    assert!(desk.worker.owner().is_none(), "a given up review was sent");
}

#[gpui::test]
fn an_older_result_running_out_leaves_a_new_request(cx: &mut TestAppContext) {
    let mut desk = Desk::new("ctrl-2", cx);
    desk.ask("read goal", None, 30_000);
    desk.keys("f8");
    let (seq, _) = desk.worker.input().expect("the new request");
    desk.worker.say(Channel::Host, 0, Reply::Cleared);
    desk.wait();
    assert_eq!(desk.status(), "Checking current project…");
    let reply = Reply::Rejected {
        reason: Reason::Missing,
    };
    desk.worker.say(Channel::Input, seq, reply);
    desk.wait();
    // A command that can be repaired comes back.
    assert_eq!(desk.text(), "read feedback");
    assert_eq!(desk.status(), Reason::Missing.message());
}

#[gpui::test]
fn a_worker_that_could_answer_a_device_is_refused(cx: &mut TestAppContext) {
    let (panel, cx) = window(cx);
    cx.simulate_keystrokes("ctrl-enter");
    let worker = WORKERS.with_borrow_mut(Vec::pop).expect("a session");
    worker.say(Channel::Host, 0, Reply::Hello);
    cx.executor().advance_clock(Duration::from_millis(120));
    cx.run_until_parked();
    assert!(panel.update(cx, |panel, _| panel.connection.is_none()));
    assert!(!matches!(worker.owner(), Some((_, Host::Open { .. }))));
}
