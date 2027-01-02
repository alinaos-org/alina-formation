//! The private host and replaceable input adapters have different vocabularies.
//! Device text is data. Only the inherited host channel can present or commit.
use serde::{Deserialize, Serialize};

pub const VERSION: u8 = 1;
pub const MAX_FRAME: usize = 16384;
pub const PREVIEW_SECONDS: u64 = 30;
pub const MAX_IDLE_SECONDS: u64 = 120;
pub const LIFE_SECONDS: u64 = 600;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    Desktop,
    Voice,
    AiGlasses,
    ArGlasses,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    Inspect,
    Goals,
    Projects,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Host,
    Input,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame<T> {
    pub v: u8,
    pub session: String,
    pub seq: u64,
    pub op: T,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Host {
    Open {
        surface: Surface,
        access: Access,
        private_output: bool,
        house: House,
        idle_seconds: u64,
    },
    Present {
        ticket: String,
    },
    Confirm {
        seal: String,
    },
    Cancel,
    Revoke,
    Lock,
    OutputLost,
    StopWork,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum House {
    Personal,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub scope: String,
    pub intent: Intent,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Intent {
    /// Exact short commands from a push-to-talk recognizer or text field.
    Transcript {
        text: String,
    },
    Status,
    Project,
    Projects {
        page: u16,
    },
    Goal,
    Goals {
        page: u8,
    },
    GoalAt {
        number: u8,
    },
    GoalNamed {
        name: String,
    },
    ChooseNamed {
        name: String,
    },
    Verify,
    Feedback,
    LastChange,
    Create {
        name: String,
    },
    Open {
        name: String,
    },
    Rename {
        name: String,
    },
    Add {
        outcome: String,
        verify: String,
    },
    Choose {
        number: u8,
    },
    Pause,
    SetGoal {
        text: String,
    },
    SetVerify {
        text: String,
    },
    SetFeedback {
        text: String,
    },
    StopReading,
    StopWork,
    /// The selected project's development run, as a read.
    RunStatus,
    /// Propose a stop request for that run. Only the host can confirm it.
    StopRun,
    /// Propose continuing that run's owner-granted checks. Only the host can
    /// confirm it. No intent starts a run, answers one or reaches a model.
    ResumeRun,
    /// Propose putting that run's verified change on a new branch in its
    /// linked repository. Only the host can confirm it.
    DeliverRun,
    /// Propose making that run's verified change again on the commit the
    /// project is at now. Only the host can confirm it. No model is asked.
    RefreshRun,
    /// Verified changes of this project that are not on a branch yet.
    Results {
        page: u8,
    },
    /// Read one of them, by its number in the list this session was shown.
    ReadResult {
        number: u8,
    },
    /// Propose putting one of them on a new branch. Only the host can
    /// confirm it.
    DeliverResult {
        number: u8,
    },
    /// Propose the same for one of them.
    RefreshResult {
        number: u8,
    },
    /// Propose the same for every finished result that the project has moved
    /// on since. Only the host can confirm it.
    RefreshAll,
    /// Propose taking one improvement out of finished work that Formation found
    /// by itself: the project's latest run, or a result this session was
    /// shown. Only the host can confirm it.
    LeaveOut {
        improvement: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result: Option<u8>,
    },
    /// Propose keeping another model's change after a race: in the project's
    /// latest run, or in a result this session was shown. Only the host can
    /// confirm it. No model is asked.
    KeepChange {
        model: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result: Option<u8>,
    },
    /// Propose starting the parts a run suggested for its goal, as they
    /// stand. Only the host can confirm it.
    ApproveParts,
    /// The queue of development runs, as counts.
    QueueStatus,
    /// The rules every run in this project follows, as counts. No intent
    /// approves one.
    RulesStatus,
    /// Propose that the queue starts nothing more and its runs stop. Only the
    /// host can confirm it. No intent adds to the queue or starts it.
    StopQueue,
    /// Do the work this project repeats once now.
    RepeatNow,
    /// Start one new goal, with what its owner allowed ahead of time.
    StartWork {
        goal: String,
        /// Files that go with it, as the worker's `attach` gave them back to
        /// the host. They are named on the card before anything is sent.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        attached: Vec<crate::bench::Attached>,
        /// Minutes after midnight, for work that begins the next time the
        /// computer's clock shows this. Without it, now.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<u16>,
    },
    /// Earlier runs of this project that hold all of these words, numbered
    /// as its results are.
    Find {
        text: String,
    },
    /// What this project's development work asked of models lately.
    Used,
    /// Ask for changes to a finished result: the project's latest run, or a
    /// result this session was shown. It starts as new work does.
    AskChanges {
        note: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result: Option<u8>,
    },
    /// Propose one question about a finished change: the project's latest run,
    /// or a result this session was shown. Only the host can confirm it. It is
    /// answered from the recorded evidence and changes nothing.
    AskAbout {
        question: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result: Option<u8>,
    },
    /// The last answer to such a question, a page at a time.
    ReadAnswer {
        page: u8,
    },
    /// Propose a stop request for whoever is answering it.
    StopAsking,
    /// Where the project's newest conversation with an editing agent stands,
    /// and the agent's latest words.
    TalkStatus,
    /// Propose one message to that agent, also while it works. Only the host
    /// can confirm it. The owner began that conversation and chose who answers
    /// on a trusted screen.
    TalkSay {
        text: String,
    },
    /// Propose a stop request for that agent.
    TalkStop,
    /// Propose going back to before the owner's last message there, files and
    /// all.
    TalkBack,
    /// Propose running the granted checks on that conversation's files.
    TalkCheck,
    /// Propose putting those files on a new branch. Every check must have
    /// passed on exactly them.
    TalkDeliver,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub scope: String,
    pub revision: i64,
    pub goals: u8,
    /// One-based position. An absent selection says nothing about running jobs.
    pub selected: Option<u8>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub label: String,
    pub text: String,
    /// Optional navigation on a *read* card. The host can propose this
    /// separately. A pick never skips permission checks or change review.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<Intent>,
}

/// One bounded semantic result. Treat field values as inert, even during readback.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub title: String,
    pub fields: Vec<Part>,
    pub note: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub v: u8,
    pub session: String,
    pub channel: Channel,
    pub seq: u64,
    pub reply: Reply,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reply {
    Hello,
    Opened {
        state: State,
    },
    /// Private text is built again under a fresh lease at presentation time.
    Ready {
        ticket: String,
    },
    View {
        card: Card,
        seal: Option<String>,
        /// Local CLOCK_BOOTTIME. Hosts discard a queued or displayed card at this time.
        expires_at_ms: u64,
    },
    Saved {
        state: State,
        receipt: String,
        operation: String,
        replay: bool,
    },
    Cleared,
    /// A request was sent. It never establishes that work ended.
    StopRequested,
    /// A separate worker was started to continue one reviewed run. Read the
    /// run's status for what it did.
    ResumeRequested,
    /// A separate worker was started to add one branch. Read the run's status
    /// for the branch it added.
    DeliverRequested,
    /// A separate worker was started to bring one finished change, or several,
    /// to a newer commit. Each is a new run. Read the run's status for how it ended.
    RefreshRequested,
    /// A separate worker was started to leave one improvement out and check the
    /// others again. Read the run's status for how it ended.
    LeaveRequested,
    KeepRequested,
    /// A separate worker was started to open the first approved part.
    ApproveRequested,
    /// A separate worker was started for work its owner had saved to repeat.
    /// Read the run's status for how far it gets.
    RepeatRequested,
    /// A separate worker was started for a new goal its owner confirmed.
    WorkRequested,
    /// A separate worker was started for the conversation its owner was shown.
    /// Read its status for how far it gets.
    TalkRequested,
    /// A separate worker was started to ask one question. Read the answer to
    /// learn what came of it.
    QuestionRequested,
    NoRun,
    Rejected {
        reason: Reason,
    },
    Closed {
        reason: Reason,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Locked,
    OutputLost,
    Revoked,
    Expired,
    Invalid,
    Busy,
    Unavailable,
    Stale,
    Denied,
    Missing,
    Ambiguous,
    Incomplete,
    Unchanged,
    Duplicate,
    Unknown,
}
