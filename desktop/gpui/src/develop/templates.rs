//! Bundled role definitions use the same strict JSON loader as manual imports.
//! The preview has no worker operations, account checks or client discovery.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TemplateAction {
    Open,
    Inspect(usize),
    Replace,
    Apply,
    Cancel,
}

pub(super) struct Template {
    pub team: Team,
    pub purpose: &'static str,
    pub scope: &'static str,
}

pub(super) struct Gallery {
    pub templates: Vec<Template>,
    pub index: usize,
    pub origin: Step,
    pub replace: bool,
}

impl Gallery {
    fn new(origin: Step, plan: Option<&GoalPlan>) -> Option<Self> {
        let templates = vec![
            Template {
                team: read_team(include_str!("teams/debug.json"))?,
                purpose: "Reproduce a failure, propose a fix and check for regressions.",
                scope: "Claude Code and Gemini Medium. Check included usage before each handoff.",
            },
            Template {
                team: read_team(include_str!("teams/feature.json"))?,
                purpose: "Design a change, compare proposed code and tests, then review the evidence.",
                scope: "Unharnessed and GitHub Copilot use manual copy. Codex requires an eligible plan with credits off.",
            },
            Template {
                team: read_team(include_str!("teams/swiftui.json"))?,
                purpose: "Design one iPhone screen and review the proposed Swift source.",
                scope: "Grok Build uses manual copy. This template cannot start a Mac or verify external billing.",
            },
            Template {
                team: read_team(include_str!("teams/local.json"))?,
                purpose: "Inspect source, derive test cases and review them on this device.",
                scope: "All roles start with Ollama. Choose an installed model for each role before running it.",
            },
            Template {
                team: Team::default(),
                purpose: "Plan, implement and review a small change using the original three roles.",
                scope: "Claude Code and Gemini Medium. Check included usage before each handoff.",
            },
            Template {
                team: read_team(include_str!("teams/optimize.json"))?,
                purpose: "Fix the contract, try to break it, then propose, prove and time a faster implementation.",
                scope: "Use Rattle only where the goal permits it. Roles propose text. This preview cannot run builds or deploy.",
            },
        ];
        // Highlight a suitable starting point without replacing a project team.
        let index = if plan.is_some_and(|p| {
            p.current().is_some_and(|g| {
                matches!(
                    approach(p.target, p.rattle, g),
                    Approach::RattleKernel | Approach::Retain
                )
            })
        }) {
            5
        } else {
            0
        };
        Some(Self {
            templates,
            origin,
            index,
            replace: false,
        })
    }

    pub(super) fn selected(&self) -> &Template {
        &self.templates[self.index]
    }
}

impl Desk {
    pub(super) fn unsaved_team(&self, cx: &App) -> bool {
        self.spec(cx) != self.saved || (self.edition.is_none() && self.saved != Team::default())
    }
}

impl Local {
    pub(super) fn template_action(&mut self, action: TemplateAction, cx: &mut Context<Desktop>) {
        use TemplateAction::*;
        let d = &mut self.dev;
        if action == Open && matches!(d.step, Step::Draft | Step::Team) {
            let Some(view) = Gallery::new(d.step, d.home.as_ref().map(|h| &h.goals.plan)) else {
                self.notice = Some(
                    "A team template could not be read. The current team is unchanged.".into(),
                );
                return;
            };
            d.gallery = Some(view);
            d.change(Step::Templates);
            d.focus_goal = true;
            return;
        }
        if d.step != Step::Templates {
            return;
        }
        let unsaved = d.unsaved_team(cx);
        let Some(view) = d.gallery.as_mut() else {
            return;
        };
        match action {
            Inspect(i) if i < view.templates.len() => {
                view.index = i;
                view.replace = false;
                d.change(Step::Templates);
                d.focus_goal = true;
            }
            Replace if unsaved => {
                view.replace = !view.replace;
                d.change(Step::Templates);
                d.focus_goal = true;
            }
            Apply if !unsaved || view.replace => {
                let team = view.selected().team.clone();
                d.load_team(team, None, cx);
                self.plans = [None; 3];
                d.change(Step::Team);
                d.focus_goal = true;
                self.notice = Some(
                    "Team loaded as an editable copy. Save a version or return to the task.".into(),
                );
            }
            Apply => {
                self.notice = Some(
                    "Confirm replacement of the unsaved team first, or go back and save it.".into(),
                );
                d.focus_goal = true;
            }
            Cancel => {
                let origin = view.origin;
                d.change(origin);
                d.focus_goal = true;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_template_is_portable_and_inert() {
        let view = Gallery::new(Step::Team, None).unwrap();
        assert_eq!(view.templates.len(), 6);
        for entry in &view.templates {
            let json = serde_json::to_string(&entry.team).unwrap();
            assert_eq!(read_team(&json).unwrap(), entry.team);
            assert_eq!(
                entry
                    .team
                    .members
                    .iter()
                    .filter(|m| m.role == "Reviewer")
                    .count(),
                1
            );
            assert!(!json.contains("approval"));
            assert!(!json.contains("working_directory"));
        }
        use Recipient::*;
        let roles = |i: usize| {
            view.templates[i]
                .team
                .members
                .iter()
                .map(|m| m.provider)
                .collect::<Vec<_>>()
        };
        assert_eq!(roles(0), [ClaudeCode, Gemini, Gemini, ClaudeCode]);
        assert_eq!(
            roles(1),
            [
                ClaudeCode,
                Gemini,
                Unharnessed,
                Codex,
                GitHubCopilot,
                ClaudeCode
            ]
        );
        assert_eq!(roles(2), [Gemini, GrokBuild, ClaudeCode]);
        assert_eq!(roles(3), [Ollama; 3]);
        assert_eq!(view.templates[4].team, Team::default());
        assert_eq!(
            roles(5),
            [ClaudeCode, Gemini, ClaudeCode, Gemini, ClaudeCode, Gemini]
        );
    }

    #[test]
    fn only_a_suitable_active_goal_highlights_optimization() {
        let mut plan = GoalPlan {
            target: Target::LinuxX64,
            goals: vec![Goal {
                outcome: "Faster parser".into(),
                verify: "Keep all errors".into(),
                ..Goal::default()
            }],
            active: Some(0),
            ..GoalPlan::default()
        };
        let highlighted = |p: &GoalPlan| {
            Gallery::new(Step::Draft, Some(p))
                .unwrap()
                .selected()
                .team
                .name
                .clone()
        };
        assert_eq!(highlighted(&plan), "Optimize a kernel");
        plan.rattle = Rattle::Off;
        assert_eq!(highlighted(&plan), "Debug a regression");
        plan.rattle = Rattle::Required;
        plan.target = Target::Other;
        assert_eq!(highlighted(&plan), "Debug a regression");
        plan.target = Target::LinuxX64;
        plan.active = None;
        assert_eq!(highlighted(&plan), "Debug a regression");
    }
}
