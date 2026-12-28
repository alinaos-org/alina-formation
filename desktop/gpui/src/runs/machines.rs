//! The owner's other computers: naming one, comparing its key, running a
//! project's checks there and moving a whole run there and back. The worker
//! holds every rule. Nothing is sent from here without a second press.
use super::{view::*, *};

/// What a press on the second button would do to the chosen computer.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Want {
    Tools,
    Checks,
    Remove,
}

pub(super) struct Machines {
    /// Name, host, user, port, key file and program, in the order shown.
    fields: [Entity<Editor>; 6],
    list: Vec<wb::Machine>,
    pub(super) open: bool,
    /// The form is on screen, for a new computer or a corrected address.
    adding: bool,
    chosen: Option<i64>,
    want: Option<Want>,
    /// What came of the last request about a computer.
    note: String,
    /// A queued entry the owner is about to place.
    placing: Option<i64>,
    /// The owner asked to send the open run, or to take it back.
    pub(super) sending: bool,
}

/// The form's fields and what each is for.
const FIELDS: [(&str, &str, usize); 6] = [
    ("Name", "What you call it, such as Tower…", 40),
    ("Host", "Its host name or address…", 253),
    ("User", "Your user name there…", 33),
    ("SSH port", "22", 5),
    (
        "Private key file",
        "Full path of your key file, or empty to use your SSH agent…",
        1024,
    ),
    (
        "Formation on that computer",
        "Full path of formation-local there…",
        1024,
    ),
];

impl Machines {
    pub(super) fn new(cx: &mut Context<Panel>) -> Self {
        let fields = FIELDS.map(|(name, hint, limit)| {
            let e = cx.new(|cx| {
                let mut e = Editor::new(hint, 1, limit, cx);
                e.entry(1, name);
                e
            });
            cx.observe(&e, |_, _, cx| cx.notify()).detach();
            e
        });
        Self {
            fields,
            list: Vec::new(),
            open: false,
            adding: false,
            chosen: None,
            want: None,
            note: String::new(),
            placing: None,
            sending: false,
        }
    }

    fn chosen(&self) -> Option<&wb::Machine> {
        self.list.iter().find(|m| Some(m.id) == self.chosen)
    }

    /// The confirmed computer work would go to: the chosen one, or the first.
    fn target(&self) -> Option<&wb::Machine> {
        self.chosen()
            .filter(|m| m.trusted)
            .or_else(|| self.list.iter().find(|m| m.trusted))
    }

    /// The computer that runs a project's checks, if it is not this one.
    pub(super) fn checks(&self, project: Option<i64>) -> Option<&wb::Machine> {
        let project = project?;
        self.list.iter().find(|m| m.projects.contains(&project))
    }

    /// A question that Escape answers with no.
    pub(super) fn asking(&self) -> bool {
        self.want.is_some() || self.placing.is_some() || self.form() && !self.list.is_empty()
    }

    /// Whether the form is on screen.
    pub(super) fn form(&self) -> bool {
        self.open && self.adding
    }

    pub(super) fn quiet(&mut self) {
        self.want = None;
        self.placing = None;
        self.sending = false;
        self.adding = false;
    }
}

/// A computer in a few sentences.
fn standing(m: &wb::Machine) -> String {
    let r = &m.reach;
    let mut say = format!("{} is {} at {}, port {}.", r.name, r.user, r.host, r.port);
    if !m.trusted {
        say.push_str(" You have not confirmed its key, so nothing is sent there.");
        return say;
    }
    match &m.facts {
        Some(f) if f.needs.is_empty() => say.push_str(&format!(
            " When it last answered, it was ready, with {} processors and {} GiB of memory.",
            f.cpus,
            f.memory_mib.div_ceil(1024)
        )),
        Some(f) => say.push_str(&format!(" It still needs this: {}", f.needs.join(" "))),
        None => say.push_str(" It has not said yet whether it can run checks."),
    }
    if m.facts.as_ref().is_some_and(|f| !f.stays) {
        say.push_str(" Work there ends when the connection is lost.");
    }
    for (n, one, more) in [
        (m.projects.len(), "project runs", "projects run"),
        (m.runs.len(), "run is", "runs are"),
    ] {
        match n {
            0 => {}
            1 => say.push_str(&format!(" 1 {one} {}there.", tail(one))),
            n => say.push_str(&format!(" {n} {more} {}there.", tail(one))),
        }
    }
    say
}

fn tail(what: &str) -> &'static str {
    if what.starts_with("project") {
        "its checks "
    } else {
        ""
    }
}

/// Where a run is while another computer has it.
fn away(a: &wb::Away) -> String {
    let mut say = format!(
        "{} has this run. What is shown here is what it last said.",
        a.name
    );
    if a.seen == 0 {
        say = format!(
            "This run was sent to {}, which has not answered yet.",
            a.name
        );
    }
    if !a.note.is_empty() {
        say.push(' ');
        say.push_str(&a.note);
    }
    say
}

impl Panel {
    /// The project's checks, and where they run.
    pub(super) fn checked_on(&self) -> String {
        self.machines
            .checks(self.project)
            .map_or_else(String::new, |m| format!(" They run on {}.", m.reach.name))
    }

    /// Read the owner's computers again. This contacts none of them.
    pub(super) fn machines_listed(
        &mut self,
        list: Vec<wb::Machine>,
        about: Option<i64>,
        note: String,
    ) {
        let m = &mut self.machines;
        m.list = list;
        if !note.is_empty() {
            m.note = note;
            m.want = None;
            m.adding = false;
        }
        if about.is_some() {
            m.chosen = about;
        } else if m.chosen().is_none() {
            m.chosen = m.list.first().map(|m| m.id);
        }
    }

    fn fill_machine(&mut self, cx: &mut Context<Self>) {
        let r = self.machines.chosen().map(|m| &m.reach);
        let text = match r {
            Some(r) => [
                r.name.clone(),
                r.host.clone(),
                r.user.clone(),
                r.port.to_string(),
                r.key_file.clone(),
                r.program.clone(),
            ],
            None => ["", "", "", "22", "", ""].map(str::to_owned),
        };
        for (field, text) in self.machines.fields.iter().zip(text) {
            field.update(cx, |e, cx| e.set(&text, cx));
        }
    }

    fn typed(&self, cx: &Context<Self>) -> Result<wb::Reach, &'static str> {
        let [name, host, user, port, key_file, program] =
            [0, 1, 2, 3, 4, 5].map(|i| self.machines.fields[i].read(cx).value().trim().to_owned());
        let reach = wb::Reach {
            name,
            host,
            user,
            port: port
                .parse()
                .map_err(|_| "Give the SSH port as a number, usually 22.")?,
            key_file,
            program,
        };
        wb::validate_reach(&reach)?;
        Ok(reach)
    }

    fn form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.machines.quiet();
        self.machines.adding = true;
        self.fill_machine(cx);
        cx.on_next_frame(window, |this, window, cx| {
            let first = this.machines.fields[0].read(cx).focus.clone();
            first.focus(window, cx);
        });
    }

    /// Handle a control about another computer. Anything else is ignored.
    pub(super) fn machine(&mut self, tap: Tap, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.machines.chosen().cloned();
        match (tap, chosen) {
            (Tap::Machines, _) => {
                self.machines.open = !self.machines.open;
                self.machines.quiet();
                self.machines.note.clear();
                if !self.machines.open {
                    self.root.focus(window, cx);
                } else if self.machines.list.is_empty() {
                    self.form(window, cx);
                } else {
                    self.ask(wb::Action::Machines, true);
                }
            }
            (Tap::Machine(i), _) => {
                self.machines.quiet();
                self.machines.note.clear();
                self.machines.chosen = self.machines.list.get(i).map(|m| m.id);
            }
            (Tap::MachineNew, _) => {
                self.machines.chosen = None;
                self.form(window, cx);
            }
            (Tap::MachineEdit, Some(_)) => self.form(window, cx),
            (Tap::MachineSave, _) if self.machines.adding => match self.typed(cx) {
                Ok(reach) => {
                    self.status = format!("Asking {} for its key…", reach.name);
                    self.ask(
                        wb::Action::AddMachine {
                            machine: Box::new(reach),
                        },
                        false,
                    );
                }
                Err(why) => self.status = why.into(),
            },
            (Tap::MachineMatch, Some(m)) if !m.trusted => self.ask(
                wb::Action::TrustMachine {
                    machine: m.id,
                    fingerprint: m.fingerprint,
                    confirmed: true,
                },
                false,
            ),
            (Tap::MachineLook, Some(m)) if m.trusted => {
                self.status = format!("Asking {} how it is…", m.reach.name);
                // Without granted checks there are no tools to ask about.
                let project = self.project.filter(|p| {
                    self.projects
                        .iter()
                        .any(|l| l.project == *p && l.checks > 0)
                });
                self.ask(
                    wb::Action::ProbeMachine {
                        machine: m.id,
                        project,
                    },
                    false,
                );
            }
            (Tap::MachineWant(want), Some(_)) => {
                self.machines.want = (self.machines.want != Some(want)).then_some(want);
            }
            (Tap::MachineHere, _) => {
                if let Some(project) = self.project {
                    self.ask(
                        wb::Action::UseMachine {
                            project,
                            machine: None,
                            confirmed: true,
                        },
                        false,
                    );
                }
            }
            (Tap::ConfirmMachine, _) if self.machines.placing.is_some() => {
                let to = self.machines.target().map(|m| m.id);
                if let (Some(item), Some(machine)) = (self.machines.placing.take(), to) {
                    self.ask(
                        wb::Action::PlaceEntry {
                            item,
                            machine: Some(machine),
                            confirmed: true,
                        },
                        false,
                    );
                }
            }
            (Tap::ConfirmMachine, Some(m)) if self.machines.open => {
                let machine = m.id;
                match (self.machines.want.take(), self.project) {
                    (Some(Want::Remove), _) => self.ask(
                        wb::Action::RemoveMachine {
                            machine,
                            confirmed: true,
                        },
                        false,
                    ),
                    (Some(Want::Checks), Some(project)) => self.ask(
                        wb::Action::UseMachine {
                            project,
                            machine: Some(machine),
                            confirmed: true,
                        },
                        false,
                    ),
                    (Some(Want::Tools), Some(project)) => {
                        // This can take long, so it does not hold up reading.
                        self.drive(wb::Action::PrepareMachine {
                            machine,
                            project,
                            confirmed: true,
                        });
                        if self.driver.is_some() {
                            self.status = format!(
                                "Copying the tools to {}. This can take a while.",
                                m.reach.name
                            );
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Move the open run, or a queued entry. Anything else is ignored.
    pub(super) fn moving(&mut self, tap: Tap) {
        let Some(run) = self.run.as_ref().map(|r| r.id.clone()) else {
            if let Tap::Place(i) = tap {
                self.place(i);
            }
            return;
        };
        let gone = self.run.as_ref().and_then(|r| r.away.clone());
        match (tap, gone) {
            (Tap::Follow, Some(a)) => {
                self.status = format!("Asking {} about this run…", a.name);
                self.drive(wb::Action::FollowRun { run });
            }
            (Tap::Send, Some(_)) => {
                self.machines.sending = !self.machines.sending && self.driver.is_none();
            }
            (Tap::ConfirmSend, Some(_)) if self.machines.sending => {
                self.machines.sending = false;
                self.drive(wb::Action::ReclaimRun {
                    run,
                    confirmed: true,
                });
            }
            (Tap::Send, None) if self.sendable() => {
                self.machines.sending = !self.machines.sending;
                self.consulting = false;
                self.removing = false;
            }
            (Tap::Elsewhere, None) => {
                let ready: Vec<i64> = self
                    .machines
                    .list
                    .iter()
                    .filter(|m| m.trusted)
                    .map(|m| m.id)
                    .collect();
                let now = self.machines.target().map(|m| m.id);
                let at = ready.iter().position(|id| Some(*id) == now);
                self.machines.chosen = at.map(|at| ready[(at + 1) % ready.len()]);
            }
            (Tap::ConfirmSend, None)
                if self.machines.sending && self.sendable() && self.unfit().is_none() =>
            {
                let Some((machine, name)) =
                    self.machines.target().map(|m| (m.id, m.reach.name.clone()))
                else {
                    return;
                };
                self.machines.sending = false;
                self.status = format!("Sending the run to {name}…");
                // Recorded replies are answered by nobody.
                let simulated = self.run.as_ref().is_some_and(|r| r.simulated);
                let team = self.setup.team;
                self.drive(wb::Action::SendRun {
                    run,
                    machine,
                    advisor: (!simulated).then(|| team.answers()),
                    reviewer: if simulated { None } else { team.reviews() },
                    confirmed: true,
                });
            }
            _ => {}
        }
    }

    fn place(&mut self, i: usize) {
        let Some((id, place)) = self.lines.placed(i) else {
            return;
        };
        if place.is_empty() {
            self.machines.want = None;
            self.machines.placing = (self.machines.placing != Some(id)).then_some(id);
        } else {
            self.ask(
                wb::Action::PlaceEntry {
                    item: id,
                    machine: None,
                    confirmed: true,
                },
                false,
            );
        }
    }

    /// Whether the open run could go on somewhere else.
    fn sendable(&self) -> bool {
        self.machines.target().is_some()
            && self.run.as_ref().is_some_and(|r| {
                r.away.is_none()
                    && r.whole.is_none()
                    && !r.active
                    && r.asking.is_empty()
                    && !self.driving(r)
                    && !matches!(r.state, wb::RunState::Verified | wb::RunState::Unverified)
            })
    }

    /// Why the chosen advisors cannot answer on another computer.
    fn unfit(&self) -> Option<&'static str> {
        let run = self.run.as_ref()?;
        let team = self.setup.team;
        let paid = std::iter::once(team.answers())
            .chain(team.reviews())
            .flat_map(|a| run.policy.reach(&a))
            .any(|a| a.client.metered().is_some());
        (paid && !run.simulated).then_some(
            "An API account answers only on this computer. Choose subscription clients to answer and review first.",
        )
    }

    /// The computers, the chosen one and what can be done with it.
    pub(super) fn machines_card(&self, window: &Window, cx: &Context<Self>) -> Div {
        let m = &self.machines;
        let mut body = card()
            .p_4()
            .gap_3()
            .child(heading("Other computers", 17.))
            .child(hint(
                "Another Linux computer of yours can run a project's checks, or take over a whole run while this one is closed. It needs Nix, an SSH server and the same version of Formation.",
            ));
        if !m.list.is_empty() {
            let mut picker = row().flex_wrap().gap_2();
            for (i, one) in m.list.iter().enumerate() {
                let now = Some(one.id) == m.chosen;
                picker = picker.child(
                    button(
                        cx,
                        gpui::SharedString::from(format!("machine-{i}")),
                        one.reach.name.clone(),
                        Tap::Machine(i),
                        now,
                    )
                    .aria_label(format!(
                        "Computer {}{}{}",
                        one.reach.name,
                        if one.trusted { "" } else { ", not confirmed" },
                        if now { ", selected" } else { "" }
                    )),
                );
            }
            body =
                body.child(picker.child(quiet(cx, "machine-new", "Add another…", Tap::MachineNew)));
        }
        if m.adding {
            for ((name, _, _), field) in FIELDS.iter().zip(&m.fields) {
                body = body.child(
                    col()
                        .gap_1()
                        .child(label(*name, 13., MUTED))
                        .child(views::field(field, window, cx)),
                );
            }
            return body
                .child(hint(
                    "This only reads the key that the computer presents. Nothing is sent there until you have compared it.",
                ))
                .child(row().child(primary(
                    cx,
                    "machine-save",
                    "Read its key",
                    Tap::MachineSave,
                )));
        }
        let Some(chosen) = m.chosen() else {
            return body;
        };
        let line = standing(chosen);
        body = body.child(spoken(
            div().child(label(&line, 14., INK)),
            "machine-standing",
            line.clone(),
        ));
        // The status line says it first.
        if !m.note.is_empty() && chosen.trusted && m.note != self.status {
            body = body.child(spoken(
                div().child(hint(&m.note)),
                "machine-note",
                m.note.clone(),
            ));
        }
        let name = &chosen.reach.name;
        let want = |id: &'static str, text: String, want| {
            button(cx, id, text, Tap::MachineWant(want), m.want == Some(want))
        };
        if !chosen.trusted {
            let compare = format!(
                "{name} presented this key: {}. On {name}, run ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub and compare. If the two differ, another computer may be answering in its place.",
                chosen.fingerprint
            );
            body = body
                .child(spoken(
                    col()
                        .gap_2()
                        .child(label(format!("{name} presented this key:"), 14., WARN))
                        .child(label(&chosen.fingerprint, 14., INK).font_family(theme::mono()))
                        .child(hint(format!("On {name}, run this and compare:")))
                        .child(
                            label("ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub", 13., INK)
                                .font_family(theme::mono()),
                        )
                        .child(hint(
                            "If the two differ, another computer may be answering in its place.",
                        )),
                    "machine-key",
                    compare,
                ))
                .child(
                    row()
                        .flex_wrap()
                        .gap_2()
                        .child(primary(
                            cx,
                            "machine-match",
                            "I compared them, and they match",
                            Tap::MachineMatch,
                        ))
                        .child(button(
                            cx,
                            "machine-edit",
                            "Change its address…",
                            Tap::MachineEdit,
                            false,
                        ))
                        .child(want("machine-remove", "Remove…".into(), Want::Remove)),
                );
        } else {
            let project = self
                .projects
                .iter()
                .find(|p| Some(p.project) == self.project);
            let mut controls = row().flex_wrap().gap_2().child(button(
                cx,
                "machine-look",
                "Look again",
                Tap::MachineLook,
                false,
            ));
            if let Some(p) = project.filter(|p| p.checks > 0) {
                controls = controls.child(want(
                    "machine-tools",
                    format!("Copy the tools of {} there…", p.name),
                    Want::Tools,
                ));
                controls = controls.child(if chosen.projects.contains(&p.project) {
                    button(
                        cx,
                        "machine-here",
                        format!("Check {} on this computer again", p.name),
                        Tap::MachineHere,
                        false,
                    )
                } else {
                    want(
                        "machine-checks",
                        format!("Check {} there…", p.name),
                        Want::Checks,
                    )
                });
            }
            body = body.child(
                controls
                    .child(button(
                        cx,
                        "machine-edit",
                        "Change its address…",
                        Tap::MachineEdit,
                        false,
                    ))
                    .child(want("machine-remove", "Remove…".into(), Want::Remove)),
            );
        }
        let project = project_name(self);
        let (question, yes) = match m.want {
            Some(Want::Tools) => (
                format!(
                    "Copy the tools that the checks of {project} use into the Nix store of {name}? It first fetches them from the caches it already trusts, and this computer sends the rest."
                ),
                "Copy them",
            ),
            Some(Want::Checks) => (
                format!(
                    "Run the checks of {project} on {name} from now on? It gets the project's files at each step, and the check settings. Files Git does not track stay here."
                ),
                "Run them there",
            ),
            Some(Want::Remove) => (
                format!("Forget {name}? Formation there removes what it kept for you."),
                "Forget it",
            ),
            None => return body,
        };
        body.child(self.question(question, yes, Tap::ConfirmMachine, "Ctrl Shift R", cx))
    }

    fn question(
        &self,
        question: String,
        yes: &str,
        tap: Tap,
        key: &str,
        cx: &Context<Self>,
    ) -> Div {
        let question = format!("{question} Esc cancels.");
        col()
            .gap_2()
            .child(spoken(
                div().child(label(&question, 14., WARN)),
                "machine-question",
                question.clone(),
            ))
            .child(
                row().child(
                    primary(cx, "machine-confirm", format!("{yes}   {key}"), tap)
                        .aria_keyshortcuts(key.replace("Ctrl", "Control").replace(' ', "+")),
                ),
            )
    }

    /// The way to change which computer does a queued entry, and the question
    /// that comes first.
    pub(super) fn place_row(
        &self,
        i: usize,
        item: &wb::QueueItem,
        cx: &Context<Self>,
    ) -> Option<(gpui::Stateful<Div>, Option<Div>)> {
        let target = self.machines.target().map(|m| m.reach.name.clone());
        let text = match &target {
            _ if !item.place.is_empty() => "Do it on this computer instead".to_owned(),
            Some(name) => format!("Do it on {name}…"),
            None => return None,
        };
        let change = button(
            cx,
            gpui::SharedString::from(format!("place-{}", item.id)),
            text.clone(),
            Tap::Place(i),
            self.machines.placing == Some(item.id),
        )
        .aria_label(format!("{text} {}", item.goal));
        let asked = (self.machines.placing == Some(item.id))
            .then_some(target)
            .flatten();
        let question = asked.map(|name| {
            self.question(
                format!(
                    "Do this on {name}? When its turn comes, {name} gets the project's files, the goal and its records, and the clients signed in there answer. No sign-in or key is sent."
                ),
                "Send it there",
                Tap::ConfirmMachine,
                "Ctrl Shift R",
                cx,
            )
        });
        Some((change, question))
    }

    /// Where the open run is, or where it could go on.
    pub(super) fn place_card(&self, run: &wb::RunView, cx: &Context<Self>) -> Option<Div> {
        if let Some(a) = &run.away {
            let line = away(a);
            let mut body = card().p_3().gap_2().child(spoken(
                div().child(label(
                    &line,
                    14.,
                    if a.note.is_empty() { INK } else { WARN },
                )),
                "run-away",
                line.clone(),
            ));
            if self.driving(run) {
                return Some(body.child(hint(
                    "You can close this window. The run goes on there, and Formation brings it back when you follow it again.",
                )));
            }
            body = body.child(
                row()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        primary(cx, "follow", "Follow it   Ctrl T", Tap::Follow)
                            .aria_keyshortcuts("Control+T"),
                    )
                    .child(button(
                        cx,
                        "reclaim",
                        "Go on here without it…",
                        Tap::Send,
                        self.machines.sending,
                    )),
            );
            if self.machines.sending {
                body = body.child(self.question(
                    format!(
                        "Go on here with this run as it was when it left? What {} did since then is given up. Choose this only if it will not answer again.",
                        a.name
                    ),
                    "Go on here",
                    Tap::ConfirmSend,
                    "Ctrl Shift T",
                    cx,
                ));
            }
            return Some(body);
        }
        if !self.sendable() {
            return None;
        }
        let target = self.machines.target()?;
        let name = &target.reach.name;
        let mut controls = row().flex_wrap().gap_2().child(
            button(
                cx,
                "send",
                format!("Go on with it on {name}…   Ctrl T"),
                Tap::Send,
                self.machines.sending,
            )
            .aria_keyshortcuts("Control+T"),
        );
        if self.machines.list.iter().filter(|m| m.trusted).count() > 1 {
            controls = controls.child(quiet(cx, "elsewhere", "Another computer", Tap::Elsewhere));
        }
        let mut body = col().gap_2().child(controls);
        if !self.machines.sending {
            return Some(body);
        }
        if let Some(why) = self.unfit() {
            return Some(body.child(spoken(
                div().child(label(why, 14., WARN)),
                "send-unfit",
                why.into(),
            )));
        }
        let team = self.setup.team;
        let who = if run.simulated {
            "Its recorded replies go with it.".to_owned()
        } else {
            let answers = run.policy.asks(&team.answers());
            format!(
                "{answers} answers there{}, with the sign-in on {name}. No sign-in or key is sent.",
                team.reviews().map_or_else(String::new, |r| format!(
                    " and {} reviews",
                    run.policy.asks(&r)
                ))
            )
        };
        body = body.child(self.question(
            format!(
                "Move this run to {name}? It gets this project's files, the goal and the run's records, and goes on also while this computer is closed. {who}"
            ),
            "Move it there",
            Tap::ConfirmSend,
            "Ctrl Shift T",
            cx,
        ));
        Some(body)
    }
}

fn project_name(panel: &Panel) -> &str {
    panel
        .projects
        .iter()
        .find(|p| Some(p.project) == panel.project)
        .map_or("this project", |p| p.name.as_str())
}

/// Which other computers measured results, for the evidence of a run.
pub(super) fn measured(bundle: &wb::Bundle) -> Option<String> {
    let mut all = Vec::<(&str, Vec<&str>)>::new();
    for r in bundle.results.iter().filter(|r| !r.place.is_empty()) {
        match all.iter_mut().find(|(place, _)| *place == r.place) {
            Some((_, names)) if names.contains(&r.name.as_str()) => {}
            Some((_, names)) => names.push(&r.name),
            None => all.push((&r.place, vec![&r.name])),
        }
    }
    let said: Vec<String> = all
        .iter()
        .map(|(place, names)| {
            format!(
                "{place} ran {}. Those results are its word.",
                names.join(", ")
            )
        })
        .collect();
    (!said.is_empty()).then(|| said.join(" "))
}
