//! Optional task preferences, independent of any particular provider or account.
use super::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const PROFILE: &str = "route-mode-v1.json";
const TASKS: &str = "route-tasks-v1.json";

fn dir() -> io::Result<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| std::env::home_dir().map(|dir| dir.join(".local/share")))
        .map(|dir| dir.join("formation"))
        .ok_or_else(|| io::Error::other("No personal data directory"))
}

fn load<T: DeserializeOwned + Default>(path: &Path, limit: u64) -> io::Result<T> {
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(e) => return Err(e),
    };
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("Expected a regular preference file"));
    }
    let mut bytes = vec![];
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::other("Preference file too large"));
    }
    Ok(serde_json::from_slice(&bytes)?)
}

fn replace(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let tmp = path.with_extension(protocol::nonce()?);
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| {
        serde_json::to_writer(&mut f, value)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    task: TaskKind,
    mode: RouteMode,
}

#[derive(Default)]
pub(super) struct Priorities {
    pub(super) profile: RouteMode,
    rules: Vec<Rule>,
    // Explicit selection on the draft wins over automatic task selection.
    pub(super) explicit: bool,
}

impl Priorities {
    pub(super) fn read() -> io::Result<Self> {
        Self::read_dir(&dir()?)
    }

    fn read_dir(root: &Path) -> io::Result<Self> {
        let profile = load(&root.join(PROFILE), 128)?;
        let rules = load::<Vec<Rule>>(&root.join(TASKS), 1024)?;
        for (i, r) in rules.iter().enumerate() {
            if rules[..i].iter().any(|v| v.task == r.task) {
                return Err(io::Error::other("Duplicate task preference"));
            }
        }
        Ok(Self {
            profile,
            rules,
            explicit: false,
        })
    }

    pub(super) fn offline() -> Self {
        Self {
            profile: RouteMode::LocalOnly,
            ..Self::default()
        }
    }

    pub(super) fn any(&self) -> bool {
        !self.rules.is_empty()
    }

    pub(super) fn rule(&self, task: TaskKind) -> Option<RouteMode> {
        self.rules.iter().find(|r| r.task == task).map(|r| r.mode)
    }

    pub(super) fn resolve(&self, task: TaskKind) -> RouteMode {
        if self.explicit || self.profile == RouteMode::LocalOnly {
            return self.profile;
        }
        self.rule(task).unwrap_or(self.profile)
    }

    pub(super) fn select(&mut self, mode: RouteMode) -> io::Result<()> {
        // Preserve the existing v1 default and its draft-only behavior on save failure.
        self.profile = mode;
        self.explicit = true;
        let root = dir()?;
        let lock = File::open(&root)?;
        lock.try_lock()?;
        replace(&root.join(PROFILE), &mode)
    }

    pub(super) fn save_rule(&mut self, task: TaskKind, mode: Option<RouteMode>) -> io::Result<()> {
        self.write_rule(&dir()?, task, mode)
    }

    fn write_rule(
        &mut self,
        root: &Path,
        task: TaskKind,
        mode: Option<RouteMode>,
    ) -> io::Result<()> {
        let lock = File::open(root)?;
        lock.try_lock()?;
        let current = Self::read_dir(root)?;
        if current.rules != self.rules || current.profile != self.profile {
            return Err(io::Error::other("Preferences changed. Reopen this draft."));
        }
        let mut rules = self.rules.clone();
        rules.retain(|r| r.task != task);
        if let Some(mode) = mode {
            rules.push(Rule { task, mode });
            rules.sort_by_key(|r| r.task);
        }
        replace(&root.join(TASKS), &rules)?;
        self.rules = rules;
        self.explicit = false;
        Ok(())
    }
}

impl Desktop {
    pub(super) fn priority_body(
        &self,
        a: &Ask,
        task: TaskKind,
        mut body: Div,
        cx: &Context<Self>,
    ) -> Div {
        let p = &a.priorities;
        let active = p.rule(task);
        let profile = p.profile.name();
        let action = |x| Chat(LocalAction::Review(x));
        let mut tabs = row().flex_wrap();
        for t in TaskKind::ALL {
            tabs = tabs.child(
                self.review_button(
                    cx,
                    format!("rule-task-{}", t.name()),
                    t.name(),
                    task == t,
                    action(A::RuleTask(t)),
                )
                .aria_label(format!(
                    "Edit priority for {}. {}. {}",
                    t.name(),
                    p.rule(t).map_or("Uses profile", RouteMode::name),
                    if task == t { "Selected" } else { "" }
                )),
            );
        }
        body = body
            .child(row().flex_wrap()
                .child(heading("Task priorities",24.).id("priority-heading").role(Role::Group)
                    .track_focus(&a.route_focus).focus_visible(|b|b.bg(rgb(ACCENT_SOFT)))
                    .aria_label(format!("Task priorities. Profile default {profile}. Choose a task, then a priority. Changes save immediately.")))
                .child(spacer()).child(tag(format!("Profile default   ·   {profile}"),MUTED)))
            .child(label("Choose a task, then a priority. Changes save immediately for all personal projects. No models are contacted.",14.,MUTED))
            .child(tabs);
        let mut choices = row().flex_wrap();
        for value in std::iter::once(None).chain(MODES.map(Some)) {
            let title = value.map_or("Use profile", RouteMode::name);
            let selected = value == active;
            choices = choices.child(
                self.review_button(
                    cx,
                    format!("rule-option-{title}"),
                    title,
                    selected,
                    action(A::SetRule(value)),
                )
                .aria_label(format!(
                    "{} priority. {title}. {} {}",
                    task.name(),
                    if selected { "Selected." } else { "" },
                    value.unwrap_or(p.profile).explanation()
                )),
            );
        }
        let choice = active.unwrap_or(p.profile);
        let mut panel = card()
            .gap_3()
            .p_4()
            .child(heading(
                format!("{}   ·   {}", task.name(), choice.name()),
                18.,
            ))
            .child(choices)
            .child(label(choice.explanation(), 14., INK));
        if p.profile == RouteMode::LocalOnly {
            panel = panel.child(label("The profile is Local only. Subscription priorities stay paused until you change the profile default.",14.,ACCENT));
        }
        let mut saved = row().flex_wrap();
        for t in TaskKind::ALL {
            if let Some(m) = p.rule(t) {
                saved = saved.child(tag(format!("{}   ·   {}", t.name(), m.name()), MUTED));
            }
        }
        body.child(panel)
            .child(heading("Saved task priorities",17.))
            .when(p.any(),|d|d.child(saved))
            .when(!p.any(),|d|d.child(label("All tasks use the profile default.",14.,MUTED)))
            .child(label("Use profile clears the selected task’s priority. Choosing a priority on the question changes the profile default and overrides these choices for that draft. Manual comparisons are separate.",14.,MUTED))
            .child(row().child(self.review_primary(cx,"finish-priorities","Back to question",Action::Chat(LocalAction::Cancel))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn isolated(f: impl FnOnce(&Path)) {
        let root =
            std::env::temp_dir().join(format!("formation-prefs-{}", protocol::nonce().unwrap()));
        std::fs::create_dir(&root).unwrap();
        f(&root);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn old_profile_preserved_independent_tasks_and_draft_priority_win() {
        isolated(|root| {
            let file = root.join(PROFILE);
            assert_eq!(
                Priorities::read_dir(root).unwrap().profile,
                RouteMode::Balanced
            );
            std::fs::write(&file, br#""allowance""#).unwrap();
            let mut p = Priorities::read_dir(root).unwrap();
            for t in TaskKind::ALL {
                p.write_rule(root, t, Some(RouteMode::Quality)).unwrap();
            }
            p.write_rule(root, TaskKind::Math, Some(RouteMode::LocalOnly))
                .unwrap();
            p.write_rule(root, TaskKind::General, None).unwrap();
            let mut p = Priorities::read_dir(root).unwrap();
            assert_eq!(p.resolve(TaskKind::Math), RouteMode::LocalOnly);
            assert_eq!(p.resolve(TaskKind::Code), RouteMode::Quality);
            assert_eq!(p.resolve(TaskKind::General), RouteMode::Allowance);
            assert_eq!(std::fs::read(&file).unwrap(), br#""allowance""#);
            assert_eq!(
                std::fs::metadata(root.join(TASKS))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
            p.explicit = true;
            assert_eq!(p.resolve(TaskKind::Code), RouteMode::Allowance);
            std::fs::write(&file, br#""local_only""#).unwrap();
            let p = Priorities::read_dir(root).unwrap();
            for t in TaskKind::ALL {
                assert_eq!(p.resolve(t), RouteMode::LocalOnly);
            }
        })
    }

    #[test]
    fn corrupt_or_oversize_preferences_never_select_a_subscription() {
        isolated(|root| {
            let file = root.join(TASKS);
            for invalid in [
                r#"[{"task":"math","mode":"speed"},{"task":"math","mode":"quality"}]"#,
                r#"[{"task":"planning","mode":"premium"}]"#,
                r#"[{"task":"unknown","mode":"balanced"}]"#,
                r#"[{"task":"code","mode":"speed","authorize":true}]"#,
            ] {
                std::fs::write(&file, invalid).unwrap();
                let p = Priorities::read_dir(root).unwrap_or_else(|_| Priorities::offline());
                assert_eq!(p.resolve(TaskKind::Code), RouteMode::LocalOnly);
            }
            std::fs::remove_file(&file).unwrap();
            symlink(root.join("gone"), &file).unwrap();
            assert!(Priorities::read_dir(root).is_err());
            std::fs::remove_file(&file).unwrap();
            std::fs::write(root.join(PROFILE), format!("{:128}x", r#""speed""#)).unwrap();
            assert!(Priorities::read_dir(root).is_err());
        })
    }

    #[test]
    fn stale_or_contested_save_cannot_erase_other_settings() {
        isolated(|root| {
            let mut first = Priorities::read_dir(root).unwrap();
            let mut stale = Priorities::read_dir(root).unwrap();
            let lock = File::open(root).unwrap();
            lock.try_lock().unwrap();
            assert!(
                first
                    .write_rule(root, TaskKind::Writing, Some(RouteMode::Quality))
                    .is_err()
            );
            assert!(!first.any());
            drop(lock);
            first
                .write_rule(root, TaskKind::Writing, Some(RouteMode::Quality))
                .unwrap();
            assert!(
                stale
                    .write_rule(root, TaskKind::Code, Some(RouteMode::Speed))
                    .is_err()
            );
            assert!(!stale.any());
            let p = Priorities::read_dir(root).unwrap();
            assert_eq!(p.rule(TaskKind::Writing), Some(RouteMode::Quality));
            assert_eq!(p.rule(TaskKind::Code), None);
        })
    }
}
