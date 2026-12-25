//! Open a saved brief without restoring credentials, a file or a send action.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TaskAction {
    Browse,
    Refresh,
    Page(bool),
    Open(TaskKey),
    Save(bool),
    Resume,
    Replies,
    Detach,
    Delete,
    CancelDelete,
    ConfirmDelete,
}

pub(super) struct Opened {
    pub key: TaskKey,
    pub data: TaskDocument,
    pub replies: Vec<AnswerLink>,
}

pub(super) struct Tasks {
    pub active: Option<TaskKey>,
    pub clean: Option<TaskDocument>,
    pub query: Entity<Editor>,
    pub page: u32,
    pub total: usize,
    pub entries: Vec<TaskInfo>,
    pub opened: Option<Opened>,
    pub pending: Option<TaskDocument>,
}

impl Tasks {
    pub(super) fn new(cx: &mut Context<Desktop>) -> Self {
        Self {
            active: None,
            clean: None,
            query: input(
                "Find a saved task",
                "Search brief, role or tool…",
                1,
                150,
                cx,
            ),
            page: 0,
            total: 0,
            entries: Vec::new(),
            opened: None,
            pending: None,
        }
    }

    pub(super) fn link(&mut self, key: Option<TaskKey>) {
        if self.active != key {
            self.clean = None;
            self.active = key;
        }
    }
}

impl Desk {
    pub(super) fn entries(&self, rail: bool) -> &[AnswerLink] {
        if !rail && let Some((_, items)) = &self.replies.scope {
            items
        } else {
            self.home.as_ref().map_or(&[], |h| h.recent.as_slice())
        }
    }
    pub(super) fn document(&self, cx: &App) -> TaskDocument {
        TaskDocument {
            schema: "formation.task/1".into(),
            member: self.current(cx),
            also: self.also.clone(),
            brief: self.fields.brief(cx),
        }
    }
    fn resume(&mut self, opened: Opened, cx: &mut Context<Desktop>) {
        let Opened { key, data, .. } = opened;
        // A separate unfinished return stays available in this project. It
        // never becomes an attachment or a confirmation on the opened task.
        let transfer = self.tools.transfer.take();
        self.reset(cx);
        self.tools.transfer = transfer;
        self.browser = Browser::new(cx);
        let team = self.spec(cx);
        if let Some(index) = team
            .members
            .iter()
            .position(|m| m.role.eq_ignore_ascii_case(&data.member.role))
        {
            self.choose(index, cx);
            self.team.members[index] = data.member.clone();
            self.fields.role(&data.member, cx);
        } else {
            self.load_team(
                Team {
                    schema: "formation.team/1".into(),
                    name: "Saved role".into(),
                    members: vec![data.member.clone()],
                },
                None,
                cx,
            );
        }
        self.fields.load(&data.brief, cx);
        self.expanded = !data.brief.decisions.is_empty() || !data.brief.questions.is_empty();
        self.also = data.also.clone();
        self.tasks.active = Some(key);
        self.tasks.clean = Some(data);
        self.focus_goal = true;
    }
}

impl Local {
    pub(super) fn task_action(
        &mut self,
        action: TaskAction,
        cx: &mut Context<Desktop>,
    ) -> Option<Command> {
        let d = &mut self.dev;
        let project = d.project()?;
        match action {
            T::Browse | T::Refresh | T::Page(_) => {
                let page = match action {
                    T::Page(true) => d
                        .tasks
                        .page
                        .saturating_add(1)
                        .min((d.tasks.total.saturating_sub(1) / PER_PAGE) as u32),
                    T::Page(false) => d.tasks.page.saturating_sub(1),
                    _ => 0,
                };
                if action == T::Browse {
                    put(&d.tasks.query, "", cx);
                }
                d.change(Step::Tasks);
                self.plans = [None; 3];
                let query = value(&d.tasks.query, cx);
                return Some(development(Operation::Tasks {
                    project,
                    query,
                    page,
                }));
            }
            T::Open(key) if d.step == Step::Tasks => {
                return Some(development(Operation::ReadTask { project, key }));
            }
            T::Save(copy) if d.step == Step::Draft => {
                let data = d.document(cx);
                let Ok(request_id) = protocol::nonce() else {
                    self.notice = Some("Could not create a task save identifier.".into());
                    return None;
                };
                let previous = if copy { None } else { d.tasks.active };
                d.tasks.pending = Some(data.clone());
                return Some(development(Operation::SaveTask {
                    project,
                    previous,
                    request_id,
                    data: Box::new(data),
                }));
            }
            T::Resume if d.step == Step::Task => {
                let open = d.tasks.opened.take()?;
                d.resume(open, cx);
                self.plans = [None; 3];
                self.notice=Some("Brief restored. Select any files, excerpts and local model again before review.".into());
            }
            T::Replies if d.step == Step::Task => {
                let open = d.tasks.opened.as_ref()?;
                d.replies = SavedReplies {
                    scope: Some((open.key.id, open.replies.clone())),
                    ..Default::default()
                };
                d.change(Step::Recent);
            }
            T::Detach if d.step == Step::Draft => {
                d.tasks.link(None);
                self.notice =
                    Some("Detached from the saved task. This brief is now independent.".into());
            }
            T::Delete if d.step == Step::Task => d.change(Step::RemoveTask),
            T::CancelDelete if d.step == Step::RemoveTask => d.change(Step::Task),
            T::ConfirmDelete if d.step == Step::RemoveTask => {
                let key = d.tasks.opened.as_ref()?.key;
                return Some(development(Operation::DeleteTask {
                    project,
                    key,
                    confirmed: true,
                }));
            }
            _ => {}
        }
        None
    }
}
