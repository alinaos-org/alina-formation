//! A versioned request and optional lane stops on stdin, newline-delimited events on stdout.
use serde::{Deserialize, Serialize};
#[path = "develop.rs"]
pub mod develop;
pub const GEMINI_MODELS: [&str; 4] = [
    "gemini-4-hydrogen-low",
    "gemini-4-hydrogen-medium",
    "gemini-4-hydrogen-high",
    "gemini-4-hydrogen-xhigh",
];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub v: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    pub command: Command,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub project: i64,
    pub id: Option<i64>,
    pub model: Model,
    pub prompt: String,
    pub path: Option<String>,
    pub lines: Option<[usize; 2]>,
    // Omit absent extensions so existing v2 request hashes stay stable.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional: Vec<Attachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<Model>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub serial: bool,
}

pub const FILES_PER_PREVIEW: usize = 4;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    pub path: String,
    pub lines: Option<[usize; 2]>,
}

#[derive(Serialize, Deserialize)]
pub struct FileReference {
    pub id: i64,
    pub sha256: String,
    pub first_line: Option<i64>,
    pub last_line: Option<i64>,
    pub chats: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Span {
    pub sha256: String,
    pub first: usize,
    pub last: usize,
    pub omitted: usize,
}

#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    pub prompt: String,
    pub span: Option<Span>,
    pub excluded: Vec<i64>,
    pub payload: serde_json::Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional: Vec<Span>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_payload: Option<serde_json::Value>,
    pub proof: String,
}

impl Command {
    pub fn inference(&self) -> bool {
        matches!(
            self,
            Self::Send { .. }
                | Self::Ask { .. }
                | Self::AskSubscriptions { .. }
                | Self::RunRole { .. }
                | Self::RetryLive { .. }
                | Self::FollowUp(_)
                | Self::Compare { .. }
                | Self::Fork { edit: Some(_), .. }
                | Self::Source { proof: Some(_), .. }
        )
    }
}

pub fn nonce() -> std::io::Result<String> {
    use std::io::Read;
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(format!("{:032x}", u128::from_le_bytes(bytes)))
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Develop {
        request: Box<develop::Operation>,
    },
    RunRole {
        delivery: Box<develop::Delivery>,
    },
    ReplayHistory {
        project: i64,
    },
    PreviewCleanup {
        project: i64,
        scope: CleanupScope,
    },
    ApplyCleanup {
        ticket: CleanupTicket,
        confirmation: String,
    },
    Scores {
        project: i64,
        task: Option<TaskKind>,
        #[serde(default)]
        period: ScorePeriod,
    },
    Rate {
        project: i64,
        id: i64,
        turn: i64,
        revision: i64,
        preference: Preference,
    },
    RecommendRoute {
        project: i64,
        model: Model,
        enabled: [bool; 3],
        task: TaskKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gemini: Option<String>,
        #[serde(default)]
        mode: RouteMode,
    },
    Subscriptions,
    SetSubscriptions {
        revision: i64,
        settings: SubscriptionSettings,
        clear_blocks: [bool; 3],
    },
    Source {
        selection: Selection,
        proof: Option<String>,
    },
    CheckUsage {
        codex: bool,
        claude: bool,
        gemini: bool,
    },
    CompareAttempts {
        project: i64,
        id: i64,
        turns: [i64; 2],
    },
    FollowUp(FollowRequest),
    RetryLive {
        project: i64,
        id: i64,
        turn: i64,
        included_only_confirmed: bool,
    },
    Ask {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<TaskKind>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        route: Option<RouteNote>,
        project: i64,
        model: Model,
        prompt: String,
        codex: bool,
        claude: bool,
        gemini: Option<String>,
        included_only_confirmed: bool,
    },
    // A separate command keeps a missing local model on Ask an error.
    AskSubscriptions {
        project: i64,
        prompt: String,
        codex: bool,
        claude: bool,
        gemini: Option<String>,
        included_only_confirmed: bool,
    },
    ComparisonChoices {
        project: i64,
    },
    CompareRoles {
        project: i64,
        turns: Vec<i64>,
        ticket: develop::Ticket,
        accept_different: bool,
    },
    SaveComparison {
        project: i64,
        turns: [i64; 3],
        allow_different_prompts: bool,
    },
    CheckCodex,
    CheckClaude,
    Limits {
        project: i64,
    },
    SetLimits {
        project: i64,
        revision: i64,
        caps: Caps,
    },
    PreviewCost {
        project: i64,
        revision: i64,
        lanes: [String; 2],
    },
    Models,
    BlindReview {
        project: i64,
        id: i64,
        turns: [i64; 4],
        reviewers: Vec<Reviewer>,
        combiner: i64,
        included_only_confirmed: bool,
    },
    ResolveReview {
        project: i64,
        id: i64,
        turns: [i64; 4],
        synthesis: i64,
        reviewer: Reviewer,
        reply: Reply,
        included_only_confirmed: bool,
    },
    Synthesize {
        project: i64,
        id: i64,
        turns: [i64; 4],
        reviewer: i64,
        model: String,
        included_only_confirmed: bool,
    },
    DiscardSynthesis {
        project: i64,
        id: i64,
        synthesis: i64,
    },
    ApproveSynthesis {
        project: i64,
        id: i64,
        synthesis: i64,
        decision: Record,
    },
    SaveDeliberation {
        project: i64,
        id: i64,
        notes: Deliberation,
    },
    SaveDecision {
        id: i64,
        decision: Record,
    },
    DeleteDecision {
        id: i64,
        revision: i64,
    },
    PreviewReport {
        options: ReportOptions,
    },
    SaveReport {
        ticket: ReportTicket,
        filename: String,
    },
    ExportDecision {
        id: i64,
        revision: i64,
        format: Format,
    },
    ImportAnswer {
        id: i64,
        turn: i64,
        source: Import,
    },

    History {
        id: Option<i64>,
    },
    CreateProject {
        name: String,
    },
    SelectProject {
        id: i64,
    },
    RenameProject {
        id: i64,
        name: String,
    },
    DeleteProject {
        id: i64,
    },
    Search {
        query: String,
    },
    Rename {
        id: i64,
        title: String,
    },
    Fork {
        id: i64,
        turn: i64,
        edit: Option<String>,
    },
    Delete {
        id: i64,
    },
    Send {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<TaskKind>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        route: Option<RouteNote>,
        project: Option<i64>,
        id: Option<i64>,
        #[serde(default)]
        lane: usize,
        model: Model,
        prompt: String,
    },
    Compare {
        project: i64,
        id: Option<i64>,
        models: [Model; 2],
        prompt: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        serial: bool,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StopLane {
    pub stop: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub name: String,
    pub digest: String,
}

#[derive(Serialize, Deserialize)]
pub struct Project {
    pub id: i64,
    pub name: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_development: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Thread {
    pub id: i64,
    pub title: String,
    pub model: Model,
    pub second: Option<Model>,
    pub parent: Option<i64>,
    pub snippet: Option<String>,
    pub decision_title: Option<String>,
    pub imported: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<Source>,
    #[serde(default)]
    pub live: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub role_run: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Ollama,
    Codex,
    ClaudeCode,
    Gemini,
    Chatgpt,
    Claude,
    Manual,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Source {
    pub chat: i64,
    pub turn: i64,
    pub origin: Origin,
    pub model: Model,
}
impl Source {
    pub fn same_model(&self, other: &Self) -> bool {
        self.origin == other.origin
            && (self.model.name == other.model.name
                || (!self.model.digest.is_empty() && self.model.digest == other.model.digest))
    }
}
#[derive(Serialize, Deserialize)]
pub struct Choice {
    pub source: Source,
    pub prompt: String,
    pub excerpt: String,
}

impl Thread {
    pub fn unified(&self) -> bool {
        !self.sources.is_empty()
    }
    pub fn origin(&self, lane: usize) -> Origin {
        if let Some(source) = self.sources.get(lane) {
            return source.origin;
        }
        match (lane, self.imported.as_deref()) {
            (1, Some("codex")) => Origin::Codex,
            (1, Some("claude_code")) => Origin::ClaudeCode,
            (1, Some("claude")) => Origin::Claude,
            (1, Some("chatgpt")) => Origin::Chatgpt,
            _ => Origin::Ollama,
        }
    }
    pub fn route(&self, lane: usize) -> Option<&Model> {
        if self.unified() {
            return self.sources.get(lane).map(|s| &s.model);
        }
        match lane {
            0 => Some(&self.model),
            1 => self.second.as_ref(),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FollowRequest {
    pub project: i64,
    pub id: i64,
    pub root: i64,
    pub after: i64,
    pub origin: Origin,
    pub model: Model,
    pub prompt: String,
    pub included_only_confirmed: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Turn {
    pub id: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub serial: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_ms: Option<u32>,
    pub lane: usize,
    pub prompt: String,
    pub answer: String,
    pub state: String,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub duration_ns: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Development {
        view: Box<develop::View>,
    },
    ReplayReady {
        report: Box<ReplayReport>,
    },
    CleanupPlanned {
        plan: Box<CleanupPlan>,
    },
    Cleaned {
        scope: CleanupScope,
        count: i64,
        checkpointed: bool,
    },
    Scores {
        report: Box<ScoreReport>,
    },
    Rated {
        id: i64,
        rating: Rating,
    },
    RouteRecommended {
        preview: RoutePreview,
    },
    Subscriptions {
        policy: SubscriptionPolicy,
        saved: bool,
    },
    Queue {
        waiting: Vec<usize>,
    },
    Snapshot {
        selection: Selection,
        snapshot: Box<Snapshot>,
    },
    Receipt {
        request_id: String,
        thread: Option<i64>,
        phases: Vec<String>,
    },
    AttemptDiff {
        turns: [i64; 2],
        answers: [String; 2],
    },
    Plan {
        origin: Origin,
        status: PlanStatus,
    },
    ReviewProgress {
        step: usize,
        total: usize,
        origin: Origin,
    },
    UsageChecked,
    ComparisonChoices {
        choices: Vec<Choice>,
    },
    ClaudeStatus,
    CodexStatus {
        #[serde(default)]
        credits_available: Option<bool>,
        included: Option<bool>,
        primary: Option<u64>,
        secondary: Option<u64>,
    },
    Limits {
        revision: i64,
        caps: Caps,
        profile: Usage,
        project: Usage,
        saved: bool,
    },
    Preview {
        total: String,
    },
    Models {
        models: Vec<Model>,
    },
    History {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<FileReference>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ratings: Vec<Rating>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subscriptions: Option<Box<SubscriptionPolicy>>,
        project: i64,
        projects: Vec<Project>,
        query: String,
        decision: Option<Record>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        synthesis: Option<Box<Synthesis>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deliberation: Option<Box<Deliberation>>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        attempts: Vec<Attempt>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        followups: Vec<Turn>,
        threads: Vec<Thread>,
        id: Option<i64>,
        turns: Vec<Turn>,
    },
    FollowStarted {
        turn: Turn,
    },
    ModelIdentified {
        lane: usize,
        name: String,
    },
    Started {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subscriptions: Option<Box<SubscriptionPolicy>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        live: Option<Box<Thread>>,
        id: i64,
        turns: Vec<Turn>,
    },
    Delta {
        lane: usize,
        text: String,
    },
    Settled {
        lane: usize,
        state: String,
        problem: Option<String>,
    },
    ReportReady {
        preview: Box<ReportPreview>,
    },
    Exported {
        path: String,
    },
    Error {
        message: String,
    },
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Markdown,
    Json,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Citation {
    pub turn: i64,
    pub quote: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub revision: i64,
    pub title: String,
    pub conclusion: String,
    pub dissent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<Box<DecisionDetails>>,
    pub citations: Vec<Citation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewer: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blind: Option<Box<Panel>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deliberation: Option<Box<Deliberation>>,
}

/// Optional author notes. No rating, model reasoning or approval evidence.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionDetails {
    pub rationale: String,
    pub alternatives: String,
    pub open_questions: String,
    pub acceptance_evidence: String,
}

impl DecisionDetails {
    pub const LIMIT: usize = 2000;
    pub fn sections(&self) -> [(&'static str, &str); 4] {
        [
            ("Rationale", &self.rationale),
            ("Alternatives considered", &self.alternatives),
            ("Open questions", &self.open_questions),
            ("Acceptance evidence", &self.acceptance_evidence),
        ]
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "provider", rename_all = "snake_case", deny_unknown_fields)]
pub enum Import {
    Chatgpt { model: String, answer: String },
    Claude { model: String, answer: String },
    Codex { thread_id: String },
    ClaudeCode { session_id: String },
}

/// Exact USD decimal strings on the wire.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Caps {
    pub comparison: String,
    pub project: String,
    pub profile: String,
}
#[derive(Serialize, Deserialize)]
pub struct Usage {
    pub spent: String,
    pub held: String,
    pub remaining: String,
}

/// Native client reports, never a guarantee of the next turn's billing.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlanStatus {
    Unavailable,
    Codex {
        #[serde(default)]
        credits_available: Option<bool>,
        included: Option<bool>,
        primary: Option<u64>,
        secondary: Option<u64>,
    },
    Claude {
        window: Option<Window>,
        used: Option<u8>,
        limited: bool,
    },
    GeminiCreditsBlocked,
    Gemini {
        minimum_remaining: u8,
        available: bool,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Window {
    FiveHour,
    SevenDay,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Attempt {
    pub origin: Origin,
    pub turn: i64,
    pub chat: i64,
    pub number: i64,
    pub model: String,
    pub state: String,
    pub started: String,
    pub duration_ns: Option<i64>,
}

/// Notes refer to exact byte ranges in this comparison's immutable replies.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deliberation {
    pub revision: i64,
    pub priorities: String,
    pub points: Vec<Point>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub claim: String,
    pub kind: Issue,
    pub positions: Vec<Position>,
    pub check: String,
    pub resolved: bool,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Issue {
    Fact,
    Assumption,
    Priority,
    Approach,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stance {
    Supports,
    Challenges,
    Context,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub turn: i64,
    pub stance: Stance,
    pub start_byte: usize,
    pub end_byte: usize,
}

impl Position {
    pub fn excerpt<'a>(&self, turns: &'a [Turn]) -> Option<&'a str> {
        let turn = turns
            .iter()
            .find(|t| t.id == self.turn && t.state == "complete")?;
        turn.answer
            .get(self.start_byte..self.end_byte)
            .filter(|q| !q.trim().is_empty())
    }
}
impl Stance {
    pub fn label(self) -> &'static str {
        match self {
            Self::Supports => "Supports",
            Self::Challenges => "Challenges",
            Self::Context => "Context",
        }
    }
}
impl Issue {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fact => "Fact",
            Self::Assumption => "Assumption",
            Self::Priority => "Priority",
            Self::Approach => "Approach",
        }
    }
}
impl Point {
    pub fn status(&self, total: usize) -> &'static str {
        let count = |s| self.positions.iter().filter(|p| p.stance == s).count();
        match (count(Stance::Supports), count(Stance::Challenges)) {
            (0, 0) => "Open question",
            (0, _) => "Challenged",
            (1, 0) => "One view",
            (n, 0) if n == total => "Consensus",
            (_, 0) => "Shared view",
            _ => "Disagreement",
        }
    }
}

/// One pending review per immutable comparison, separate from human notes.
#[derive(Serialize, Deserialize)]
pub struct Synthesis {
    pub id: i64,
    pub reviewer: i64,
    pub proposal: Option<Proposal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blind: Option<Box<Panel>>,
    pub problem: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    pub consensus: String,
    pub disagreement: String,
    pub recommendation: String,
    pub verify: String,
    pub quotes: [String; 4],
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reviewer {
    pub turn: i64,
    pub model: String,
}

/// A reviewer sees A–D in this private order. Saved reports always use original lanes.
#[derive(Clone, Serialize, Deserialize)]
pub struct PanelMember {
    pub turn: i64,
    pub order: [usize; 4],
    pub report: Option<Assessment>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Panel {
    pub members: Vec<PanelMember>,
    pub combined_order: [usize; 4],
    pub report_order: Vec<usize>,
    pub combined: Option<Assessment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resolutions: Vec<Resolution>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    pub question: String,
    pub answer: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Resolution {
    pub reply: Reply,
    pub report: Option<Assessment>,
    pub problem: Option<String>,
}

impl Panel {
    pub fn current(&self) -> Option<&Assessment> {
        self.resolutions
            .iter()
            .rev()
            .find_map(|r| r.report.as_ref())
            .or(self.combined.as_ref())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assessment {
    pub insufficient: bool,
    pub outdated: bool,
    pub conflict: Conflict,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<Guidance>,
    pub proposal: Proposal,
}

/// Schema 12 originally stored a single flag. Never infer the kind of an old conflict.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Conflict {
    Classified {
        factual: Dispute,
        priorities: Dispute,
    },
    Legacy(bool),
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dispute {
    None,
    Resolved,
    Unresolved,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Guidance {
    Proceed,
    Clarify,
    Withhold,
}

impl Assessment {
    /// Advisory only. A missing fact takes precedence over a missing preference.
    pub fn guidance(&self) -> Option<Guidance> {
        let Conflict::Classified {
            factual,
            priorities,
        } = self.conflict
        else {
            return None;
        };
        Some(
            if self.insufficient || self.outdated || factual == Dispute::Unresolved {
                Guidance::Withhold
            } else if priorities == Dispute::Unresolved {
                Guidance::Clarify
            } else {
                Guidance::Proceed
            },
        )
    }
}

// Array order is stable on the wire, including when only one client is selected.
pub const NATIVE: [Origin; 3] = [Origin::Codex, Origin::ClaudeCode, Origin::Gemini];

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionSettings {
    pub parallel: u8,
    pub reserve_pct: u8,
    pub daily: [Option<u32>; 3],
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SubscriptionPolicy {
    pub revision: i64,
    pub day: String,
    pub settings: SubscriptionSettings,
    pub starts: [u32; 3],
    pub blocked: [bool; 3],
    /// When a pause for a plan's limit ends by itself, in seconds since 1970.
    /// A blocked client without it waits for its owner.
    #[serde(default)]
    pub resumes: [Option<i64>; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    General,
    Code,
    Writing,
    Research,
    Engineering,
    Math,
    Planning,
    Mixed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteMode {
    #[default]
    Balanced,
    TaskFirst,
    Allowance,
    LocalOnly,
    Quality,
    Speed,
}

/// A desktop annotation on a confirmed selection. No permission, client
/// settings, text, private quota details or feedback are copied here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteNote {
    pub mode: RouteMode,
    pub manual_task: bool,
    pub baseline: Origin,
    pub paired: u16,
    pub used_history: bool,
}

impl RouteNote {
    /// Validate a claimed pairing of policy and destination. Confers no execution authority.
    pub fn consistent(self, task: TaskKind, selected: Origin) -> bool {
        let RouteNote {
            mode,
            baseline,
            paired,
            used_history,
            ..
        } = self;
        if mode == RouteMode::LocalOnly {
            return baseline == Origin::Ollama
                && selected == baseline
                && paired == 0
                && !used_history;
        }
        if !matches!(baseline, Origin::Codex | Origin::Gemini)
            || !matches!(selected, Origin::Codex | Origin::Gemini | Origin::Ollama)
            || paired > 512
            || (matches!(task, TaskKind::General | TaskKind::Mixed) && paired != 0)
        {
            return false;
        }
        if used_history {
            matches!(mode, RouteMode::Quality | RouteMode::Speed) && paired >= 8
        } else {
            selected == baseline
                && (paired == 0 || matches!(mode, RouteMode::Quality | RouteMode::Speed))
        }
    }
}

impl TaskKind {
    pub const ALL: [Self; 8] = [
        Self::General,
        Self::Code,
        Self::Writing,
        Self::Research,
        Self::Engineering,
        Self::Math,
        Self::Planning,
        Self::Mixed,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Code => "code",
            Self::Writing => "writing",
            Self::Research => "research",
            Self::Engineering => "engineering",
            Self::Math => "math",
            Self::Planning => "planning",
            Self::Mixed => "mixed",
        }
    }
}

#[path = "task.rs"]
mod task;

#[derive(Serialize, Deserialize)]
pub struct RoutePreview {
    pub task: TaskKind,
    pub selected: Option<Origin>,
    pub local_available: bool,
    pub reasons: [String; 3],
    // Only eligible routes have a remaining percentage. Never parse UI prose
    // to determine which edge of the billing boundary a route is on.
    pub remaining: [Option<u8>; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<HistoryAdvice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_history: Option<LocalHistory>,
}

/// Advisory comparisons only. Never a change to the selected model.
#[derive(Serialize, Deserialize)]
pub struct LocalHistory {
    pub summary: String,
    pub comparisons: Vec<LocalComparison>,
}

#[derive(Serialize, Deserialize)]
pub struct LocalComparison {
    pub alternative: Model,
    pub paired: u32,
    pub quality: LocalHint,
    pub speed: LocalHint,
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum LocalSide {
    Selected,
    Alternative,
}

#[derive(Serialize, Deserialize)]
pub struct LocalHint {
    pub leader: Option<LocalSide>,
    pub reason: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct HistoryAdvice {
    pub baseline: Option<Origin>,
    pub paired: u32,
    pub quality: HistoryHint,
    pub speed: HistoryHint,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct HistoryHint {
    pub winner: Option<Origin>,
    pub reason: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScorePeriod {
    #[default]
    All,
    Month,
    Quarter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preference {
    Useful,
    Missed,
    Clear,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Rating {
    pub turn: i64,
    pub revision: i64,
    pub preference: Option<Preference>,
}

#[derive(Serialize, Deserialize)]
pub struct ScoreReport {
    pub project: i64,
    pub task: Option<TaskKind>,
    pub period: ScorePeriod,
    pub rows: Vec<ModelScore>,
    pub not_sent: u32,
    pub unknown: u32,
    pub subscriptions: SubscriptionPolicy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routes: Option<RouteLog>,
}

#[derive(Serialize, Deserialize)]
pub struct RouteLog {
    pub modes: Vec<RouteSummary>,
    pub recent: Vec<RouteEntry>,
}

#[derive(Serialize, Deserialize)]
pub struct RouteSummary {
    pub mode: RouteMode,
    pub choices: u32,
    pub started: u32,
    pub stopped: u32,
    pub unsent: u32,
    pub unknown: u32,
    pub used_history: u32,
    pub changed: u32,
    pub completion: RateEstimate,
    pub useful: RateEstimate,
    pub arithmetic: RateEstimate,
    pub median_ms: Option<u64>,
    pub timings: u32,
}

#[derive(Serialize, Deserialize)]
pub struct RouteEntry {
    pub note: RouteNote,
    pub started: Option<bool>,
    pub origin: Origin,
    pub model: Model,
    pub sample: ScoreSample,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct RateEstimate {
    pub hits: u32,
    pub total: u32,
    // Approximate 95% Wilson interval, rounded out to whole percentage points.
    pub interval: Option<[u8; 2]>,
}

#[derive(Serialize, Deserialize)]
pub struct ModelScore {
    #[serde(default)]
    pub serial_attempts: u32,
    #[serde(default)]
    pub queue_median_ms: Option<u64>,
    pub origin: Origin,
    pub model: Model,
    pub completion: RateEstimate,
    pub useful: RateEstimate,
    pub arithmetic: RateEstimate,
    pub retries: u32,
    pub cited: u32,
    pub interrupted: u32,
    pub truncated: u32,
    pub stopped: u32,
    pub timings: u32,
    pub median_ms: Option<u64>,
    pub p90_ms: Option<u64>,
    #[serde(default)]
    pub median_interval_ms: Option<[u64; 2]>,
    pub legacy_timings: u32,
    pub legacy_median_ms: Option<u64>,
    // Three consecutive rolling 30-day periods, oldest first.
    pub trend: [ScoreBucket; 3],
    #[serde(default)]
    pub by_task: Vec<TaskScore>,
    pub recent: Vec<ScoreSample>,
}

#[derive(Serialize, Deserialize)]
pub struct TaskScore {
    pub task: TaskKind,
    pub completion: RateEstimate,
    pub useful: RateEstimate,
    pub arithmetic: RateEstimate,
    pub timings: u32,
    pub median_ms: Option<u64>,
    pub p90_ms: Option<u64>,
    #[serde(default)]
    pub median_interval_ms: Option<[u64; 2]>,
    pub retries: u32,
    pub cited: u32,
}

#[derive(Default, Serialize, Deserialize)]
pub struct ScoreBucket {
    pub complete: u32,
    pub attempts: u32,
    pub useful: u32,
    pub ratings: u32,
    #[serde(default)]
    pub timings: u32,
    pub median_ms: Option<u64>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ScoreSample {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub serial: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_ms: Option<u32>,
    pub chat: i64,
    pub turn: i64,
    pub date: String,
    pub task: TaskKind,
    pub state: String,
    pub elapsed_ms: Option<u64>,
    pub preference: Option<Preference>,
    pub verified: Option<bool>,
    pub retry: bool,
    pub cited: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanupScope {
    Ratings,
    Older30,
    Older90,
    Older365,
    AllHistory,
    Source { reference: i64 },
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CleanupTicket {
    pub project: i64,
    pub scope: CleanupScope,
    pub issued: i64,
    pub proof: String,
}

#[derive(Serialize, Deserialize)]
pub struct CleanupPlan {
    pub ticket: CleanupTicket,
    pub chats: i64,
    pub turns: i64,
    pub ratings: i64,
    pub decisions: i64,
    pub reviews: i64,
    pub examples: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_hash: Option<String>,
}

pub const CLEANUP_SECONDS: u64 = 300;

impl CleanupPlan {
    pub fn count(&self) -> i64 {
        if self.ticket.scope == CleanupScope::Ratings {
            self.ratings
        } else {
            self.chats
        }
    }
    pub fn phrase(&self) -> String {
        if self.ticket.scope == CleanupScope::Ratings {
            format!("CLEAR {}", self.ratings)
        } else {
            format!("DELETE {}", self.chats)
        }
    }
}

/// Optional export only. Retain the existing brief decision format unchanged.
pub const REPORT_SECONDS: u64 = 300;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportOptions {
    pub project: i64,
    pub id: i64,
    pub revision: i64,
    pub format: Format,
    pub questions: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub include_details: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportTicket {
    pub options: ReportOptions,
    pub issued: i64,
    pub proof: String,
}

#[derive(Serialize, Deserialize)]
pub struct ReportPreview {
    pub ticket: ReportTicket,
    pub text: String,
    pub name: String,
    pub sha256: String,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Json => "json",
        }
    }
}

/// On-demand retrospective. Never part of a dispatch or a spending grant.
#[derive(Serialize, Deserialize)]
pub struct ReplayReport {
    pub project: i64,
    pub chats: u32,
    pub truncated: bool,
    pub cold_groups: u32,
    pub rows: Vec<ReplayRow>,
}

#[derive(Serialize, Deserialize)]
pub struct ReplayRow {
    pub task: TaskKind,
    pub models: [(Origin, Model); 2],
    pub matched: u32,
    pub opportunities: u32,
    #[serde(default)]
    pub withheld: u32,
    pub quality: ReplayTally,
    pub speed: ReplayTally,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<ReplayWindow>,
}

/// Passive sensitivity checks on the same unseen questions as the full replay.
#[derive(Default, Serialize, Deserialize)]
pub struct ReplayWindow {
    pub limit: u8,
    pub withheld: u32,
    pub quality_changed: u32,
    pub speed_changed: u32,
    pub quality: ReplayTally,
    pub speed: ReplayTally,
}

#[derive(Default, Serialize, Deserialize)]
pub struct ReplayTally {
    pub suggested: [u32; 2],
    pub completed: u32,
    pub missed_completion: u32,
    pub latest_missed: Option<i64>,
    pub ratings: ReplayComparison,
    pub checks: ReplayComparison,
    pub timing: ReplayComparison,
}

#[derive(Default, Serialize, Deserialize)]
pub struct ReplayComparison {
    pub wins: u32,
    pub losses: u32,
    pub ties: u32,
    pub last_loss: Option<i64>,
}
