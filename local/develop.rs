//! Portable, inert role definitions and explicit one-step handoffs. All fields
//! crossing into an external client are constructed separately from Draft.
#[path = "goals.rs"]
mod goals;
use super::Model;
pub use goals::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Recipient {
    ClaudeCode,
    Gemini,
    Codex,
    Ollama,
    GrokBuild,
    Cursor,
    GitHubCopilot,
    OpenCode,
    Unharnessed,
    ClaudeDesktop,
    ChatGpt,
    GeminiCli,
    Other,
}

/// Only the transport implemented in this build matters. A matching executable
/// on PATH is never evidence of a subscription, identity or approval.
impl Recipient {
    pub const ALL: [Self; 13] = [
        Self::ClaudeCode,
        Self::Gemini,
        Self::Codex,
        Self::Ollama,
        Self::GrokBuild,
        Self::Cursor,
        Self::GitHubCopilot,
        Self::OpenCode,
        Self::Unharnessed,
        Self::ClaudeDesktop,
        Self::ChatGpt,
        Self::GeminiCli,
        Self::Other,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Gemini => "Gemini",
            Self::Codex => "Codex",
            Self::Ollama => "Ollama",
            Self::GrokBuild => "Grok Build",
            Self::Cursor => "Cursor",
            Self::GitHubCopilot => "GitHub Copilot",
            Self::OpenCode => "OpenCode",
            Self::Unharnessed => "Unharnessed",
            Self::ClaudeDesktop => "Claude Desktop",
            Self::ChatGpt => "ChatGPT",
            Self::GeminiCli => "Gemini CLI",
            Self::Other => "Other tool",
        }
    }
    pub fn manual(self) -> bool {
        !matches!(
            self,
            Self::ClaudeCode | Self::Gemini | Self::Codex | Self::Ollama
        )
    }
    pub fn command_name(self) -> Option<&'static str> {
        Some(match self {
            Self::ClaudeCode => "claude",
            Self::Gemini => "agy",
            Self::Codex => "codex",
            Self::Ollama => "ollama",
            Self::GrokBuild => "grok",
            Self::Cursor => "cursor",
            Self::GitHubCopilot => "copilot",
            Self::OpenCode => "opencode",
            Self::Unharnessed => "alina-task",
            Self::GeminiCli => "gemini",
            _ => return None,
        })
    }
}

/// No executable, secret, approval, spending limit or directory handles.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub role: String,
    pub provider: Recipient,
    pub instructions: String,
    pub deliverable: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Team {
    pub schema: String,
    pub name: String,
    pub members: Vec<Member>,
}

/// Only the selected subscription recipients may share a reviewed task.
/// Explicitly reject a duplicate, manual client or silent local addition.
pub fn recipients(first: Recipient, others: &[Recipient]) -> Result<Vec<Recipient>, &'static str> {
    use Recipient::*;
    let mut all = vec![first];
    let supported = |r: Recipient| matches!(r, ClaudeCode | Gemini | Codex);
    for &r in others {
        if !supported(first) || !supported(r) || all.contains(&r) {
            return Err("Choose distinct subscription clients for a shared role.");
        }
        all.push(r)
    }
    Ok(all)
}

impl Default for Team {
    fn default() -> Self {
        use Recipient::*;
        let members = [
            (
                "Planner",
                ClaudeCode,
                "Clarify the requirement, identify risks and outline a small change.",
                "A short plan with acceptance tests.",
            ),
            (
                "Developer",
                Gemini,
                "Propose a concrete change using only supplied evidence. Label assumptions.",
                "A proposed patch with tests. Say what remains unverified.",
            ),
            (
                "Reviewer",
                ClaudeCode,
                "Check the proposed work against the goal. Look for regressions and missing evidence.",
                "Findings in order of importance, with suggested tests.",
            ),
        ];
        Self {
            schema: "formation.team/1".into(),
            name: "Engineering".into(),
            members: members
                .into_iter()
                .map(|(role, provider, instructions, deliverable)| Member {
                    role: role.into(),
                    provider,
                    instructions: instructions.into(),
                    deliverable: deliverable.into(),
                })
                .collect(),
        }
    }
}

#[derive(Clone, Default, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Brief {
    pub objective: String,
    pub constraints: String,
    pub acceptance: String,
    #[serde(default)]
    pub decisions: String,
    #[serde(default)]
    pub questions: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Prior {
    pub turn: i64,
    pub quote: String,
}

/// Local source identity and confirmation of the displayed differences.
/// Only exact passages and warnings enter a handoff.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PassageChoice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison: Option<i64>,
    pub review_hash: String,
    pub accept_different: bool,
    pub quotes: Vec<Prior>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FileChoice {
    pub path: String,
    pub lines: [usize; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<SourceProof>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<Replacement>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceProof {
    pub sha256: String,
    pub change: Option<ChangeProof>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeProof {
    pub root: String,
    pub sha256: String,
}

/// Replacement text, never a shell command or a patch supplied by a model.
/// The worker owns the header, the destination and the removed bytes.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Replacement {
    pub lines: [usize; 2],
    pub text: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PatchRequest {
    pub project: i64,
    pub root: String,
    pub path: String,
    pub sha256: String,
    pub edit: Replacement,
}

#[derive(Deserialize, Serialize)]
pub struct PatchPreview {
    pub ticket: Ticket,
    pub relative: String,
    pub diff: String,
    pub hunk_sha256: String,
    pub lines: usize,
    pub removed: usize,
    pub added: usize,
    pub result_sha256: String,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PatchExport {
    Clipboard,
    Downloads,
}

/// Local-only directory request. No context reaches a model implicitly.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Location {
    pub root: String,
    pub relative: String,
    pub changes: bool,
    pub filter: String,
    pub offset: usize,
}

#[derive(Deserialize, Serialize)]
pub struct Listing {
    pub at: Location,
    pub total: usize,
    pub entries: Vec<Entry>,
    pub skipped: usize,
}

#[derive(Deserialize, Serialize)]
pub struct Entry {
    pub relative: String,
    pub directory: bool,
    pub bytes: u64,
    pub status: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FileQuery {
    pub root: String,
    pub relative: String,
    pub changes: bool,
    pub first: usize,
    #[serde(default)]
    pub find: String,
}

#[derive(Deserialize, Serialize)]
pub struct SourcePage {
    pub query: FileQuery,
    pub proof: SourceProof,
    pub total: usize,
    pub text: String,
    pub last: usize,
    pub suggested: [usize; 2],
}

/// A compact annotation about a suggestion the user chose. Not a permission.
/// Kept out of the external message, saved brief and team definitions.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SuggestedRoute {
    pub task: super::TaskKind,
    pub note: super::RouteNote,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goals_revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passages: Option<PassageChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<SuggestedRoute>,
    pub project: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<TaskKey>,
    pub team_revision: Option<i64>,
    pub member: Member,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<Recipient>,
    pub brief: Brief,
    pub prior: Option<Prior>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<DecisionChoice>,
    pub file: Option<FileChoice>,
    pub local: Option<Model>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ticket {
    pub request_id: String,
    pub issued_at: i64,
    pub binding: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Delivery {
    pub draft: Draft,
    pub ticket: Ticket,
    pub included_only_confirmed: bool,
    pub share_evidence_confirmed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionKey {
    pub thread: i64,
    pub revision: i64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionChoice {
    pub key: DecisionKey,
    pub conclusion: String,
    pub dissent: String,
}

impl DecisionChoice {
    pub fn check(&self) -> Result<(), &'static str> {
        field(&self.conclusion, 3500, false, false)?;
        field(&self.dissent, 3500, false, false)?;
        if self.conclusion.trim().is_empty() && self.dissent.trim().is_empty() {
            return Err("Keep a passage from the conclusion or dissent.");
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
pub struct DecisionSummary {
    pub key: DecisionKey,
    pub title: String,
    pub has_dissent: bool,
}

#[derive(Deserialize, Serialize)]
pub struct DecisionSource {
    pub info: DecisionSummary,
    pub conclusion: String,
    pub dissent: String,
    pub citations: u32,
    pub cites_unverified: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TaskKey {
    pub id: i64,
    pub revision: i64,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TaskDocument {
    pub schema: String,
    pub member: Member,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<Recipient>,
    pub brief: Brief,
}

#[derive(Deserialize, Serialize)]
pub struct TaskInfo {
    pub key: TaskKey,
    pub title: String,
    pub role: String,
    pub provider: Recipient,
    pub peers: Vec<Recipient>,
    pub modified: i64,
    pub replies: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    Home,
    Goals {
        project: i64,
    },
    /// Status by default. Request a single private field at the observed revision.
    GoalBrief {
        project: i64,
        detail: Option<GoalRead>,
    },
    SaveGoals {
        project: i64,
        previous: i64,
        plan: Box<GoalPlan>,
    },
    Tools,
    Suggest {
        project: i64,
        task: super::TaskKind,
        mode: super::RouteMode,
        enabled: [bool; 3],
        local: Option<Model>,
    },
    FindDecisions {
        project: i64,
        query: String,
        page: u32,
    },
    DecisionSource {
        project: i64,
        key: DecisionKey,
    },
    Tasks {
        project: i64,
        query: String,
        page: u32,
    },
    SaveTask {
        project: i64,
        previous: Option<TaskKey>,
        request_id: String,
        data: Box<TaskDocument>,
    },
    ReadTask {
        project: i64,
        key: TaskKey,
    },
    DeleteTask {
        project: i64,
        key: TaskKey,
        confirmed: bool,
    },
    ReviewCurrent {
        project: i64,
        thread: i64,
    },
    PreviewReview {
        project: i64,
        turns: Vec<i64>,
    },
    RecordManual {
        draft: Draft,
        ticket: Ticket,
        share_evidence_confirmed: bool,
        confirmed_manual: bool,
        reply: String,
    },
    PreviewPatch {
        request: Box<PatchRequest>,
    },
    ExportPatch {
        request: Box<PatchRequest>,
        ticket: Ticket,
        destination: PatchExport,
    },
    Browse {
        project: i64,
        location: Location,
    },
    ReadFile {
        project: i64,
        query: FileQuery,
    },
    Version {
        project: i64,
        revision: i64,
    },
    SaveTeam {
        project: i64,
        parent: Option<i64>,
        team: Team,
    },
    DeleteTeam {
        project: i64,
        latest: i64,
        confirm_name: String,
    },
    ReadAnswer {
        project: i64,
        turn: i64,
    },
    Preview {
        draft: Draft,
    },
    CopyPacket {
        draft: Draft,
        ticket: Ticket,
        share_evidence_confirmed: bool,
    },
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Edition {
    pub id: i64,
    pub version: i64,
    pub name: String,
    pub previous: Option<i64>,
    pub latest: i64,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct AnswerLink {
    pub turn: i64,
    pub thread: i64,
    pub title: String,
    pub state: String,
    pub model: String,
}

#[derive(Deserialize, Serialize)]
pub struct Home {
    pub goals: GoalBook,
    pub project: i64,
    pub name: String,
    pub teams: Vec<Edition>,
    pub newest: Option<Team>,
    pub recent: Vec<AnswerLink>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Answer {
    pub link: AnswerLink,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<TaskKey>,
    pub text: String,
    pub problem: Option<String>,
    pub brief: Option<Brief>,
    pub member: Option<Member>,
    pub team_revision: Option<i64>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Preview {
    pub ticket: Ticket,
    pub text: String,
    pub digest: String,
    pub needs_evidence: bool,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct ReviewItem {
    pub answer: String,
    pub source: super::Source,
    pub prompt: String,
    pub packet_hash: String,
    pub reply_hash: String,
    pub role: String,
    pub objective: String,
    pub excerpt: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct ReviewPreview {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison: Option<i64>,
    pub review_hash: String,
    pub ticket: Ticket,
    pub different: bool,
    pub repeated: bool,
    pub items: Vec<ReviewItem>,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum View {
    GoalBrief {
        project: i64,
        revision: i64,
        focus: GoalFocus,
        #[serde(skip_serializing_if = "Option::is_none")]
        detail: Option<GoalDetail>,
    },
    Goals {
        project: i64,
        book: GoalBook,
    },
    Suggestions {
        preview: Box<super::RoutePreview>,
    },
    DecisionMatches {
        matches: Vec<DecisionSummary>,
        page: u32,
        total: usize,
    },
    DecisionSource {
        home: Box<Home>,
        source: Box<DecisionSource>,
    },
    Tasks {
        tasks: Vec<TaskInfo>,
        page: u32,
        total: usize,
    },
    TaskSaved {
        key: TaskKey,
    },
    Task {
        key: TaskKey,
        data: Box<TaskDocument>,
        replies: Vec<AnswerLink>,
    },
    TaskRemoved {
        key: TaskKey,
    },
    CurrentReplies {
        home: Box<Home>,
        preview: Box<ReviewPreview>,
    },
    Review {
        preview: Box<ReviewPreview>,
    },
    Tools {
        found: Vec<Recipient>,
    },
    Home {
        home: Home,
    },
    Patch {
        preview: Box<PatchPreview>,
    },
    PatchCopy {
        text: String,
    },
    PatchSaved {
        path: String,
    },
    Listing {
        listing: Box<Listing>,
    },
    Source {
        page: Box<SourcePage>,
    },
    Version {
        edition: Edition,
        team: Team,
    },
    Answer {
        answer: Box<Answer>,
        home: Box<Home>,
    },
    Preview {
        preview: Preview,
    },
    Copied {
        text: String,
    },
}

pub fn field(
    text: &str,
    limit: usize,
    single_line: bool,
    required: bool,
) -> Result<(), &'static str> {
    if (required && text.trim().is_empty())
        || text.chars().count() > limit
        || (single_line && text != text.trim())
        || text.chars().any(|c| {
            (c.is_control() && (single_line || !matches!(c, '\t' | '\n' | '\r')))
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
    {
        return Err("Complete each required field using plain text within the size limits.");
    }
    // Deny obvious credential material and private paths. This is an extra
    // precaution, never a certification that arbitrary user text is safe.
    let lower = text.to_ascii_lowercase();
    if [
        "-----begin private key",
        "-----begin rsa private key",
        "-----begin openssh private key",
        "authorization: bearer ",
        "oauth_token=",
        "access_token=",
        "api_key=",
        "api-key: ",
        "x-api-key:",
        "sk-proj-",
        "sk-ant-",
        "ghp_",
        "github_pat_",
        "/home/",
        "/users/",
        "/root/",
        "c:\\users\\",
        "~/.ssh",
        "~/.codex",
        "~/.claude",
        "~/.gemini",
        "file://",
    ]
    .iter()
    .any(|m| lower.contains(m))
    {
        return Err("Remove credential material and private paths before using this text.");
    }
    Ok(())
}

pub fn validate_manual_reply(text: &str) -> Result<(), &'static str> {
    if text.len() > 65_536 || text.replace("\r\n", "").contains('\r') {
        return Err("Use up to 64 KiB of plain reply text.");
    }
    field(text, 65_536, false, true)
}

pub fn validate_member(value: &Member) -> Result<(), &'static str> {
    field(&value.role, 48, true, true)?;
    field(&value.instructions, 700, false, true)?;
    field(&value.deliverable, 400, false, true)?;
    Ok(())
}

pub fn validate_team(value: &Team) -> Result<(), &'static str> {
    if value.schema != "formation.team/1" || !(1..=8).contains(&value.members.len()) {
        return Err("Use a formation.team/1 definition with one to eight roles.");
    }
    field(&value.name, 60, true, true)?;
    let mut names = std::collections::HashSet::new();
    for role in &value.members {
        validate_member(role)?;
        if !names.insert(role.role.trim().to_lowercase()) {
            return Err("Give each role a distinct name.");
        }
    }
    if serde_json::to_vec(value)
        .map_err(|_| "Invalid team.")?
        .len()
        > 32_768
    {
        return Err("Team definition exceeds 32 KiB.");
    }
    Ok(())
}
