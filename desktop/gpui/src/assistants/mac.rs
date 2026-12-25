//! The only external app interaction here is an explicit, reviewed clipboard
//! handoff. All plan checks and local lifecycle transitions run in the worker.
use super::*;
use crate::environment::{
    Action as Op, AgentStatus, Approval, Desk as Snapshot, Phase, Request, Run, State,
};
use std::{
    io::{Read, Write},
    path::PathBuf,
};
mod view;

const BILLING: &str = "https://grok.com/dashboard/billing";
const SAFETY: [&str; 5] = [
    "This personal subscription matches the editor and includes Cloud Agents.",
    "Additional usage credit is zero, including prepaid and bonus credit.",
    "Auto Top-up and all paid fallback are off. No API keys are selected.",
    "Grok 4.7 · 256k · medium · Fast off. No Auto, Router or other models.",
    "One empty macOS beta machine is included. No repository, secrets or tools attached.",
];

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Control {
    Enter,
    Exit,
    Reload,
    Billing,
    Files,
    Evidence,
    More,
    Prepare,
    Check,
    Toggle(usize),
    Review,
    Dismiss,
    Confirm,
    Link,
    Refresh,
    Record,
    Stop,
    Stopped,
    Unused,
    Reconcile,
    Cancel,
    Delete,
}

impl Control {
    fn question(self, phase: Phase) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Review if phase == Phase::Prepared => (
                "Copy a single setup brief?",
                "For one fresh Grok Build Mac only. The brief requests a ready terminal, with no app files or repository. You must start it yourself in the Agents Window. No automatic retry. Other apps can read the clipboard.",
                "Recheck & copy brief",
            ),
            Self::Review => (
                "Copy the simulator test?",
                "One Python command contains the six files shown. Paste only in this Mac’s shared terminal. It verifies their digest, creates a private folder and temporary iPhone simulator, runs one UI test and deletes only that simulator. No signing or upload. Clipboard managers may retain this command.",
                "Recheck & copy test",
            ),
            Self::Stop => (
                "Record a stop request?",
                "First request a stop in Grok Build. This records your action. The machine and subscription use may continue.",
                "I requested a stop",
            ),
            Self::Stopped => (
                "Has the cloud session ended?",
                "Check the identified agent and terminal in Grok. Confirm the job and machine have stopped. Keep billing open until the usage records settle.",
                "I verified shutdown",
            ),
            Self::Unused => (
                "Confirm that no agent started",
                "Check Grok activity first. A lost response can still mean a run started. Do not close this record if uncertain.",
                "No agent started",
            ),
            Self::Reconcile => (
                "Check final usage in Grok",
                "Confirm the trial used included allowance only. Check for delayed credit use and invoices. Leave this open if anything is missing, paid or uncertain.",
                "I verified included use",
            ),
            Self::Delete => (
                "Delete local trial history?",
                "Removes this closed trial, status history and receipt from this device. Grok’s records and any external files stay unchanged.",
                "Delete local record",
            ),
            _ => (
                "Cancel this local plan?",
                "Nothing was issued to the clipboard for this trial. The cancellation stays in history.",
                "Cancel trial",
            ),
        }
    }
}

pub(super) struct Lab {
    pub(super) open: bool,
    input: Entity<Editor>,
    data: Option<Snapshot>,
    pending: Option<&'static str>,
    epoch: u64,
    checked: [bool; 5],
    confirmation: Option<Control>,
    expanded: bool,
    error: Option<&'static str>,
}

fn action(c: Control) -> Action {
    Action::Assistant(Command::Lab(c))
}

fn installed_project() -> Option<PathBuf> {
    let bin = std::env::current_exe().ok()?;
    let project = bin
        .parent()?
        .parent()?
        .join("share/formation/PocketCheck/PocketCheck.xcodeproj");
    project.is_dir().then_some(project)
}

fn unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn worker(request: &Request) -> Option<Snapshot> {
    let exe = std::env::current_exe()
        .ok()?
        .with_file_name("formation-local");
    let mut child = Process::new(exe)
        .arg("--mac-lab")
        .env_clear()
        .envs(
            [
                "HOME",
                "XDG_CONFIG_HOME",
                "XDG_DATA_HOME",
                "XDG_STATE_HOME",
                "XDG_RUNTIME_DIR",
                "DBUS_SESSION_BUS_ADDRESS",
            ]
            .into_iter()
            .filter_map(|k| std::env::var_os(k).map(|v| (k, v))),
        )
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let bytes = serde_json::to_vec(request).ok()?;
    let wrote = child.stdin.take()?.write_all(&bytes).is_ok();
    let mut reply = Vec::new();
    let read = child.stdout.take()?.take(131073).read_to_end(&mut reply);
    if !wrote || read.is_err() || reply.len() > 131072 {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    if !child.wait().ok()?.success() {
        return None;
    }
    let reply: Snapshot = serde_json::from_slice(&reply).ok()?;
    (reply.v == 1).then_some(reply)
}

impl Lab {
    pub(super) fn new(cx: &mut Context<Desktop>) -> Self {
        let input = cx.new(|cx| Editor::new("", 1, 2048, cx));
        cx.observe(&input, |_, _, cx| cx.notify()).detach();
        Self {
            open: false,
            input,
            data: None,
            pending: None,
            epoch: 0,
            checked: [false; 5],
            confirmation: None,
            expanded: false,
            error: None,
        }
    }
    fn current(&self) -> Option<&Run> {
        self.data.as_ref()?.current.as_ref()
    }
    pub(super) fn writing(&self, window: &Window, cx: &App) -> bool {
        self.input.read(cx).focus.is_focused(window)
    }
    pub(super) fn escape(&self) -> Action {
        action(if self.confirmation.is_some() {
            Control::Dismiss
        } else {
            Control::Exit
        })
    }
    pub(super) fn leave(&mut self, cx: &mut Context<Desktop>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.epoch = self.epoch.wrapping_add(1);
        self.pending = None;
        self.checked.fill(false);
        self.confirmation = None;
        self.data = None;
        self.expanded = false;
        self.error = None;
        self.input.update(cx, |editor, cx| editor.set("", cx));
    }

    fn confirmed(&self, run: &Run) -> Option<Op> {
        use Control::*;
        Some(match self.confirmation? {
            Stop => Op::StopRequested {},
            Stopped => Op::ConfirmStopped {},
            Unused => Op::ConfirmUnused {},
            Reconcile => Op::ConfirmIncluded {},
            Cancel => Op::Cancel {},
            Delete => Op::Delete {},
            Review if self.checked.iter().all(|a| *a) && run.check.as_ref()?.fresh(unix()) => {
                let [
                    personal_account,
                    zero_credits,
                    paid_extras_off,
                    fixed_included_model,
                    empty_mac,
                ] = self.checked;
                let approval = Approval {
                    source: run.source.clone(),
                    personal_account,
                    zero_credits,
                    paid_extras_off,
                    fixed_included_model,
                    empty_mac,
                };
                match run.phase {
                    Phase::Prepared => Op::Issue { approval },
                    Phase::Linked => Op::Transfer { approval },
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    fn receive(&mut self, mut snapshot: Snapshot, cx: &mut Context<Desktop>) {
        self.error = None;
        self.checked.fill(false);
        self.confirmation = None;
        self.input.update(cx, |editor, cx| {
            let linking = snapshot
                .current
                .as_ref()
                .is_some_and(|r| r.phase == Phase::Issued);
            editor.entry(
                if linking { 1 } else { 3 },
                if linking {
                    "Grok agent ID, starting with bc-"
                } else {
                    "Paste the simulator receipt JSON"
                },
            );
            editor.set("", cx)
        });
        if let Some(text) = snapshot.copy.take() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
        self.data = Some(snapshot);
    }
}

impl Desktop {
    pub(crate) fn open_mac(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let desk = &mut self.assistants;
        desk.selected = Build;
        desk.step = Step::Draft;
        desk.lab.leave(cx);
        desk.lab.open = true;
        self.mac_action(Control::Reload, window, cx);
    }

    pub(super) fn mac_action(
        &mut self,
        control: Control,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use Control::*;
        if control == Enter {
            self.open_mac(window, cx);
            return;
        }
        let desk = &mut self.assistants;
        let lab = &mut desk.lab;
        if !lab.open {
            return;
        }
        if control == Exit {
            lab.leave(cx);
            desk.scroll.set_offset(Default::default());
            desk.detail.focus(window, cx);
            return;
        }
        if lab.pending.is_some() {
            return;
        }
        let operation = match control {
            Billing => {
                cx.open_url(BILLING);
                return;
            }
            Evidence => {
                let epoch = lab.epoch;
                let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
                    files: false,
                    directories: true,
                    multiple: false,
                    prompt: Some("Check Pocket Check evidence".into()),
                });
                lab.pending = Some("Choose the evidence folder…");
                desk.detail.focus(window, cx);
                cx.spawn(async move |view, cx| {
                    let selected = picker.await;
                    let _ = view.update(cx, |this, cx| {
                        let lab = &mut this.assistants.lab;
                        if this.page != Page::Assistants || !lab.open || lab.epoch != epoch {
                            return;
                        }
                        lab.pending = None;
                        match selected {
                            Ok(Ok(Some(mut paths))) if paths.len() == 1 => {
                                this.mac_request(
                                    Op::MatchFiles {
                                        directory: paths.remove(0),
                                    },
                                    cx,
                                );
                            }
                            Ok(Ok(None)) => {}
                            _ => {
                                lab.error = Some(
                                    "Could not open a folder. Check your desktop file chooser.",
                                )
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
                return;
            }
            Files => {
                if let Some(path) = installed_project() {
                    cx.reveal_path(&path)
                }
                return;
            }
            More => {
                lab.expanded = !lab.expanded;
                return;
            }
            Toggle(i) if i < SAFETY.len() && lab.confirmation.is_none() => {
                lab.checked[i] = !lab.checked[i];
                return;
            }
            Dismiss | Review | Stop | Stopped | Unused | Reconcile | Cancel | Delete => {
                lab.confirmation = (control != Dismiss).then_some(control);
                desk.detail.focus(window, cx);
                desk.scroll.set_offset(Default::default());
                return;
            }
            Confirm => {
                let Some(op) = lab.current().and_then(|r| lab.confirmed(r)) else {
                    lab.error =
                        Some("Review expired. Reload the trial and check the subscription again.");
                    lab.confirmation = None;
                    return;
                };
                op
            }
            Reload => Op::Read {},
            Prepare => Op::Prepare {},
            Check => Op::Check {},
            Refresh => Op::Refresh {},
            Link => Op::Link {
                agent: lab.input.read(cx).value().trim().to_string(),
            },
            Record => {
                let Ok(receipt) = serde_json::from_str(lab.input.read(cx).value()) else {
                    lab.error = Some(
                        "Paste only the full receipt.json from the test. No transcript or command.",
                    );
                    return;
                };
                Op::Record { receipt }
            }
            _ => return,
        };
        desk.detail.focus(window, cx);
        self.mac_request(operation, cx);
    }

    fn mac_request(&mut self, operation: Op, cx: &mut Context<Self>) {
        let desk = &mut self.assistants;
        let lab = &mut desk.lab;
        lab.pending = Some(match &operation {
            Op::MatchFiles { .. } => "Comparing local artifacts…",
            Op::Check {} | Op::Issue { .. } | Op::Transfer { .. } => {
                "Checking Grok’s native subscription…"
            }
            Op::Link { .. } | Op::Refresh {} => "Reading this agent’s metadata…",
            _ => "Opening local records…",
        });
        let request = Request {
            v: 1,
            key: lab.current().map(|r| r.key.clone()),
            action: operation,
        };
        let epoch = lab.epoch;
        lab.confirmation = None;
        lab.error = None;
        desk.scroll.set_offset(Default::default());
        let task = cx
            .background_executor()
            .spawn(async move { worker(&request) });
        cx.spawn(async move |view,cx|{
            let result=task.await;
            let _=view.update(cx,|this,cx|{
                let a=&mut this.assistants;
                if this.page!=Page::Assistants || !a.lab.open || a.lab.epoch!=epoch{return}
                a.lab.pending=None;
                if let Some(snapshot)=result {
                    let expires=snapshot.current.as_ref().and_then(|r|r.check.as_ref()).is_some_and(|c|c.fresh(unix()));
                    a.lab.receive(snapshot,cx);
                    if expires {
                        cx.spawn(async move |view,cx|{
                            cx.background_executor().timer(Duration::from_secs(181)).await;
                            let _=view.update(cx,|_,cx|cx.notify());
                        }).detach();
                    }
                } else {
                    a.lab.checked.fill(false);
                    a.lab.data=None;
                    a.lab.error=Some("Could not confirm this action. Reload the record and check Grok before any retry.");
                }
                cx.notify();
            });
        }).detach();
    }
}
