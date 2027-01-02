//! Getting a project ready for development runs: link its repository, grant
//! the exact checks that may run and choose who answers and who reviews.
//! Every step is a headless workbench request the owner confirms here.
use super::{view::*, *};

/// Clients and models the owner can name. An empty model is the client's own
/// default. An API account's models are offered only while the owner has that
/// account on. Nothing here is asked until the owner confirms a request.
pub(super) const CHOICES: [(wb::Client, &str); 19] = [
    (wb::Client::Claude, ""),
    (wb::Client::Claude, "claude-haiku-5-5"),
    (wb::Client::Claude, "claude-sonnet-5-6"),
    (wb::Client::Claude, "claude-opus-5-6"),
    (wb::Client::Claude, "claude-fable-5-2"),
    (wb::Client::Codex, ""),
    (wb::Client::Grok, "grok-4.7"),
    (wb::Client::AnthropicApi, "claude-haiku-5-5"),
    (wb::Client::AnthropicApi, "claude-sonnet-5-6"),
    (wb::Client::AnthropicApi, "claude-opus-5-6"),
    (wb::Client::OpenaiApi, "gpt-6-luna"),
    (wb::Client::OpenaiApi, "gpt-6.1-terra"),
    (wb::Client::OpenaiApi, "gpt-6.2-sol"),
    (wb::Client::XaiApi, "grok-4.7"),
    (wb::Client::GoogleApi, "gemini-4-hydrogen"),
    (wb::Client::GoogleApi, "gemini-4-carbon"),
    (wb::Client::Abliteration, "arlen-1"),
    // The one model Ollama has on this computer.
    (wb::Client::Ollama, ""),
    // Formation picks one for each request, within the owner's bounds.
    (wb::Client::Auto, ""),
];
const AUTO: usize = CHOICES.len() - 1;

fn advisor(i: usize) -> wb::Advisor {
    let (client, model) = CHOICES[i % CHOICES.len()];
    wb::Advisor {
        client,
        model: model.into(),
    }
}

/// Who answers requests and who gives an opinion on the result. Without a
/// reviewer a run waits at the review for the owner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Team {
    answers: usize,
    reviews: Option<usize>,
    /// Which API accounts are on, in `Provider::ALL` order.
    on: [bool; wb::Provider::ALL.len()],
}

impl Team {
    /// Two models of one subscription, so a first run can reach a verified
    /// change. The owner sees both names and confirms before either is asked.
    pub(super) fn complete() -> Self {
        Self {
            answers: 2,
            reviews: Some(1),
            on: [false; wb::Provider::ALL.len()],
        }
    }

    /// Whether Formation chooses who answers, and who reviews.
    pub(super) fn automatic(self) -> (bool, bool) {
        (self.answers == AUTO, self.reviews == Some(AUTO))
    }

    /// Leave both to Formation, or go back to the two named models.
    pub(super) fn choose_itself(&mut self, on: bool) {
        let named = Self::complete();
        (self.answers, self.reviews) = if on {
            (AUTO, Some(AUTO))
        } else {
            (named.answers, named.reviews)
        };
    }

    /// The models that can race now, by their place in `CHOICES`.
    pub(super) fn racers(self) -> Vec<(usize, wb::Advisor)> {
        (0..AUTO)
            .filter(|i| self.offered(*i))
            .map(|i| (i, advisor(i)))
            .collect()
    }

    fn offered(self, i: usize) -> bool {
        match advisor(i).client.metered() {
            Some(p) => wb::Provider::ALL
                .iter()
                .zip(self.on)
                .any(|(q, on)| *q == p && on),
            None => true,
        }
    }

    /// The place of an advisor this window can offer now and is not using.
    fn place(self, wanted: &wb::Advisor) -> Option<usize> {
        (0..CHOICES.len())
            .find(|i| advisor(*i) == *wanted)
            .filter(|i| self.offered(*i) && *i != self.answers)
    }

    fn answer_with(&mut self, i: usize) {
        self.answers = i;
        let author = self.answers().label();
        if self.reviews().is_some_and(|r| !r.independent(&author)) {
            self.reviews = None;
        }
    }

    /// Take which API accounts are on. A choice that is no longer offered
    /// falls back to the first one and to no reviewer, never to a paid route.
    pub(super) fn allow(&mut self, on: [bool; wb::Provider::ALL.len()]) {
        self.on = on;
        if !self.offered(self.answers) {
            self.answers = 0;
            self.reviews = None;
        }
        if self.reviews.is_some_and(|i| !self.offered(i)) {
            self.reviews = None;
        }
    }

    pub(super) fn answers(self) -> wb::Advisor {
        advisor(self.answers)
    }

    pub(super) fn reviews(self) -> Option<wb::Advisor> {
        self.reviews.map(advisor)
    }

    /// Who would be asked for this request, if anyone may be.
    pub(super) fn asked(self, ask: &wb::Ask) -> Option<wb::Advisor> {
        match ask {
            wb::Ask::Review { author, .. } => self.reviews().filter(|r| r.independent(author)),
            _ => Some(self.answers()),
        }
    }

    pub(super) fn next_answers(&mut self) {
        let next = (1..=CHOICES.len())
            .map(|n| (self.answers + n) % CHOICES.len())
            .find(|i| self.offered(*i))
            .unwrap_or(0);
        self.answer_with(next);
    }

    /// The next reviewer who is not the author, then nobody.
    pub(super) fn next_reviews(&mut self, author: Option<&str>) {
        let author = author.map_or_else(|| self.answers().label(), str::to_owned);
        let from = self.reviews.map_or(0, |i| i + 1);
        self.reviews =
            (from..CHOICES.len()).find(|i| self.offered(*i) && advisor(*i).independent(&author));
    }
}

/// Checks being reviewed before they are granted.
pub(super) struct Grant {
    project: i64,
    /// The revision these would replace, once it has been read.
    previous: Option<i64>,
    notes: Vec<String>,
    /// Copying outside packages from this computer could add more checks.
    more: bool,
    /// Packages that could be downloaded for more checks.
    fetch: Vec<wb::Fetch>,
    /// That copy is being made.
    copying: bool,
    /// The download is running.
    fetching: bool,
    /// The granted tests are being tried, to see which already fail.
    trying: bool,
    /// The first suggestion has arrived. Until then nothing else is tried,
    /// so its answer cannot be taken for a later one.
    offered: bool,
    runner: Option<Box<wb::Runner>>,
    /// The owner's own command, when it takes the place of the suggestion.
    command: String,
    /// The owner confirmed and the worker has not answered yet.
    sent: bool,
}

impl Grant {
    /// Whether checks granted before can be tried now.
    fn untried(&self) -> bool {
        self.offered && !self.sent && !self.copying && self.previous.is_some_and(|p| p > 0)
    }
}

pub(super) struct Setup {
    pub(super) root: Entity<Editor>,
    pub(super) runner: Entity<Editor>,
    pub(super) command: Entity<Editor>,
    /// The name of a model the owner prefers.
    pub(super) prefer: Entity<Editor>,
    pub(super) unlinked: Vec<wb::Unlinked>,
    target: Option<i64>,
    /// The folder joins the open project instead of starting one.
    beside: bool,
    read_only: bool,
    /// The repositories of the open project, as last read.
    repos: Option<(i64, Repos)>,
    /// The one its owner asked to take out.
    dropping: Option<usize>,
    /// A link was asked for, and its answer has not arrived.
    joining: bool,
    pub(super) linking: bool,
    pub(super) grant: Option<Grant>,
    pub(super) team: Team,
    /// What this project's own results favour, and why.
    pub(super) advice: Option<(Option<wb::Advisor>, String)>,
}

impl Setup {
    pub(super) fn new(cx: &mut Context<Panel>) -> Self {
        let mut field = |hint, name| {
            let e = cx.new(|cx| {
                let mut e = Editor::new(hint, 1, 4096, cx);
                e.entry(1, name);
                e
            });
            cx.observe(&e, |_, _, cx| cx.notify()).detach();
            e
        };
        Self {
            root: field("Full path of the repository folder…", "Repository folder"),
            runner: field("Full path of a runner file…", "Runner file"),
            command: field("Such as make test…", "Your own test command"),
            prefer: field("Such as grok-5…", "A model you prefer"),
            unlinked: Vec::new(),
            target: None,
            beside: false,
            read_only: false,
            repos: None,
            dropping: None,
            joining: false,
            linking: false,
            grant: None,
            team: Team::complete(),
            advice: None,
        }
    }

    fn target(&self) -> Option<&wb::Unlinked> {
        self.unlinked
            .iter()
            .find(|p| Some(p.project) == self.target)
    }
}

/// What a project has beside its first repository.
struct Repos {
    /// The first one: its name in private copies and its folder.
    first: (String, String),
    companions: Vec<wb::Companion>,
    submodules: Vec<wb::Submodule>,
}

/// One repository as the owner reads it.
fn placed(at: &str, root: &str, read_only: bool, closed: &[String]) -> String {
    let mut text = if at.is_empty() {
        root.to_owned()
    } else {
        format!("{at}, from {root}")
    };
    text.push_str(if read_only {
        ". Read and tested, never changed."
    } else {
        ". A goal may change it."
    });
    if !closed.is_empty() {
        text.push_str(&format!(" Closed to every goal: {}.", closed.join(", ")));
    }
    text
}

/// The downloads on offer, in words.
fn told(fetch: &[wb::Fetch]) -> String {
    fetch
        .iter()
        .map(wb::Fetch::label)
        .collect::<Vec<_>>()
        .join(", and ")
}

/// One check as the owner reads it before granting it.
fn spelled(check: &wb::Check) -> String {
    let l = &check.limits;
    let command: Vec<String> = check
        .argv
        .iter()
        .map(|a| {
            if a.is_empty() || a.chars().any(char::is_whitespace) {
                format!("{a:?}")
            } else {
                a.clone()
            }
        })
        .collect();
    format!(
        "{}. Runs {}{}. At most {} s, {} MiB of memory and {} processors.",
        check.name,
        command.join(" "),
        if check.folder.is_empty() {
            String::new()
        } else {
            format!(" in {}", check.folder)
        },
        l.seconds,
        l.memory_mib,
        l.cpus
    ) + &check.look.as_ref().map_or_else(String::new, |look| {
        let pages: Vec<String> = look.pages.iter().map(wb::Page::said).collect();
        format!(
            " Then opens in {} at {}: {}.",
            look.browser,
            look.measured(),
            pages.join("; ")
        )
    })
}

impl Panel {
    /// Read the project's build files and show checks the owner could grant.
    pub(super) fn suggest(&mut self, project: i64) {
        self.setup.grant = Some(Grant {
            project,
            previous: None,
            notes: Vec::new(),
            more: false,
            fetch: Vec::new(),
            copying: false,
            fetching: false,
            trying: false,
            offered: false,
            runner: None,
            command: String::new(),
            sent: false,
        });
        self.ask(wb::Action::Runner { project }, true);
        self.ask(
            wb::Action::Suggest {
                project,
                prepare: false,
                command: String::new(),
            },
            false,
        );
    }

    /// Handle a setup control. Anything else is ignored.
    pub(super) fn prepare(&mut self, tap: Tap, window: &mut Window, cx: &mut Context<Self>) {
        match tap {
            Tap::Linking => {
                // With nothing linked yet the card is always open.
                self.setup.linking = !self.setup.linking || self.projects.is_empty();
                (self.setup.joining, self.setup.dropping) = (false, None);
                if let Some(project) = self.project.filter(|_| self.setup.linking) {
                    self.ask(wb::Action::Desk { project }, true);
                }
                if self.setup.linking {
                    self.setup.grant = None;
                    self.accounts.open = false;
                    cx.on_next_frame(window, |this, window, cx| {
                        this.setup.root.read(cx).focus.clone().focus(window, cx);
                    });
                } else {
                    self.root.focus(window, cx);
                }
            }
            Tap::Beside => self.setup.beside = true,
            Tap::ReadOnly => self.setup.read_only = !self.setup.read_only,
            Tap::Detach(i) => {
                if self.setup.dropping != Some(i) {
                    self.setup.dropping = Some(i);
                    self.status = "Press again to take that repository out of the project. The repository stays as it is.".into();
                } else if let Some((project, repos)) = &self.setup.repos
                    && let Some(one) = repos.companions.get(i)
                {
                    let (project, at) = (*project, one.at.clone());
                    (self.setup.dropping, self.setup.joining) = (None, true);
                    self.ask(
                        wb::Action::RemoveRepository {
                            project,
                            at,
                            confirmed: true,
                        },
                        false,
                    );
                }
            }
            Tap::Target(i) => {
                self.setup.beside = false;
                // The first choice is a new project.
                self.setup.target = i
                    .checked_sub(1)
                    .and_then(|i| self.setup.unlinked.get(i))
                    .map(|p| p.project);
            }
            Tap::Pick => self.pick(cx),
            Tap::Link => {
                let root = self.setup.root.read(cx).value().trim().to_owned();
                if root.is_empty() {
                    self.status = "Give the full path of the repository folder first.".into();
                } else {
                    self.setup.linking = true;
                    self.setup.joining = true;
                    self.status = "Reading that repository…".into();
                    let joined = self.project.filter(|_| self.setup.beside);
                    let read_only = self.setup.read_only;
                    self.ask(
                        match joined {
                            Some(project) => wb::Action::AddRepository {
                                project,
                                root,
                                name: String::new(),
                                read_only,
                                closed: vec![],
                            },
                            None => match self.setup.target().map(|p| p.project) {
                                Some(project) => wb::Action::Link { project, root },
                                None => wb::Action::Adopt { root },
                            },
                        },
                        false,
                    );
                }
            }
            Tap::StopTrying => {
                if let Some(grant) = self.setup.grant.as_ref().filter(|_| self.trying()) {
                    let project = grant.project;
                    self.ask(wb::Action::StopChecks { project }, false);
                }
            }
            // Leaving the card ends what it was trying.
            Tap::Suggest if self.trying() => self.prepare(Tap::StopTrying, window, cx),
            Tap::Suggest => match (self.setup.grant.take(), self.project) {
                (None, Some(project)) => {
                    self.setup.linking = false;
                    self.accounts.open = false;
                    self.rules.open = false;
                    self.status = "Reading the project's build files…".into();
                    self.suggest(project);
                }
                _ => self.root.focus(window, cx),
            },
            Tap::Command => {
                let command = self.setup.command.read(cx).value().trim().to_owned();
                if command.is_empty() {
                    self.status = "Write the command that tests this project.".into();
                    self.setup.command.read(cx).focus.clone().focus(window, cx);
                } else if let Some(grant) = self
                    .setup
                    .grant
                    .as_mut()
                    // The first suggestion could be taken for this answer.
                    .filter(|g| g.offered && !g.copying && !g.sent)
                {
                    grant.more = false;
                    grant.fetch.clear();
                    grant.copying = true;
                    grant.runner = None;
                    grant.notes.clear();
                    grant.command.clone_from(&command);
                    let project = grant.project;
                    self.status = "Looking for the programs that command needs…".into();
                    self.ask(
                        wb::Action::Suggest {
                            project,
                            prepare: false,
                            command,
                        },
                        false,
                    );
                } else {
                    self.status = "Formation is still working on the last request.".into();
                }
            }
            // The command in the field starts the project's server here. An
            // empty field leaves that to Formation.
            Tap::Pages => {
                let command = self.setup.command.read(cx).value().trim().to_owned();
                if let Some(grant) = self
                    .setup
                    .grant
                    .as_mut()
                    .filter(|g| g.offered && !g.copying && !g.sent)
                {
                    grant.more = false;
                    grant.fetch.clear();
                    grant.copying = true;
                    grant.runner = None;
                    grant.notes.clear();
                    let project = grant.project;
                    self.status = "Looking for the project's pages and a browser…".into();
                    self.ask(
                        wb::Action::SuggestLook {
                            project,
                            command,
                            port: None,
                            pages: vec![],
                            sizes: vec![],
                        },
                        false,
                    );
                } else {
                    self.status = "Formation is still working on the last request.".into();
                }
            }
            Tap::Packages => {
                if let Some(grant) = self.setup.grant.as_mut().filter(|g| g.more && !g.sent) {
                    grant.more = false;
                    grant.fetch.clear();
                    grant.copying = true;
                    grant.runner = None;
                    grant.notes.clear();
                    let project = grant.project;
                    let command = grant.command.clone();
                    self.status =
                        "Copying what this project needs from this computer. Nothing is downloaded. This can take a few minutes.".into();
                    self.ask(
                        wb::Action::Suggest {
                            project,
                            prepare: true,
                            command,
                        },
                        false,
                    );
                }
            }
            Tap::Download if self.driver.is_some() => {
                self.status = "Formation is still working on the last request.".into();
            }
            Tap::Download => {
                if let Some(grant) = self
                    .setup
                    .grant
                    .as_mut()
                    .filter(|g| !g.fetch.is_empty() && !g.sent && !g.copying)
                {
                    let fetch = std::mem::take(&mut grant.fetch);
                    grant.more = false;
                    grant.copying = true;
                    grant.fetching = true;
                    grant.runner = None;
                    grant.notes.clear();
                    let project = grant.project;
                    let command = grant.command.clone();
                    self.status = format!("Downloading {}.", told(&fetch));
                    self.drive(wb::Action::Fetch {
                        project,
                        fetch,
                        command,
                    });
                }
            }
            Tap::SetAside if self.driver.is_some() => {
                self.status = "Formation is still working on the last request.".into();
            }
            Tap::SetAside => {
                if let Some(grant) = self.setup.grant.as_mut().filter(|g| g.untried()) {
                    grant.more = false;
                    grant.fetch.clear();
                    grant.copying = true;
                    grant.trying = true;
                    grant.runner = None;
                    grant.notes.clear();
                    let project = grant.project;
                    self.status = "Trying the granted test checks on the untouched code, to see which tests already fail. This can take as long as the tests do, a few times over.".into();
                    self.drive(wb::Action::SetAside { project });
                }
            }
            Tap::LoadRunner => {
                let path = self.setup.runner.read(cx).value().trim().to_owned();
                if let Some(grant) = &mut self.setup.grant {
                    match document::<wb::Runner>(&path).filter(|r| wb::validate_runner(r).is_ok()) {
                        Some(runner) => {
                            grant.notes.clear();
                            grant.more = false;
                            grant.fetch.clear();
                            grant.runner = Some(Box::new(runner));
                            self.status = "Read that runner file. Review each command, then grant them. Nothing is granted yet.".into();
                        }
                        None => {
                            self.status =
                                "That file is not a valid runner. Nothing was granted.".into();
                        }
                    }
                }
            }
            Tap::Grant => {
                if let Some(grant) = &mut self.setup.grant
                    && !grant.sent
                    && let (Some(previous), Some(runner)) = (grant.previous, grant.runner.clone())
                {
                    grant.sent = true;
                    let project = grant.project;
                    self.ask(
                        wb::Action::SaveRunner {
                            project,
                            previous,
                            runner,
                        },
                        false,
                    );
                }
            }
            Tap::Answers => {
                self.setup.team.next_answers();
                self.consulting = false;
                self.status = self.team_line();
            }
            Tap::Suggested => {
                if let Some(i) = self.suggested() {
                    self.setup.team.answer_with(i);
                    self.consulting = false;
                    self.status = self.team_line();
                }
            }
            Tap::Reviews => {
                let author = self.run.as_ref().and_then(|r| match r.ask.as_deref() {
                    Some(wb::Ask::Review { author, .. }) => Some(author.clone()),
                    _ => None,
                });
                self.setup.team.next_reviews(author.as_deref());
                self.consulting = false;
                self.status = self.team_line();
            }
            _ => {}
        }
    }

    fn suggested(&self) -> Option<usize> {
        let (wanted, _) = self.setup.advice.as_ref()?;
        self.setup.team.place(wanted.as_ref()?)
    }

    /// What this project's results say about who should answer. The owner
    /// takes the suggestion with its own control. Nothing changes by itself.
    pub(super) fn advice_row(&self, cx: &Context<Self>) -> Option<Div> {
        let (wanted, why) = self.setup.advice.as_ref()?;
        let mut line = row().flex_wrap().gap_3().child(spoken(
            div().child(hint(why)),
            "runs-advice",
            why.clone(),
        ));
        if let Some(wanted) = wanted.as_ref().filter(|_| self.suggested().is_some()) {
            line = line.child(button(
                cx,
                "suggested",
                format!("Answer with {}", wanted.label()),
                Tap::Suggested,
                false,
            ));
        }
        Some(line)
    }

    pub(super) fn team_line(&self) -> String {
        let team = self.setup.team;
        format!(
            "{} answers when you ask. {}",
            team.answers().label(),
            match team.reviews() {
                Some(r) => format!("{} reviews the change.", r.label()),
                None => "The run waits for you to choose a reviewer.".into(),
            }
        )
    }

    fn pick(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Use repository folder".into()),
        });
        cx.spawn(async move |view, cx| {
            let result = picker.await;
            let _ = view.update(cx, |this, cx| {
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let [path] = paths.as_slice()
                            && let Some(path) = path.to_str()
                        {
                            this.setup.root.update(cx, |e, cx| e.set(path, cx));
                            this.status = "Chose a folder. Link it to continue.".into();
                        }
                    }
                    Ok(Ok(None)) => {}
                    _ => this.status = "Type the full path of the repository folder.".into(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Take a setup answer. Returns it unless this window was waiting for it.
    pub(super) fn prepared(&mut self, say: &str, view: wb::View) -> Option<wb::View> {
        match view {
            wb::View::Desk {
                project,
                repository: Some(first),
                at,
                companions,
                submodules,
                ..
            } if self.setup.linking && !self.setup.joining => {
                let first = (at, first.root);
                let repos = Repos {
                    first,
                    companions,
                    submodules,
                };
                self.setup.repos = Some((project, repos));
                None
            }
            wb::View::Desk {
                project,
                repository: Some(_),
                ..
            } if self.setup.linking => {
                self.setup.linking = false;
                self.setup.joining = false;
                (self.setup.beside, self.setup.read_only) = (false, false);
                self.setup.repos = None;
                self.project = Some(project);
                self.issues.leave();
                self.runs.clear();
                self.status = say.to_owned();
                self.ask(wb::Action::Projects, true);
                self.suggest(project);
                None
            }
            wb::View::Runner {
                project, revision, ..
            } if self
                .setup
                .grant
                .as_ref()
                .is_some_and(|g| g.project == project) =>
            {
                if self.setup.grant.as_ref().is_some_and(|g| g.sent) {
                    self.setup.grant = None;
                    self.status = format!("{say} You can describe an improvement now.");
                    self.ask(wb::Action::Projects, true);
                } else if let Some(grant) = &mut self.setup.grant {
                    grant.previous = Some(revision);
                }
                None
            }
            wb::View::Suggested {
                project,
                notes,
                runner,
                prepare,
                fetch,
                ..
            } => {
                if let Some(grant) = &mut self.setup.grant
                    && grant.project == project
                    && grant.runner.is_none()
                {
                    grant.notes = notes;
                    grant.more = prepare;
                    grant.fetch = fetch;
                    grant.fetching = false;
                    grant.copying = false;
                    grant.trying = false;
                    grant.offered = true;
                    grant.runner = runner;
                    self.status = say.to_owned();
                }
                None
            }
            other => Some(other),
        }
    }

    /// Something long is running for the open card, and can be stopped.
    pub(super) fn trying(&self) -> bool {
        self.driver.is_some()
            && self
                .setup
                .grant
                .as_ref()
                .is_some_and(|g| g.trying || g.fetching)
    }

    /// Whether the open card offers a download.
    pub(super) fn downloads(&self) -> bool {
        self.setup
            .grant
            .as_ref()
            .is_some_and(|g| !g.fetch.is_empty())
    }

    /// A refused grant is reviewed again from the start.
    pub(super) fn unprepared(&mut self) {
        self.setup.joining = false;
        if self
            .setup
            .grant
            .as_ref()
            .is_some_and(|g| g.sent || g.copying)
            // While the tests are still being tried, the error is about something else.
            && !self.trying()
        {
            self.setup.grant = None;
        }
    }

    pub(super) fn link_card(&self, window: &Window, cx: &Context<Self>) -> Div {
        let mut body = card()
            .p_4()
            .gap_3()
            .child(heading("Link a repository", 17.));
        let open = self
            .projects
            .iter()
            .find(|p| Some(p.project) == self.project);
        let open = open.filter(|_| self.setup.linking);
        let beside = open.filter(|_| self.setup.beside);
        let target = self.setup.target().filter(|_| beside.is_none());
        let named = |i: usize, name: &str, chosen: bool| {
            button(
                cx,
                gpui::SharedString::from(format!("target-{i}")),
                name.to_owned(),
                Tap::Target(i),
                chosen,
            )
            .aria_label(format!(
                "Link to {}{}",
                if i == 0 {
                    "a new project named after the folder".into()
                } else {
                    format!("project {name}")
                },
                if chosen { ", selected" } else { "" }
            ))
        };
        let mut picker = row().flex_wrap().gap_2().child(named(
            0,
            "New project",
            target.is_none() && beside.is_none(),
        ));
        if let Some(open) = open {
            picker = picker.child(
                button(
                    cx,
                    "target-beside",
                    format!("Add to {}", open.name),
                    Tap::Beside,
                    beside.is_some(),
                )
                .aria_label(format!(
                    "Add to project {}, beside its first repository{}",
                    open.name,
                    if beside.is_some() { ", selected" } else { "" }
                )),
            );
        }
        for (i, p) in self.setup.unlinked.iter().enumerate() {
            let chosen = target.is_some_and(|t| t.project == p.project);
            picker = picker.child(named(i + 1, &p.name, chosen));
        }
        const READS: &str =
            "Formation reads the folder's last commit. It writes there only when you add a branch.";
        let goal = self.goal.read(cx).value().trim();
        if self.projects.is_empty() && !goal.is_empty() {
            let kept = format!("Your words are kept for the next step: {goal}");
            body = body.child(spoken(
                div().child(label(&kept, 14., INK)),
                "runs-link-kept",
                kept.clone(),
            ));
        }
        if let Some((_, repos)) =
            (self.setup.repos.as_ref()).filter(|(p, _)| open.is_some_and(|open| open.project == *p))
        {
            body = body.child(self.repositories(repos, cx));
        }
        body = body
            .child(picker)
            .child(spoken(
                div().child(hint(READS)),
                "runs-link-reads",
                READS.into(),
            ))
            .when(beside.is_some(), |body| {
                const MANY: &str = "In a private copy each repository has its own folder. One goal can change several of them. Its branch goes into every repository it changes, or into none.";
                let on = self.setup.read_only;
                body.child(spoken(div().child(hint(MANY)), "runs-link-many", MANY.into()))
                    .child(
                        row().child(
                            button(
                                cx,
                                "read-only",
                                "Only read and test it",
                                Tap::ReadOnly,
                                on,
                            )
                            .aria_label(format!(
                                "Only read and test this repository, never change it. {}",
                                if on { "On" } else { "Off" }
                            )),
                        ),
                    )
            })
            .child(views::field(&self.setup.root, window, cx))
            .child(
                row()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        primary(
                            cx,
                            "link",
                            match target {
                                _ if beside.is_some() => {
                                    "Add this repository   Ctrl Shift L".into()
                                }
                                Some(t) => format!("Link to {}   Ctrl Shift L", t.name),
                                None => "Link this folder   Ctrl Shift L".into(),
                            },
                            Tap::Link,
                        )
                        .aria_keyshortcuts("Control+Shift+L"),
                    )
                    .child(button(cx, "pick", "Choose folder…", Tap::Pick, false)),
            );
        body
    }

    /// The repositories and submodules of the open project.
    fn repositories(&self, repos: &Repos, cx: &Context<Self>) -> Div {
        let mut list = col().gap_2();
        let first = placed(&repos.first.0, &repos.first.1, false, &[]);
        list = list.child(
            spoken(
                div().child(label(&first, 14., INK)),
                "repository-first",
                format!("Repository {first}"),
            )
            .role(Role::ListItem),
        );
        for (i, c) in repos.companions.iter().enumerate() {
            let text = placed(&c.at, &c.root, c.read_only, &c.closed);
            let sure = self.setup.dropping == Some(i);
            list = list.child(
                row()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        spoken(
                            div().child(label(&text, 14., INK)),
                            gpui::SharedString::from(format!("repository-{i}")),
                            format!("Repository {text}"),
                        )
                        .role(Role::ListItem),
                    )
                    .child(
                        quiet(
                            cx,
                            gpui::SharedString::from(format!("detach-{i}")),
                            if sure {
                                "Yes, take it out"
                            } else {
                                "Take it out…"
                            },
                            Tap::Detach(i),
                        )
                        .aria_label(format!(
                            "{} {} out of this project",
                            if sure { "Yes, take" } else { "Take" },
                            c.at
                        )),
                    ),
            );
        }
        for (i, s) in repos.submodules.iter().enumerate() {
            let (text, tone) = if s.reason.is_empty() {
                (
                    format!("{}. A submodule, read and tested, never changed.", s.at),
                    INK,
                )
            } else {
                (s.reason.clone(), WARN)
            };
            list = list.child(
                spoken(
                    div().child(label(&text, 14., tone)),
                    gpui::SharedString::from(format!("submodule-{i}")),
                    text.clone(),
                )
                .role(Role::ListItem),
            );
        }
        list
    }

    pub(super) fn grant_card(&self, window: &Window, cx: &Context<Self>) -> Option<Div> {
        let grant = self.setup.grant.as_ref()?;
        let mut body = card()
            .p_4()
            .gap_3()
            .child(heading("Checks Formation may run", 17.));
        for (i, note) in grant.notes.iter().enumerate() {
            body = body.child(spoken(
                div().child(label(note, 14., WARN)),
                gpui::SharedString::from(format!("grant-note-{i}")),
                note.clone(),
            ));
        }
        if !grant.fetch.is_empty() {
            let what = told(&grant.fetch);
            body = body.child(
                row().child(
                    primary(
                        cx,
                        "download",
                        "Download what it needs   Ctrl Shift K",
                        Tap::Download,
                    )
                    .aria_label(format!("Download {what}. Nothing is granted by this"))
                    .aria_keyshortcuts("Control+Shift+K"),
                ),
            );
        }
        // Someone who wants no download can still copy what is here.
        if grant.more {
            let keys = grant.fetch.is_empty();
            let text = if keys {
                "Copy what it needs   Ctrl Shift K"
            } else {
                "Only copy what is already here"
            };
            let mut copy = primary(cx, "packages", text, Tap::Packages);
            if keys {
                copy = copy.aria_keyshortcuts("Control+Shift+K");
            }
            body = body.child(row().child(copy));
        }
        if self.trying() {
            let now = match &self.checking {
                Some((what, seconds)) if grant.fetching => {
                    format!("The {what} has run for {seconds} s.")
                }
                None if grant.fetching => "Downloading packages.".into(),
                Some((check, seconds)) => {
                    format!(
                        "Trying the check {check} on the untouched code. This try has run for {seconds} s."
                    )
                }
                None => "Trying the granted test checks on the untouched code.".into(),
            };
            body = body
                .child(spoken(
                    div().child(label(&now, 14., INK)),
                    "grant-trying",
                    now.clone(),
                ))
                .child(
                    row().child(
                        button(
                            cx,
                            "stop-trying",
                            if grant.fetching {
                                "Stop the download   Ctrl ."
                            } else {
                                "Stop trying   Ctrl ."
                            },
                            Tap::StopTrying,
                            false,
                        )
                        .aria_keyshortcuts("Control+."),
                    ),
                );
        }
        if grant.untried() {
            body = body.child(
                row().child(
                    button(
                        cx,
                        "set-aside",
                        "Leave out tests that already fail   Ctrl Shift O",
                        Tap::SetAside,
                        false,
                    )
                    .aria_label("Leave out tests that already fail. Tries the granted test checks first and grants nothing")
                    .aria_keyshortcuts("Control+Shift+O"),
                ),
            );
        }
        if let Some(runner) = &grant.runner {
            let now = self
                .projects
                .iter()
                .find(|p| p.project == grant.project)
                .map_or(0, |p| p.checks);
            let about = format!(
                "These exact commands may run in private copies of this project, with no network and no access to your files.{}",
                match now {
                    0 => String::new(),
                    1 => " Granting them replaces the 1 check granted now.".into(),
                    n => format!(" Granting them replaces the {n} checks granted now."),
                }
            );
            body = body.child(spoken(
                div().child(hint(&about)),
                "grant-about",
                about.clone(),
            ));
            for check in &runner.checks {
                let text = spelled(check);
                body = body.child(
                    spoken(
                        div().child(label(&text, 14., INK)),
                        gpui::SharedString::from(format!("grant-{}", check.name)),
                        format!("Check {text}"),
                    )
                    .role(Role::ListItem),
                );
            }
            // What else the grant opens to those commands.
            let mut also = runner.reads();
            if !runner.files.is_empty() {
                also.push_str(&format!(
                    " They can also read these files: {}.",
                    runner.files.keys().cloned().collect::<Vec<_>>().join(", ")
                ));
            }
            if !runner.env.is_empty() {
                let set: Vec<String> = runner.env.iter().map(|(k, v)| format!("{k}={v}")).collect();
                also.push_str(&format!(" Settings: {}.", set.join(", ")));
            }
            body = body.child(spoken(div().child(hint(&also)), "grant-also", also.clone()));
            if grant.previous.is_some() && !grant.sent {
                body = body.child(
                    row().child(
                        primary(
                            cx,
                            "grant",
                            format!(
                                "Grant {}   Ctrl Shift U",
                                if runner.checks.len() == 1 {
                                    "this check".into()
                                } else {
                                    format!("these {} checks", runner.checks.len())
                                }
                            ),
                            Tap::Grant,
                        )
                        .aria_keyshortcuts("Control+Shift+U"),
                    ),
                );
            }
        }
        Some(
            body.child(hint("Or give the command that tests this project. It runs in the same sandbox and passes when it ends with 0."))
                .child(views::field(&self.setup.command, window, cx))
                .child(
                    row().child(
                        button(
                            cx,
                            "command",
                            "Use this command   Ctrl Shift D",
                            Tap::Command,
                            false,
                        )
                        .aria_keyshortcuts("Control+Shift+D"),
                    ),
                )
                .child(hint("Or add a check that opens the project's pages in a browser, with no network, and compares pictures before and after a change. A command above then starts the project's server. Leave it empty to let Formation find one."))
                .child(
                    row().child(
                        button(
                            cx,
                            "pages",
                            "Look at the pages too   Ctrl Shift X",
                            Tap::Pages,
                            false,
                        )
                        .aria_keyshortcuts("Control+Shift+X"),
                    ),
                )
                .child(hint("Or grant the checks a runner file describes."))
                .child(views::field(&self.setup.runner, window, cx))
                .child(
                    row()
                        .flex_wrap()
                        .gap_2()
                        .child(button(
                            cx,
                            "load-runner",
                            "Read runner file",
                            Tap::LoadRunner,
                            false,
                        ))
                        .child(
                            button(cx, "grant-close", "Not now   Ctrl U", Tap::Suggest, false)
                                .aria_keyshortcuts("Control+U"),
                        ),
                ),
        )
    }

    /// Who answers and who reviews. One control each, so a key, a click or a
    /// spoken button name all reach them.
    pub(super) fn team_row(&self, cx: &Context<Self>) -> Div {
        let team = self.setup.team;
        row()
            .flex_wrap()
            .gap_1()
            // The words line up with the text above them.
            .ml(gpui::rems(-0.625))
            .child(
                quiet(
                    cx,
                    "answers",
                    format!("Answers: {}   Ctrl M", team.answers().label()),
                    Tap::Answers,
                )
                .aria_keyshortcuts("Control+M"),
            )
            .child(
                quiet(
                    cx,
                    "reviews",
                    format!(
                        "Reviews: {}   Ctrl Shift M",
                        team.reviews()
                            .map_or_else(|| "wait for me".into(), |r| r.label())
                    ),
                    Tap::Reviews,
                )
                .aria_keyshortcuts("Control+Shift+M"),
            )
            .child(
                quiet(
                    cx,
                    "itself",
                    if team.automatic() == (true, true) {
                        "Choose them myself   Ctrl I"
                    } else {
                        "Let Formation choose   Ctrl I"
                    },
                    Tap::Itself,
                )
                .aria_keyshortcuts("Control+I"),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reviewer_is_never_the_author_or_the_authors_default() {
        let first = Team::complete();
        let author = first.answers().label();
        assert_eq!(author, "Claude Code claude-sonnet-5-6");
        assert!(first.reviews().unwrap().independent(&author));
        let mut team = Team::default();
        assert!(CHOICES.iter().enumerate().all(|(i, _)| advisor(i).valid()));
        assert_eq!(team.reviews(), None);
        // The client's default could be any of its models.
        team.next_reviews(None);
        assert_eq!(team.reviews().unwrap().client, wb::Client::Codex);
        team.next_reviews(None);
        assert_eq!(team.reviews().unwrap().client, wb::Client::Grok);
        team.next_reviews(None);
        assert_eq!(team.reviews().unwrap().client, wb::Client::Ollama);
        team.next_reviews(None);
        assert_eq!(team.reviews().unwrap().client, wb::Client::Auto);
        team.next_reviews(None);
        assert_eq!(team.reviews(), None);
        // A named model can be reviewed by another named one.
        team.next_answers();
        let author = team.answers().label();
        let mut seen = vec![];
        loop {
            team.next_reviews(None);
            let Some(r) = team.reviews() else { break };
            assert!(
                r.independent(&author) && !r.model.is_empty() || r.client != wb::Client::Claude
            );
            seen.push(r.label());
        }
        assert_eq!(seen.len(), 7, "{seen:?}");
        // Choosing the reviewer's model to answer clears the reviewer.
        team.next_reviews(None);
        assert_eq!(team.reviews().unwrap().model, "claude-sonnet-5-6");
        team.next_answers();
        assert_eq!(team.reviews(), None);
        // A suggestion is offered only when this window could ask it.
        let luna = wb::Advisor::parse("OpenAI API gpt-6-luna").unwrap();
        assert_eq!(Team::default().place(&luna), None);
        assert_eq!(Team::default().place(&Team::default().answers()), None);
        // A paid model is offered only while its account is on.
        let mut paid = Team::default();
        paid.allow(wb::Provider::ALL.map(|p| p == wb::Provider::Openai));
        assert_eq!(advisor(paid.place(&luna).unwrap()), luna);
        let mut offered = vec![];
        loop {
            paid.next_reviews(Some("Matt"));
            let Some(r) = paid.reviews() else { break };
            offered.push(r.client);
        }
        assert_eq!(offered.len(), 12);
        assert!(!offered.contains(&wb::Client::AnthropicApi));
        paid.next_reviews(Some("Claude Code"));
        paid.next_reviews(Some("Claude Code"));
        assert_eq!(paid.reviews().unwrap().label(), "Grok Build grok-4.7");
        paid.next_reviews(Some("Claude Code"));
        assert_eq!(paid.reviews().unwrap().label(), "OpenAI API gpt-6-luna");
        paid.allow([false; wb::Provider::ALL.len()]);
        assert_eq!(paid.reviews(), None);
        // The recorded author decides once there is one.
        team.next_reviews(Some("Matt"));
        assert_eq!(team.reviews().unwrap().label(), "Claude Code");
    }

    #[test]
    fn a_check_is_spelled_out_before_it_is_granted() {
        let check = wb::Check {
            look: None,
            name: "unit".into(),
            argv: vec!["sh".into(), "-c".into(), "a b".into()],
            folder: "local".into(),
            cache: wb::Cache::Fresh,
            limits: wb::Limits {
                seconds: 60,
                memory_mib: 512,
                tasks: 8,
                cpus: 2,
                output_kib: 64,
                disk_mib: 64,
            },
        };
        assert_eq!(
            spelled(&check),
            "unit. Runs sh -c \"a b\" in local. At most 60 s, 512 MiB of memory and 2 processors."
        );
    }
}
