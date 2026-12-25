//! Portable project goals. No authority, route, credential, file or approval can be saved here.
use super::field;
use serde::{Deserialize, Serialize};

pub const GOAL_LIMIT: usize = 12;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Rattle {
    #[default]
    Auto,
    Required,
    Off,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    #[default]
    Unknown,
    LinuxX64,
    Other,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Workload {
    #[default]
    Auto,
    Kernel,
    Application,
}

/// Advisory timings for a synthetic Rattle vs Rust comparison. Even a
/// favorable result can only recommend a trial, never a build or promotion.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SyntheticTrial {
    pub report_sha256: String,
    pub scope_sha256: String,
    pub pairs: u32,
    pub rust_ns: u64,
    pub rattle_ns: u64,
    pub upper_ratio_bp: u32,
    pub minimum_gain_bp: u16,
}

impl SyntheticTrial {
    fn validate(&self) -> Result<(), &'static str> {
        if [self.report_sha256.as_bytes(), self.scope_sha256.as_bytes()]
            .iter()
            .any(|s| {
                s.len() != 64
                    || !s
                        .iter()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            })
            || self.pairs == 0
            || self.rust_ns == 0
            || self.rattle_ns == 0
            || self.upper_ratio_bp == 0
            || !(1..10_000).contains(&self.minimum_gain_bp)
        {
            return Err("Invalid synthetic Rattle comparison.");
        }
        Ok(())
    }

    fn qualifies(&self) -> bool {
        self.pairs >= 21
            && u64::from(self.upper_ratio_bp) + u64::from(self.minimum_gain_bp) <= 10_000
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    pub outcome: String,
    pub verify: String,
    pub feedback: String,
    pub workload: Workload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synthetic_trial: Option<SyntheticTrial>,
}

impl Goal {
    pub fn validate(&self) -> Result<(), &'static str> {
        if let Some(trial) = &self.synthetic_trial {
            trial.validate()?;
            if self.workload != Workload::Kernel {
                return Err("A synthetic comparison needs a compute kernel.");
            }
        }
        field(&self.outcome, 420, false, true)?;
        field(&self.verify, 420, false, true)?;
        field(&self.feedback, 360, false, false)?;
        if self.outcome.len() + self.verify.len() + self.feedback.len() > 2024 {
            return Err("Shorten the goal, verification or feedback to fit in 2,024 bytes.");
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct GoalPlan {
    pub target: Target,
    pub rattle: Rattle,
    pub goals: Vec<Goal>,
    pub active: Option<usize>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct GoalBook {
    pub revision: i64,
    pub plan: GoalPlan,
}

/// Guidance for future handoffs only. This says nothing about running jobs,
/// approval, cancellation or settlement.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GoalFocus {
    Empty,
    Paused,
    Selected,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GoalField {
    Outcome,
    Verify,
    Feedback,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GoalRead {
    pub revision: i64,
    pub field: GoalField,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GoalDetail {
    pub field: GoalField,
    pub text: String,
}

impl GoalPlan {
    pub fn focus(&self) -> GoalFocus {
        if self.goals.is_empty() {
            GoalFocus::Empty
        } else if self.current().is_some() {
            GoalFocus::Selected
        } else {
            GoalFocus::Paused
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if self.goals.len() > GOAL_LIMIT || self.active.is_some_and(|i| i >= self.goals.len()) {
            return Err("Select one of up to 12 project goals.");
        }
        for goal in &self.goals {
            goal.validate()?;
            if goal.synthetic_trial.is_some() && self.target != Target::LinuxX64 {
                return Err("The comparison is specific to Linux x86-64.");
            }
        }
        Ok(())
    }

    pub fn current(&self) -> Option<&Goal> {
        self.active.and_then(|index| self.goals.get(index))
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Approach {
    Standard,
    Assess,
    RattleKernel,
    Retain,
    Incompatible,
}

// Routing is a recommendation about code, never a claim of speed, availability
// or proven correctness. The goal owner can explicitly identify a kernel.
pub fn approach(target: Target, rattle: Rattle, goal: &Goal) -> Approach {
    use Approach::*;
    match (rattle, target, goal.workload) {
        (Rattle::Off, ..) => Standard,
        (Rattle::Required, Target::Other, _) => Incompatible,
        (_, Target::Other, _) => Standard,
        (Rattle::Auto, _, Workload::Application) => Standard,
        (_, Target::Unknown, _) => Assess,
        (Rattle::Auto, _, Workload::Kernel)
            if goal
                .synthetic_trial
                .as_ref()
                .is_some_and(|t| !t.qualifies()) =>
        {
            Retain
        }
        (Rattle::Required, _, _) | (_, _, Workload::Kernel) => RattleKernel,
        (_, _, Workload::Auto) => {
            let lower = goal.outcome.to_ascii_lowercase();
            let mut words = lower.split(|c: char| !c.is_ascii_alphanumeric());
            // A document or UI about a parser is not a parsing workload.
            if words.clone().any(|w| {
                matches!(
                    w,
                    "docs"
                        | "documentation"
                        | "document"
                        | "readme"
                        | "tutorial"
                        | "guide"
                        | "explain"
                        | "dashboard"
                        | "ui"
                        | "screen"
                        | "iphone"
                        | "ios"
                        | "android"
                        | "windows"
                        | "macos"
                        | "website"
                        | "presentation"
                        | "report"
                        | "example"
                )
            }) {
                return Standard;
            }
            if words.any(|word| {
                matches!(
                    word,
                    "parser"
                        | "parsing"
                        | "parse"
                        | "sort"
                        | "compress"
                        | "decompress"
                        | "decompression"
                        | "scanner"
                        | "tokenize"
                        | "codec"
                        | "compression"
                        | "kernel"
                        | "simd"
                        | "sorting"
                        | "allocator"
                        | "decoder"
                        | "encoder"
                        | "tokenizer"
                        | "checksum"
                )
            }) {
                RattleKernel
            } else {
                Assess
            }
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct GoalContext {
    schema: String,
    pub goal: Goal,
    pub target: Target,
    rattle: Rattle,
    approach: Approach,
    method: String,
}

// The method and routing rules are part of the saved formation.goal/1 text.
// Preserve this reader when introducing another version.
impl GoalContext {
    pub fn selected(plan: &GoalPlan) -> Option<Self> {
        let goal = plan.current()?.clone();
        let approach = approach(plan.target, plan.rattle, &goal);
        let how = match approach {
            Approach::Retain => {
                "Keep Rust. The synthetic Rattle comparison did not establish the required gain. Only revisit this candidate with a different design or changed workload."
            }
            Approach::Standard => "Use the project's existing stack. Do not introduce Rattle.",
            Approach::Incompatible => {
                "Rattle is required but the target is unsupported. Report the conflict. Do not silently substitute another language or assume deployment."
            }
            Approach::Assess if plan.rattle == Rattle::Required => {
                "Rattle required. Confirm target support before proposing code. Report incompatibility instead of changing languages."
            }
            Approach::Assess => {
                "First establish a supported x86-64 Linux target and an isolatable, measurable computation. Use Rattle only where both fit. Report unresolved requirements."
            }
            Approach::RattleKernel => {
                "Trial a self-contained Rattle kernel. Keep UI and external I/O outside its contract."
            }
        };
        let proof = if matches!(approach, Approach::RattleKernel | Approach::Assess) {
            " For Rattle, check x86-64-v3 and Linux 6.18 assumptions. Pin one AnTT spec for reference and optimized code. Challenge it with seeded faults. Prove totality for pure kernels, loop invariants, bounds and arithmetic. Reuse verified primitives and lemmas. Require a full proved Bazel binary, no foreign assumptions, axioms or skipped proofs. Check whole-program O3 notes and measure the exact verified artifact. Proof excludes time and memory use. Research preview only."
        } else {
            ""
        };
        let trial = if goal.synthetic_trial.is_some() {
            " Treat the paired timings as synthetic observations only. Durations are median batch nanoseconds. Ratios and the required gain are in basis points. No production claims."
        } else {
            ""
        };
        let method = format!(
            "{how}{proof}{trial} Preserve the goal and independent checks. Prioritize verified speed and resource use over readability. Try algorithms and data layout before low-level tuning. Compare outputs and repeated timings against the incumbent on fresh workloads. Keep it unless gains clear noise and limits hold. Propose evidence only. No execution or release authority."
        );
        Some(Self {
            schema: "formation.goal/1".into(),
            goal,
            target: plan.target,
            rattle: plan.rattle,
            approach,
            method,
        })
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        let plan = GoalPlan {
            target: self.target,
            rattle: self.rattle,
            goals: vec![self.goal.clone()],
            active: Some(0),
        };
        plan.validate()?;
        if Self::selected(&plan).as_ref() != Some(self) {
            return Err("Invalid goal or development method.");
        }
        Ok(())
    }
}
