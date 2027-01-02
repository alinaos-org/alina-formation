//! The window itself, opened without a display, with a stand-in for the
//! worker. Each test plays one thing an owner can do and looks at what is left.
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use std::cell::RefCell;

/// One request the window sent. Dropping `say` ends the stand-in worker.
pub(crate) struct Sent {
    pub(crate) action: wb::Action,
    pub(crate) say: mpsc::Sender<wb::Event>,
}

thread_local! {
    static SENT: RefCell<Vec<Sent>> = const { RefCell::new(Vec::new()) };
}

/// Take the place of the worker. No test starts the real one.
pub(super) fn answered(action: &wb::Action) -> mpsc::Receiver<wb::Event> {
    let (say, events) = mpsc::channel();
    let action = serde_json::to_value(action).unwrap();
    let action = serde_json::from_value(action).unwrap();
    SENT.with_borrow_mut(|sent| sent.push(Sent { action, say }));
    events
}

/// Every request no test has answered yet.
pub(crate) fn sent<R>(f: impl FnOnce(&mut Vec<Sent>) -> R) -> R {
    SENT.with_borrow_mut(f)
}

const A: &str = "0123456789abcdef0123456789abcdef";
const B: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

struct Desk<'a> {
    panel: gpui::Entity<Panel>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Desk<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        SENT.with_borrow_mut(Vec::clear);
        let (panel, cx) = cx.add_window_view(|window, cx| Panel::new(Some(1), window, cx));
        // Two controls with one name path would hide one of them from a screen
        // reader. With a reader connected, a debug build stops on that.
        cx.simulate_accessibility_activation();
        let mut desk = Self { panel, cx };
        desk.quiet();
        desk
    }

    fn with<R>(&mut self, f: impl FnOnce(&mut Panel, &mut Window, &mut Context<Panel>) -> R) -> R {
        self.panel
            .update_in(self.cx, |panel, window, cx| f(panel, window, cx))
    }

    fn tick(&mut self) {
        self.with(|panel, window, cx| panel.tick(window, cx));
    }

    /// Let every small request end without an answer.
    fn quiet(&mut self) {
        for _ in 0..12 {
            self.tick();
            SENT.with_borrow_mut(|sent| sent.retain(|s| long(&s.action)));
        }
    }

    /// The oldest request of a kind that is still open.
    fn take(&mut self, wanted: impl Fn(&wb::Action) -> bool) -> Sent {
        for _ in 0..12 {
            self.tick();
            let found = SENT.with_borrow_mut(|sent| {
                let found = sent
                    .iter()
                    .position(|s| wanted(&s.action))
                    .map(|i| sent.remove(i));
                sent.retain(|s| long(&s.action));
                found
            });
            if let Some(found) = found {
                return found;
            }
        }
        panic!("the window never sent that request");
    }

    fn open(&mut self, run: wb::RunView) {
        self.with(|panel, _, cx| {
            panel.opening = Some(run.id.clone());
            panel.shown(
                "Opened.".into(),
                wb::View::Run { run: run.into() },
                Then::Hush,
                cx,
            );
        });
    }

    fn describe(&mut self, goal: &str) {
        self.with(|panel, _, cx| panel.goal.update(cx, |e, cx| e.set(goal, cx)));
    }

    fn goal(&mut self) -> String {
        self.with(|panel, _, cx| panel.goal.read(cx).value().to_owned())
    }

    fn status(&mut self) -> String {
        self.with(|panel, _, _| panel.status.clone())
    }

    fn shown(&mut self) -> Option<String> {
        self.with(|panel, _, _| panel.open_run().map(str::to_owned))
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
    }
}

/// A request that lasts as long as its run.
fn long(action: &wb::Action) -> bool {
    matches!(
        action,
        wb::Action::Begin { .. }
            | wb::Action::Revise { .. }
            | wb::Action::Refresh { .. }
            | wb::Action::RefreshAll { .. }
            | wb::Action::Resume { .. }
            | wb::Action::Consult { .. }
            | wb::Action::Question { .. }
            | wb::Action::Fetch { .. }
    )
}

fn begins(action: &wb::Action) -> bool {
    matches!(action, wb::Action::Begin { .. })
}

fn reads(action: &wb::Action) -> bool {
    matches!(action, wb::Action::Run { .. })
}

fn run(id: &str, state: wb::RunState) -> wb::RunView {
    let mut run = super::tests::run(state, false);
    run.id = id.into();
    run.ask = Some(Box::new(wb::Ask::Evidence {
        goal: String::new(),
        files: vec![],
        truncated: false,
    }));
    run
}

fn view(run: wb::RunView, say: &str) -> wb::Event {
    wb::Event::View {
        v: wb::VERSION,
        say: say.into(),
        view: Box::new(wb::View::Run { run: run.into() }),
    }
}

fn stage(id: &str, say: &str) -> wb::Event {
    wb::Event::Stage {
        v: wb::VERSION,
        run: id.into(),
        stage: wb::Stage::Test,
        say: say.into(),
    }
}

fn refusal() -> wb::Event {
    wb::Event::Error {
        message: "The repository has moved.".into(),
    }
}

#[gpui::test]
fn a_refused_run_leaves_the_typed_goal(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.describe("Add a triple function.");
    desk.keys("ctrl-enter");
    let begin = desk.take(begins);
    begin.say.send(refusal()).unwrap();
    drop(begin);
    desk.quiet();
    assert_eq!(desk.goal(), "Add a triple function.");
    assert_eq!(desk.status(), "The repository has moved.");
    // One that starts empties the field, unless the owner went on typing.
    for (typed, left) in [(None, ""), (Some("The next one."), "The next one.")] {
        desk.describe("Add a triple function.");
        desk.keys("ctrl-enter");
        let begin = desk.take(begins);
        if let Some(typed) = typed {
            desk.describe(typed);
        }
        begin.say.send(stage(A, "Recorded the goal.")).unwrap();
        desk.tick();
        assert_eq!(desk.goal(), left);
        drop(begin);
        desk.quiet();
    }
}

#[gpui::test]
fn a_goal_takes_the_files_the_worker_prepared_and_no_others(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.describe("Make the totals fit.");
    desk.with(|p, _, cx| p.hand_over(&["/home/me/wrong.png".into()], cx));
    let attach = desk.take(|a| matches!(a, wb::Action::Attach { .. }));
    let wb::Action::Attach { files } = &attach.action else {
        unreachable!()
    };
    assert_eq!(files[0].path, "/home/me/wrong.png");
    assert!(desk.with(|p, _, _| p.attached.is_empty()));
    let file = |name: &str, digit: &str| wb::Attached {
        name: name.into(),
        media: "image/png".into(),
        bytes: 900,
        sha256: digit.repeat(64),
        width: 640,
        height: 360,
    };
    let view = wb::View::Attached {
        files: vec![file("wrong.png", "a"), file("other.png", "b")],
    };
    attach
        .say
        .send(wb::Event::View {
            v: wb::VERSION,
            say: "Ready.".into(),
            view: Box::new(view),
        })
        .unwrap();
    drop(attach);
    desk.tick();
    desk.with(|p, window, cx| p.act(Tap::LeaveOut(1), window, cx));
    desk.keys("ctrl-enter");
    let begun = desk.take(begins);
    let wb::Action::Begin { policy, .. } = &begun.action else {
        unreachable!()
    };
    assert_eq!(policy.attached, [file("wrong.png", "a")]);
}

fn linked(project: i64, checks: usize) -> wb::Linked {
    wb::Linked {
        project,
        name: format!("Project {project}"),
        runs: 0,
        open: 0,
        checks,
    }
}

#[gpui::test]
fn a_copied_picture_is_attached_while_the_goal_is_typed(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    // The field is on the page once a project is linked.
    desk.with(|panel, _, cx| {
        let view = wb::View::Projects {
            projects: vec![linked(1, 2)],
            unlinked: vec![],
        };
        panel.shown("Read.".into(), view, Then::Hush, cx);
        cx.notify();
    });
    desk.quiet();
    desk.describe("Make the totals fit.");
    for keys in ["ctrl-v", "ctrl-shift-v"] {
        let picture = gpui::Image::from_bytes(gpui::ImageFormat::Png, vec![1, 2, 3]);
        let copied = gpui::ClipboardItem::new_image(&picture);
        desk.cx.write_to_clipboard(copied);
        desk.with(|p, window, cx| p.goal.read(cx).focus.clone().focus(window, cx));
        desk.keys(keys);
        let attach = desk.take(|a| matches!(a, wb::Action::Attach { .. }));
        let wb::Action::Attach { files } = &attach.action else {
            unreachable!()
        };
        assert_eq!(files[0].data, "AQID");
        drop(attach);
        desk.quiet();
    }
    // Words are still pasted, and choosing files does not select the goal.
    let words = gpui::ClipboardItem::new_string(" Keep the font.".into());
    desk.cx.write_to_clipboard(words);
    desk.keys("ctrl-shift-v");
    assert!(desk.goal().ends_with("Keep the font."));
    desk.keys("ctrl-shift-a");
    assert!(desk.cx.did_prompt_for_paths());
}

#[gpui::test]
fn another_run_shows_none_of_a_workers_progress(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Stopped));
    desk.keys("ctrl-r");
    let resume = desk.take(long);
    resume.say.send(stage(A, "Testing the first.")).unwrap();
    desk.tick();
    desk.keys("escape");
    // Its own worker was lost, so nobody is advancing this one.
    desk.open(run(B, wb::RunState::Working));
    // Stop would halt this run, which nobody is working on.
    desk.keys("ctrl-.");
    desk.keys("ctrl-r");
    desk.quiet();
    let resumed = SENT.with_borrow(|sent| sent.iter().filter(|s| long(&s.action)).count());
    assert_eq!(resumed, 0, "a second worker took the place of the first");
    assert_eq!(desk.status(), BUSY);
    desk.with(|panel, _, _| {
        assert!(panel.driver.is_some());
        let open = panel.run.as_ref().unwrap();
        assert!(!offer(open, panel.driving(open), panel.setup.team).stop);
    });
    // The first run still has its worker and its Stop.
    desk.keys("escape");
    desk.open(run(A, wb::RunState::Working));
    desk.keys("ctrl-.");
    let halt = desk.take(|a| matches!(a, wb::Action::Halt { .. }));
    assert!(matches!(halt.action, wb::Action::Halt { run } if run == A));
    drop(resume);
}

#[gpui::test]
fn going_back_to_the_list_stays_there(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.describe("Add a triple function.");
    desk.keys("ctrl-enter");
    let begin = desk.take(begins);
    begin.say.send(stage(A, "Recorded the goal.")).unwrap();
    // A new run opens by itself once.
    let read = desk.take(reads);
    read.say
        .send(view(run(A, wb::RunState::Working), "Working."))
        .unwrap();
    drop(read);
    desk.tick();
    assert_eq!(desk.shown().as_deref(), Some(A));
    desk.keys("escape");
    begin.say.send(stage(A, "Testing the change.")).unwrap();
    desk.quiet();
    desk.with(|panel, _, _| assert!(panel.run.is_none() && panel.opening.is_none()));
    drop(begin);
}

#[gpui::test]
fn only_the_run_that_was_begun_offers_to_send_by_itself(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.describe("Add a triple function.");
    desk.keys("ctrl-enter");
    let begin = desk.take(begins);
    begin.say.send(refusal()).unwrap();
    drop(begin);
    desk.quiet();
    desk.open(run(B, wb::RunState::Waiting));
    desk.with(|panel, _, _| assert!(!panel.consulting));
    desk.keys("escape");
    // The run that does begin asks once it waits.
    desk.keys("ctrl-enter");
    let begin = desk.take(begins);
    begin.say.send(stage(A, "Recorded the goal.")).unwrap();
    desk.tick();
    drop(begin);
    let read = desk.take(reads);
    read.say
        .send(view(run(A, wb::RunState::Waiting), "Waiting."))
        .unwrap();
    drop(read);
    desk.quiet();
    desk.with(|panel, _, _| assert!(panel.consulting));
}

#[gpui::test]
fn an_earlier_look_at_the_queue_is_not_the_answer(cx: &mut TestAppContext) {
    let queue = |paused| wb::Event::View {
        v: wb::VERSION,
        say: "The queue is empty.".into(),
        view: Box::new(wb::View::Queue {
            items: vec![],
            policy: wb::QueuePolicy {
                revision: 1,
                paused,
                slots: 1,
                tell: false,
                awake: false,
                news: false,
                clean: 0,
            },
            working: false,
            repeats: vec![],
            allowed: vec![],
            watches: vec![],
            background: Default::default(),
        }),
    };
    let mut desk = Desk::new(cx);
    desk.describe("Add a triple function.");
    // A look that was already on its way when the owner adds the goal.
    desk.with(|panel, _, _| panel.ask(wb::Action::Queue, true));
    let look = desk.take(|a| matches!(a, wb::Action::Queue));
    desk.keys("ctrl-shift-enter");
    look.say.send(queue(false)).unwrap();
    drop(look);
    desk.tick();
    assert_eq!(desk.goal(), "Add a triple function.");
    assert!(!desk.status().starts_with("Added."), "{}", desk.status());
    let add = desk.take(|a| matches!(a, wb::Action::Enqueue { .. }));
    add.say.send(queue(false)).unwrap();
    drop(add);
    desk.tick();
    assert_eq!(desk.goal(), "");
    assert!(desk.status().starts_with("Added."), "{}", desk.status());
}

#[gpui::test]
fn a_refusal_stays_on_screen_while_a_run_is_open(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Stopped));
    desk.keys("ctrl-r");
    let resume = desk.take(long);
    resume.say.send(refusal()).unwrap();
    drop(resume);
    let read = desk.take(reads);
    read.say
        .send(view(run(A, wb::RunState::Stopped), "This run is stopped."))
        .unwrap();
    drop(read);
    desk.quiet();
    assert_eq!(desk.status(), "The repository has moved.");
}

#[gpui::test]
fn closing_a_run_forgets_what_was_marked_in_it(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Verified));
    desk.with(|panel, _, _| {
        panel.leaving = vec![1];
        panel.changing = true;
    });
    desk.with(|panel, window, cx| panel.act(Tap::Back, window, cx));
    // Escape on the list closes the queue, as the queue says.
    desk.with(|panel, _, _| panel.lines.open = true);
    desk.keys("escape");
    desk.with(|panel, _, _| {
        assert!(panel.leaving.is_empty() && !panel.changing);
        assert!(!panel.lines.open);
    });
}

#[gpui::test]
fn a_new_owner_can_type_the_folder_at_once(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.with(|panel, window, cx| panel.describe("Keep twenty results", window, cx));
    // The projects are read only after the owner arrived.
    desk.with(|panel, _, cx| {
        let none = wb::View::Projects {
            projects: vec![],
            unlinked: vec![],
        };
        panel.shown("No project is linked yet.".into(), none, Then::Hush, cx);
        let message = "Create a project first.".into();
        panel.heard(wb::Event::Error { message }, false, Then::Hush, cx);
    });
    desk.tick();
    assert_eq!(desk.status(), "No project is linked yet.");
    assert_eq!(desk.goal(), "Keep twenty results");
    desk.with(|panel, window, cx| {
        assert!(panel.setup.root.read(cx).focus.is_focused(window));
    });
}

#[gpui::test]
fn a_delivered_branch_is_taken_back_only_after_a_second_yes(cx: &mut TestAppContext) {
    let undoes = |action: &wb::Action| matches!(action, wb::Action::Undeliver { .. });
    let mut desk = Desk::new(cx);
    let mut placed = run(A, wb::RunState::Verified);
    placed.delivered = Some(wb::Delivered {
        branch: "formation/x".into(),
        commit: String::new(),
        at: 0,
        places: vec![],
    });
    desk.open(placed);
    desk.keys("ctrl-shift-p");
    desk.with(|panel, _, _| assert!(!panel.queue.iter().any(|(a, _)| undoes(a))));
    desk.keys("ctrl-p");
    desk.keys("escape");
    desk.keys("ctrl-shift-p");
    desk.with(|panel, _, _| assert!(!panel.queue.iter().any(|(a, _)| undoes(a))));
    desk.keys("ctrl-p");
    desk.keys("ctrl-shift-p");
    let sent = desk.take(undoes);
    assert!(matches!(
        sent.action,
        wb::Action::Undeliver { run, confirmed: true } if run == A
    ));
}

#[gpui::test]
fn a_pull_request_sends_only_what_was_shown(cx: &mut TestAppContext) {
    let asks = |action: &wb::Action| matches!(action, wb::Action::PullRequest { .. });
    let offer = |run: &str| wb::View::PullOffer {
        offer: Box::new(wb::PullOffer {
            run: run.into(),
            repository: "a/b".into(),
            public: true,
            base: "main".into(),
            branch: "formation/x".into(),
            commits: 1,
            commit: "c".into(),
            draft: false,
            title: "T".into(),
            body: "B".into(),
            updates: None,
            seal: "s".into(),
        }),
    };
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Verified));
    desk.keys("ctrl-shift-h");
    desk.with(|panel, _, _| assert!(!panel.queue.iter().any(|(a, _)| asks(a))));
    desk.keys("ctrl-h");
    let sent = desk.take(asks);
    assert!(matches!(
        &sent.action,
        wb::Action::PullRequest { confirmed: false, seal, .. } if seal.is_empty()
    ));
    drop(sent);
    // An answer about another run is not shown here.
    desk.with(|panel, _, cx| {
        panel.shown("Read it.".into(), offer(B), Then::Say, cx);
        assert!(!panel.pulls.asking());
        panel.shown("Read it.".into(), offer(A), Then::Say, cx);
        assert!(panel.pulls.asking());
    });
    desk.keys("escape");
    desk.keys("ctrl-shift-h");
    desk.with(|panel, _, cx| {
        assert!(!panel.queue.iter().any(|(a, _)| asks(a)));
        panel.shown("Read it.".into(), offer(A), Then::Say, cx);
    });
    desk.keys("ctrl-shift-h");
    let sent = desk.take(asks);
    assert!(matches!(
        sent.action,
        wb::Action::PullRequest { run, confirmed: true, seal, .. } if run == A && seal == "s"
    ));
}

#[gpui::test]
fn remarks_on_a_pull_request_fill_the_request_and_start_nothing(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let mut placed = run(A, wb::RunState::Verified);
    let pull = wb::Pull {
        repository: "a/b".into(),
        number: 7,
        url: "https://github.com/a/b/pull/7".into(),
        base: "main".into(),
        branch: "formation/x".into(),
        commit: "c".into(),
        at: 0,
    };
    placed.pull = Some(pull.clone());
    desk.open(placed);
    desk.keys("ctrl-h");
    desk.take(|a| matches!(a, wb::Action::PullStatus { run } if run == A));
    let remark = |text: &str, inside| wb::PullRemark {
        by: "ann".into(),
        at: String::new(),
        verdict: "commented".into(),
        place: String::new(),
        text: text.into(),
        inside,
        fresh: true,
    };
    let status = wb::PullStatus {
        pull,
        state: wb::PullState::Open,
        conflicts: false,
        moved: false,
        checks: vec![wb::PullCheck {
            name: "unit".into(),
            result: wb::PullResult::Failed,
        }],
        remarks: vec![remark("Name it", true), remark("Run this", false)],
        note: Some("Answer this: Name it".into()),
    };
    desk.with(|panel, _, cx| {
        let view = wb::View::Pull {
            status: Box::new(status),
        };
        panel.shown("It is open.".into(), view, Then::Say, cx);
    });
    desk.keys("ctrl-shift-h");
    desk.with(|panel, _, cx| {
        assert_eq!(panel.note.read(cx).value(), "Answer this: Name it");
        assert!(panel.revising && panel.driver.is_none());
    });
}

#[gpui::test]
fn a_finished_run_shows_its_change_unasked(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Verified));
    let asks = |a: &wb::Action| matches!(a, wb::Action::Evidence { run } if run == A);
    desk.take(asks);
    let files =
        |desk: &mut Desk| desk.with(|panel, _, _| (panel.review.files.len(), panel.details));
    assert_eq!(files(&mut desk), (0, false));
    let bundle = |patch: &str| {
        let bundle = serde_json::json!({
            "schema": "", "run": A, "goal": "", "state": "verified", "simulated": true,
            "repository": "", "base": "", "head": "", "runner_digest": "", "criteria": null,
            "criteria_digest": "", "policy": {}, "table": [], "results": [], "opinions": [],
            "authors": [], "attempts": [], "journal": [], "files": [],
            "patch": patch, "patch_sha256": patch.len().to_string(),
        });
        wb::View::Evidence {
            bundle: serde_json::from_value(bundle).unwrap(),
        }
    };
    let one = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b\n";
    desk.with(|panel, _, cx| panel.shown("Read.".into(), bundle(one), Then::Hush, cx));
    assert_eq!(files(&mut desk), (1, false));
    // A file the owner closed stays closed when the same change is read again.
    desk.with(|panel, window, cx| change::mark(panel, change::Mark::File(0), window, cx));
    desk.with(|panel, _, cx| panel.shown("Read.".into(), bundle(one), Then::Hush, cx));
    assert_eq!(desk.with(|panel, _, _| panel.review.turned.clone()), [0]);
    // Nothing of it is left for the next run.
    desk.open(run(B, wb::RunState::Working));
    assert_eq!(files(&mut desk), (0, false));
    assert!(desk.with(|panel, _, _| panel.review.turned.is_empty() && panel.bundle.is_none()));
}

fn chooses(action: &wb::Action) -> bool {
    matches!(action, wb::Action::Choices { .. })
}

/// What the worker would say about two subscription models.
fn offers(desk: &mut Desk) {
    let haiku = wb::Advisor::parse("Claude Code claude-haiku-5-5").unwrap();
    desk.with(|panel, _, _| {
        let offer = wb::Offer {
            client: wb::Client::Claude,
            ready: true,
            note: String::new(),
            models: vec!["claude-haiku-5-5".into(), "claude-sonnet-5-6".into()],
            read: Some(1),
            used: None,
            left: None,
        };
        let choices = wb::REQUESTS.map(|request| wb::Choice {
            request: request.into(),
            advisor: Some(haiku.clone()),
            why: "It is the lightest that fits.".into(),
        });
        panel.chose(1, vec![offer], choices.into());
    });
}

#[gpui::test]
fn formation_chooses_only_within_what_the_owner_allows(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.with(|panel, _, _| assert!(panel.policy().choosing == wb::Choosing::default()));
    desk.keys("ctrl-i");
    let sent = desk.take(chooses);
    let wb::Action::Choices {
        project: 1,
        policy,
        refresh: false,
    } = sent.action
    else {
        panic!("asked something else")
    };
    // Nothing that costs money may be used unless the owner names it.
    assert!(policy.choosing.among.is_empty());
    offers(&mut desk);
    desk.with(|panel, window, cx| {
        let auto = |a: wb::Advisor| a.client == wb::Client::Auto;
        assert!(auto(panel.setup.team.answers()));
        assert!(panel.setup.team.reviews().is_some_and(auto));
        // The Anthropic API, then a fixed model for the change.
        panel.act(Tap::Route(4), window, cx);
        assert!(panel.status.contains("Every request costs money"));
        panel.act(Tap::Route(0), window, cx);
        assert!(panel.status.contains("Anthropic API costs money"));
        // The bounds changed, so what was shown no longer holds.
        assert!(panel.choosing_card(window, cx).is_some());
    });
    offers(&mut desk);
    desk.with(|panel, window, cx| {
        panel.act(Tap::Fix(2), window, cx);
        assert!(panel.status.contains("always Claude Code claude-haiku-5-5"));
        panel.act(Tap::Fix(2), window, cx);
        let policy = panel.policy();
        assert_eq!(
            policy.choosing.among,
            [wb::Client::Claude, wb::Client::AnthropicApi]
        );
        assert_eq!(policy.choosing.fixed.len(), 1);
        assert_eq!(policy.choosing.fixed[0].request, "change");
        assert_eq!(policy.choosing.fixed[0].advisor.model, "claude-sonnet-5-6");
        assert!(wb::validate_policy(&policy).is_ok());
        // Finding work is not part of this run, so a model fixed for it is
        // not sent.
        panel.act(Tap::Fix(5), window, cx);
        assert_eq!(panel.policy().choosing.fixed.len(), 1);
        // A preferred model may be one that nobody offers yet.
        panel.act(Tap::Prefer(1), window, cx);
        assert!(panel.status.contains("Type the name"));
        panel.setup.prefer.update(cx, |e, cx| e.set("grok-5", cx));
        panel.act(Tap::Prefer(1), window, cx);
        panel.act(Tap::Prefer(5), window, cx);
        let policy = panel.policy();
        assert_eq!(policy.choosing.prefer.len(), 1);
        assert_eq!(policy.choosing.prefer[0].model, "grok-5");
        assert!(wb::validate_policy(&policy).is_ok());
        panel.act(Tap::Prefer(1), window, cx);
        assert!(panel.policy().choosing.prefer.is_empty());
    });
    desk.describe("Add a triple function.");
    desk.keys("ctrl-enter");
    let begun = desk.take(begins);
    assert!(matches!(
        begun.action,
        wb::Action::Begin { policy, .. } if policy.choosing.among.len() == 2
    ));
    // Named models carry no bounds.
    desk.with(|panel, window, cx| {
        panel.setup.team.choose_itself(false);
        assert!(panel.policy().choosing == wb::Choosing::default());
        panel.act(Tap::Answers, window, cx);
    });
}

#[gpui::test]
fn an_automatic_choice_names_its_routes_before_anything_is_sent(cx: &mut TestAppContext) {
    let _ = cx;
    let mut policy = wb::Policy::default();
    let auto = wb::Advisor {
        client: wb::Client::Auto,
        model: String::new(),
    };
    assert_eq!(
        choosing::who(&policy, &auto),
        "whoever Formation chooses from your signed-in subscriptions"
    );
    // A fixed model of a route that is not allowed otherwise is named, and
    // one of a named route adds nothing.
    let paid = wb::Advisor::parse("OpenAI API gpt-6.2-sol").unwrap();
    policy.choosing.fixed = vec![wb::Fixed {
        request: "change".into(),
        advisor: paid,
    }];
    assert_eq!(
        choosing::who(&policy, &auto),
        "whoever Formation chooses from your signed-in subscriptions, OpenAI API gpt-6.2-sol (costs money)"
    );
    policy.choosing.among = vec![wb::Client::Claude, wb::Client::OpenaiApi];
    assert_eq!(
        choosing::whom(&policy, &auto),
        "Whoever Formation chooses from Claude Code, OpenAI API (costs money)"
    );
    assert_eq!(
        choosing::clients(&policy.reach(&auto)),
        "Claude Code and OpenAI API"
    );
}

fn tower(trusted: bool) -> wb::Machine {
    wb::Machine {
        id: 7,
        reach: wb::Reach {
            name: "Tower".into(),
            host: "tower.lan".into(),
            user: "me".into(),
            port: 22,
            key_file: String::new(),
            program: "/opt/formation-local".into(),
        },
        fingerprint: "SHA256:synthetic".into(),
        trusted,
        projects: vec![],
        runs: vec![],
        seen: None,
        facts: None,
    }
}

#[gpui::test]
fn a_run_goes_to_a_confirmed_computer_only_after_a_second_key(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Stopped));
    desk.quiet();
    // A computer whose key nobody compared is never offered.
    desk.with(|panel, _, _| panel.machines_listed(vec![tower(false)], None, String::new()));
    desk.keys("ctrl-t");
    desk.with(|panel, _, _| {
        assert!(!panel.machines.sending);
        panel.machines_listed(vec![tower(true)], None, String::new());
    });
    desk.keys("ctrl-shift-t");
    desk.with(|panel, _, _| assert!(panel.driver.is_none()));
    desk.keys("ctrl-t escape ctrl-shift-t");
    desk.with(|panel, _, _| assert!(panel.driver.is_none() && panel.run.is_some()));
    desk.keys("ctrl-t ctrl-shift-t");
    let sent = SENT.with_borrow_mut(|sent| {
        let at = sent
            .iter()
            .position(|s| matches!(s.action, wb::Action::SendRun { .. }));
        sent.remove(at.expect("the run was not sent"))
    });
    assert!(matches!(
        sent.action,
        wb::Action::SendRun { run, machine: 7, confirmed: true, advisor: Some(_), .. } if run == A
    ));
}

#[gpui::test]
fn a_run_that_is_away_can_only_be_followed_stopped_or_taken_back(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let mut gone = run(A, wb::RunState::Waiting);
    gone.away = Some(wb::Away {
        machine: 7,
        name: "Tower".into(),
        since: 1,
        seen: 1,
        note: String::new(),
    });
    let can = offer(&gone, false, setup::Team::complete());
    assert!(can.stop && !can.remove && !can.reply && !can.resume && can.consult.is_none());
    desk.open(gone);
    desk.quiet();
    // Giving up what it did takes a second key.
    desk.keys("ctrl-shift-t");
    desk.with(|panel, _, _| assert!(panel.driver.is_none()));
    desk.keys("ctrl-t");
    desk.with(|panel, _, _| assert!(panel.driver.is_some()));
    SENT.with_borrow(|sent| {
        assert!(
            sent.iter()
                .any(|s| matches!(&s.action, wb::Action::FollowRun { run } if run == A))
        );
    });
}

#[gpui::test]
fn the_first_page_leads_to_the_project_with_nothing_allowed(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let suggests = |a: &wb::Action| {
        matches!(
            a,
            wb::Action::Suggest {
                project: 2,
                prepare: false,
                ..
            }
        )
    };
    // The page has not read its projects yet, so the request waits.
    desk.with(|panel, window, cx| {
        panel.loaded = false;
        panel.visit(Visit::Checks, window, cx);
    });
    assert!(desk.with(|panel, _, _| panel.setup.grant.is_none()));
    desk.with(|panel, window, cx| {
        let view = wb::View::Projects {
            projects: vec![linked(1, 2), linked(2, 0)],
            unlinked: vec![],
        };
        panel.shown("Read.".into(), view, Then::Hush, cx);
        panel.settle(window, cx);
    });
    desk.take(suggests);
    assert_eq!(desk.with(|panel, _, _| panel.project), Some(2));
    // Asking again leaves the open card as it is.
    desk.with(|panel, window, cx| panel.visit(Visit::Checks, window, cx));
    assert!(desk.with(|panel, _, _| panel.setup.grant.is_some()));
}

#[gpui::test]
fn packages_are_downloaded_only_after_the_owner_agrees(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let offer = wb::Fetch {
        kind: "Node.js".into(),
        folders: vec!["web".into()],
        packages: 3,
        scripts: 0,
        from: "registry.npmjs.org".into(),
        lock: "ab".into(),
    };
    let suggested = |fetch: Vec<wb::Fetch>| wb::View::Suggested {
        project: 1,
        kinds: vec![],
        notes: vec!["Something is missing.".into()],
        prepare: false,
        runner: None,
        fetch,
    };
    desk.with(|panel, _, _| {
        panel.run = None;
        panel.suggest(1);
        assert!(
            panel
                .prepared("Read.", suggested(vec![offer.clone()]))
                .is_none()
        );
        // Reading the offer starts nothing.
        assert!(panel.downloads() && panel.driver.is_none());
    });
    desk.keys("ctrl-shift-k");
    desk.with(|panel, _, _| {
        assert!(panel.trying() && !panel.downloads());
        assert_eq!(
            panel.status,
            "Downloading 3 Node.js packages from registry.npmjs.org."
        );
    });
    SENT.with_borrow(|sent| {
        let asked = |s: &&Sent| matches!(&s.action, wb::Action::Fetch { project: 1, fetch, .. } if *fetch == [offer.clone()]);
        assert_eq!(sent.iter().filter(asked).count(), 1);
    });
    desk.keys("ctrl-.");
    desk.take(|a| matches!(a, wb::Action::StopChecks { project: 1 }));
}

#[gpui::test]
fn changes_to_a_finished_result_open_the_new_run(cx: &mut TestAppContext) {
    let revises = |action: &wb::Action| matches!(action, wb::Action::Revise { .. });
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Verified));
    // Nothing starts without words, or while the card is closed.
    desk.keys("ctrl-enter ctrl-k ctrl-enter");
    desk.with(|panel, _, _| {
        assert!(panel.revising && panel.driver.is_none());
        assert!(panel.status.contains("should be different"));
    });
    desk.with(|panel, _, cx| {
        panel
            .note
            .update(cx, |e, cx| e.set("Name the function", cx))
    });
    // Closing the card keeps what was written for this run.
    desk.keys("escape ctrl-k ctrl-enter");
    let sent = desk.take(revises);
    assert!(matches!(
        &sent.action,
        wb::Action::Revise { run, note, remarks, policy: None, script: None }
            if run == A && note == "Name the function" && remarks.is_empty()
    ));
    let first = wb::Event::Stage {
        v: 1,
        run: B.into(),
        stage: wb::Stage::Inspect,
        say: "Recorded the goal.".into(),
    };
    sent.say.send(first).unwrap();
    let reads = desk.take(reads);
    assert!(matches!(&reads.action, wb::Action::Run { run } if run == B));
    desk.with(|panel, _, cx| assert_eq!(panel.note.read(cx).value(), ""));
    desk.open(run(B, wb::RunState::Working));
    assert_eq!(desk.shown().as_deref(), Some(B));
    desk.with(|panel, _, _| assert!(!panel.revising));
}

#[gpui::test]
fn comments_on_lines_ask_for_changes_by_themselves(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Verified));
    let patch = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1,2 @@\n-a\n+b\n+c\n";
    let bundle = serde_json::json!({
        "schema": "", "run": A, "goal": "", "state": "verified", "simulated": true,
        "repository": "", "base": "", "head": "", "runner_digest": "", "criteria": null,
        "criteria_digest": "", "policy": {}, "table": [], "results": [], "opinions": [],
        "authors": [], "attempts": [], "journal": [], "files": [],
        "patch": patch, "patch_sha256": "1",
    });
    let bundle = wb::View::Evidence {
        bundle: serde_json::from_value(bundle).unwrap(),
    };
    desk.with(|panel, _, cx| panel.shown("Read.".into(), bundle, Then::Hush, cx));
    // The second added line, then up to the first one.
    desk.with(|panel, window, cx| {
        change::mark(panel, change::Mark::Line(0, 0, 2, false), window, cx);
        change::mark(panel, change::Mark::Line(0, 0, 1, true), window, cx);
        assert!(!panel.revising);
    });
    desk.cx.run_until_parked();
    // Nothing is added without words.
    desk.keys("ctrl-enter");
    desk.with(|panel, _, _| assert!(panel.review.writing && panel.review.remarks.is_empty()));
    desk.cx.simulate_input("Why two?");
    desk.keys("ctrl-enter");
    desk.with(|panel, _, _| {
        assert!(panel.revising && !panel.review.writing);
        assert_eq!(panel.review.remarks[0].spot(), "x:1-2");
    });
    // One taken up again is in the form, and is not lost.
    desk.with(|panel, window, cx| {
        change::mark(panel, change::Mark::Drop(0), window, cx);
        assert!(panel.review.writing && panel.review.remarks.is_empty());
    });
    desk.keys("ctrl-enter");
    desk.with(|panel, _, _| assert_eq!(panel.review.remarks.len(), 1));
    desk.cx.run_until_parked();
    desk.keys("ctrl-enter");
    let sent = desk.take(|a| matches!(a, wb::Action::Revise { .. }));
    assert!(matches!(
        &sent.action,
        wb::Action::Revise { note, remarks, .. }
            if note.is_empty() && remarks.len() == 1 && remarks[0].text == "Why two?"
    ));
    // They are kept until the new run exists.
    desk.with(|panel, _, _| assert_eq!(panel.review.remarks.len(), 1));
    sent.say.send(stage(B, "Recorded the goal.")).unwrap();
    desk.tick();
    desk.with(|panel, _, _| assert!(panel.review.remarks.is_empty()));
}

#[gpui::test]
fn a_result_follows_its_project_only_once_that_moved(cx: &mut TestAppContext) {
    let refreshes = |action: &wb::Action| matches!(action, wb::Action::Refresh { .. });
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Verified));
    let stands = |desk: &mut Desk, moved: bool| {
        let bundle: wb::Bundle = serde_json::from_value(serde_json::json!({
            "schema": wb::EVIDENCE_SCHEMA, "run": A, "goal": "", "state": "verified",
            "simulated": false, "repository": "", "base": "", "head": "",
            "runner_digest": "", "criteria": null, "criteria_digest": "",
            "policy": wb::Policy::default(), "table": [], "results": [],
            "opinions": [], "authors": [], "attempts": [], "journal": [],
            "files": [], "patch": "", "patch_sha256": "", "moved": moved,
        }))
        .unwrap();
        desk.with(|panel, _, cx| {
            let view = wb::View::Evidence {
                bundle: bundle.into(),
            };
            panel.shown("Read.".into(), view, Then::Hush, cx);
        });
    };
    stands(&mut desk, false);
    desk.keys("ctrl-u ctrl-shift-u");
    desk.with(|panel, _, _| assert!(panel.driver.is_none()));
    stands(&mut desk, true);
    desk.keys("ctrl-u");
    let sent = desk.take(refreshes);
    assert!(matches!(
        &sent.action,
        wb::Action::Refresh { run, redo: false, policy: None, script: None } if run == A
    ));
    // Both changed the same place. The other way on is still there.
    let message = format!("The same place. {}", wb::CLASHES);
    sent.say.send(wb::Event::Error { message }).unwrap();
    drop(sent);
    desk.quiet();
    assert!(desk.status().ends_with(wb::CLASHES));
    desk.keys("ctrl-shift-u");
    let sent = desk.take(refreshes);
    assert!(matches!(
        &sent.action,
        wb::Action::Refresh { redo: true, .. }
    ));
    let first = wb::Event::Stage {
        v: 1,
        run: B.into(),
        stage: wb::Stage::Inspect,
        say: "Recorded the goal.".into(),
    };
    sent.say.send(first).unwrap();
    let reads = desk.take(reads);
    assert!(matches!(&reads.action, wb::Action::Run { run } if run == B));
}

#[gpui::test]
fn all_finished_results_follow_their_project_together(cx: &mut TestAppContext) {
    let all = |action: &wb::Action| matches!(action, wb::Action::RefreshAll { project: 1, .. });
    let mut desk = Desk::new(cx);
    let list = |desk: &mut Desk, late: Vec<String>| {
        desk.with(|panel, _, cx| {
            let linked = |project| wb::Linked {
                project,
                name: "Calculator".into(),
                runs: 1,
                open: 0,
                checks: 1,
            };
            panel.projects = vec![linked(1)];
            let brief = wb::RunBrief {
                id: A.into(),
                goal: "Add triple".into(),
                state: wb::RunState::Verified,
                stage: wb::Stage::Prepare,
                simulated: false,
                updated: 0,
            };
            let view = wb::View::Runs {
                project: 1,
                runs: vec![brief],
                late,
            };
            panel.shown("Read.".into(), view, Then::Hush, cx);
            cx.notify();
        });
        desk.cx.run_until_parked();
    };
    list(&mut desk, vec![]);
    desk.keys("ctrl-p");
    desk.with(|panel, _, _| assert!(panel.driver.is_none()));
    list(&mut desk, vec![A.into()]);
    desk.keys("ctrl-p");
    let sent = desk.take(all);
    let first = wb::Event::Stage {
        v: 1,
        run: B.into(),
        stage: wb::Stage::Inspect,
        say: "Recorded the goal.".into(),
    };
    sent.say.send(first).unwrap();
    // The new run is listed at once, and the page stays where it is.
    desk.take(|a| matches!(a, wb::Action::Runs { project: 1 }));
    assert_eq!(desk.shown(), None);
    desk.keys("ctrl-.");
    let halt = desk.take(|a| matches!(a, wb::Action::Halt { .. }));
    assert!(matches!(&halt.action, wb::Action::Halt { run } if run == B));
    let view = wb::View::Followed {
        project: 1,
        results: vec![wb::Followed {
            run: A.into(),
            goal: "Add triple".into(),
            became: wb::Became::Left,
            new: Some(B.into()),
            why: "The new run is stopped.".into(),
        }],
    };
    let answer = wb::Event::View {
        v: 1,
        say: "Brought 0 of 1 finished result up to date. 1 needs you.".into(),
        view: view.into(),
    };
    sent.say.send(answer).unwrap();
    drop(sent);
    desk.quiet();
    assert!(desk.status().ends_with("1 needs you."));
    desk.with(|panel, _, _| assert!(!panel.following && panel.followed.len() == 1));
}

#[gpui::test]
fn a_refused_change_keeps_the_words_and_the_finished_run(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Verified));
    desk.keys("ctrl-k");
    desk.with(|panel, _, cx| {
        panel
            .note
            .update(cx, |e, cx| e.set("Name the function", cx))
    });
    desk.keys("ctrl-enter");
    let sent = desk.take(|a| matches!(a, wb::Action::Revise { .. }));
    let message = "Save a runner first.".to_owned();
    sent.say.send(wb::Event::Error { message }).unwrap();
    drop(sent);
    desk.quiet();
    assert_eq!(desk.shown().as_deref(), Some(A));
    assert_eq!(desk.status(), "Save a runner first.");
    desk.with(|panel, _, cx| {
        assert!(panel.revising);
        assert_eq!(panel.note.read(cx).value(), "Name the function");
    });
    // Another run starts with an empty field.
    desk.open(run(B, wb::RunState::Verified));
    desk.keys("ctrl-k");
    desk.with(|panel, _, cx| assert_eq!(panel.note.read(cx).value(), ""));
}

#[gpui::test]
fn changes_to_a_finished_result_can_wait_in_the_queue(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let mut done = run(A, wb::RunState::Verified);
    done.policy.parts = 3;
    done.policy.consults = 60;
    desk.open(done);
    desk.keys("ctrl-k");
    desk.with(|panel, _, cx| {
        panel
            .note
            .update(cx, |e, cx| e.set("Name the function", cx))
    });
    desk.keys("ctrl-shift-enter");
    let sent = desk.take(|a| matches!(a, wb::Action::Enqueue { .. }));
    let wb::Action::Enqueue {
        goal,
        policy,
        revises,
        ..
    } = &sent.action
    else {
        unreachable!()
    };
    assert_eq!(
        (goal.as_str(), revises.as_deref()),
        ("Name the function", Some(A))
    );
    // It is one piece, with no more requests than one piece gets.
    assert_eq!(policy.parts, 0);
    assert_eq!(policy.consults, wb::Policy::default().consults);
}

#[gpui::test]
fn a_run_that_waits_for_its_subscription_gets_one_worker(cx: &mut TestAppContext) {
    let carries = |sent: &Sent| matches!(sent.action, wb::Action::CarryOn);
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Waiting));
    desk.quiet();
    SENT.with_borrow(|sent| assert!(!sent.iter().any(carries)));
    let mut waits = run(A, wb::RunState::Waiting);
    waits.resumes = Some(4_000_000_000);
    desk.open(waits.clone());
    let worker = desk.take(|a| matches!(a, wb::Action::CarryOn));
    // It is stopped like one at work, and read again without a second worker.
    desk.with(|panel, _, _| assert!(offer(&waits, false, panel.setup.team).stop));
    desk.open(waits.clone());
    desk.tick();
    SENT.with_borrow(|sent| assert!(!sent.iter().any(carries)));
    // With Formation in the background that worker ends at once. That is no
    // reason to start another.
    drop(worker);
    desk.quiet();
    desk.open(waits);
    desk.tick();
    SENT.with_borrow(|sent| assert!(!sent.iter().any(carries)));
}

fn project_rules(revision: i64, files: Vec<wb::RulesFile>) -> wb::Standards {
    wb::Standards {
        project: 1,
        revision,
        files,
        checks: vec!["unit".into()],
        ..Default::default()
    }
}

fn rules_file(path: &str, state: wb::RulesState, sha256: &str, approved: &str) -> wb::RulesFile {
    wb::RulesFile {
        path: path.into(),
        state,
        sha256: sha256.into(),
        approved: approved.into(),
        text: "Use plain names.\n".into(),
        folder: String::new(),
        change: vec![],
        proposed: false,
    }
}

#[gpui::test]
fn only_the_words_on_screen_can_be_followed(cx: &mut TestAppContext) {
    let (one, two) = ("1".repeat(64), "2".repeat(64));
    let answer = |rules: wb::Standards| wb::Event::View {
        v: wb::VERSION,
        say: "This project follows no rules files.".into(),
        view: Box::new(wb::View::Rules {
            rules: Box::new(rules),
        }),
    };
    let asks = |action: &wb::Action| matches!(action, wb::Action::Rules { .. });
    let saves = |action: &wb::Action| matches!(action, wb::Action::SaveRules { .. });
    let waits = |sha: &str| rules_file("AGENTS.md", wb::RulesState::Waiting, sha, "");

    let mut desk = Desk::new(cx);
    desk.with(|panel, _, _| {
        panel.loaded = true;
        panel.project = Some(1);
        panel.projects = vec![wb::Linked {
            project: 1,
            name: "Calculator".into(),
            runs: 0,
            open: 0,
            checks: 1,
        }];
    });
    desk.keys("ctrl-o");
    let read = desk.take(asks);
    read.say
        .send(answer(project_rules(0, vec![waits(&one)])))
        .unwrap();
    drop(read);
    desk.tick();
    // The first press shows the file and sends nothing.
    desk.keys("ctrl-shift-o");
    assert!(desk.status().starts_with("Read AGENTS.md."));
    sent(|sent| assert!(!sent.iter().any(|s| saves(&s.action))));
    // The file changed while it was on screen, so it has to be read again.
    desk.with(|panel, _, _| {
        panel.ruled(String::new(), project_rules(0, vec![waits(&two)]).into());
    });
    desk.keys("ctrl-shift-o");
    sent(|sent| assert!(!sent.iter().any(|s| saves(&s.action))));
    desk.keys("ctrl-shift-o");
    let save = desk.take(saves);
    let wb::Action::SaveRules {
        previous, rules, ..
    } = &save.action
    else {
        unreachable!()
    };
    assert_eq!(*previous, 0);
    assert_eq!(rules.files[0].sha256, two);
    // A refusal is shown and the rules are read again.
    save.say
        .send(wb::Event::Error {
            message: "AGENTS.md changed since you read it.".into(),
        })
        .unwrap();
    drop(save);
    desk.take(asks);
    assert_eq!(desk.status(), "AGENTS.md changed since you read it.");
    desk.keys("escape");
    assert!(!desk.with(|panel, _, _| panel.rules.open));
}

fn asks(action: &wb::Action) -> bool {
    matches!(action, wb::Action::Question { .. })
}

fn inquiry(number: i64, state: wb::InquiryState) -> wb::Inquiry {
    wb::Inquiry {
        number,
        question: format!("Question {number}?"),
        by: "Codex".into(),
        chosen: String::new(),
        wrote: false,
        state,
        short: "It adds a guard.".into(),
        more: vec![],
        files: vec![],
        astray: 0,
        why: String::new(),
        older: false,
        exchange: None,
        at: 0,
    }
}

fn answers(run: &str, questions: Vec<wb::Inquiry>) -> wb::Event {
    wb::Event::View {
        v: wb::VERSION,
        say: "Codex says: It adds a guard.".into(),
        view: Box::new(wb::View::Questions {
            run: run.into(),
            goal: "G".into(),
            questions,
        }),
    }
}

#[gpui::test]
fn a_question_is_asked_once_and_its_answer_stays_with_its_run(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Verified));
    let first = desk.take(|a| matches!(a, wb::Action::Questions { .. }));
    first.say.send(answers(A, vec![])).unwrap();
    drop(first);
    desk.keys("ctrl-j");
    // Nothing is sent without words.
    desk.keys("ctrl-enter");
    desk.quiet();
    assert!(SENT.with_borrow(|sent| !sent.iter().any(|s| asks(&s.action))));
    desk.with(|panel, _, cx| panel.questions.write("What was not tested?", cx));
    desk.keys("ctrl-enter");
    let sent = desk.take(asks);
    assert!(matches!(
        &sent.action,
        wb::Action::Question { run, question, .. } if run == A && question == "What was not tested?"
    ));
    // A second one waits for the first, and the words stay.
    desk.keys("ctrl-enter");
    desk.quiet();
    assert!(SENT.with_borrow(|sent| !sent.iter().any(|s| asks(&s.action))));
    assert!(desk.status().starts_with("Wait for the answer"));
    // Its owner went to another run before the answer came.
    desk.keys("escape");
    desk.keys("escape");
    desk.open(run(B, wb::RunState::Verified));
    sent.say
        .send(answers(A, vec![inquiry(1, wb::InquiryState::Answered)]))
        .unwrap();
    drop(sent);
    desk.quiet();
    desk.with(|panel, _, _| assert!(panel.questions.shown().is_empty()));
    assert!(!desk.status().contains("Codex"));
}

#[gpui::test]
fn a_refused_question_keeps_its_words(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.open(run(A, wb::RunState::Verified));
    desk.keys("ctrl-j");
    desk.with(|panel, _, cx| panel.questions.write("Why?", cx));
    desk.keys("ctrl-enter");
    let sent = desk.take(asks);
    sent.say.send(refusal()).unwrap();
    drop(sent);
    desk.quiet();
    assert_eq!(desk.status(), "The repository has moved.");
    desk.with(|panel, _, cx| assert_eq!(panel.questions.words(cx), "Why?"));
    // One that was answered frees the field and shows the answer.
    desk.keys("ctrl-enter");
    let sent = desk.take(asks);
    sent.say
        .send(answers(A, vec![inquiry(1, wb::InquiryState::Answered)]))
        .unwrap();
    drop(sent);
    desk.quiet();
    desk.with(|panel, _, cx| {
        assert_eq!(panel.questions.words(cx), "");
        assert_eq!(panel.questions.shown().len(), 1);
    });
    // Escape closes the field and then leaves the run.
    desk.keys("escape");
    assert_eq!(desk.shown().as_deref(), Some(A));
    desk.keys("escape");
    assert_eq!(desk.shown(), None);
}

#[gpui::test]
fn a_run_at_work_takes_no_question(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let mut busy = run(A, wb::RunState::Working);
    busy.active = true;
    desk.open(busy);
    desk.keys("ctrl-j");
    desk.with(|panel, _, _| assert!(!panel.questions.open));
}

#[gpui::test]
fn a_picture_that_is_gone_says_nothing_and_is_asked_for_once(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let sight = |page: &str, state, sha: &str| wb::Sight {
        check: "pages".into(),
        page: page.into(),
        width: 800,
        height: 600,
        state,
        part: 40,
        area: [0, 500, 20, 20],
        before: sha.repeat(64),
        after: sha.repeat(64),
        say: format!("{page} said."),
        fault: String::new(),
    };
    let mut view = run(A, wb::RunState::Stopped);
    view.sights = vec![
        sight("home", wb::Seeing::Same, "a"),
        sight("settings", wb::Seeing::Changed, "b"),
    ];
    desk.open(view.clone());
    desk.with(|panel, _, _| panel.status = "As it was.".into());
    let asked = desk.take(|a| matches!(a, wb::Action::Picture { .. }));
    // One that looks the same is told in words alone.
    assert!(
        matches!(&asked.action, wb::Action::Picture { sha256, .. } if *sha256 == "b".repeat(64))
    );
    asked.say.send(refusal()).unwrap();
    drop(asked);
    desk.quiet();
    assert_eq!(desk.status(), "As it was.");
    let missing = desk.with(|panel, _, _| panel.pictures.missing(&view));
    assert!(
        missing.is_empty(),
        "a refused picture is asked for again and again"
    );
}

#[gpui::test]
fn work_gets_a_time_only_when_what_was_typed_is_one(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.describe("Add a triple function.");
    desk.keys("ctrl-shift-e");
    desk.with(|panel, _, cx| panel.begins.update(cx, |e, cx| e.set("25:00", cx)));
    desk.keys("ctrl-shift-enter");
    // A mistyped time never turns into work without one.
    SENT.with_borrow(|sent| {
        assert!(!(sent.iter()).any(|s| matches!(s.action, wb::Action::Enqueue { .. })))
    });
    desk.with(|panel, _, cx| {
        assert!(panel.status.starts_with("Write a time"), "{}", panel.status);
        panel.begins.update(cx, |e, cx| e.set("tomorrow 06:00", cx));
    });
    desk.keys("ctrl-shift-enter");
    let sent = desk.take(|a| matches!(a, wb::Action::Enqueue { .. }));
    let wb::Action::Enqueue { start, .. } = sent.action else {
        unreachable!()
    };
    assert_eq!(start, Some(wb::Start { days: 1, at: 360 }));
}

#[gpui::test]
fn old_results_go_only_after_they_were_shown(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.keys("ctrl-shift-s");
    let cleans = |a: &wb::Action| matches!(a, wb::Action::Clean { .. });
    // Nothing was listed, so nothing can be removed.
    desk.with(|panel, window, cx| panel.recall(Tap::RemoveOld, window, cx));
    SENT.with_borrow(|sent| assert!(!sent.iter().any(|s| cleans(&s.action))));
    desk.with(|panel, window, cx| panel.recall(Tap::Old, window, cx));
    let look = desk.take(cleans);
    assert!(matches!(
        look.action,
        wb::Action::Clean {
            confirmed: false,
            ..
        }
    ));
    let hit = wb::Hit {
        project: 1,
        name: "One".into(),
        run: wb::RunBrief {
            id: A.into(),
            goal: "Add a triple function.".into(),
            state: wb::RunState::Verified,
            stage: wb::Stage::Prepare,
            simulated: false,
            updated: 1,
        },
        branch: "tripling".into(),
        why: "Its change is on a branch.".into(),
    };
    look.say
        .send(wb::Event::View {
            v: wb::VERSION,
            say: "1 finished run is older than 30 days.".into(),
            view: Box::new(wb::View::Found {
                project: None,
                text: String::new(),
                hits: vec![hit],
                more: 0,
                days: Some(30),
                removed: false,
            }),
        })
        .unwrap();
    drop(look);
    desk.tick();
    desk.with(|panel, window, cx| panel.recall(Tap::RemoveOld, window, cx));
    let gone = desk.take(cleans);
    let wb::Action::Clean {
        runs, confirmed, ..
    } = &gone.action
    else {
        unreachable!()
    };
    assert!(*confirmed && runs == &[A.to_owned()]);
}

#[gpui::test]
fn a_repository_joins_the_open_project_and_leaves_only_when_sure(cx: &mut TestAppContext) {
    let companion = |at: &str| wb::Companion {
        at: at.into(),
        root: format!("/work/{at}"),
        identity: String::new(),
        read_only: false,
        closed: vec![],
        linked: 0,
        checkout: wb::Checkout::Unavailable {
            reason: String::new(),
        },
    };
    let desk_of = |companions: Vec<wb::Companion>| wb::View::Desk {
        project: 1,
        name: "api".into(),
        repository: Some(wb::Repository {
            root: "/work/api".into(),
            identity: String::new(),
            linked: 0,
            checkout: wb::Checkout::Unavailable {
                reason: String::new(),
            },
        }),
        at: "api".into(),
        closed: vec![],
        companions,
        submodules: vec![],
        spaces: vec![],
    };
    let reads = |action: &wb::Action| matches!(action, wb::Action::Desk { project: 1 });
    let adds = |action: &wb::Action| matches!(action, wb::Action::AddRepository { .. });
    let removes = |action: &wb::Action| matches!(action, wb::Action::RemoveRepository { .. });
    let mut desk = Desk::new(cx);
    desk.with(|panel, _, cx| {
        let view = wb::View::Projects {
            projects: vec![wb::Linked {
                project: 1,
                name: "api".into(),
                runs: 0,
                open: 0,
                checks: 1,
            }],
            unlinked: vec![],
        };
        panel.shown("".into(), view, Then::Hush, cx);
    });
    desk.keys("ctrl-l");
    let asked = desk.take(reads);
    let say = |view: wb::View| wb::Event::View {
        v: wb::VERSION,
        say: "Here.".into(),
        view: Box::new(view),
    };
    asked
        .say
        .send(say(desk_of(vec![companion("web")])))
        .unwrap();
    drop(asked);
    desk.tick();
    // Reading what is there does not close the card.
    desk.with(|panel, window, cx| {
        assert!(panel.setup.linking);
        panel.act(Tap::Beside, window, cx);
        panel.act(Tap::ReadOnly, window, cx);
        panel.setup.root.update(cx, |e, cx| e.set("/work/docs", cx));
        panel.act(Tap::Link, window, cx);
    });
    let asked = desk.take(adds);
    assert!(matches!(
        &asked.action,
        wb::Action::AddRepository { project: 1, root, read_only: true, .. } if root == "/work/docs"
    ));
    asked
        .say
        .send(say(desk_of(vec![companion("web"), companion("docs")])))
        .unwrap();
    drop(asked);
    desk.tick();
    desk.with(|panel, _, _| assert!(!panel.setup.linking));

    desk.keys("ctrl-l");
    let asked = desk.take(reads);
    asked
        .say
        .send(say(desk_of(vec![companion("web")])))
        .unwrap();
    drop(asked);
    desk.tick();
    desk.with(|panel, window, cx| panel.act(Tap::Detach(0), window, cx));
    desk.with(|panel, _, _| assert!(!panel.queue.iter().any(|(a, _)| removes(a))));
    desk.with(|panel, window, cx| panel.act(Tap::Detach(0), window, cx));
    assert!(matches!(
        desk.take(removes).action,
        wb::Action::RemoveRepository { project: 1, at, confirmed: true } if at == "web"
    ));
}

#[gpui::test]
fn a_branch_that_was_cut_off_can_be_taken_back(cx: &mut TestAppContext) {
    let undoes = |action: &wb::Action| matches!(action, wb::Action::Undeliver { .. });
    let mut desk = Desk::new(cx);
    let mut cut = run(A, wb::RunState::Verified);
    cut.lands = vec!["api".into(), "web".into()];
    cut.unfinished = Some(wb::Unfinished {
        branch: "formation/x".into(),
        with: vec!["api".into()],
        without: vec!["web".into()],
    });
    desk.open(cut);
    desk.with(|panel, window, cx| panel.act(Tap::TakeBack, window, cx));
    assert!(matches!(
        desk.take(undoes).action,
        wb::Action::Undeliver { run, confirmed: true } if run == A
    ));
}

fn listed(project: i64, title: &str) -> wb::Event {
    wb::Event::View {
        v: wb::VERSION,
        say: "1 open issue.".into(),
        view: Box::new(wb::View::Issues {
            project,
            repository: "a/b".into(),
            issues: vec![wb::Issue {
                number: 7,
                title: title.into(),
                by: "eve".into(),
                labels: vec!["bug".into()],
                goal: format!("{title}\n\nIt is taken."),
                shortened: false,
            }],
            more: false,
        }),
    }
}

/// Open the list, answer it and take its first issue.
fn take_issue(desk: &mut Desk) {
    desk.keys("ctrl-g");
    let look = desk.take(|a| matches!(a, wb::Action::Issues { .. }));
    assert!(matches!(
        look.action,
        wb::Action::Issues { project: 1, number: None, ref label } if label.is_empty()
    ));
    look.say.send(listed(1, "Refuse a negative price")).unwrap();
    drop(look);
    desk.tick();
    desk.keys("ctrl-1");
    // Without a project the page does not draw the field that now has the keys.
    desk.with(|panel, window, cx| panel.root.focus(window, cx));
}

#[gpui::test]
fn a_goal_from_an_issue_says_so_until_the_owner_lets_go(cx: &mut TestAppContext) {
    let seven = wb::Origin::Issue {
        repository: "a/b".into(),
        number: 7,
    };
    let mut desk = Desk::new(cx);
    take_issue(&mut desk);
    assert_eq!(desk.goal(), "Refuse a negative price\n\nIt is taken.");
    // Choosing it starts nothing.
    desk.with(|panel, _, _| {
        assert!(!panel.queue.iter().any(|(a, _)| begins(a)) && !panel.issues.open)
    });
    desk.keys("ctrl-enter");
    let begin = desk.take(begins);
    assert!(matches!(&begin.action, wb::Action::Begin { origin: Some(o), .. } if *o == seven));
    begin.say.send(refusal()).unwrap();
    drop(begin);
    desk.quiet();
    // The words stay after a refusal, and the owner can let go of the issue.
    desk.with(|panel, window, cx| {
        panel.act(Tap::NoIssue, window, cx);
        panel.root.focus(window, cx);
    });
    assert!(desk.goal().starts_with("Refuse"));
    desk.keys("ctrl-enter");
    let begin = desk.take(begins);
    assert!(matches!(
        &begin.action,
        wb::Action::Begin { origin: None, .. }
    ));
    begin.say.send(refusal()).unwrap();
    drop(begin);
    desk.quiet();
}

#[gpui::test]
fn other_words_or_another_project_are_not_about_the_issue(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    take_issue(&mut desk);
    desk.describe("");
    desk.tick();
    desk.describe("Add a triple function.");
    desk.with(|panel, _, _| assert_eq!(panel.issues.origin(1), None));
    take_issue(&mut desk);
    desk.with(|panel, _, _| {
        assert!(panel.issues.origin(1).is_some() && panel.issues.origin(2).is_none())
    });
    // A late answer about another project is not shown.
    desk.with(|panel, _, cx| {
        let wb::Event::View { say, view, .. } = listed(2, "Another") else {
            unreachable!()
        };
        panel.shown(say, *view, Then::Say, cx);
        assert_ne!(panel.status, "1 open issue.");
    });
}

#[gpui::test]
fn github_starts_work_only_with_a_reviewer(cx: &mut TestAppContext) {
    let watches = |a: &wb::Action| matches!(a, wb::Action::Watch { .. });
    let mut desk = Desk::new(cx);
    desk.with(|panel, window, cx| {
        panel.lines.open = true;
        while panel.setup.team.reviews().is_some() {
            panel.setup.team.next_reviews(None);
        }
        panel.act(Tap::Labels, window, cx);
        assert!(!panel.queue.iter().any(|(a, _)| watches(a)));
        assert!(panel.status.contains("who reviews"), "{}", panel.status);
        panel.setup.team.next_reviews(None);
        panel.act(Tap::Labels, window, cx);
    });
    let sent = desk.take(watches);
    assert!(matches!(
        &sent.action,
        wb::Action::Watch { project: 1, source: wb::Source::Issues { label }, daily: 3, .. }
            if label == wb::LABEL
    ));
    drop(sent);
    desk.quiet();
}
