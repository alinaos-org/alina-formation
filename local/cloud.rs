//! Version 1 of the attended development environment boundary. No user prompt,
//! credential, repository, command, price, arbitrary destination or shell path. Evidence is a local read only.
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub v: u8,
    pub key: Option<Key>,
    pub action: Action,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Read {},
    Prepare {},
    Check {},
    Issue { approval: Approval },
    Link { agent: String },
    Refresh {},
    Transfer { approval: Approval },
    Record { receipt: Receipt },
    MatchFiles { directory: std::path::PathBuf },
    StopRequested {},
    ConfirmStopped {},
    ConfirmUnused {},
    ConfirmIncluded {},
    Cancel {},
    Delete {},
}

/// Each condition is checked by the operator in the native dashboard or
/// Agents Window. It cannot promote a blocked native reading.
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    pub source: String,
    pub personal_account: bool,
    pub zero_credits: bool,
    pub paid_extras_off: bool,
    pub fixed_included_model: bool,
    pub empty_mac: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub id: String,
    pub revision: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Prepared,
    Issued,
    Linked,
    Transferred,
    StopRequested,
    Stopped,
    Reconciled,
    Unused,
    Cancelled,
}

impl Phase {
    pub fn closed(self) -> bool {
        matches!(self, Self::Reconciled | Self::Unused | Self::Cancelled)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Plan {
    Premium,
    Super,
    Ultra,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Missing,
    Unsupported,
    Unavailable,
    SignedOut,
    Identity,
    Subscription,
    Plan,
    Incomplete,
    Quota,
    Credits,
    Extras,
    Unlimited,
    Expired,
    Changed,
    NeedsOwner,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            Self::Missing => "Grok CLI unavailable on this system.",
            Self::Unsupported => "This Grok CLI version has not been qualified.",
            Self::Unavailable => "The native check failed or timed out.",
            Self::SignedOut => "Signed out. Sign in to your personal subscription in Grok.",
            Self::Identity => "Could not match a stable personal sign-in.",
            Self::Subscription => "API, team and other billing routes are blocked.",
            Self::Plan => "Requires a weekly personal Premium, Super or Ultra cloud plan.",
            Self::Incomplete => "Grok did not report complete, supported usage and billing data.",
            Self::Quota => "The included weekly allowance is exhausted.",
            Self::Credits => "A paid credit balance or paid usage was reported.",
            Self::Extras => "Paid fallback is enabled or its status is unclear.",
            Self::Unlimited => {
                "Grok reports pay-as-you-go as unlimited. Zero paid use does not confirm that paid fallback is off."
            }
            Self::Expired => "Check expired. Read current allowance again.",
            Self::Changed => "Account, plan or allowance changed. Recheck before sharing.",
            Self::NeedsOwner => "Check the personal dashboard and Mac settings before continuing.",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub state: State,
    pub at: i64,
    pub plan: Option<Plan>,
    pub remaining_percent: Option<u8>,
    pub remaining_basis_points: Option<u16>,
    pub extras: Option<ExtraUsage>,
    pub reset_at: Option<i64>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ExtraUsage {
    pub mode: PayMode,
    pub paid_use: bool,
    pub credit_balance: Option<bool>,
    pub auto_top_up: Option<bool>,
    pub on_demand: Option<bool>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PayMode {
    Off,
    Unlimited,
    Limited,
    Unknown,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    Active,
    Creating,
    Inactive,
    Unknown,
    Mismatch,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub v: u8,
    pub request: String,
    pub source: String,
    pub xcode: String,
    pub device: String,
    pub ios: String,
    pub result: Outcome,
    pub tests: u8,
    pub cleaned: bool,
    pub screenshot_sha256: Option<String>,
    pub summary_sha256: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Passed,
    Failed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub key: Key,
    pub phase: Phase,
    pub source: String,
    pub created: i64,
    pub updated: i64,
    pub check: Option<Check>,
    pub agent: Option<String>,
    pub status: Option<AgentStatus>,
    pub observed_at: Option<i64>,
    pub transferred_at: Option<i64>,
    pub receipt: Option<Receipt>,
    pub files_match: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Desk {
    pub v: u8,
    pub source: String,
    pub files: Vec<(String, u32)>,
    pub current: Option<Run>,
    pub past: Vec<Run>,
    pub copy: Option<String>,
}

impl Check {
    pub fn fresh(&self, now: i64) -> bool {
        self.state == State::NeedsOwner
            && self.plan.is_some()
            && self.remaining_percent.is_some()
            && (0..180).contains(&now.saturating_sub(self.at))
            && self.reset_at.is_some_and(|reset| reset > now)
    }
}

// One source for the exact review text and the approved clipboard payload.
pub fn brief(run: &Run) -> String {
    format!(
        "Formation · Pocket Check · trial {}\nStart from scratch on a clean macOS Cloud Agent. Leave the shared terminal ready for my single simulator test. I will provide and run the fixed sample there myself. Reply with readiness only. Do not call tools, inspect files, attach repositories, start other agents, modify settings, sign, push, publish or make external requests. Use only my included Grok 4.7 allowance. No credits, top-ups, API keys, overages or paid extras. Stop if anything is uncertain.",
        run.key.id
    )
}
