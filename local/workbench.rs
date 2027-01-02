//! The development workbench. A project links one source repository and
//! Formation changes private copies only. Each copy starts at a pinned commit.
//! Every accepted change is a checkpoint with one exact parent. Nothing in
//! this contract publishes or writes the checkout. Only `Consult` asks a
//! model, and only an API advisor the owner named there can spend.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VERSION: u8 = 1;
/// Where the owner's language tools keep themselves and what they downloaded.
/// Whoever starts a worker passes these on, or packages would seem missing.
pub const TOOL_FOLDERS: [&str; 4] = ["CARGO_HOME", "RUSTUP_HOME", "GOPATH", "GOMODCACHE"];
/// Where packages come from in place of their public registries. The command
/// and the window hand these on to the worker.
pub const MIRRORS: [&str; 4] = [
    "FORMATION_NPM_MIRROR",
    "FORMATION_CRATES_MIRROR",
    "FORMATION_GO_MIRROR",
    "FORMATION_PYTHON_MIRROR",
];
pub const RUNNER_SCHEMA: &str = "formation.runner/1";
pub const CRITERIA_SCHEMA: &str = "formation.criteria/1";
pub const SCRIPT_SCHEMA: &str = "formation.script/1";
pub const EVIDENCE_SCHEMA: &str = "formation.evidence/1";
/// A project's own file in its repository that proposes settings. It can
/// propose and nothing else.
pub const PROJECT_FILE: &str = "formation.json";
pub const PROJECT_SCHEMA: &str = "formation.project/1";
/// Rules files one project may follow, and their combined size.
pub const MAX_RULES: usize = 16;
pub const MAX_RULES_BYTES: usize = 64 * 1024;
/// File names offered when a run asks which files matter.
pub const MAX_INVENTORY: usize = 2000;
/// Files a run may read as evidence, and their combined size.
pub const MAX_EVIDENCE_FILES: usize = 24;
pub const MAX_EVIDENCE_BYTES: usize = 512 * 1024;
/// Bytes of combined output kept with each result. The rest is counted only.
pub const OUTPUT_TAIL: usize = 64 * 1024;
pub const CHANGE_SCHEMA: &str = "formation.change/1";
pub const MAX_EDITS: usize = 64;
/// Passages one edit may replace in a file.
pub const MAX_PARTS: usize = 64;
/// The most parts one larger goal is split into.
pub const MAX_SPLIT: usize = 8;
/// The most models that may work on one goal at the same time.
pub const MAX_RACE: usize = 4;
/// The most improvements one shift may try.
pub const MAX_SHIFT: usize = 24;
/// The longest a shift may go on starting new work.
pub const MAX_SHIFT_MINUTES: u32 = 24 * 60;
/// Model requests an ordinary run may make at most, and a shift.
pub const MAX_CONSULTS: u32 = 64;
pub const MAX_SHIFT_CONSULTS: u32 = 256;
/// What one improvement needs when nothing goes wrong: evidence, criteria, a
/// change and a review. A shift starts nothing it could not finish.
pub const SHIFT_PIECE: u32 = 4;
pub const MAX_FILE_BYTES: usize = 1024 * 1024;
pub const MAX_CHANGE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_PATCH_BYTES: usize = 8 * 1024 * 1024;
/// Copies open for work in one project, and all it may keep with finished runs.
pub const MAX_SPACES: usize = 8;
pub const MAX_KEPT_SPACES: usize = 100;
pub const PAGE: usize = 200;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub v: u8,
    pub action: Action,
}

/// One file operation. A change never carries a command, a mode beyond the
/// executable bit, a link or a path outside the copy.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "edit", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    Write {
        path: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        executable: Option<bool>,
    },
    Delete {
        path: String,
    },
    /// Exact swaps inside one existing file, in order. Formation turns them
    /// into the whole file before anything is stored or applied.
    Replace {
        path: String,
        parts: Vec<Part>,
    },
}

/// `find` must occur exactly once in the file as the earlier parts left it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub find: String,
    pub with: String,
}

impl Edit {
    pub fn path(&self) -> &str {
        match self {
            Self::Write { path, .. } | Self::Delete { path } | Self::Replace { path, .. } => path,
        }
    }

    /// The text this edit supplies.
    pub fn texts(&self) -> Vec<&str> {
        match self {
            Self::Write { text, .. } => vec![text],
            Self::Delete { .. } => vec![],
            Self::Replace { parts, .. } => parts.iter().map(|p| p.with.as_str()).collect(),
        }
    }
}

/// The file after every part, or why one does not fit.
pub fn swap(path: &str, text: &str, parts: &[Part]) -> Result<String, String> {
    let mut text = text.to_owned();
    for (i, part) in parts.iter().enumerate() {
        // Overlapping matches are two places too.
        let places = text
            .char_indices()
            .filter(|(at, _)| text[*at..].starts_with(&part.find))
            .take(2)
            .count();
        if places != 1 {
            return Err(format!(
                "Part {} for {path} names text that is {}. Copy a passage that occurs exactly once.",
                i + 1,
                if places == 0 {
                    "not in the file"
                } else {
                    "there more than once"
                }
            ));
        }
        text = text.replacen(&part.find, &part.with, 1);
    }
    Ok(text)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub schema: String,
    /// The checkpoint the author saw. Any other current checkpoint is stale.
    pub parent: String,
    pub summary: String,
    pub edits: Vec<Edit>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Desk {
        project: i64,
    },
    Link {
        project: i64,
        root: String,
    },
    /// Start a project named after a repository folder and link it.
    Adopt {
        root: String,
    },
    Unlink {
        project: i64,
        confirmed: bool,
    },
    /// Add a repository to a linked project, so one goal can read or change
    /// it too, or settle again what a goal may do with one it already has.
    AddRepository {
        project: i64,
        root: String,
        /// The name of its folder in private copies. Empty takes the folder's
        /// own name.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        name: String,
        /// Read and tested, never changed.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        read_only: bool,
        /// Folders of this repository that no goal may change.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        closed: Vec<String>,
    },
    /// Take a repository out of a project. The repository stays as it is.
    RemoveRepository {
        project: i64,
        at: String,
        confirmed: bool,
    },
    Open {
        project: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base: Option<String>,
    },
    Space {
        space: String,
    },
    Apply {
        space: String,
        change: Box<Change>,
    },
    Rollback {
        space: String,
        checkpoint: String,
    },
    Patch {
        space: String,
    },
    Files {
        space: String,
        #[serde(default)]
        folder: String,
        #[serde(default)]
        page: u32,
    },
    Read {
        space: String,
        path: String,
    },
    Close {
        space: String,
        confirmed: bool,
    },
    Runner {
        project: i64,
    },
    /// Propose checks from the build files in the linked commit. Nothing is
    /// saved or run. The owner reviews the result and saves it. With
    /// `prepare`, packages from outside the repository are first copied from
    /// this computer's own caches into its Nix store, or into Formation's own
    /// folder when there is no Nix. Nothing is downloaded. With `command`, the
    /// owner's own command takes the place of the checks that were found.
    Suggest {
        project: i64,
        #[serde(default)]
        prepare: bool,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        command: String,
    },
    /// Download packages that `Suggested` offered, after the owner agreed to
    /// exactly these. Formation keeps them in its own folder. It then proposes
    /// checks again, as `Suggest` with `prepare` does.
    Fetch {
        project: i64,
        fetch: Vec<Fetch>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        command: String,
    },
    /// Try the granted test checks on the untouched code and propose them
    /// without the tests that already fail. Nothing is saved.
    SetAside {
        project: i64,
    },
    /// Take improvements out of a finished shift that is on no branch yet, by
    /// their numbers. The others are put together again without them and every
    /// check runs again. No model is asked. If that fails, nothing changes.
    LeaveOut {
        run: String,
        numbers: Vec<u32>,
        #[serde(default)]
        confirmed: bool,
    },
    /// Keep the verified change of this racer, by its number, instead of the
    /// one Formation would keep or kept. While others still work, they stop.
    /// A finished run that is on a branch stays as it is. No model is asked.
    Keep {
        run: String,
        number: u32,
        #[serde(default)]
        confirmed: bool,
    },
    /// Ask the checks running in this project's own copies to end, such as
    /// those `SetAside` is trying. Development runs have their own stop.
    StopChecks {
        project: i64,
    },
    /// The owner's grant of exact commands. No change or model reply can
    /// alter it. `previous` is the revision the owner last saw, 0 for none.
    SaveRunner {
        project: i64,
        previous: i64,
        runner: Box<Runner>,
    },
    /// The rules a project follows, the rules files its current commit holds
    /// and what its own file proposes. `also` names further files to read.
    /// Reading approves nothing.
    Rules {
        project: i64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        also: Vec<String>,
    },
    /// The owner's word on exactly these rules. A file counts only with the
    /// content the owner read. `previous` is the revision they last saw, 0
    /// for none.
    SaveRules {
        project: i64,
        previous: i64,
        rules: Rules,
    },
    /// Resolve named programs on the worker's search path and list the Nix
    /// store paths or system folders they need. Nothing is saved or run in the project.
    Toolchain {
        programs: Vec<String>,
        #[serde(default)]
        extra: Vec<String>,
    },
    /// Propose a check that opens the project's pages in a browser and takes
    /// pictures, beside the checks already granted. An empty field is worked
    /// out from the build files. Nothing is saved or run.
    SuggestLook {
        project: i64,
        /// Starts the project's own server.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        command: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        port: Option<u16>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pages: Vec<Page>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sizes: Vec<Size>,
    },
    /// One picture that a check of this copy took, by its digest.
    Picture {
        space: String,
        sha256: String,
    },
    Check {
        space: String,
        name: String,
    },
    Results {
        space: String,
    },
    /// Ask a running check to end. The answer reports the request only.
    Stop {
        space: String,
    },
    /// Start a development run toward a goal in a new private copy. With a
    /// script, every reply is synthetic and the run is marked simulated.
    Begin {
        project: i64,
        goal: String,
        #[serde(default)]
        policy: Policy,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        script: Option<Box<Script>>,
        /// What on GitHub the goal came from, when it came from there.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        origin: Option<Origin>,
    },
    /// Ask for changes to a verified change. A new run starts from its files
    /// and does what `note` asks. The earlier run stays as it is. Without a
    /// policy it keeps the earlier one, as one change without parts.
    Revise {
        run: String,
        /// May be empty when `remarks` says it all.
        #[serde(default)]
        note: String,
        /// What the owner said about particular lines of the result.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        remarks: Vec<Remark>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        policy: Option<Box<Policy>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        script: Option<Box<Script>>,
    },
    /// Bring a verified change to the commit the linked checkout is at now. A
    /// new run makes the same change there in a private copy and runs its
    /// checks again. Nobody is asked unless the change came out different and
    /// the policy wants a review. With `redo`, a model does it again on that
    /// commit instead and sees what was done before. Only that takes a policy
    /// or a script. The earlier run stays as it is.
    Refresh {
        run: String,
        #[serde(default)]
        redo: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        policy: Option<Box<Policy>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        script: Option<Box<Script>>,
    },
    /// Bring every finished result along that the project has moved on since
    /// and that is not on a branch, oldest first. Nobody is asked. One that
    /// cannot come does not hold up the others, and a stopped one ends it.
    RefreshAll {
        project: i64,
        /// Only these, when any are named.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        runs: Vec<String>,
    },
    Run {
        run: String,
    },
    Runs {
        project: i64,
    },
    /// Answer the request a waiting run is showing.
    Reply {
        run: String,
        reply: Box<Reply>,
    },
    /// Ask one of the owner's subscription clients or API accounts for the
    /// reply a waiting run needs. Only a trusted host sends this. It sends the
    /// request, with the project text it carries, to exactly that route. An
    /// API account spends within the owner's ceilings. The answer is a
    /// proposal like any other reply.
    Consult {
        run: String,
        /// The request the owner saw. A consult for an older one is refused.
        step: i64,
        advisor: Advisor,
        /// Who gives an opinion on a change this advisor proposed. Without
        /// one the run waits at the review.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reviewer: Option<Advisor>,
        /// Requests this one start may make, at least one. The run's policy
        /// caps the total.
        #[serde(default = "one")]
        rounds: u32,
    },
    /// The owner's decision on how a larger goal is split. Only a trusted host
    /// sends this, and no reply can stand in for it.
    Approve {
        run: String,
        /// The request the owner saw. A decision about an older one is refused.
        step: i64,
        /// The goal of every part that is not finished yet, in order. Without
        /// it the proposed parts stand. Empty ends with the finished parts.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parts: Option<Vec<String>>,
        confirmed: bool,
    },
    /// Raise the most model requests an unfinished run may make, parts and
    /// all. Only the owner's host sends this. It asks nobody by itself.
    Allow {
        run: String,
        consults: u32,
        confirmed: bool,
    },
    /// Continue a run that was stopped or lost its worker.
    Resume {
        run: String,
    },
    /// Ask a working run to stop at the next safe point.
    Halt {
        run: String,
    },
    Evidence {
        run: String,
    },
    /// Put a verified change on a new branch of the linked repository. Only a
    /// trusted host sends this, after the owner confirmed. It adds one commit
    /// and one branch. The checkout, its files and other branches stay as
    /// they are.
    Deliver {
        run: String,
        /// Empty for the name Formation suggests.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        branch: String,
        confirmed: bool,
    },
    /// Put a verified change on GitHub as a pull request, through the owner's
    /// own GitHub command line. Without a seal it only reads from GitHub and
    /// answers with what would be sent. With the seal of that answer, and the
    /// owner's yes, it opens exactly that one. A result that was made from one
    /// under review moves its pull request on. Only a trusted host sends this.
    PullRequest {
        run: String,
        /// The branch to merge into. Empty for the repository's default.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        base: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        draft: bool,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        seal: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        confirmed: bool,
    },
    /// Read how a run's pull request stands on GitHub. Changes nothing.
    PullStatus {
        run: String,
    },
    /// Take a delivered branch back. It is removed only while it still points at
    /// the commit Formation put there and no worktree is on it. The verified
    /// change stays, so it can be delivered again. Only a trusted host sends
    /// this, after the owner confirmed.
    Undeliver {
        run: String,
        confirmed: bool,
    },
    Discard {
        run: String,
        confirmed: bool,
    },
    /// Every project linked to a repository, to choose where to work.
    Projects,
    /// What is set up and what a first run still needs. Contacts nobody.
    Ready,
    /// Add a run to the owner's queue with exactly who it may ask. Nothing
    /// starts until the queue is worked through.
    Enqueue {
        project: i64,
        goal: String,
        #[serde(default)]
        policy: Policy,
        advisor: Advisor,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reviewer: Option<Advisor>,
        /// The verified run this asks to change. The goal then says how.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        revises: Option<String>,
        /// What the owner said about particular lines of that run's result.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        remarks: Vec<Remark>,
        /// Start it by itself at this time. Only a trusted host sends this,
        /// after the owner read whom it asks.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<Start>,
        /// What on GitHub the goal came from, when it came from there.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        origin: Option<Origin>,
    },
    /// Read the open issues of a project's repository on GitHub, newest
    /// change first, each with the goal it would make. Starts nothing.
    Issues {
        project: i64,
        /// Only issues with this label.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        label: String,
        /// Only this issue.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        number: Option<u64>,
    },
    /// Let GitHub start work in a project: issues that the owner labels, or
    /// failed checks of a branch. Who answers, who reviews, how much one goal
    /// may use and how many a day are decided here. A project has one of each
    /// kind, and saving it again replaces it. Only a trusted host sends this.
    Watch {
        project: i64,
        source: Source,
        policy: Policy,
        advisor: Advisor,
        reviewer: Advisor,
        /// Goals it may start in 24 hours.
        daily: u32,
    },
    /// Look on GitHub once now and start what is found, whether or not
    /// Formation goes on by itself. Only a trusted host sends this, after the
    /// owner read what it asks and may use.
    WatchNow {
        watch: i64,
        #[serde(default)]
        confirmed: bool,
    },
    /// Take that back. Work already started goes on.
    EndWatch {
        watch: i64,
    },
    Queue,
    /// Give a waiting entry a time to start by itself, or take that back.
    /// Only a trusted host sends this, after the owner read whom it asks.
    StartAt {
        item: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<Start>,
    },
    /// Take an entry that is not running off the list. Its run stays.
    Dequeue {
        item: i64,
    },
    /// The owner's queue settings. `previous` is the revision last seen.
    SetQueue {
        previous: i64,
        paused: bool,
        /// Runs that may work at the same time, 1 to 4.
        slots: u32,
    },
    /// Work through the queue as the computer has room, until it is empty or
    /// paused. Only a trusted host sends this. It asks the advisors the owner
    /// queued, and it outlives the window that started it.
    WorkQueue,
    /// Go on with the runs that wait for a subscription to have room again,
    /// and with whatever else the owner already started. Starts nothing that
    /// merely waits in the queue. With Formation in the background this ends
    /// at once, because the service manager does the same.
    CarryOn,
    /// Pause the queue and ask every run it started to stop.
    StopQueue,
    /// Add work that repeats. Saving it sends nothing. Each time it is due it
    /// joins the queue by itself, unless the project is as it was last time.
    Repeat {
        project: i64,
        goal: String,
        policy: Policy,
        advisor: Advisor,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reviewer: Option<Advisor>,
        every: Every,
    },
    /// Do repeated work once now, whether or not the project changed. Only a
    /// trusted host sends this, after the owner read what it asks and may use.
    RepeatNow {
        repeat: i64,
        #[serde(default)]
        confirmed: bool,
    },
    /// Let private voice and glasses sessions and paired phones start new
    /// goals in a project, with whom they ask and how much each may use
    /// decided here.
    AllowSpoken {
        project: i64,
        policy: Policy,
        advisor: Advisor,
        reviewer: Advisor,
        /// Goals a session may start in 24 hours.
        daily: u32,
    },
    /// Take that back. Work already started goes on.
    EndSpoken {
        project: i64,
    },
    /// Let sessions ask this many questions about results here in 24 hours.
    /// The reviewer of the same arrangement answers them. 0 takes it back.
    AllowQuestions {
        project: i64,
        daily: u32,
    },
    /// Ask a model one question about a run, answered from its stored evidence
    /// alone. This changes nothing in the run, whatever the answer says.
    Question {
        run: String,
        question: String,
        advisor: Advisor,
    },
    /// The same from a private session, after its owner heard who answers.
    /// `seen` names the arrangement that was shown to them.
    SpokenQuestion {
        run: String,
        question: String,
        seen: String,
        #[serde(default)]
        confirmed: bool,
    },
    /// What was asked about a run, and the answers. Asks nobody.
    Questions {
        run: String,
    },
    /// Ask the model that is answering a question to stop.
    QuestionStop {
        run: String,
    },
    /// Start one goal the owner spoke or typed in a private session or on a
    /// paired phone. `seen` names the arrangement that was shown to them.
    Spoken {
        project: i64,
        goal: String,
        seen: String,
        #[serde(default)]
        confirmed: bool,
        /// The verified run they asked to change. The goal then says how.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        revises: Option<String>,
        /// Files that go with this one goal, as `attach` gave them back.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        attached: Vec<Attached>,
        /// When it starts. Without it, now.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<Start>,
    },
    /// Clean pictures and text files and keep them outside the repository, so
    /// a goal's policy can name them. Nothing is sent. What no goal took is
    /// deleted after a day. Only a trusted host sends this, for files its
    /// owner chose: it reads any path they can read.
    Attach {
        files: Vec<Handed>,
    },
    /// Take repeated work off the list. What it already made stays.
    EndRepeat {
        repeat: i64,
    },
    /// Let this computer's service manager wake Formation for work the owner
    /// already started or repeats, or stop that. Only a trusted host sends
    /// this, after the owner read whom the listed work may ask.
    SetBackground {
        on: bool,
    },
    /// Show one notice on this desktop when queued work is done, or stop
    /// that. Turning it on shows one now.
    SetNotice {
        on: bool,
    },
    /// Hold off sleep on mains power while a run works here, or stop that.
    /// Turning it on tries it once.
    SetAwake {
        on: bool,
    },
    /// Ask GitHub once a day for the number of the newest Formation, or stop
    /// that. Turning it on asks now. Nothing is ever installed by this.
    SetNews {
        on: bool,
    },
    /// Remove finished runs older than this many days, once a day. 0 stops
    /// that. What is never removed is listed at `Clean`.
    SetClean {
        days: u32,
        #[serde(default)]
        confirmed: bool,
    },
    /// Finished runs older than this many days. Confirmed, those of `runs`
    /// that still fit are removed with their private copies. A verified change
    /// that is on no branch, the last few of each project and whatever
    /// unfinished work starts from always stay.
    Clean {
        days: u32,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        runs: Vec<String>,
        #[serde(default)]
        confirmed: bool,
    },
    /// Runs that hold every one of these words in a goal, a summary, a
    /// changed file, a branch or a pull request, newest first.
    Find {
        /// Without it, every linked project.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        project: Option<i64>,
        text: String,
    },
    /// Requests and tokens of development work by day, project and model,
    /// from Formation's own records only.
    Used {
        days: u32,
    },
    /// What the service manager asks for. It queues repeated work that is due
    /// and goes on with what the owner started. Usually it finds nothing.
    Attend,
    /// Whether Formation can be left alone, in plain lines. It works when the
    /// saved work itself is damaged, and it contacts nobody.
    Health,
    /// Put the last daily copy in place of damaged saved work. The damaged
    /// file is kept for two weeks, and the queue is paused. Only a trusted
    /// host sends this.
    Mend {
        #[serde(default)]
        confirmed: bool,
    },
    /// What each advisor's requests came to in this project, and which one
    /// the results favour, if any. A proposal only.
    Scorecard {
        project: i64,
    },
    /// The models each route offers, and whom an automatic choice under this
    /// policy would ask for each kind of request. No model is asked. With
    /// `refresh`, routes that may be used are asked for their lists first.
    Choices {
        project: i64,
        #[serde(default)]
        policy: Policy,
        #[serde(default)]
        refresh: bool,
    },
    /// The owner's direct API accounts, their ceilings and this month's use.
    Accounts,
    /// The owner's choice for one API account. `previous` is the revision the
    /// owner last saw. The key itself is never sent here.
    SaveAccount {
        provider: Provider,
        previous: i64,
        enabled: bool,
        /// Full path of a private file that holds the key and nothing else.
        key_file: String,
        /// The most this account may spend in a calendar month (UTC), in USD.
        monthly: String,
    },
    /// The coding agents the owner added, and those Formation knows how to
    /// start. Starts none of them.
    Agents,
    /// The owner's settings for one agent. `previous` is the revision the
    /// owner last saw, or 0 for a new one.
    SaveAgent {
        agent: Box<Agent>,
        previous: i64,
        confirmed: bool,
    },
    /// Start one agent in its sandbox and read what it says about itself. It
    /// gets no project and no question.
    LookAgent {
        name: String,
    },
    /// Forget an agent and delete its own folder, which holds its sign-in.
    RemoveAgent {
        name: String,
        confirmed: bool,
    },
    /// The owner's other computers, reached over SSH. Contacts nobody.
    Machines,
    /// Name another computer. This reads the key it presents and shows the
    /// fingerprint. Nothing is sent there until the owner confirms it.
    AddMachine {
        machine: Box<Reach>,
    },
    /// The owner compared the fingerprint with the other computer's own.
    TrustMachine {
        machine: i64,
        fingerprint: String,
        #[serde(default)]
        confirmed: bool,
    },
    /// Ask a confirmed computer whether it can hold a check. With a project,
    /// also whether it has the store paths that project's grant names.
    ProbeMachine {
        machine: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        project: Option<i64>,
    },
    /// Let that computer's own Nix fetch the store paths a grant names from
    /// the caches it already trusts, and copy the rest from here.
    PrepareMachine {
        machine: i64,
        project: i64,
        #[serde(default)]
        confirmed: bool,
    },
    /// Run this project's checks on that computer from now on, or here again
    /// without one. It receives the project's files at each checkpoint.
    UseMachine {
        project: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        machine: Option<i64>,
        #[serde(default)]
        confirmed: bool,
    },
    /// Forget a computer that nothing uses any more.
    RemoveMachine {
        machine: i64,
        #[serde(default)]
        confirmed: bool,
    },
    /// Move an unfinished run to that computer, where it goes on without this
    /// one, and follow it until it is back. With an advisor, the client
    /// signed in there answers. No sign-in or key is sent.
    SendRun {
        run: String,
        machine: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        advisor: Option<Advisor>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reviewer: Option<Advisor>,
        #[serde(default)]
        confirmed: bool,
    },
    /// Look after a run on another computer again, and bring it back once it
    /// has ended or needs the owner.
    FollowRun {
        run: String,
    },
    /// Go on here with a run as it was when it left, without what the other
    /// computer did. For a computer that will not answer again.
    ReclaimRun {
        run: String,
        #[serde(default)]
        confirmed: bool,
    },
    /// Do a queued entry on that computer, or here without one.
    PlaceEntry {
        item: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        machine: Option<i64>,
        #[serde(default)]
        confirmed: bool,
    },
    /// Talk with an agent while it edits a new private copy. It works through
    /// Formation's own tools there and has no others. Each edit is a
    /// checkpoint. Events follow the work, and the answer comes when it ends.
    TalkStart {
        project: i64,
        text: String,
        advisor: Advisor,
    },
    /// Say something more. While the agent works, the message reaches it
    /// between two of its steps and this answers at once. Otherwise the agent
    /// starts again and this follows it.
    TalkSay {
        talk: String,
        #[serde(default)]
        text: String,
        /// Comments on lines of the change as it was at `seen`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        remarks: Vec<Remark>,
        /// The checkpoint whose change the remarks are about, and the message
        /// it was shown since, if it was not the whole change.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        seen: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        since: Option<i64>,
        /// Who answers from now on, when it is someone else.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        advisor: Option<Advisor>,
    },
    Talk {
        talk: String,
    },
    Talks {
        project: i64,
    },
    /// Ask the agent to stop. What it did so far stays. The answer reports the
    /// request. The conversation says when the agent has ended.
    TalkStop {
        talk: String,
    },
    /// Go back to just before one of the owner's messages: the files, and what
    /// the agent knows of the conversation. Nothing is lost until more is said.
    TalkRewind {
        talk: String,
        item: i64,
    },
    /// Take the last rewind back, while nothing was said since.
    TalkForward {
        talk: String,
    },
    /// The whole change, or only what followed one of the owner's messages.
    TalkPatch {
        talk: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item: Option<i64>,
    },
    /// Run the project's checks on the files as they are, all of them or one.
    TalkCheck {
        talk: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        name: String,
    },
    /// Put the change on a new branch of the linked repository. Every check
    /// must have passed on exactly these files, unless `unchecked` says that
    /// the owner wants it anyway. The commit says which did.
    TalkDeliver {
        talk: String,
        #[serde(default)]
        branch: String,
        #[serde(default)]
        confirmed: bool,
        #[serde(default)]
        unchecked: bool,
    },
    /// Take that branch back, if nothing was added to it.
    TalkUndeliver {
        talk: String,
        #[serde(default)]
        confirmed: bool,
    },
    /// Remove a conversation with its private copy.
    TalkDiscard {
        talk: String,
        #[serde(default)]
        confirmed: bool,
    },
}

/// What the owner says about some lines of a change.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Remark {
    pub path: String,
    /// The first line, counted in the new file or, for `removed`, in the old.
    pub line: u32,
    /// How many lines it is about.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub lines: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
    pub text: String,
}

/// A remark together with the lines it is about, copied from the change.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Quoted {
    pub remark: Remark,
    pub quote: String,
}

pub const MAX_REMARKS: usize = 32;
/// Lines one remark may be about.
pub const MAX_QUOTED: u32 = 40;
/// Bytes of one message in a conversation.
pub const MAX_SAID: usize = 32 * 1024;

fn is_one(n: &u32) -> bool {
    *n == 1
}

impl Remark {
    /// Read `PATH:LINE` or `PATH:FIRST-LAST`, as a person types it. A `~`
    /// before the first number means lines that were removed.
    #[allow(dead_code)] // The worker does not need it.
    pub fn at(place: &str, text: &str) -> Option<Self> {
        let (path, at) = place.trim().rsplit_once(':')?;
        let (removed, at) = match at.strip_prefix('~') {
            Some(at) => (true, at),
            None => (false, at),
        };
        let (first, last) = at.split_once('-').unwrap_or((at, at));
        let number = |s: &str| s.trim().parse::<u32>().ok().filter(|n| *n > 0);
        let (line, last) = (number(first)?, number(last)?);
        let lines = last.checked_sub(line)?.checked_add(1)?;
        (!path.is_empty() && lines <= MAX_QUOTED).then(|| Self {
            path: path.into(),
            line,
            lines,
            removed,
            text: text.trim().into(),
        })
    }

    /// The same place, written the way `at` reads it.
    #[allow(dead_code)] // The worker does not need it.
    pub fn spot(&self) -> String {
        let old = if self.removed { "~" } else { "" };
        match self.lines {
            1 => format!("{}:{old}{}", self.path, self.line),
            n => format!(
                "{}:{old}{}-{}",
                self.path,
                self.line,
                self.line.saturating_add(n.saturating_sub(1))
            ),
        }
    }

    /// Where it is, as a person would say it.
    pub fn place(&self) -> String {
        let old = if self.removed { "removed " } else { "" };
        if self.lines == 1 {
            format!("{}, {old}line {}", self.path, self.line)
        } else {
            format!(
                "{}, {old}lines {} to {}",
                self.path,
                self.line,
                self.line.saturating_add(self.lines.saturating_sub(1))
            )
        }
    }
}

/// How far one line in a conversation got.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Fate {
    /// A message that has not left yet.
    Waiting,
    /// It left. Whether the agent read it is not known.
    Sent,
    /// The agent has it.
    Read,
    /// It never left, and it will not leave by itself.
    Unsent,
    Done,
    /// A step that did not do what it was for.
    Failed,
    /// The agent's words up to where it was ended.
    Cut,
}

/// One step an agent took with Formation's tools.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Deed {
    List,
    Read,
    Search,
    Edit,
    Write,
    Delete,
    Check,
    Look,
}

impl Deed {
    pub fn doing(self) -> &'static str {
        match self {
            Self::List => "Listed",
            Self::Read => "Read",
            Self::Search => "Searched for",
            Self::Edit => "Edited",
            Self::Write => "Wrote",
            Self::Delete => "Deleted",
            Self::Check => "Ran the check",
            Self::Look => "Looked over the change",
        }
    }
    /// Whether it left the files different.
    #[allow(dead_code)] // The worker does not need it.
    pub fn changes(self) -> bool {
        matches!(self, Self::Edit | Self::Write | Self::Delete)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Said {
    /// The owner's message.
    Ask {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        remarks: Vec<Quoted>,
    },
    /// The agent's words.
    Reply { text: String },
    /// A step the agent took. `what` is a path, a pattern or a check's name.
    Did {
        deed: Deed,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        what: String,
        /// What came of it, in one plain sentence. Empty when that is plain.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        note: String,
    },
    /// The agent ended, and what the client reported about it.
    Ended {
        by: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        served: String,
        millis: u64,
        /// Why, when it did not finish by itself.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        why: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input_tokens: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cached_tokens: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        output_tokens: Option<u64>,
    },
    /// The owner went back to before a message, from this checkpoint.
    Back { to: i64, from: String },
    /// Something Formation did or noticed.
    Note { text: String },
}

/// One line of a conversation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TalkItem {
    pub seq: i64,
    pub said: Said,
    pub fate: Fate,
    /// For a message, the files as they were when the agent got it. For
    /// anything else, as they were right after.
    pub checkpoint: String,
    /// A rewind took it back. The agent no longer knows of it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undone: bool,
    pub at: i64,
}

/// A conversation and the private copy it changes.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TalkView {
    pub id: String,
    pub project: i64,
    pub space: String,
    pub title: String,
    pub advisor: Advisor,
    /// An agent or a check is working now.
    pub active: bool,
    /// It was asked to stop and has not ended yet.
    #[serde(default)]
    pub stopping: bool,
    /// The newest lines, oldest first.
    pub items: Vec<TalkItem>,
    /// Lines before those.
    #[serde(default)]
    pub earlier: usize,
    /// The copy's checkpoint now.
    pub head: String,
    /// Every file that differs from the starting commit.
    pub files: Vec<Touched>,
    /// The checks the owner granted, and how each ended on these exact files.
    pub checks: Vec<TalkCheck>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered: Option<Delivered>,
    /// The repositories this change touches, when the project has several.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lands: Vec<String>,
    /// Its branch is in some of them and not in others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unfinished: Option<Unfinished>,
    /// That branch holds the files exactly as they are now.
    #[serde(default)]
    pub current: bool,
    /// The branch name offered.
    #[serde(default)]
    pub branch: String,
    /// The last rewind can still be taken back.
    #[serde(default)]
    pub forward: bool,
    pub created: i64,
    pub updated: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TalkCheck {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Outcome>,
}

impl TalkView {
    #[allow(dead_code)] // The worker does not need it.
    pub fn target(&self) -> String {
        target(
            self.delivered.as_ref().filter(|_| self.current),
            &self.lands,
        )
    }

    /// The agent's latest words, without any that a rewind took back.
    pub fn reply(&self) -> Option<&str> {
        self.items.iter().rev().find_map(|i| match &i.said {
            Said::Reply { text } if !i.undone => Some(text.as_str()),
            _ => None,
        })
    }
    /// Every granted check passed on exactly these files.
    pub fn checked(&self) -> bool {
        !self.checks.is_empty() && (self.checks.iter()).all(|c| c.outcome == Some(Outcome::Passed))
    }
    /// An agent's worker was lost, or it ended before it was done.
    #[allow(dead_code)] // The worker does not need it.
    pub fn broken(&self) -> bool {
        !self.active
            && self
                .items
                .iter()
                .rev()
                .find(|i| !i.undone)
                .is_some_and(|i| matches!(&i.said, Said::Ended { why, .. } if !why.is_empty()))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TalkBrief {
    pub id: String,
    pub title: String,
    pub by: String,
    pub active: bool,
    /// The branch it is on, if it was put on one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub branch: String,
    pub updated: i64,
}

/// The lines a remark is about, as Git's patch shows them. None when the
/// patch does not show every one of them.
pub fn quoted(patch: &str, remark: &Remark) -> Option<String> {
    if !(1..=MAX_QUOTED).contains(&remark.lines) || remark.line == 0 {
        return None;
    }
    let last = remark.line.checked_add(remark.lines - 1)?;
    let wanted = |path: &str| {
        let path = path.trim_end_matches('\t');
        path.split_once('/').is_some_and(|(_, p)| p == remark.path)
    };
    let (mut here, mut old, mut new) = (false, (0u32, 0u32), (0u32, 0u32));
    let mut lines = vec![];
    for raw in patch.split('\n') {
        if old.1 > 0 || new.1 > 0 {
            let (is_old, is_new) = match raw.as_bytes().first() {
                Some(b'+') => (false, true),
                Some(b'-') => (true, false),
                Some(b'\\') => continue,
                _ => (true, true),
            };
            let (at, counts) = if remark.removed {
                (old.0, is_old && !is_new)
            } else {
                (new.0, is_new)
            };
            if here && counts && (remark.line..=last).contains(&at) {
                lines.push(raw.get(1..).unwrap_or_default());
            }
            if is_old {
                old = (old.0.saturating_add(1), old.1.saturating_sub(1));
            }
            if is_new {
                new = (new.0.saturating_add(1), new.1.saturating_sub(1));
            }
        } else if raw.starts_with("diff --git ") {
            here = false;
        } else if let Some(path) = raw.strip_prefix("--- ") {
            here = wanted(path);
        } else if let Some(path) = raw.strip_prefix("+++ ") {
            here |= wanted(path);
        } else if let Some(span) = raw.strip_prefix("@@ -") {
            let (a, rest) = span.split_once(" +")?;
            let (b, _) = rest.split_once(" @@")?;
            let pair = |s: &str| -> Option<(u32, u32)> {
                let (at, long) = s.split_once(',').unwrap_or((s, "1"));
                Some((at.parse().ok()?, long.parse().ok()?))
            };
            (old, new) = (pair(a)?, pair(b)?);
        }
    }
    (lines.len() == remark.lines as usize).then(|| lines.join("\n"))
}

/// Check the owner's remarks against the change they are about, and copy the
/// lines each one names.
pub fn quote(patch: &str, remarks: &[Remark]) -> Result<Vec<Quoted>, String> {
    if remarks.len() > MAX_REMARKS {
        return Err(format!(
            "Comment on at most {MAX_REMARKS} places at a time."
        ));
    }
    remarks
        .iter()
        .map(|remark| {
            valid_path(&remark.path)?;
            let text = remark.text.trim();
            if text.is_empty() || text.len() > 2000 || text.chars().any(|c| hidden(c) && c != '\n')
            {
                return Err("Write each comment in up to 2000 plain characters.".into());
            }
            let quote = quoted(patch, remark)
                .ok_or_else(|| format!("The change does not show {}.", remark.place()))?;
            Ok(Quoted {
                remark: Remark {
                    text: text.to_owned(),
                    ..remark.clone()
                },
                quote,
            })
        })
        .collect()
}

/// A message and its comments as the one text a model reads.
pub fn with_remarks(text: &str, remarks: &[Quoted]) -> String {
    let mut out = text.trim().to_owned();
    for q in remarks {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        let plain: String = (q.quote.chars())
            .filter(|c| !hidden(*c) || matches!(c, '\n' | '\t'))
            .map(|c| if c == '\t' { ' ' } else { c })
            .collect();
        let quote: Vec<String> = plain.lines().map(|l| format!("> {l}")).collect();
        out.push_str(&format!(
            "About {}:\n{}\n{}",
            q.remark.place(),
            quote.join("\n"),
            q.remark.text
        ));
    }
    out
}

/// How to reach another computer. Formation uses only what is named here and
/// never the owner's SSH settings.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Reach {
    /// What the owner calls it. Read aloud.
    pub name: String,
    pub host: String,
    pub user: String,
    #[serde(default = "ssh_port")]
    pub port: u16,
    /// Full path of a private key file. SSH reads it and Formation does not.
    /// Empty asks the owner's running SSH agent.
    #[serde(default)]
    pub key_file: String,
    /// Full path of `formation-local` there.
    pub program: String,
}

fn ssh_port() -> u16 {
    22
}

/// Another computer and what it last said about itself.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Machine {
    pub id: i64,
    pub reach: Reach,
    /// SHA-256 of the key it presented, as `ssh-keygen -l` prints it.
    pub fingerprint: String,
    pub trusted: bool,
    /// Projects whose checks run there.
    pub projects: Vec<i64>,
    /// Unfinished runs that are there now.
    pub runs: Vec<String>,
    /// When it last answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facts: Option<Facts>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Facts {
    pub version: String,
    pub cpus: u32,
    pub memory_mib: u64,
    /// Work there goes on after the connection is lost.
    pub stays: bool,
    /// What it still needs before it can hold a check, in plain sentences.
    pub needs: Vec<String>,
    /// Store paths of the project asked about that are not there.
    #[serde(default)]
    pub missing: usize,
}

/// Where a run is while another computer has it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Away {
    pub machine: i64,
    pub name: String,
    pub since: i64,
    /// When this computer last heard of the run. What is shown is from then.
    pub seen: i64,
    /// Why it is not known how the run stands now, in one plain sentence.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

fn one() -> u32 {
    1
}

/// A provider reached through its own API and billed for each request.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Anthropic,
    Openai,
    Xai,
    Google,
    Orcarouter,
    Abliteration,
    Explabs,
}

impl Provider {
    pub const ALL: [Self; 7] = [
        Self::Anthropic,
        Self::Openai,
        Self::Xai,
        Self::Google,
        Self::Orcarouter,
        Self::Abliteration,
        Self::Explabs,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::Openai => "openai",
            Self::Xai => "xai",
            Self::Google => "google",
            Self::Orcarouter => "orcarouter",
            Self::Abliteration => "abliteration",
            Self::Explabs => "explabs",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Anthropic => "Anthropic API",
            Self::Openai => "OpenAI API",
            Self::Xai => "xAI API",
            Self::Google => "Google API",
            Self::Orcarouter => "OrcaRouter",
            Self::Abliteration => "Abliteration.ai",
            Self::Explabs => "Experiential Labs",
        }
    }

    /// Whether it passes requests on to many makers' models. Its own list of
    /// models then also gives their prices.
    pub fn routes(self) -> bool {
        matches!(self, Self::Orcarouter | Self::Explabs)
    }

    /// What the owner should know before sending project text there.
    #[allow(dead_code, reason = "only the window and the command say it")]
    pub fn about(self) -> &'static str {
        match self {
            Self::Orcarouter | Self::Explabs => {
                "It passes project text on to the company that runs the chosen model. Some of them may keep it or train on it."
            }
            Self::Google => {
                "With a key that has no billing, Google may use project text to improve its products."
            }
            Self::Abliteration => "Its models are changed so that they refuse less.",
            Self::Anthropic | Self::Openai | Self::Xai => "",
        }
    }
}

/// One direct API account. Amounts are USD for this calendar month in UTC.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Account {
    pub provider: Provider,
    pub revision: i64,
    pub enabled: bool,
    pub key_file: String,
    pub monthly: String,
    /// Settled from the provider's own token reports.
    pub spent: String,
    /// Held for requests in flight and for ones whose outcome is not known.
    pub held: String,
    pub requests: i64,
    /// Why Formation stopped using it. Saving the account clears this.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub blocked: String,
    /// Models with a known price. No other model can be asked.
    pub models: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum QueueState {
    Queued,
    Running,
    /// The queue has finished with it. Its run says how it ended.
    Done,
    /// No run could be started, or its worker failed.
    Failed,
}

impl QueueState {
    pub fn code(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }
    pub fn parse(code: &str) -> Option<Self> {
        [Self::Queued, Self::Running, Self::Done, Self::Failed]
            .into_iter()
            .find(|s| s.code() == code)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueueItem {
    pub id: i64,
    pub project: i64,
    pub name: String,
    pub goal: String,
    pub policy: Policy,
    pub advisor: Advisor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewer: Option<Advisor>,
    pub state: QueueState,
    /// The verified run this asks to change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revises: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// Where that run stands now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<RunState>,
    /// Why it is waiting, or what it left, in plain words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The other computer it is to run on.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
    /// What on GitHub it came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// When it starts by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<Due>,
}

/// A moment, and how this computer's clock shows it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Due {
    pub at: i64,
    pub say: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueuePolicy {
    pub revision: i64,
    pub paused: bool,
    pub slots: u32,
    /// A notice on the desktop when queued work is done.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tell: bool,
    /// The computer stays awake on mains power while a run works.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub awake: bool,
    /// GitHub is asked once a day for the newest version.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub news: bool,
    /// Finished runs older than this many days are removed. 0 keeps them.
    #[serde(default, skip_serializing_if = "none")]
    pub clean: u32,
}

fn none(n: &u32) -> bool {
    *n == 0
}

/// The longest a finished run may be kept by a rule that removes it.
pub const MAX_CLEAN_DAYS: u32 = 365;
/// The days a clean-up takes when its owner names none.
#[allow(dead_code)] // Used by the hosts that offer a clean-up.
pub const CLEAN_DAYS: u32 = 30;
/// How far back use over time goes.
pub const MAX_USED_DAYS: u32 = 365;

/// When one piece of work starts: the next time this computer's clock shows
/// `at`, and `days` later at least.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Start {
    #[serde(default)]
    pub days: u32,
    /// Minutes after midnight.
    pub at: u32,
}

#[allow(dead_code)] // The hosts read and say it.
impl Start {
    pub fn valid(self) -> bool {
        self.days <= MAX_EVERY_DAYS && self.at < 24 * 60
    }
    /// `22:30`, `tomorrow 06:00` or `3d 06:00`.
    pub fn parse(text: &str) -> Option<Self> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let (days, time) = match words[..] {
            [time] => (0, time),
            ["tomorrow", time] => (1, time),
            [days, time] => (days.strip_suffix('d')?.parse().ok()?, time),
            _ => return None,
        };
        let (hours, minutes) = time.split_once(':')?;
        let two = |t: &str| {
            let plain = t.len() <= 2 && t.bytes().all(|b| b.is_ascii_digit());
            plain.then(|| t.parse::<u32>().ok()).flatten()
        };
        let (hours, minutes) = (two(hours)?, two(minutes)?);
        let start = Self {
            days,
            at: hours * 60 + minutes,
        };
        (minutes < 60 && start.valid()).then_some(start)
    }
    pub fn say(self) -> String {
        let time = format!("{:02}:{:02}", self.at / 60, self.at % 60);
        match self.days {
            0 => format!("at {time}"),
            1 => format!("tomorrow at {time}"),
            n => format!("in {n} days at {time}"),
        }
    }
}

/// A run that a search or a clean-up found.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Hit {
    pub project: i64,
    pub name: String,
    pub run: RunBrief,
    /// The branch its change is on.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub branch: String,
    /// What the words were found in, or why it can go.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}

/// What one model was asked in one project on one day.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Use {
    /// Such as 2027-01-31, on this computer's clock.
    pub day: String,
    pub project: i64,
    pub name: String,
    pub by: String,
    pub requests: u64,
    /// Requests whose tokens nobody reported. They are not in the sums.
    #[serde(default)]
    pub unreported: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// USD settled for a metered route, in millionths.
    #[serde(default)]
    pub micros: i64,
}

impl Use {
    pub fn add(&mut self, other: &Self) {
        self.requests += other.requests;
        self.unreported += other.unreported;
        self.input_tokens += other.input_tokens;
        self.output_tokens += other.output_tokens;
        self.micros += other.micros;
    }
}

/// Rows put together by whatever `key` names, most requests first.
pub fn sum_use<K: Ord>(rows: &[Use], key: impl Fn(&Use) -> K) -> Vec<(K, Use)> {
    let mut all = std::collections::BTreeMap::<K, Use>::new();
    for row in rows {
        let sum = all.entry(key(row)).or_insert_with(|| Use {
            day: row.day.clone(),
            project: row.project,
            name: row.name.clone(),
            by: row.by.clone(),
            ..Use::default()
        });
        sum.add(row);
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by_key(|(_, u)| std::cmp::Reverse(u.requests));
    all
}

/// A count of tokens, short enough to read at a glance.
pub fn tokens(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => format!("{:.1}k", n as f64 / 1e3),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}

/// When work repeats: every so many days at a time on this computer's clock.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Every {
    pub days: u32,
    /// Minutes after midnight.
    pub at: u32,
}

pub const MAX_EVERY_DAYS: u32 = 30;

impl Every {
    pub fn valid(self) -> bool {
        (1..=MAX_EVERY_DAYS).contains(&self.days) && self.at < 24 * 60
    }
    pub fn say(self) -> String {
        let time = format!("{:02}:{:02}", self.at / 60, self.at % 60);
        match self.days {
            1 => format!("every day at {time}"),
            7 => format!("every week at {time}"),
            n => format!("every {n} days at {time}"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Repeated {
    pub id: i64,
    pub project: i64,
    pub name: String,
    pub goal: String,
    pub policy: Policy,
    pub advisor: Advisor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewer: Option<Advisor>,
    pub every: Every,
    /// When it is next due, in seconds since 1970.
    pub due: i64,
    /// Why it did not start when it was last due, in plain words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// What on GitHub a goal came from.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "from", rename_all = "snake_case", deny_unknown_fields)]
pub enum Origin {
    Issue {
        /// Its owner and name on github.com.
        repository: String,
        number: u64,
    },
    Checks {
        repository: String,
        branch: String,
        /// The commit they failed on. The run starts from it.
        commit: String,
    },
}

impl Origin {
    pub fn repository(&self) -> &str {
        match self {
            Self::Issue { repository, .. } | Self::Checks { repository, .. } => repository,
        }
    }
    pub fn valid(&self) -> bool {
        valid_repository(self.repository())
            && match self {
                Self::Issue { number, .. } => *number > 0,
                Self::Checks { branch, commit, .. } => {
                    valid_branch(branch) && hex(commit, &[40, 64])
                }
            }
    }
    #[allow(dead_code)] // The worker does not need it.
    pub fn say(&self) -> String {
        match self {
            Self::Issue { repository, number } => format!("issue {number} of {repository}"),
            Self::Checks {
                repository, branch, ..
            } => format!("failed checks of {branch} in {repository}"),
        }
    }
    #[allow(dead_code)] // The worker does not need it.
    pub fn url(&self) -> String {
        match self {
            Self::Issue { repository, number } => {
                format!("https://github.com/{repository}/issues/{number}")
            }
            Self::Checks {
                repository, commit, ..
            } => format!("https://github.com/{repository}/commit/{commit}"),
        }
    }
}

/// An owner and a name as github.com writes them, and nothing that could be
/// read as another address.
pub fn valid_repository(text: &str) -> bool {
    let plain = |t: &str| {
        (1..=100).contains(&t.len())
            && !t.starts_with(['.', '-'])
            && t.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    };
    text.split_once('/')
        .is_some_and(|(owner, name)| plain(owner) && plain(name))
}

/// An open issue on GitHub. Its words are somebody else's.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    /// Who wrote it. Empty when that account is gone.
    pub by: String,
    pub labels: Vec<String>,
    /// The goal it would make, for the owner to read and change.
    pub goal: String,
    /// The goal leaves out the end of a long issue.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shortened: bool,
}

/// What on GitHub may start work.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "on", rename_all = "snake_case", deny_unknown_fields)]
pub enum Source {
    /// An open issue, once the owner puts this label on it.
    Issues { label: String },
    /// Failed checks on the newest commit of a branch. Empty for the
    /// repository's default branch.
    Checks {
        #[serde(default)]
        branch: String,
    },
}

/// The label that starts work unless the owner names another.
#[allow(dead_code)] // The worker does not need it.
pub const LABEL: &str = "formation";

impl Source {
    pub fn valid(&self) -> bool {
        match self {
            Self::Issues { label } => {
                (1..=50).contains(&label.chars().count())
                    && label.trim() == label
                    && !label.chars().any(hidden)
            }
            Self::Checks { branch } => branch.is_empty() || valid_branch(branch),
        }
    }
    /// What starts work, as the end of a sentence.
    #[allow(dead_code)] // The worker does not need it.
    pub fn say(&self) -> String {
        match self {
            Self::Issues { label } => format!("issues you label {label}"),
            Self::Checks { branch } if branch.is_empty() => {
                "failed checks of the default branch".into()
            }
            Self::Checks { branch } => format!("failed checks of {branch}"),
        }
    }
}

/// What may start work in one project from GitHub.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Watch {
    pub id: i64,
    pub project: i64,
    pub name: String,
    pub repository: String,
    pub source: Source,
    /// The GitHub account of the owner. Only its label counts.
    pub account: String,
    pub policy: Policy,
    pub advisor: Advisor,
    pub reviewer: Advisor,
    pub daily: u32,
    /// Goals it started in the last 24 hours.
    pub used: u32,
    /// When it last looked, in seconds since 1970. 0 before the first time.
    pub looked: i64,
    /// What it found that did not start, in plain words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The owner has to do something about that.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stuck: bool,
}

/// What private sessions may start in one project.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Allowed {
    pub project: i64,
    pub name: String,
    pub policy: Policy,
    pub advisor: Advisor,
    pub reviewer: Advisor,
    pub daily: u32,
    /// Goals started this way in the last 24 hours.
    #[serde(default)]
    pub used: u32,
    /// Questions about results a session may ask in 24 hours. 0 allows none.
    #[serde(default, skip_serializing_if = "none")]
    pub questions: u32,
    /// Questions asked this way in the last 24 hours.
    #[serde(default, skip_serializing_if = "none")]
    pub asked: u32,
    /// Names everything above but the counts. A host sends it back with a
    /// goal, so nothing starts under limits its owner did not read.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub seen: String,
}

/// Goals a session may start in one project in 24 hours.
pub const MAX_DAILY: u32 = 12;

/// Questions a session may ask in one project in 24 hours.
pub const MAX_QUESTIONS: u32 = 48;
/// Questions kept with one run. The oldest goes first.
pub const KEPT_QUESTIONS: usize = 40;
/// The most bytes in a question.
pub const MAX_QUESTION: usize = 1000;

/// Whether work goes on when no window is open and after a restart.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Background {
    pub on: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// One advisor's results in one project. Only requests Formation sent itself.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Score {
    pub by: String,
    pub requests: u32,
    /// Requests that gave nothing the run could use.
    pub unusable: u32,
    /// Changes asked for whose result is known, and how many were verified.
    pub changes: u32,
    pub verified: u32,
    /// Runs in which it proposed, and how many had its first change verified.
    pub runs: u32,
    pub first: u32,
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// Median time to answer a request for a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub millis: Option<u64>,
    /// USD settled for a metered route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<String>,
}

/// Where a request goes. The first four are native clients signed in to the
/// owner's subscriptions, whose credentials Formation never holds. Grok Build
/// offers several makers' models under one plan. The ones after it, up to
/// Ollama, are metered API accounts. Ollama serves the owner's own models on the
/// computer the run is on. An agent is any program the owner added that speaks
/// the Agent Client Protocol. No kind ever stands in for another.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Client {
    Codex,
    Claude,
    Gemini,
    Grok,
    AnthropicApi,
    OpenaiApi,
    XaiApi,
    GoogleApi,
    Orcarouter,
    Abliteration,
    Explabs,
    Ollama,
    /// A coding agent the owner added. The advisor's model holds its name and,
    /// after a colon, the model it should use.
    Agent,
    /// Not a route. Formation picks one for each request, within `Choosing`.
    Auto,
}

impl Client {
    /// Every route Formation has itself, the included ones first. An agent the
    /// owner added is not among them, since nothing chooses one unasked.
    pub const ROUTES: [Self; 12] = [
        Self::Claude,
        Self::Codex,
        Self::Gemini,
        Self::Grok,
        Self::AnthropicApi,
        Self::OpenaiApi,
        Self::XaiApi,
        Self::GoogleApi,
        Self::Orcarouter,
        Self::Abliteration,
        Self::Explabs,
        Self::Ollama,
    ];

    /// Whether Formation can give it a picture. None when only the model or
    /// the agent itself can say, or when nobody has been chosen yet.
    pub fn sees(self) -> Option<bool> {
        match self {
            Self::Codex
            | Self::Claude
            | Self::AnthropicApi
            | Self::OpenaiApi
            | Self::XaiApi
            | Self::GoogleApi => Some(true),
            Self::Ollama | Self::Agent | Self::Auto => None,
            // Antigravity and Grok Build take only words from a program, and
            // a router's models differ.
            Self::Gemini | Self::Grok | Self::Orcarouter | Self::Abliteration | Self::Explabs => {
                Some(false)
            }
        }
    }

    /// The word for it on the command line.
    #[allow(dead_code, reason = "only the command takes it")]
    pub fn word(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Gemini => "gemini",
            Self::Grok => "grok",
            Self::AnthropicApi => "anthropic-api",
            Self::OpenaiApi => "openai-api",
            Self::XaiApi => "xai-api",
            Self::GoogleApi => "google-api",
            Self::Orcarouter => "orcarouter",
            Self::Abliteration => "abliteration",
            Self::Explabs => "explabs",
            Self::Ollama => "ollama",
            Self::Agent => "agent",
            Self::Auto => "auto",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude Code",
            Self::Gemini => "Gemini",
            Self::Grok => "Grok Build",
            Self::Ollama => "Ollama",
            Self::Agent => "Agent",
            Self::Auto => "Automatic",
            Self::AnthropicApi
            | Self::OpenaiApi
            | Self::XaiApi
            | Self::GoogleApi
            | Self::Orcarouter
            | Self::Abliteration
            | Self::Explabs => match self.metered() {
                Some(provider) => provider.name(),
                None => "",
            },
        }
    }

    /// The account that pays for each request, for a metered route.
    pub fn metered(self) -> Option<Provider> {
        match self {
            Self::AnthropicApi => Some(Provider::Anthropic),
            Self::OpenaiApi => Some(Provider::Openai),
            Self::XaiApi => Some(Provider::Xai),
            Self::GoogleApi => Some(Provider::Google),
            Self::Orcarouter => Some(Provider::Orcarouter),
            Self::Abliteration => Some(Provider::Abliteration),
            Self::Explabs => Some(Provider::Explabs),
            Self::Codex
            | Self::Claude
            | Self::Gemini
            | Self::Grok
            | Self::Ollama
            | Self::Agent
            | Self::Auto => None,
        }
    }

    /// Whether its requests count toward a plan the owner signed in to. An
    /// agent has an account of its own, and only its owner knows which kind.
    pub fn subscribed(self) -> bool {
        self.metered().is_none() && !matches!(self, Self::Ollama | Self::Agent)
    }

    /// Whose models it serves when the model's own name does not say.
    fn serves(self) -> &'static str {
        match self {
            Self::Claude | Self::AnthropicApi => "anthropic",
            Self::Codex | Self::OpenaiApi => "openai",
            Self::Gemini | Self::GoogleApi => "google",
            Self::XaiApi => "xai",
            Self::Abliteration => "abliteration",
            Self::Grok | Self::Orcarouter | Self::Explabs | Self::Agent => "",
            Self::Ollama => "ollama",
            Self::Auto => "auto",
        }
    }
}

/// The longest name of an agent, and of what it should use.
const MAX_AGENT_NAME: usize = 24;
const MAX_AGENT_MODEL: usize = 48;

pub fn valid_agent_name(name: &str) -> bool {
    (1..=MAX_AGENT_NAME).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !name.starts_with('-')
}

/// What an agent may call a model, such as `provider/model:tag`. A dash first
/// could be read as an option.
pub fn valid_agent_model(model: &str) -> bool {
    model.len() <= MAX_AGENT_MODEL
        && !model.starts_with('-')
        && model
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-:/".contains(c))
}

/// One model under every name it goes by: the provider before it, a tag after
/// it and how its version is written do not make it another one.
fn bare_model(name: &str) -> String {
    let name = name.rsplit('/').next().unwrap_or_default();
    let name = name.split(':').next().unwrap_or_default();
    name.to_ascii_lowercase().replace('.', "-")
}

/// Whose model a name says it is, where the name says so.
fn model_maker(name: &str) -> Option<&'static str> {
    let name = bare_model(name);
    let has = |part: &str| name.split('-').any(|p| p.starts_with(part));
    if ["claude", "opus", "sonnet", "haiku", "fable"]
        .into_iter()
        .any(has)
    {
        Some("anthropic")
    } else if has("gpt") || has("codex") {
        Some("openai")
    } else if has("gemini") {
        Some("google")
    } else if has("grok") {
        Some("xai")
    } else {
        None
    }
}

/// Whether two names could be one model. A longer one may only add a date or
/// how hard it thinks.
fn one_model(a: &str, b: &str) -> bool {
    let (a, b) = (bare_model(a), bare_model(b));
    let within = |whole: &str, part: &str| {
        whole
            .strip_prefix(part)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
    };
    within(&a, &b) || within(&b, &a)
}

/// Who pays for what an agent asks. Formation cannot know, so the owner says.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Pays {
    /// A plan with a fixed price.
    Plan,
    /// Each request costs money that Formation neither sees nor limits.
    Metered,
    /// A free service or the owner's own computer.
    Free,
}

#[allow(dead_code)] // Used by the hosts that show an agent.
impl Pays {
    pub const ALL: [Self; 3] = [Self::Plan, Self::Metered, Self::Free];

    pub fn code(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::Metered => "metered",
            Self::Free => "free",
        }
    }

    /// What a request to it costs, as its owner said.
    pub fn says(self) -> &'static str {
        match self {
            Self::Plan => "Its requests count toward a plan you pay for.",
            Self::Metered => {
                "Each request costs you money. Formation cannot see or limit that, so set a limit in its own account."
            }
            Self::Free => "You said that its requests cost nothing.",
        }
    }
}

/// The most requests one agent can be allowed in a day.
pub const MAX_AGENT_DAILY: u32 = 500;

/// A coding agent the owner added. Formation starts it in a sandbox with a
/// private home folder and talks to it over its standard input and output.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Agent {
    pub name: String,
    /// Full path of the program.
    pub program: String,
    /// What makes it speak the Agent Client Protocol, such as `acp`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// What starts its own sign-in in a terminal. Without it, Formation asks
    /// the agent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sign_in: Vec<String>,
    /// Folders of this computer it can also read, such as where it is
    /// installed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<String>,
    /// The model it uses when none is named. Empty when the owner does not
    /// know, and then it can never review.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    pub pays: Pays,
    /// The most requests in 24 hours.
    pub daily: u32,
}

pub fn validate_agent(agent: &Agent) -> Result<(), &'static str> {
    let word = |w: &String| !w.is_empty() && w.len() <= 256 && !w.chars().any(hidden);
    let path = |p: &String| {
        p.len() <= 1024
            && p.starts_with('/')
            && !p.chars().any(hidden)
            && p.split('/').all(|part| part != ".." && part != ".")
    };
    if !valid_agent_name(&agent.name) {
        return Err("Name an agent in up to 24 lowercase letters, digits or dashes.");
    }
    if !path(&agent.program) || agent.program.ends_with('/') {
        return Err("Give the full path of the agent's program.");
    }
    if agent.args.len() > 16 || agent.sign_in.len() > 16 {
        return Err("An agent takes at most 16 arguments.");
    }
    if !agent.args.iter().chain(&agent.sign_in).all(word) {
        return Err("Use plain arguments of up to 256 characters.");
    }
    if agent.folders.len() > 8 || !agent.folders.iter().all(path) {
        return Err("Name up to 8 folders by their full path.");
    }
    if !valid_agent_model(&agent.model) {
        return Err("That is not the name of a model.");
    }
    if !(1..=MAX_AGENT_DAILY).contains(&agent.daily) {
        return Err("Allow an agent 1 to 500 requests a day.");
    }
    Ok(())
}

/// One agent as the owner sees it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Added {
    pub agent: Agent,
    pub revision: i64,
    /// Requests in the last 24 hours.
    pub used: u32,
    /// Its program is where the owner said.
    pub here: bool,
}

/// An agent Formation knows how to start.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Known {
    pub name: String,
    pub title: String,
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sign_in: Vec<String>,
    /// Where its program is on this computer. Empty when it was not found.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub program: String,
}

/// What an agent said about itself. All of it is the agent's own text.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Looked {
    pub name: String,
    pub title: String,
    pub version: String,
    /// It opened a session, so nothing it knows of is missing.
    pub ready: bool,
    /// The model it would use now.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<String>,
    /// Why it is not ready, or what the owner should know, in Formation's
    /// words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// A model's own name, without the maker a router puts before it and with one
/// way to write a version, so `anthropic/claude-opus-5.6` is
/// `claude-opus-5-6`.
pub fn plain_model(model: &str) -> String {
    let own = model.rsplit_once('/').map_or(model, |(_, own)| own);
    own.to_ascii_lowercase().replace('.', "-")
}

/// One client and model to ask. An empty model means the client's default.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Advisor {
    pub client: Client,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
}

impl Advisor {
    /// The name recorded beside every reply this advisor gives.
    pub fn label(&self) -> String {
        if self.model.is_empty() {
            self.client.name().into()
        } else {
            format!("{} {}", self.client.name(), self.model)
        }
    }

    /// The agent's name and the model it should use, for an agent.
    pub fn agent(&self) -> Option<(&str, &str)> {
        (self.client == Client::Agent)
            .then(|| self.model.split_once(':').unwrap_or((&self.model, "")))
    }

    /// The model it was asked for, without the name of an agent.
    fn asked_model(&self) -> &str {
        self.agent().map_or(&self.model, |(_, model)| model)
    }

    /// Where a request to it goes, as a sentence names it.
    pub fn place(&self) -> String {
        match self.client {
            Client::Auto => "your signed-in subscriptions".into(),
            _ => self.label(),
        }
    }

    /// The advisor a recorded name stands for, if it is one.
    pub fn parse(label: &str) -> Option<Self> {
        Client::ROUTES
            .into_iter()
            .chain([Client::Agent])
            .find_map(|client| {
                let rest = label.strip_prefix(client.name())?;
                (rest.is_empty() || rest.starts_with(' ')).then(|| Self {
                    client,
                    model: rest.trim().into(),
                })
            })
    }

    /// Whose model answers, whichever way it is reached. Empty when nothing
    /// says.
    pub fn maker(&self) -> &'static str {
        if self.client == Client::Agent {
            return model_maker(self.asked_model()).unwrap_or_default();
        }
        // The owner's own models may have any name.
        if self.client != Client::Ollama {
            let model = plain_model(&self.model);
            for (start, maker) in [
                ("claude-", "anthropic"),
                ("gpt-", "openai"),
                ("gemini-", "google"),
                ("grok-", "xai"),
            ] {
                if model.starts_with(start) {
                    return maker;
                }
            }
        }
        self.client.serves()
    }

    /// Whether an opinion from this advisor on that author's change comes from
    /// someone else. A client's default could be any of its models, so it is
    /// never independent of a named one from the same maker. One model is one
    /// opinion, whichever plan or account reached it.
    pub fn independent(&self, author: &str) -> bool {
        // An automatic reviewer is picked among those who are.
        if self.client == Client::Auto {
            return true;
        }
        let parsed = Self::parse(author);
        if let Some(known) = &parsed
            && (known.client == Client::Agent || self.client == Client::Agent)
        {
            return self.apart(known);
        }
        if let Some(known) = parsed
            && known.maker() == self.maker()
            && (known.model.is_empty()
                || self.model.is_empty()
                || plain_model(&known.model) == plain_model(&self.model))
        {
            return false;
        }
        let label = self.label();
        let within = |whole: &str, part: &str| {
            whole
                .strip_prefix(part)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        };
        !within(&label, author) && !within(author, &label)
    }

    /// The same where an agent is one of the two. An agent can reach anybody's
    /// model, so only a name tells, and one that is not known tells nothing.
    fn apart(&self, other: &Self) -> bool {
        let (a, b) = (self.asked_model(), other.asked_model());
        match (a.is_empty(), b.is_empty()) {
            (false, false) => !one_model(a, b),
            (true, true) => false,
            // A named model beside a client's own default. That default is
            // some model of its maker. An agent or Ollama could have any.
            (named, _) => {
                let (model, client) = if named {
                    (b, self.client)
                } else {
                    (a, other.client)
                };
                // So could a plan or a router that serves several makers.
                !matches!(client, Client::Agent | Client::Ollama)
                    && !client.serves().is_empty()
                    && model_maker(model).is_some_and(|m| m != client.serves())
            }
        }
    }

    pub fn valid(&self) -> bool {
        if let Some((name, model)) = self.agent() {
            return valid_agent_name(name)
                && valid_agent_model(model)
                && (!self.model.contains(':') || !model.is_empty());
        }
        // Ollama names a model like a path, with a tag after a colon.
        // A router puts the maker before it.
        let (most, marks) = match self.client {
            Client::Ollama => (48, "._-:/"),
            _ if self.client.metered().is_some_and(Provider::routes) => (96, "._-/"),
            _ => (48, "._-"),
        };
        self.model.len() <= most
            && self
                .model
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || marks.contains(c))
    }
}

/// The thirteen stages of a development run, in order.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Understand,
    Inspect,
    Evidence,
    Criteria,
    Propose,
    Apply,
    Test,
    Evaluate,
    Defects,
    Correct,
    Compare,
    Preserve,
    Prepare,
}

impl Stage {
    pub const ALL: [Self; 13] = [
        Self::Understand,
        Self::Inspect,
        Self::Evidence,
        Self::Criteria,
        Self::Propose,
        Self::Apply,
        Self::Test,
        Self::Evaluate,
        Self::Defects,
        Self::Correct,
        Self::Compare,
        Self::Preserve,
        Self::Prepare,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Self::Understand => "understand",
            Self::Inspect => "inspect",
            Self::Evidence => "evidence",
            Self::Criteria => "criteria",
            Self::Propose => "propose",
            Self::Apply => "apply",
            Self::Test => "test",
            Self::Evaluate => "evaluate",
            Self::Defects => "defects",
            Self::Correct => "correct",
            Self::Compare => "compare",
            Self::Preserve => "preserve",
            Self::Prepare => "prepare",
        }
    }
    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.code() == code)
    }
    /// This stage's place in the run, counted from one.
    pub fn number(self) -> usize {
        self as usize + 1
    }
    /// How far along a run is, for speech and cards.
    pub fn progress(self) -> String {
        format!("stage {} of {}", self.number(), Self::ALL.len())
    }
    /// A short phrase for speech and cards.
    pub fn doing(self) -> &'static str {
        match self {
            Self::Understand => "understanding the goal",
            Self::Inspect => "inspecting the repository",
            Self::Evidence => "selecting evidence",
            Self::Criteria => "defining acceptance criteria",
            Self::Propose => "waiting for a proposed change",
            Self::Apply => "applying the change to the private copy",
            Self::Test => "building and testing",
            Self::Evaluate => "getting an independent evaluation",
            Self::Defects => "listing regressions and defects",
            Self::Correct => "asking for a correction",
            Self::Compare => "comparing with the original",
            Self::Preserve => "preserving the patch and evidence",
            Self::Prepare => "preparing the result for integration",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    /// Formation is doing deterministic work, or was when its worker was lost.
    Working,
    /// A request is waiting for a reply.
    Waiting,
    Stopped,
    /// Every frozen check passed and the patch is preserved.
    Verified,
    /// The attempts ran out. The copy is back at its frozen starting point.
    Unverified,
}

impl RunState {
    pub const ALL: [Self; 5] = [
        Self::Working,
        Self::Waiting,
        Self::Stopped,
        Self::Verified,
        Self::Unverified,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Waiting => "waiting",
            Self::Stopped => "stopped",
            Self::Verified => "verified",
            Self::Unverified => "unverified",
        }
    }
    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.code() == code)
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReviewRule {
    Off,
    /// An independent opinion is recorded beside the results. It changes
    /// nothing else.
    Advisory,
    /// A rejection is a defect, and a run is verified only when someone other
    /// than the proposer accepts it. An opinion can block a result. It can
    /// never turn a failed check into a pass.
    #[default]
    Required,
}

/// The owner's bounds on one run. Nothing a reply says can widen them.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Policy {
    /// Proposed changes a run may try, including corrections.
    pub attempts: u32,
    pub max_files: u32,
    pub max_bytes: u32,
    /// Folders or files a change or its tests may touch. Empty means the whole
    /// repository.
    pub allow: Vec<String>,
    /// Folders or files no change and no test may touch.
    pub deny: Vec<String>,
    pub review: ReviewRule,
    /// Requests this run may send to a model, in total. Zero keeps every
    /// model out of the run.
    pub consults: u32,
    /// Run every granted check on the untouched code before asking anyone,
    /// so a grant that cannot work costs no request.
    pub rehearse: bool,
    /// Split the goal into at most this many parts, each its own run. 0 keeps
    /// it as one run. `consults` then covers every part together.
    #[serde(skip_serializing_if = "none")]
    pub parts: u32,
    /// Start the proposed parts without asking the owner about them first.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub preapproved: bool,
    /// Granted checks that must pass after every change, whatever the
    /// criteria name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub must: Vec<String>,
    /// Let Formation find the work itself, one improvement after another.
    /// The goal then only says what to look for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shift: Option<Shift>,
    /// What an automatic choice of model may use in this run.
    #[serde(skip_serializing_if = "Choosing::is_default")]
    pub choosing: Choosing,
    /// Give the goal to each of these models at once. Each makes its change in
    /// a copy of its own, against the same frozen criteria and checks, and the
    /// best one that passes is kept. `consults` covers all of them together.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub race: Vec<Advisor>,
    /// Pictures and text files that go with the goal, in every request. The
    /// worker keeps what is in them, outside the repository.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attached: Vec<Attached>,
}

impl Policy {
    /// The same limits for one more change, which is made in one piece.
    pub fn single(&self) -> Self {
        let mut policy = self.clone();
        if policy.parts > 0 || policy.shift.is_some() {
            // Its ceiling was meant for all the parts together.
            policy.consults = policy.consults.min(Self::default().consults);
            (policy.parts, policy.shift, policy.preapproved) = (0, None, false);
        }
        if !policy.race.is_empty() {
            policy.consults = policy.consults.min(Self::default().consults);
            policy.race.clear();
        }
        policy
    }

    pub fn pictures(&self) -> usize {
        self.attached.iter().filter(|f| f.picture()).count()
    }

    /// Refuse anyone who certainly cannot be given the attached pictures, so
    /// that none is ever left out silently. A local model and an agent are
    /// asked about it before each request.
    pub fn seen_by<'a>(
        &'a self,
        asked: impl IntoIterator<Item = &'a Advisor>,
    ) -> Result<(), String> {
        if self.pictures() == 0 {
            return Ok(());
        }
        const ELSE: &str = "Choose someone else, or leave the pictures out.";
        let fixed = self.choosing.fixed.iter().map(|f| &f.advisor);
        for who in asked.into_iter().chain(&self.race).chain(fixed) {
            if who.client == Client::Auto {
                let among = &self.choosing.among;
                if !among.is_empty() && among.iter().all(|c| c.sees() == Some(false)) {
                    return Err(format!(
                        "No route the automatic choice may take can be given pictures. {ELSE}"
                    ));
                }
            } else if who.client.sees() == Some(false) {
                return Err(format!(
                    "{} cannot be given pictures by Formation. {ELSE}",
                    who.label()
                ));
            }
        }
        Ok(())
    }

    /// The fewest model requests a race between this many needs: the files and
    /// the criteria once, then a change and its review for each.
    pub fn race_needs(&self, racers: usize) -> u32 {
        2 + racers as u32 * self.round()
    }

    /// Enough for every racer to use all its attempts, within the most a run
    /// may have. What a window or a command proposes, so a worker never asks.
    #[allow(dead_code)] // The worker does not need it.
    pub fn race_wants(&self, racers: usize) -> u32 {
        (2 + racers as u32 * self.round() * self.attempts).min(MAX_CONSULTS)
    }

    /// Requests one attempt takes.
    fn round(&self) -> u32 {
        1 + u32::from(self.review != ReviewRule::Off)
    }

    /// The attached files by name and kind, as their owner reads them before
    /// they leave. Empty when there are none.
    #[allow(dead_code, reason = "not every host shows it")]
    pub fn files(&self) -> String {
        let all = self.attached.iter();
        all.map(|f| format!("{} ({})", f.name, f.told()))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Who races, for the owner to read. Empty for any other run.
    pub fn racing(&self) -> String {
        together(
            &self
                .race
                .iter()
                .map(|a| match a.client.metered() {
                    Some(_) => format!("{} (costs money)", a.label()),
                    None => a.label(),
                })
                .collect::<Vec<_>>(),
        )
    }

    /// Everyone this advisor could turn out to be, once each, to warn about
    /// what is sent or billed. `Auto` stands for signed-in subscriptions.
    pub fn reach(&self, advisor: &Advisor) -> Vec<Advisor> {
        let mut all = self.alone(advisor);
        // A race asks every one of them, and they may review each other.
        for racer in &self.race {
            if !all.contains(racer) {
                all.push(racer.clone());
            }
        }
        all
    }

    /// The same without the models that race.
    fn alone(&self, advisor: &Advisor) -> Vec<Advisor> {
        if advisor.client != Client::Auto {
            return vec![advisor.clone()];
        }
        let whole = |client: &Client| Advisor {
            client: *client,
            model: String::new(),
        };
        let mut all: Vec<Advisor> = self.choosing.among.iter().map(whole).collect();
        if all.is_empty() {
            all.push(advisor.clone());
        }
        for f in &self.choosing.fixed {
            if !all.contains(&f.advisor) {
                all.push(f.advisor.clone());
            }
        }
        all
    }

    /// Who may be asked, for the owner to read before they agree. An
    /// automatic choice names every route it may take.
    pub fn asks(&self, advisor: &Advisor) -> String {
        if advisor.client != Client::Auto {
            return advisor.label();
        }
        let names: Vec<String> = self
            .alone(advisor)
            .iter()
            .map(|a| match a.client.metered() {
                Some(_) => format!("{} (costs money)", a.place()),
                None => a.place(),
            })
            .collect();
        format!("Automatic from {}", names.join(", "))
    }
}

/// The owner's bounds on an automatic choice. The default never costs money
/// for a request.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Choosing {
    /// The only routes it may take. Empty means every subscription client that
    /// is signed in. An API account or Ollama is used only when it is named here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub among: Vec<Client>,
    /// Requests the owner gave to one exact advisor. Nothing stands in for it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fixed: Vec<Fixed>,
    /// Models the owner thinks best at a request. One is taken whenever an
    /// allowed route offers it, and the usual choice is made when none does.
    /// An included model still comes before one that costs money.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub prefer: Vec<Preferred>,
}

impl Choosing {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Fixed {
    /// One of `REQUESTS`.
    pub request: String,
    pub advisor: Advisor,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Preferred {
    /// One of `REQUESTS`.
    pub request: String,
    /// A model's name or how it begins, such as `grok-5`. It may be one that
    /// no route offers yet.
    pub model: String,
}

impl Preferred {
    /// A later part of the name must start at a mark, so `grok-5` is not
    /// `grok-50`.
    pub fn matches(&self, model: &str) -> bool {
        plain_model(model)
            .strip_prefix(&plain_model(&self.model))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['-', ':']))
    }
}

/// The requests a model can answer, by the name a run records them under.
pub const REQUESTS: [&str; 6] = [
    "evidence", "criteria", "change", "review", "split", "survey",
];

/// One route and what is known of it. Reading this contacts nobody.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Offer {
    pub client: Client,
    /// It could be asked now.
    pub ready: bool,
    /// Why not, or why its list may be out of date, in plain words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The models it listed itself, as it names them.
    pub models: Vec<String>,
    /// When it listed them, in seconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<i64>,
    /// Percent of the plan's allowance in use, if it said so in the last hours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used: Option<u8>,
    /// Requests left today under the owner's own limit, if there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<u32>,
}

/// Whom an automatic choice would ask for one kind of request now, and why.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Choice {
    pub request: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advisor: Option<Advisor>,
    pub why: String,
}

/// How long a shift may go on. It ends at the first limit it reaches.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Shift {
    /// Improvements it may try, whether or not they stand.
    pub most: u32,
    /// Minutes after which it starts nothing new. 0 sets no time.
    #[serde(default, skip_serializing_if = "none")]
    pub minutes: u32,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            attempts: 3,
            max_files: 16,
            max_bytes: 256 * 1024,
            allow: vec![],
            deny: vec![],
            review: ReviewRule::Required,
            consults: 12,
            rehearse: true,
            parts: 0,
            preapproved: false,
            must: vec![],
            shift: None,
            choosing: Choosing::default(),
            race: vec![],
            attached: vec![],
        }
    }
}

/// The most files one goal takes, and how many of them may be pictures.
pub const MAX_ATTACHED: usize = 8;
pub const MAX_PICTURES: usize = 4;
/// Text in one file, and in all of them together.
pub const MAX_ATTACHED_TEXT: u64 = 64 * 1024;
pub const MAX_ATTACHED_TEXTS: u64 = 128 * 1024;
/// A picture as it is kept and sent.
pub const MAX_PICTURE: u64 = 5 * 1024 * 1024;

/// A picture or a text file its owner gave with a goal, as the worker cleaned
/// and kept it. These are exactly the bytes that are sent.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Attached {
    /// The file's own name, without its folder.
    pub name: String,
    /// `image/png`, `image/jpeg` or `text/plain`.
    pub media: String,
    pub bytes: u64,
    pub sha256: String,
    /// Of a picture, in pixels.
    #[serde(default, skip_serializing_if = "none")]
    pub width: u32,
    #[serde(default, skip_serializing_if = "none")]
    pub height: u32,
}

impl Attached {
    pub fn picture(&self) -> bool {
        self.media != "text/plain"
    }

    /// What it is, for the owner to read: "a picture, 1280 by 800, 240 KB".
    pub fn told(&self) -> String {
        let size = format!("{} KB", self.bytes.div_ceil(1024));
        if self.picture() {
            format!("a picture, {} by {}, {size}", self.width, self.height)
        } else {
            format!("text, {size}")
        }
    }

    fn valid(&self) -> bool {
        let sized = match self.media.as_str() {
            "image/png" | "image/jpeg" => {
                self.bytes <= MAX_PICTURE
                    && (1..=8192).contains(&self.width)
                    && (1..=8192).contains(&self.height)
            }
            "text/plain" => self.bytes <= MAX_ATTACHED_TEXT && self.width == 0 && self.height == 0,
            _ => false,
        };
        sized && self.bytes > 0 && hex(&self.sha256, &[64]) && valid_file_name(&self.name)
    }
}

/// One plain name without a folder.
pub fn valid_file_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= 120 && !name.contains('/') && !name.chars().any(hidden)
}

/// A file its owner hands over: a path on this computer, or its content with
/// a name when it has no path, such as a pasted picture.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Handed {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub path: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The content in base64.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub data: String,
}

/// Whether these files can go with one goal.
pub fn validate_attached(files: &[Attached]) -> Result<(), &'static str> {
    if files.len() > MAX_ATTACHED || files.iter().filter(|f| f.picture()).count() > MAX_PICTURES {
        return Err("A goal takes up to 8 files, and up to 4 of them may be pictures.");
    }
    if !files.iter().all(Attached::valid) {
        return Err("An attached file is not one Formation prepared. Add it again.");
    }
    if (files.iter().enumerate()).any(|(i, f)| files[..i].iter().any(|g| g.sha256 == f.sha256)) {
        return Err("The same file is attached twice.");
    }
    let text = files.iter().filter(|f| !f.picture()).map(|f| f.bytes);
    if text.sum::<u64>() > MAX_ATTACHED_TEXTS {
        return Err("The attached text files hold more than 128 KB together. Attach less.");
    }
    Ok(())
}

/// Names in one phrase: "A", "A and B" or "A, B and C".
pub fn together(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Before {
    Passes,
    Fails,
    Any,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Expect {
    /// A check the owner's runner grants.
    pub check: String,
    /// What this check does before the change. A criterion that claims to
    /// measure the goal must fail first.
    pub before: Before,
}

/// What success means, fixed before any implementation is proposed. Every
/// named check must pass afterwards. The tests and protected paths cannot be
/// touched by a later change.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Criteria {
    pub schema: String,
    pub statement: String,
    pub expect: Vec<Expect>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<Edit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub protect: Vec<String>,
    /// What a check that takes pictures must also show.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<Views>,
}

/// Pages a check opens beside its own, and what their pictures must do.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Views {
    /// A granted check that takes pictures.
    pub check: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<Page>,
    /// Pages that must look the same after the change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub still: Vec<String>,
    /// Pages that must look different after it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub differ: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Accept,
    Reject,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Excerpt {
    pub path: String,
    pub text: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Granted {
    pub name: String,
    pub argv: Vec<String>,
    /// The project's folder it runs in. Empty is the top.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    /// What it did on the untouched code, when the run tried it first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<Outcome>,
    /// The end of its output there, when it did not pass. Untrusted text.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output: String,
    /// The owner requires it to pass after every change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub must: bool,
    /// The pages it opens, when it takes pictures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Box<Look>>,
}

/// Why the last attempt did not stand. Output is untrusted text.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Feedback {
    /// `check`, `refused`, `review` or `beside` for the last attempt. `tried`
    /// is its patch, and `earlier` why a review rejected one before it.
    pub kind: String,
    pub name: String,
    pub detail: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output: String,
}

/// One check before and after the change.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Row {
    pub check: String,
    pub expected_before: Before,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Outcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Outcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_millis: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_millis: Option<u64>,
    /// Ledger rows of the two results, for the full record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_result: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_result: Option<i64>,
}

/// A granted check the criteria leave out, before and after the change. It
/// informs the owner and a reviewer and never decides whether a run stands.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Aside {
    pub check: String,
    pub before: Outcome,
    pub after: Outcome,
    /// Lines it printed only after the change, ignoring numbers in them.
    /// Untrusted text.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<String>,
    /// How many more such lines there were.
    #[serde(default, skip_serializing_if = "none")]
    pub more: u32,
    /// Only the end of an output was kept, so the comparison covers that.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub partial: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_result: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_result: Option<i64>,
}

impl Aside {
    /// The change may have made this check worse.
    pub fn worse(&self) -> bool {
        self.after != Outcome::Passed
            && (self.before == Outcome::Passed
                || self.after != Outcome::Failed
                || !self.added.is_empty())
    }
}

/// What a run needs from a person or a model before it can continue. A
/// reply is a proposal. Formation checks it and decides.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum Ask {
    Evidence {
        goal: String,
        files: Vec<String>,
        truncated: bool,
    },
    Criteria {
        goal: String,
        evidence: Vec<Excerpt>,
        checks: Vec<Granted>,
        /// Why an earlier set was refused or did not hold on the original.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        feedback: Vec<Feedback>,
        #[serde(default, skip_serializing_if = "Bounds::open")]
        bounds: Bounds,
    },
    Change {
        goal: String,
        evidence: Vec<Excerpt>,
        criteria: Box<Criteria>,
        attempt: u32,
        attempts: u32,
        feedback: Vec<Feedback>,
        #[serde(default, skip_serializing_if = "Bounds::open")]
        bounds: Bounds,
    },
    Review {
        goal: String,
        criteria: Box<Criteria>,
        patch: String,
        results: Vec<Row>,
        /// Checks outside the criteria that the change may have made worse.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        beside: Vec<Aside>,
        /// How each page looked before and after the change.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sights: Vec<Sight>,
        /// Test files that search the project's code instead of running it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        searching: Vec<String>,
        /// Who proposed the change. The reviewer must be someone else.
        author: String,
    },
    /// How to split a larger goal into parts that can each be checked.
    Split {
        goal: String,
        evidence: Vec<Excerpt>,
        checks: Vec<Granted>,
        /// The most parts the owner allows.
        most: u32,
        #[serde(default, skip_serializing_if = "Bounds::open")]
        bounds: Bounds,
    },
    /// What is worth improving, for a shift.
    Survey {
        goal: String,
        evidence: Vec<Excerpt>,
        checks: Vec<Granted>,
        /// Notes, open tasks and skipped tests found in the files, as
        /// `path:line: text`. Untrusted text.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        signs: Vec<String>,
        most: u32,
        #[serde(default, skip_serializing_if = "Bounds::open")]
        bounds: Bounds,
    },
    /// The proposed parts wait for the owner. Only `Approve` answers this.
    Approve { goal: String, parts: Vec<String> },
    /// The open request belongs to this part's own run.
    Part { run: String, number: u32, of: u32 },
    /// Several models work on the goal, each in its own run. Their requests
    /// are open there.
    Race { of: u32 },
    /// The owner asks about a result. No run ever waits for this, and its
    /// answer changes none.
    Question {
        goal: String,
        question: String,
        /// Earlier questions about this run and their answers, oldest first.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        earlier: Vec<Asked>,
        facts: Box<Recorded>,
        /// The patch, one entry for each file it changes.
        evidence: Vec<Excerpt>,
    },
}

/// An earlier question about a run.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Asked {
    pub question: String,
    pub answer: String,
}

/// What Formation recorded about a run, for a question about it. Everything
/// but the measurements is the word of a model or the output of a program.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Recorded {
    /// How far the run got, in Formation's own words.
    pub state: String,
    /// The criteria that were fixed before the change was written.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub criteria: String,
    /// Test files those criteria wrote.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<String>,
    pub results: Vec<Row>,
    /// How the project's pages looked before and after, in words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<String>,
    /// Checks outside the criteria. They decided nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beside: Vec<Aside>,
    /// Every check the owner granted, and the command it runs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<Granted>,
    /// Those this run has no result of.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub never_ran: Vec<String>,
    /// The end of what a check printed when it did not pass.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub output: Vec<Printed>,
    /// Earlier tests in which the change removes or rewrites lines.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub altered: Vec<String>,
    /// Tests that search the code instead of running it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub searching: Vec<String>,
    /// Whether someone else had to review the change, and what they said.
    pub review: ReviewRule,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opinions: Vec<Opinion>,
    /// Every change that was tried, without its checks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attempts: Vec<Attempt>,
    /// Every file the change touches.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<Touched>,
    /// True when `evidence` is a change that did not stand.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unfinished: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Portion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub racers: Vec<Racer>,
    /// The run step by step, in Formation's own words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub journal: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Printed {
    pub check: String,
    pub outcome: Outcome,
    /// Untrusted text.
    pub end: String,
}

/// Where the owner lets a reply write, so nobody has to guess it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bounds {
    /// Empty means anywhere that is not closed.
    pub allow: Vec<String>,
    pub deny: Vec<String>,
}

impl Bounds {
    fn open(&self) -> bool {
        self.allow.is_empty() && self.deny.is_empty()
    }
}

impl Ask {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Evidence { .. } => "evidence",
            Self::Criteria { .. } => "criteria",
            Self::Change { .. } => "change",
            Self::Review { .. } => "review",
            Self::Split { .. } => "split",
            Self::Survey { .. } => "survey",
            Self::Approve { .. } => "approve",
            Self::Part { .. } => "part",
            Self::Race { .. } => "race",
            Self::Question { .. } => "question",
        }
    }
    /// What the change is for. A part's own run has its goal.
    pub fn goal(&self) -> &str {
        match self {
            Self::Evidence { goal, .. }
            | Self::Criteria { goal, .. }
            | Self::Change { goal, .. }
            | Self::Review { goal, .. }
            | Self::Split { goal, .. }
            | Self::Survey { goal, .. }
            | Self::Question { goal, .. }
            | Self::Approve { goal, .. } => goal,
            Self::Part { .. } | Self::Race { .. } => "",
        }
    }
    /// The project files it shows, where it shows any.
    pub fn evidence(&mut self) -> Option<&mut Vec<Excerpt>> {
        match self {
            Self::Criteria { evidence, .. }
            | Self::Change { evidence, .. }
            | Self::Split { evidence, .. }
            | Self::Survey { evidence, .. }
            | Self::Question { evidence, .. } => Some(evidence),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "answer", rename_all = "snake_case", deny_unknown_fields)]
pub enum Answer {
    Evidence {
        paths: Vec<String>,
    },
    Criteria {
        criteria: Box<Criteria>,
    },
    /// The run supplies the format and the parent checkpoint itself.
    Change {
        summary: String,
        edits: Vec<Edit>,
    },
    Review {
        verdict: Verdict,
        #[serde(default)]
        findings: Vec<String>,
    },
    /// One goal for each part, in the order they are to be done.
    Split {
        parts: Vec<String>,
    },
    /// Improvements in the order they are worth doing. Empty when nothing is.
    Survey {
        ideas: Vec<Idea>,
    },
    /// What the evidence says about a question. An opinion.
    Told {
        /// One plain sentence that can be read aloud.
        short: String,
        /// More, one plain sentence each.
        #[serde(default)]
        more: Vec<String>,
        /// The changed files it rests on.
        #[serde(default)]
        files: Vec<String>,
        /// False when the evidence does not say.
        #[serde(default = "yes")]
        known: bool,
    },
    Decline {
        reason: String,
    },
}

fn yes() -> bool {
    true
}

/// One improvement a survey found.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Idea {
    pub goal: String,
    /// What is wrong or missing now, in one plain sentence.
    pub why: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    /// The request this answers. A reply to an older request is refused.
    pub step: i64,
    /// Who answered: a person, a role or a model. Recorded, never trusted.
    pub by: String,
    pub answer: Answer,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Scripted {
    pub by: String,
    pub answer: Answer,
}

/// Recorded replies for tests and demonstrations. A run driven by a script
/// is always labelled simulated.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Script {
    pub schema: String,
    pub replies: Vec<Scripted>,
    /// Replies for each part of a split goal, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Vec<Scripted>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Step {
    pub seq: i64,
    pub stage: Stage,
    /// One plain sentence. No source text.
    pub summary: String,
    pub at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunView {
    pub id: String,
    pub project: i64,
    pub space: String,
    pub goal: String,
    pub state: RunState,
    pub stage: Stage,
    pub attempt: u32,
    pub policy: Policy,
    /// True when replies come from a recorded script, never a live model.
    pub simulated: bool,
    /// False while `working` means the worker was lost. Resume continues.
    pub active: bool,
    pub halting: bool,
    /// Requests sent to a model so far. The policy caps them.
    #[serde(default)]
    pub consults: u32,
    /// Who is being asked right now.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub asking: String,
    /// Who was being asked when the worker was lost. Whether that request
    /// was sent, answered or counted by the provider is not known.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unconfirmed: String,
    /// The request waiting for a reply, with the step number to answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<Box<Ask>>,
    pub step: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub criteria: Option<Box<Criteria>>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub criteria_digest: String,
    pub table: Vec<Row>,
    /// Granted checks outside the criteria, once the others pass.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beside: Vec<Aside>,
    /// How each page looked before and after the change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sights: Vec<Sight>,
    /// Test files from before this run in which the kept change removes or
    /// rewrites lines. Passing checks say nothing about what those tests
    /// expected before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub altered: Vec<String>,
    /// Test files this run added or changed that search the project's code as
    /// text. They pass whatever that code does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub searching: Vec<String>,
    /// The branch name Formation suggests for a verified change.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub branch: String,
    /// Where the owner put the verified change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered: Option<Delivered>,
    /// The repositories this change touches, when the project has several.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lands: Vec<String>,
    /// Its branch is in some of them and not in others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unfinished: Option<Unfinished>,
    /// The pull request Formation opened or moved on for this change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<Pull>,
    /// What on GitHub the goal came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    pub journal: Vec<Step>,
    pub created: i64,
    pub updated: i64,
    /// The parts of a split goal, in order. Empty for an ordinary run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Portion>,
    /// The part that is being worked on now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<Box<RunView>>,
    /// The models that race for this goal, in the owner's order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub racers: Vec<Racer>,
    /// The run this one is a part of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole: Option<String>,
    /// Another computer has this run now. Nothing here can change it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away: Option<Away>,
    /// The finished result this run was asked to change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revises: Option<Revises>,
    /// The owner's rules files that every request of this run carries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Applied>,
    /// When it goes on by itself, because a subscription has room again. Set
    /// only while it waits for that in the queue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumes: Option<i64>,
}

/// How a refusal to bring a result up to date ends when both sides changed
/// the same place. A host then offers to have it done again.
pub const CLASHES: &str = "Have it done again on the newer code, or merge it yourself.";

/// The refusal when a result already is on the project's current commit.
pub const STANDS: &str = "The project is still at the commit this result started from.";

/// The refusal when the project's current commit has all of a result.
pub const HOLDS: &str = "The project already holds this change.";

/// What became of one finished result that was to follow its project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Followed {
    /// The finished run. It stays as it is.
    pub run: String,
    pub goal: String,
    pub became: Became,
    /// The run on the newer commit, once there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<String>,
    /// Why it was left for the owner.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Became {
    /// Its change is verified on the newer commit.
    Moved,
    /// The project already has it.
    Held,
    /// It needs its owner.
    Left,
}

/// What a run does with the finished result it came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum From {
    /// It changes that result further.
    #[default]
    Change,
    /// It makes the same change on a newer commit.
    Move,
    /// It does the same goal again on a newer commit.
    Redo,
}

impl From {
    pub fn is_change(&self) -> bool {
        *self == Self::Change
    }
}

/// The finished result a run came from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revises {
    /// The run it started from. It may have been removed since.
    pub run: String,
    /// What was asked for up to then, oldest first.
    pub goals: Vec<String>,
    /// What that run did, in its author's words.
    #[serde(default)]
    pub summary: String,
    #[serde(default, skip_serializing_if = "From::is_change")]
    pub how: From,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InquiryState {
    Asking,
    Answered,
    /// The evidence does not say.
    Unknown,
    /// The model would not answer.
    Declined,
    Failed,
    Stopped,
    /// The worker was lost. Whether it was asked is not known, and Formation
    /// does not ask again.
    Lost,
}

/// One question about a run and what came of it. The answer is the opinion of
/// the model named, and no state of a run follows from it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Inquiry {
    pub number: i64,
    pub question: String,
    /// Whom Formation asked.
    pub by: String,
    /// Why Formation picked them. Empty when the owner did.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub chosen: String,
    /// The same model wrote part of the change it speaks about.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wrote: bool,
    pub state: InquiryState,
    /// The answer in one sentence. Untrusted text.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub short: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<String>,
    /// Changed files it names. Only ones the evidence has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    /// How many files it named that the evidence does not have.
    #[serde(default, skip_serializing_if = "none")]
    pub astray: u32,
    /// Why there is no answer, in Formation's own words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// The run changed after this was asked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub older: bool,
    /// The request itself, once it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exchange: Option<Box<Exchange>>,
    pub at: i64,
}

impl Inquiry {
    /// What to say of it in Formation's own words: who, and how sure.
    pub fn stands(&self) -> String {
        let by = &self.by;
        match self.state {
            InquiryState::Asking => format!("{by} is answering."),
            InquiryState::Answered if self.wrote => {
                format!("The opinion of {by}, which wrote part of this change.")
            }
            InquiryState::Answered => format!("The opinion of {by}."),
            InquiryState::Unknown => format!("{by} says the evidence does not show this."),
            InquiryState::Declined => format!("{by} declined to answer."),
            InquiryState::Failed | InquiryState::Stopped | InquiryState::Lost => self.why.clone(),
        }
    }

    /// What an owner without a screen should know before they rely on it.
    pub fn caution(&self) -> String {
        let mut say = vec![];
        let unseen = self.exchange.as_ref().map_or(0, |e| e.unseen.len());
        if unseen > 0 {
            say.push(format!(
                "{unseen} changed {} did not fit, so it was not shown {}.",
                if unseen == 1 { "file" } else { "files" },
                if unseen == 1 { "that one" } else { "those" },
            ));
        }
        if self.astray > 0 {
            say.push(format!(
                "It named {} the evidence does not have.",
                if self.astray == 1 {
                    "a file".into()
                } else {
                    format!("{} files", self.astray)
                }
            ));
        }
        if self.older {
            say.push("The run has changed since.".into());
        }
        say.join(" ")
    }
}

/// One part of a larger goal.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Portion {
    pub goal: String,
    /// Its latest run, once it has one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub run: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<RunState>,
    /// What its verified change did.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    /// Why a shift chose it, in the words of whoever proposed it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// Why a shift left it out, in Formation's own words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub left: String,
    /// Verified and joined to the parts before it.
    pub done: bool,
    /// Earlier runs of this part that ended without a verified change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<String>,
}

/// One model in a race, and how far its change got. Its own run has the
/// patch, the results and the journal.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Racer {
    pub by: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub run: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<RunState>,
    /// What it is doing, or how it ended, to follow its name in a sentence.
    pub doing: String,
    pub attempt: u32,
    /// Model requests it used, with the reviews of its change.
    pub consults: u32,
    /// What its verified change did, in its own words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    /// Who accepted the change.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub accepted: String,
    /// Files in its verified patch, and lines that patch adds or removes.
    #[serde(default)]
    pub files: u32,
    #[serde(default)]
    pub lines: u32,
    /// Checks outside the criteria that may be worse after it.
    #[serde(default, skip_serializing_if = "none")]
    pub worse: u32,
    /// Earlier tests it removes or rewrites lines in.
    #[serde(default, skip_serializing_if = "none")]
    pub altered: u32,
    /// Its change is the run's result.
    pub kept: bool,
    /// Why it was kept, in Formation's own words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}

impl Racer {
    /// Its change passed everything, so it can be the result.
    pub fn stands(&self) -> bool {
        self.state == Some(RunState::Verified)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunBrief {
    pub id: String,
    pub goal: String,
    pub state: RunState,
    pub stage: Stage,
    pub simulated: bool,
    pub updated: i64,
}

/// A verified change on a branch of the linked repository.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Delivered {
    pub branch: String,
    pub commit: String,
    pub at: i64,
    /// Each repository that got the branch, when the project has several.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<Place>,
}

impl Delivered {
    /// Where the branch is, as it is said after "in" or "to".
    #[allow(dead_code)] // The worker does not need it.
    pub fn whereabouts(&self) -> String {
        whereabouts(self.places.iter().map(|p| p.at.as_str()))
    }
}

/// The one or several repositories that get a change, as said after "to".
#[allow(dead_code)] // The worker does not need it.
fn target(delivered: Option<&Delivered>, lands: &[String]) -> String {
    match delivered.filter(|d| !d.places.is_empty()) {
        Some(there) => there.whereabouts(),
        None => whereabouts(lands.iter().map(String::as_str)),
    }
}

impl RunView {
    #[allow(dead_code)] // The worker does not need it.
    pub fn target(&self) -> String {
        target(self.delivered.as_ref(), &self.lands)
    }

    /// The branch that can be taken back, whole or cut off.
    #[allow(dead_code)] // The worker does not need it.
    pub fn placed(&self) -> Option<&str> {
        (self.delivered.as_ref().map(|d| d.branch.as_str()))
            .or_else(|| self.unfinished.as_ref().map(|u| u.branch.as_str()))
    }
}

/// What is added to a question about a branch that goes to several places.
#[allow(dead_code)] // The worker does not need it.
pub fn all_or_none(lands: usize) -> &'static str {
    if lands > 1 {
        " Either every one of them gets it or none does."
    } else {
        ""
    }
}

/// Repositories by name, or the only one there is.
pub fn whereabouts<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.filter(|n| !n.is_empty()).collect();
    match &names[..] {
        [] => "your repository".into(),
        [one] => format!("the repository {one}"),
        [most @ .., last] => format!("the repositories {} and {last}", most.join(", ")),
    }
}

/// A branch in one of a project's repositories.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Place {
    /// The repository's folder in the private copy.
    pub at: String,
    pub commit: String,
}

/// A delivery that was cut off between two repositories. Delivering again
/// finishes it, and taking the branch back undoes it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Unfinished {
    pub branch: String,
    /// Repositories that have the branch.
    pub with: Vec<String>,
    /// Repositories that do not.
    pub without: Vec<String>,
}

impl Unfinished {
    pub fn said(&self) -> String {
        format!(
            "Adding branch {} was interrupted. It is in {}{}. Add it again to finish, or take it back.",
            self.branch,
            if self.with.is_empty() {
                "no repository".into()
            } else {
                whereabouts(self.with.iter().map(String::as_str))
            },
            if self.without.is_empty() {
                String::new()
            } else {
                format!(
                    " and not in {}",
                    whereabouts(self.without.iter().map(String::as_str))
                )
            }
        )
    }
}

/// A pull request that holds a verified change.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Pull {
    /// Its owner and name on github.com.
    pub repository: String,
    pub number: u64,
    pub url: String,
    pub base: String,
    pub branch: String,
    /// The last commit Formation put there.
    pub commit: String,
    pub at: i64,
}

/// Everything a pull request would send, for the owner to read first.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PullOffer {
    pub run: String,
    pub repository: String,
    /// Anyone can read it there.
    pub public: bool,
    pub base: String,
    pub branch: String,
    /// How many commits it adds.
    pub commits: usize,
    pub commit: String,
    pub draft: bool,
    pub title: String,
    pub body: String,
    /// The open pull request it moves on. Its title and text stay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updates: Option<u64>,
    /// Names exactly this offer.
    pub seal: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PullState {
    Draft,
    Open,
    Merged,
    Closed,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PullResult {
    Running,
    Passed,
    Failed,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PullCheck {
    pub name: String,
    pub result: PullResult,
}

/// What somebody said on a pull request. Their words, never an instruction.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PullRemark {
    pub by: String,
    /// When, as GitHub writes it.
    pub at: String,
    pub verdict: String,
    /// The file and line it is about, when it is about one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
    pub text: String,
    /// GitHub says they belong to the repository.
    pub inside: bool,
    /// Said after Formation last put a change there.
    pub fresh: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PullStatus {
    pub pull: Pull,
    pub state: PullState,
    /// It no longer fits its base.
    pub conflicts: bool,
    /// It holds another commit than the one Formation put there.
    pub moved: bool,
    pub checks: Vec<PullCheck>,
    /// The latest remarks, oldest first.
    pub remarks: Vec<PullRemark>,
    /// A request for changes that answers what is new: remarks of people who
    /// belong to the repository, and failed checks. The owner reads it before
    /// anything is asked. None when there is nothing to answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A linked project and how many of its runs still need attention.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Linked {
    pub project: i64,
    pub name: String,
    pub runs: usize,
    /// Runs that are working, waiting or stopped.
    pub open: usize,
    /// Checks the owner has granted. Without one a run can prove nothing.
    #[serde(default)]
    pub checks: usize,
}

/// One thing a run needs, or one way to reach a model.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Need {
    pub key: String,
    pub title: String,
    pub done: bool,
    /// One plain sentence.
    pub detail: String,
    /// A terminal command that settles it, when there is one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
}

/// A project with no repository yet.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Unlinked {
    pub project: i64,
    pub name: String,
}

/// Everything needed to review a finished run without trusting its summary.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bundle {
    pub schema: String,
    pub run: String,
    pub goal: String,
    pub state: RunState,
    pub simulated: bool,
    pub repository: String,
    /// Every repository and submodule in the private copy, when there is more
    /// than the one above.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<Member>,
    pub base: String,
    pub head: String,
    pub runner_digest: String,
    pub criteria: Option<Box<Criteria>>,
    pub criteria_digest: String,
    pub policy: Policy,
    /// Deterministic results. These alone decide whether a run is verified.
    pub table: Vec<Row>,
    /// Granted checks outside the criteria. They decide nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beside: Vec<Aside>,
    /// How each page looked before and after the change. The pictures are in
    /// the results by digest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sights: Vec<Sight>,
    /// Earlier test files in which the change removes or rewrites lines.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub altered: Vec<String>,
    /// Test files this run added or changed that search the project's code as
    /// text. They pass whatever that code does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub searching: Vec<String>,
    pub results: Vec<Record>,
    /// Opinions from reviewers. Recorded apart from the results.
    pub opinions: Vec<Opinion>,
    /// Who answered each request.
    pub authors: Vec<Author>,
    /// Every request Formation sent to a model, including unusable ones.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exchanges: Vec<Exchange>,
    /// Every proposed change, including those that did not stand.
    pub attempts: Vec<Attempt>,
    pub journal: Vec<Step>,
    pub files: Vec<Touched>,
    pub patch: String,
    pub patch_sha256: String,
    /// Whether the linked checkout has left the commit this run started
    /// from, read when the evidence is requested. Absent when unreadable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved: Option<bool>,
    /// The parts of a split goal. Each has evidence of its own by its run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Portion>,
    /// The models that raced for the goal. Each has evidence of its own by
    /// its run, also when its change was not kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub racers: Vec<Racer>,
    /// The finished result this run was asked to change. The patch holds
    /// both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revises: Option<Revises>,
    /// The owner's rules files that every request of this run carried.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Applied>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// Outside policy or the frozen criteria, or not applicable. Nothing ran.
    Refused,
    /// A frozen check did not pass.
    Failed,
    /// The checks passed and a required reviewer rejected it.
    Rejected,
    Verified,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Attempt {
    pub attempt: u32,
    pub by: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint: Option<String>,
    pub standing: Standing,
    pub reason: String,
    /// The checks after this change. Empty when nothing ran.
    pub table: Vec<Row>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Opinion {
    pub attempt: u32,
    pub by: String,
    pub verdict: Verdict,
    pub findings: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Author {
    pub step: i64,
    pub request: String,
    pub by: String,
    /// True when Formation asked this client itself. Otherwise the name is
    /// the word of whoever sent the reply.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
}

fn never(at: &i64) -> bool {
    *at == 0
}

/// One request to a model and what came of it, usable or not. Counts are the
/// provider's own report. An absent count was not reported.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Exchange {
    pub step: i64,
    pub request: String,
    /// The advisor asked, as recorded beside its reply.
    pub by: String,
    /// Why Formation picked this advisor itself. Empty when the owner did.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub chosen: String,
    /// The attached files that left with it, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attached: Vec<String>,
    /// Evidence that did not fit in the request, so the model did not see it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unseen: Vec<String>,
    /// The model the provider says answered. Empty when it never said.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub served: String,
    /// The request left for the provider and counts against its limits.
    pub sent: bool,
    /// The run accepted the reply. Acceptance is not verification.
    pub used: bool,
    /// The owner stopped it before a usable reply arrived.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
    /// Why it declined, in its own words. Untrusted text.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub declined: String,
    /// A whole reply came back, so its cost is known even if it was no use.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub answered: bool,
    /// Why the reply was not used, in Formation's own words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unusable: String,
    /// All input tokens, including those the provider read from a cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tokens: Option<u64>,
    /// USD settled for a metered request. Absent for a subscription.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<String>,
    /// USD still held because a metered request's outcome is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<String>,
    /// The subscription had no room for it, and this is when it can be asked
    /// again. No model answered, so it counts as a request never made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    /// What an agent said the request cost, in its own words and unchecked.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub claimed: String,
    /// When it ended. 0 in a record from before this was kept.
    #[serde(default, skip_serializing_if = "never")]
    pub at: i64,
    pub millis: u64,
}

/// How long until a time in seconds since 1970, in words. For the hosts: the
/// worker itself writes the time of day.
#[allow(dead_code)] // The worker does not need it.
pub fn wait(at: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let plural = |n: i64, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    match (at - now).max(0) {
        s if s < 90 => "a minute".into(),
        s if s < 90 * 60 => plural((s + 59) / 60, "minute"),
        s if s < 48 * 3600 => plural((s + 1800) / 3600, "hour"),
        s => plural((s + 43_200) / 86_400, "day"),
    }
}

impl Exchange {
    /// It left, and the plan had room for it. A model may have worked on it.
    pub fn reached(&self) -> bool {
        self.sent && self.until.is_none()
    }
}

/// Ceilings for one check and everything it starts.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub seconds: u32,
    pub memory_mib: u32,
    pub tasks: u32,
    pub cpus: u32,
    pub output_kib: u32,
    pub disk_mib: u32,
}

/// Build output from an earlier candidate can steer a later result. A fresh
/// cache is the default. Keeping it trades that protection for speed.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Cache {
    #[default]
    Fresh,
    Kept,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub name: String,
    /// A program name found on the runner's path, then its exact arguments.
    pub argv: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    #[serde(default)]
    pub cache: Cache,
    pub limits: Limits,
    /// Set when the command starts a server whose pages are looked at. The
    /// check then ends with the last picture, not with the command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Box<Look>>,
}

/// Pages of the project's own server, opened in a browser inside the sandbox.
/// The server and the browser share a loopback address that nothing else can
/// reach, and the browser starts with an empty profile.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Look {
    /// A browser of the Chromium family on the runner's path.
    pub browser: String,
    /// Where the server listens. It also finds this number in `PORT`.
    pub port: u16,
    pub pages: Vec<Page>,
    pub sizes: Vec<Size>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub name: String,
    /// The address after the host, from its first slash.
    pub path: String,
    /// What to do there before the picture, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Do>,
    /// It must look the same after any change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub still: bool,
}

/// One step on a page. `on` is the name a person would use for the control,
/// such as the words on a button or the label of a field. One that starts
/// with `#`, `.` or `[` is a CSS selector.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Do {
    Click {
        on: String,
    },
    Fill {
        on: String,
        text: String,
    },
    /// Enter, Tab, Escape, Space, Backspace or an arrow key.
    Press {
        key: String,
    },
    /// These words must be visible. Waits a moment for them.
    See {
        text: String,
    },
    /// These words must not be visible. Waits a moment for them to go.
    Gone {
        text: String,
    },
}

impl Do {
    /// The step in words.
    pub fn said(&self) -> String {
        match self {
            Self::Click { on } => format!("click {on}"),
            Self::Fill { on, text } => format!("fill {on} with {text}"),
            Self::Press { key } => format!("press {key}"),
            Self::See { text } => format!("see {text}"),
            Self::Gone { text } => format!("no longer see {text}"),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

/// The most pictures one check takes.
pub const MAX_SHOTS: usize = 24;
pub const KEYS: [&str; 10] = [
    "Enter",
    "Tab",
    "Escape",
    "Space",
    "Backspace",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Delete",
];

/// One picture a check took, with what a person would find on the page.
/// Everything here came from the project's own page. Treat it as untrusted.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Shot {
    pub page: String,
    pub width: u32,
    pub height: u32,
    /// SHA-256 of the PNG. Empty when no picture could be taken or kept.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sha256: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seen: Vec<Seen>,
    /// Errors the page reported.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
    /// The page is wider than the screen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wide: bool,
    /// It never stood still, so its picture proves little.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub moving: bool,
    /// Why the page did not do what was asked. Empty when it did.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fault: String,
}

/// One visible thing on a page.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Seen {
    /// `button`, `link`, `heading`, `field`, `picture` or `text`, mostly.
    pub role: String,
    pub text: String,
    /// Left, top, width and height in the picture.
    pub at: [i32; 4],
    /// The colour of its words and of what lies behind them, as `rrggbb`.
    pub ink: String,
    pub fill: String,
    /// The height of its letters.
    pub size: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Seeing {
    Same,
    Changed,
    /// Only one of the two pictures exists.
    Alone,
    /// The page never stood still, so nothing is judged.
    Unsteady,
}

impl Look {
    /// The sizes in words.
    #[allow(dead_code)] // The worker does not need it.
    pub fn measured(&self) -> String {
        let all: Vec<String> = self
            .sizes
            .iter()
            .map(|s| format!("{} by {}", s.width, s.height))
            .collect();
        all.join(", ")
    }
}

impl Page {
    /// What opening this page does, in words an owner can approve.
    #[allow(dead_code)] // The worker does not need it.
    pub fn said(&self) -> String {
        let steps: Vec<String> = self.steps.iter().map(Do::said).collect();
        format!(
            "{} at {}{}{}",
            self.name,
            self.path,
            if steps.is_empty() {
                String::new()
            } else {
                format!(", then {}", steps.join(", "))
            },
            if self.still {
                ". No change may alter how it looks"
            } else {
                ""
            }
        )
    }
}

/// A short name for a page from its path.
#[allow(dead_code)] // The worker does not need it.
pub fn page_name(path: &str) -> String {
    let name: String = path
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .trim_end_matches(".html")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let name: Vec<&str> = name.split('-').filter(|w| !w.is_empty()).collect();
    match name.join("-") {
        n if n.is_empty() || n == "index" => "home".into(),
        n => n.chars().take(32).collect(),
    }
}

/// One page at one size, before and after a change.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Sight {
    pub check: String,
    pub page: String,
    pub width: u32,
    pub height: u32,
    pub state: Seeing,
    /// How much of the picture changed, in hundredths of a percent.
    #[serde(default)]
    pub part: u32,
    /// Left, top, width and height of the smallest box around the changes.
    #[serde(default)]
    pub area: [u32; 4],
    /// The digests of the two pictures. Empty where there is none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub before: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub after: String,
    /// What changed, for a person who cannot see the pictures. It repeats
    /// words from the page, so treat it as untrusted text.
    pub say: String,
    /// Why this counts against the change. Empty when it does not.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fault: String,
}

/// Everything a check may see besides the copy: read-only roots, a
/// search path within them, plain settings and small read-only files in its
/// private home. Values are visible to project code. Never put a secret here.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Runner {
    pub schema: String,
    pub roots: Vec<String>,
    pub path: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// A `node_modules` folder in a listed root. Checks find it above
    /// the project, where Node.js also looks.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub modules: String,
    pub checks: Vec<Check>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Running,
    Passed,
    Failed,
    Stopped,
    TimedOut,
    /// A memory, output or disk ceiling ended the check.
    Limit,
    /// The worker running it was lost. There is no result.
    Interrupted,
    /// Containment or the granted command could not be set up. Nothing ran.
    Refused,
}

impl Outcome {
    pub const ALL: [Self; 8] = [
        Self::Running,
        Self::Passed,
        Self::Failed,
        Self::Stopped,
        Self::TimedOut,
        Self::Limit,
        Self::Interrupted,
        Self::Refused,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
            Self::TimedOut => "timed_out",
            Self::Limit => "limit",
            Self::Interrupted => "interrupted",
            Self::Refused => "refused",
        }
    }
    /// The same after the name of a check, in a sentence.
    pub fn said(self) -> &'static str {
        match self {
            Self::Running => "is running",
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Stopped => "was stopped",
            Self::TimedOut => "ran out of time",
            Self::Limit => "reached a ceiling",
            Self::Interrupted => "was interrupted",
            Self::Refused => "could not start",
        }
    }
    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.code() == code)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Detail {
    /// One plain sentence. Never the program's own output.
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<i32>,
    pub millis: u64,
    pub output_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_memory: Option<u64>,
    /// Entries the check changed or created in the tree. The next operation
    /// discards them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_behind: Option<usize>,
    /// True once every process of the check was observed gone.
    pub ended: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Record {
    pub id: i64,
    pub space: String,
    pub checkpoint: String,
    pub name: String,
    /// SHA-256 over the runner, this exact command and the checkpoint.
    pub command: String,
    pub outcome: Outcome,
    pub detail: Detail,
    /// The last bytes of combined output. Treat as untrusted text.
    pub output: String,
    /// The pictures it took.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<Shot>,
    pub started: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished: Option<i64>,
    /// The other computer that measured this. Empty means this one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Checkout {
    /// A live reading. The checkout itself is never modified.
    Ready {
        head: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
        /// Uncommitted entries. A copy starts from a commit and omits them.
        uncommitted: usize,
    },
    Unavailable {
        reason: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Repository {
    pub root: String,
    /// The first commit of the linked history. A path alone is not identity.
    pub identity: String,
    pub linked: i64,
    pub checkout: Checkout,
}

/// What a goal may do with one repository in its private copy.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// It gets a branch of its own when the goal changes it.
    Change,
    /// Linked to be read and tested only.
    Read,
    /// A submodule, held at the commit its repository names.
    Pinned,
}

/// One repository as a private copy holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Member {
    /// Its folder in the copy. Empty is the whole copy.
    pub at: String,
    pub role: Role,
    /// The first commit of its history. Empty for a submodule.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub identity: String,
    /// The commit it was copied from.
    pub base: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// That commit's files, as Git names them.
    pub tree: String,
    /// Folders within it that no goal may change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closed: Vec<String>,
}

/// Another repository of a project.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Companion {
    /// Its folder in private copies, and its name.
    pub at: String,
    pub root: String,
    pub identity: String,
    pub read_only: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closed: Vec<String>,
    pub linked: i64,
    pub checkout: Checkout,
}

/// A submodule of a linked repository.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Submodule {
    /// Its folder in private copies.
    pub at: String,
    pub commit: String,
    /// Why it cannot be copied. Empty when it can.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Space {
    pub id: String,
    pub project: i64,
    /// Source commit this copy started from.
    pub base: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Checkpoint holding exactly the base tree.
    pub origin: String,
    /// Current checkpoint.
    pub head: String,
    pub changes: usize,
    pub created: i64,
    /// The repositories in it. Empty when it holds one without submodules.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<Member>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MarkKind {
    Change,
    Rollback,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Mark {
    pub seq: i64,
    pub kind: MarkKind,
    pub checkpoint: String,
    pub parent: String,
    pub summary: String,
    pub files: usize,
    /// SHA-256 of the canonical change document. Empty for a rollback.
    pub change: String,
    pub at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Touched {
    /// Git's one-letter status against the base. A, M or D.
    pub status: String,
    pub path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum View {
    /// Files that are ready to go with a goal.
    Attached {
        files: Vec<Attached>,
    },
    Desk {
        project: i64,
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        repository: Option<Repository>,
        /// The folder of that repository in private copies. Empty is the top.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        at: String,
        /// Folders of that repository that no goal may change.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        closed: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        companions: Vec<Companion>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        submodules: Vec<Submodule>,
        spaces: Vec<Space>,
    },
    Space {
        space: Space,
        history: Vec<Mark>,
    },
    Applied {
        space: Space,
        mark: Mark,
    },
    /// A picture a check took, as base64.
    Picture {
        space: String,
        sha256: String,
        png: String,
    },
    Patch {
        space: String,
        base: String,
        head: String,
        files: Vec<Touched>,
        patch: String,
        sha256: String,
    },
    Files {
        space: String,
        checkpoint: String,
        folder: String,
        page: u32,
        total: usize,
        names: Vec<String>,
    },
    Source {
        space: String,
        checkpoint: String,
        path: String,
        text: String,
        sha256: String,
    },
    Closed {
        space: String,
    },
    Runner {
        project: i64,
        revision: i64,
        digest: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        runner: Option<Box<Runner>>,
    },
    Toolchain {
        roots: Vec<String>,
        path: Vec<String>,
        missing: Vec<String>,
    },
    Checked {
        record: Box<Record>,
    },
    Results {
        space: String,
        records: Vec<Record>,
    },
    Stopping {
        space: String,
        /// False when nothing was running. True means the request was left
        /// for the running check. Read its result to learn what ended.
        requested: bool,
    },
    Run {
        run: Box<RunView>,
    },
    Runs {
        project: i64,
        runs: Vec<RunBrief>,
        /// Finished results the project has moved on since, oldest first.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        late: Vec<String>,
    },
    /// What became of each result that was to follow the project.
    Followed {
        project: i64,
        results: Vec<Followed>,
    },
    Evidence {
        bundle: Box<Bundle>,
    },
    /// What was asked about a run, oldest first.
    Questions {
        run: String,
        goal: String,
        questions: Vec<Inquiry>,
    },
    /// A pull request nobody has sent yet.
    PullOffer {
        offer: Box<PullOffer>,
    },
    Pull {
        status: Box<PullStatus>,
    },
    Issues {
        project: i64,
        repository: String,
        issues: Vec<Issue>,
        /// There are more than these.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        more: bool,
    },
    Discarded {
        run: String,
    },
    Projects {
        projects: Vec<Linked>,
        /// Projects a repository could be linked to, newest first.
        #[serde(default)]
        unlinked: Vec<Unlinked>,
    },
    Rules {
        rules: Box<Standards>,
    },
    /// Checks the owner could grant. A proposal only.
    Suggested {
        project: i64,
        /// The kinds of project recognised, such as Rust.
        kinds: Vec<String>,
        /// Why something was left out, in plain sentences.
        notes: Vec<String>,
        /// Asking again with `prepare` could add more checks.
        #[serde(default)]
        prepare: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        runner: Option<Box<Runner>>,
        /// Packages that could be downloaded for more checks.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        fetch: Vec<Fetch>,
    },
    Queue {
        items: Vec<QueueItem>,
        policy: QueuePolicy,
        /// A worker is taking entries now.
        working: bool,
        /// Work that repeats, and whether anything runs without a window.
        #[serde(default)]
        repeats: Vec<Repeated>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        allowed: Vec<Allowed>,
        /// What may start work from GitHub.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        watches: Vec<Watch>,
        #[serde(default)]
        background: Background,
    },
    /// What a search found, or what a clean-up would remove or has removed.
    Found {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        project: Option<i64>,
        /// The words that were looked for. Empty for a clean-up.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        text: String,
        hits: Vec<Hit>,
        /// How many more there are.
        #[serde(default)]
        more: usize,
        /// For a clean-up: how old, and whether they are gone now.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        days: Option<u32>,
        #[serde(default)]
        removed: bool,
    },
    Used {
        days: u32,
        /// Newest day first.
        rows: Vec<Use>,
    },
    Scorecard {
        project: i64,
        /// How far back the results go.
        days: i64,
        scores: Vec<Score>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        suggested: Option<Advisor>,
        /// Why that advisor, or why none, in plain sentences.
        why: String,
    },
    Choices {
        project: i64,
        offers: Vec<Offer>,
        choices: Vec<Choice>,
    },
    Ready {
        /// What a run needs, in order, then each way to reach a model.
        needs: Vec<Need>,
        /// The first thing still missing. Absent when a run can start.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        next: Option<String>,
    },
    Health {
        /// One line for each thing looked at. One that is not done needs the
        /// owner.
        needs: Vec<Need>,
        well: bool,
    },
    Agents {
        agents: Vec<Added>,
        known: Vec<Known>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        looked: Option<Looked>,
    },
    Accounts {
        accounts: Vec<Account>,
        /// The day the built-in price list was read from the providers.
        priced: String,
    },
    Talk {
        talk: Box<TalkView>,
    },
    Talks {
        project: i64,
        talks: Vec<TalkBrief>,
    },
    Machines {
        machines: Vec<Machine>,
        /// The one the request was about.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        about: Option<i64>,
        /// What came of the request, in plain sentences.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        note: String,
    },
}

/// Newline-delimited output. `say` is one short sentence suitable for speech
/// or a compact card. It never contains source text, paths outside the copy or
/// identifiers that must be read aloud to continue.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    View {
        v: u8,
        say: String,
        view: Box<View>,
    },
    /// A running check is alive. Sent about every two seconds.
    Progress {
        v: u8,
        check: String,
        seconds: u64,
        output_bytes: u64,
    },
    /// A development run moved on. `say` is one plain sentence.
    Stage {
        v: u8,
        run: String,
        stage: Stage,
        say: String,
    },
    /// One line of a conversation was added or changed.
    Said {
        v: u8,
        talk: String,
        item: Box<TalkItem>,
    },
    /// The next words of a reply that is still being written.
    Typing {
        v: u8,
        talk: String,
        text: String,
    },
    Error {
        message: String,
    },
}

pub fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{061c}')
}

pub fn hex(s: &str, lengths: &[usize]) -> bool {
    lengths.contains(&s.len()) && s.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// Packages a project's lock file names and this computer does not have. The
/// owner agrees to each of these before anything is downloaded.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Fetch {
    /// The language, such as Rust.
    pub kind: String,
    /// The project's folders whose lock files name them. Empty is the top.
    pub folders: Vec<String>,
    /// How many, and how many of them have a script that will not run.
    pub packages: u32,
    #[serde(default)]
    pub scripts: u32,
    /// The registry they come from.
    pub from: String,
    /// Identifies the lock files. A download for others is refused.
    pub lock: String,
}

impl Fetch {
    pub fn label(&self) -> String {
        format!(
            "{} {} {} from {}",
            self.packages,
            self.kind,
            if self.packages == 1 {
                "package"
            } else {
                "packages"
            },
            self.from
        )
    }
}

/// A plain relative path inside a copy. Git's own directory, parent steps,
/// absolute paths, quoting and invisible characters are refused by name.
pub fn valid_path(path: &str) -> Result<(), &'static str> {
    const BAD: &str = "Use a plain relative file path inside the project.";
    if path.is_empty()
        || path.len() > 1024
        || path.contains(['\\', '"'])
        || path.chars().any(hidden)
    {
        return Err(BAD);
    }
    for part in path.split('/') {
        let name = part.trim_end_matches(['.', ' ']).to_ascii_lowercase();
        if part.is_empty()
            || part.len() > 255
            || part == "."
            || part == ".."
            || part.trim() != part
            || name == ".git"
            || name.starts_with("git~")
        {
            return Err(BAD);
        }
    }
    Ok(())
}

/// A plain branch name. Git's own rules are narrower in places and are applied
/// by Git when the branch is made.
pub fn valid_branch(name: &str) -> bool {
    (1..=100).contains(&name.len())
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c))
        && name.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with(['.', '-'])
                && !part.ends_with('.')
                && !part.ends_with(".lock")
                && !part.contains("..")
        })
        && name != "HEAD"
}

/// The suggested branch for a run: a few words of its goal and its own name.
pub fn branch_for(goal: &str, run: &str) -> String {
    let mut words = String::new();
    for word in goal
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        if words.len() + word.len() > 40 {
            break;
        }
        if !words.is_empty() {
            words.push('-');
        }
        words.push_str(&word.to_ascii_lowercase());
    }
    if words.is_empty() {
        words.push_str("change");
    }
    format!("formation/{words}-{}", &run[..run.len().min(8)])
}

/// A folder filter for listings. Empty means the top of the copy.
pub fn valid_folder(folder: &str) -> Result<(), &'static str> {
    if folder.is_empty() {
        Ok(())
    } else {
        valid_path(folder)
    }
}

pub fn validate_change(change: &Change) -> Result<(), &'static str> {
    if change.schema != CHANGE_SCHEMA {
        return Err("Unknown change format.");
    }
    if !hex(&change.parent, &[40, 64]) {
        return Err("A change names the checkpoint it was written against.");
    }
    let summary = change.summary.trim();
    if summary.is_empty()
        || summary != change.summary
        || summary.chars().count() > 200
        || summary.chars().any(hidden)
    {
        return Err("Describe the change in one plain line of at most 200 characters.");
    }
    if change.edits.is_empty() || change.edits.len() > MAX_EDITS {
        return Err("A change edits between 1 and 64 files.");
    }
    let mut total = 0usize;
    let mut paths: Vec<&str> = Vec::with_capacity(change.edits.len());
    for edit in &change.edits {
        valid_path(edit.path())?;
        if let Edit::Replace { parts, .. } = edit
            && (parts.is_empty()
                || parts.len() > MAX_PARTS
                || parts.iter().any(|p| p.find.is_empty()))
        {
            return Err("Replace between 1 and 64 passages in a file, and name each one.");
        }
        for text in edit.texts() {
            if text.len() > MAX_FILE_BYTES {
                return Err("Each written file is limited to 1 MiB.");
            }
            if text
                .chars()
                .any(|c| hidden(c) && !matches!(c, '\t' | '\n' | '\r'))
            {
                return Err("Remove control or text direction characters from the change.");
            }
            total += text.len();
        }
        paths.push(edit.path());
    }
    if total > MAX_CHANGE_BYTES {
        return Err("A change is limited to 4 MiB of text.");
    }
    paths.sort_unstable();
    for pair in paths.windows(2) {
        // Sorted order puts a folder directly before the first path beneath it
        // unless another sibling sorts between them. Check every later path.
        if pair[0] == pair[1] {
            return Err("A change edits each file once.");
        }
    }
    for (i, a) in paths.iter().enumerate() {
        if paths[i + 1..]
            .iter()
            .any(|b| b.len() > a.len() && b.starts_with(a) && b.as_bytes()[a.len()] == b'/')
        {
            return Err("A change cannot use one path as both a file and a folder.");
        }
    }
    Ok(())
}

/// A whole entry of the Nix store, never a path inside one.
pub fn store_path(path: &str) -> bool {
    path.strip_prefix("/nix/store/").is_some_and(|name| {
        (1..=255).contains(&name.len())
            && !name.starts_with('.')
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"+-._?=".contains(&c))
    })
}

/// A computer Formation can name in one argument without a shell or an SSH
/// option reading anything else into it.
pub fn validate_reach(reach: &Reach) -> Result<(), &'static str> {
    let word = |text: &str, limit: usize, more: &[u8]| {
        (1..=limit).contains(&text.len())
            && text.as_bytes()[0].is_ascii_alphanumeric()
            && text
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || more.contains(&c))
    };
    if !word(&reach.name, 40, b" -_") || reach.name.ends_with(' ') {
        return Err("Name the computer in up to 40 letters, digits, spaces and dashes.");
    }
    if !(word(&reach.host, 253, b".-") || reach.host.parse::<std::net::Ipv6Addr>().is_ok()) {
        return Err("Give the computer's plain host name or address.");
    }
    let user = reach.user.strip_prefix('_').unwrap_or(&reach.user);
    if !word(user, 32, b"._-") || reach.port == 0 {
        return Err("Give the plain name of a user there, and its SSH port.");
    }
    if !reach.key_file.is_empty()
        && (!reach.key_file.starts_with('/')
            || !plain(&reach.key_file, 1024)
            // SSH expands these in a file name.
            || reach.key_file.contains(['%', '$', '"']))
    {
        return Err("Give the full path of the private key file.");
    }
    if !reach.program.starts_with('/')
        || reach.program.len() > 1024
        || reach.program.split('/').any(|part| part == "..")
        || !reach
            .program
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/._+-".contains(&c))
    {
        return Err("Give the full path of formation-local on that computer.");
    }
    Ok(())
}

/// One version of a language tool, installed in a home folder by its usual
/// installer. Never the home folder or the installer's own folder.
pub fn tool_folder(path: &str) -> bool {
    const KINDS: [&str; 4] = [
        "/.rustup/toolchains",
        "/.nvm/versions/node",
        "/.local/share/uv/python",
        "/.pyenv/versions",
    ];
    ordinary(path)
        && path
            .rsplit_once('/')
            .is_some_and(|(folder, _)| KINDS.iter().any(|k| folder.ends_with(k)))
}

/// Outside packages Formation gathered for one project without Nix.
pub fn gathered(path: &str) -> bool {
    ordinary(path)
        && path.rsplit_once('/').is_some_and(|(folder, name)| {
            folder.ends_with("/workbench/packages") && name.starts_with("formation-")
        })
}

/// A whole path with nothing in it that a search path or a link could change.
fn ordinary(path: &str) -> bool {
    path.len() <= 1024
        && path.strip_prefix('/').is_some_and(|rest| {
            rest.split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..")
        })
        && !path
            .chars()
            .any(|c| hidden(c) || matches!(c, ':' | '"' | '\\' | '\n'))
}

/// What a runner may name: a store path, the system's own software, one
/// version of a language tool, or packages Formation gathered.
pub fn valid_root(path: &str) -> bool {
    store_path(path) || path == "/usr" || tool_folder(path) || gathered(path)
}

impl Runner {
    /// What the owner opens to its commands besides the copy, in a sentence.
    pub fn reads(&self) -> String {
        let (stored, other): (Vec<&String>, Vec<&String>) =
            self.roots.iter().partition(|r| store_path(r));
        let mut parts: Vec<String> = vec![];
        if !stored.is_empty() {
            parts.push(format!(
                "{} store path{}",
                stored.len(),
                if stored.len() == 1 { "" } else { "s" }
            ));
        }
        for root in other {
            parts.push(if root == "/usr" {
                "this computer's software in /usr".into()
            } else if gathered(root) {
                "the outside packages Formation copied".into()
            } else {
                root.clone()
            });
        }
        parts.dedup();
        format!("They can read {}.", parts.join(", "))
    }
}

pub fn valid_check_name(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

fn plain(text: &str, limit: usize) -> bool {
    text.len() <= limit && !text.chars().any(hidden)
}

pub fn validate_runner(runner: &Runner) -> Result<(), &'static str> {
    if runner.schema != RUNNER_SCHEMA {
        return Err("Unknown runner format.");
    }
    if runner.roots.is_empty()
        || runner.roots.len() > 4096
        || !runner.roots.iter().all(|r| valid_root(r))
    {
        return Err(
            "A runner lists between 1 and 4096 roots: whole Nix store paths, /usr, or one version of a language tool.",
        );
    }
    let mut roots: Vec<&str> = runner.roots.iter().map(String::as_str).collect();
    roots.sort_unstable();
    if roots.windows(2).any(|w| w[0] == w[1]) {
        return Err("A runner lists each root once.");
    }
    let inside = |entry: &str| {
        plain(entry, 1024)
            && !entry.split('/').any(|part| part == "..")
            && roots.iter().any(|root| {
                entry.len() > root.len()
                    && entry.starts_with(root)
                    && entry.as_bytes()[root.len()] == b'/'
            })
    };
    if runner.path.is_empty() || runner.path.len() > 64 || !runner.path.iter().all(|p| inside(p)) {
        return Err("Each search path entry is a folder inside a listed root.");
    }
    if runner.env.len() > 64
        || runner.env.iter().any(|(key, value)| {
            key.is_empty()
                || key.len() > 64
                || key.as_bytes()[0].is_ascii_digit()
                || !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                || matches!(key.as_str(), "HOME" | "PATH" | "TMPDIR")
                || !plain(value, 4096)
        })
    {
        return Err(
            "Runner settings are up to 64 plain names and values. HOME, PATH and TMPDIR are fixed.",
        );
    }
    if runner.files.len() > 16
        || runner
            .files
            .iter()
            .any(|(path, text)| valid_path(path).is_err() || text.len() > 64 * 1024)
    {
        return Err("A runner places up to 16 small text files in the private home.");
    }
    if !runner.modules.is_empty()
        && !(inside(&runner.modules) && runner.modules.ends_with("/node_modules"))
    {
        return Err("Outside Node.js packages are a node_modules folder in a listed root.");
    }
    if runner.checks.is_empty() || runner.checks.len() > 32 {
        return Err("A runner defines between 1 and 32 checks.");
    }
    let mut names: Vec<&str> = vec![];
    for check in &runner.checks {
        if !valid_check_name(&check.name) || names.contains(&check.name.as_str()) {
            return Err("Name each check once with lowercase letters, digits and hyphens.");
        }
        names.push(&check.name);
        if check.argv.is_empty()
            || check.argv.len() > 64
            || check
                .argv
                .iter()
                .any(|a| a.len() > 4096 || a.contains('\0'))
            || check.argv[0].is_empty()
            || check.argv[0].contains('/')
            || check.argv[0].starts_with('-')
            || !plain(&check.argv[0], 255)
        {
            return Err("A check is a program name from the runner's path and up to 63 arguments.");
        }
        valid_folder(&check.folder)?;
        let l = &check.limits;
        if !(1..=7200).contains(&l.seconds)
            || !(64..=65536).contains(&l.memory_mib)
            || !(1..=8192).contains(&l.tasks)
            || !(1..=256).contains(&l.cpus)
            || !(1..=65536).contains(&l.output_kib)
            || !(1..=65536).contains(&l.disk_mib)
        {
            return Err("Check limits are outside the supported range.");
        }
        if let Some(look) = &check.look {
            validate_look(look)?;
        }
    }
    Ok(())
}

fn line(text: &str, most: usize) -> bool {
    !text.trim().is_empty() && plain(text, most)
}

fn valid_pages(pages: &[Page]) -> Result<(), &'static str> {
    for (i, page) in pages.iter().enumerate() {
        if !valid_check_name(&page.name) || pages[..i].iter().any(|p| p.name == page.name) {
            return Err("Name each page once with lowercase letters, digits and hyphens.");
        }
        // Two slashes would name another host.
        if !page.path.starts_with('/')
            || page.path.starts_with("//")
            || page.path.contains('\\')
            || page.path.contains(char::is_whitespace)
            || !plain(&page.path, 1024)
        {
            return Err("A page's path starts with one slash and has no spaces.");
        }
        let fits = |step: &Do| match step {
            Do::Click { on } => line(on, 200),
            Do::Fill { on, text } => line(on, 200) && plain(text, 1000),
            Do::Press { key } => KEYS.contains(&key.as_str()),
            Do::See { text } | Do::Gone { text } => line(text, 200),
        };
        if page.steps.len() > 20 || !page.steps.iter().all(fits) {
            return Err(
                "A page takes up to 20 steps: click, fill, press, see or gone, each on one plain line.",
            );
        }
    }
    Ok(())
}

pub fn validate_look(look: &Look) -> Result<(), &'static str> {
    if look.browser.is_empty()
        || look.browser.contains('/')
        || look.browser.starts_with('-')
        || !plain(&look.browser, 255)
    {
        return Err("Name the browser as a program from the runner's path.");
    }
    if look.port < 1024 {
        return Err("The project's server listens on a port from 1024 to 65535.");
    }
    valid_pages(&look.pages)?;
    let mut sizes = look.sizes.iter().enumerate();
    if !(1..=4).contains(&look.sizes.len())
        || !sizes.all(|(i, s)| {
            (240..=3840).contains(&s.width)
                && (240..=2160).contains(&s.height)
                && !look.sizes[..i].contains(s)
        })
    {
        return Err("Look at 1 to 4 different sizes, from 240 by 240 to 3840 by 2160.");
    }
    if look.pages.is_empty() || look.pages.len() * look.sizes.len() > MAX_SHOTS {
        return Err("A check takes between 1 and 24 pictures, one for each page at each size.");
    }
    Ok(())
}

/// The pages a check opens under these criteria.
pub fn looking(look: &Look, views: &Views) -> Result<Look, &'static str> {
    let mut look = look.clone();
    look.pages.extend(views.pages.iter().cloned());
    for name in views.still.iter().chain(&views.differ) {
        let page = look.pages.iter_mut().find(|p| p.name == *name);
        let page = page.ok_or("The criteria name a page that the check does not open.")?;
        if views.differ.contains(name) {
            if page.still {
                return Err("A page cannot have to stay the same and to change.");
            }
        } else {
            page.still = true;
        }
    }
    validate_look(&look)?;
    Ok(look)
}

/// True when `path` is `rule` itself or lies beneath the folder `rule`.
pub fn covers(rule: &str, path: &str) -> bool {
    path == rule
        || path
            .strip_prefix(rule)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn rules(list: &[String]) -> bool {
    list.len() <= 64 && list.iter().all(|r| valid_path(r).is_ok())
}

/// A rules file with the exact content its owner read.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Approved {
    pub path: String,
    pub sha256: String,
}

/// What an owner settles for every run in one project.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rules {
    /// Files such as AGENTS.md whose text goes with every request.
    pub files: Vec<Approved>,
    /// Folders or files no change and no test may touch.
    pub closed: Vec<String>,
    /// Allowed checks that must pass after every change.
    pub must: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RulesState {
    /// Approved with the content the project has now.
    Followed,
    /// Approved earlier with other content. The approved words still count.
    Changed,
    /// Approved earlier, and no longer in the project.
    Gone,
    /// Never approved.
    Waiting,
}

/// One rules file of a project.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RulesFile {
    pub path: String,
    /// The folder it speaks for. Empty is the whole project.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    pub state: RulesState,
    /// What it holds now, for the owner to read. Empty when it is gone.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sha256: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// The content the owner approved, when there is one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub approved: String,
    /// Lines that left or came since then, each led by a minus or a plus.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub change: Vec<String>,
    /// The project's own file names it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub proposed: bool,
}

/// A rules file as one run carries it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Applied {
    pub path: String,
    pub sha256: String,
    /// The project held other content when the run began.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub changed: bool,
}

/// A check that a project proposes for itself.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProposedCheck {
    pub name: String,
    /// One line for `sh`. It passes when it ends with 0.
    pub command: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_mib: Option<u32>,
}

/// The project's own file. Everything in it waits for the owner.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectFile {
    pub schema: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closed: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub must: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<ProposedCheck>,
}

/// How a project's rules stand.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Standards {
    pub project: i64,
    /// 0 when the owner has settled nothing yet.
    pub revision: i64,
    pub files: Vec<RulesFile>,
    pub closed: Vec<String>,
    pub must: Vec<String>,
    /// The checks the owner allows, which alone can be required.
    pub checks: Vec<String>,
    /// What the project's own file proposes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<Box<ProjectFile>>,
    /// Why something was left out, in plain sentences.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The rules as a project file the owner can commit.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
}

#[allow(dead_code)]
impl Standards {
    /// What is settled now, as `SaveRules` takes it.
    pub fn settled(&self) -> Rules {
        Rules {
            files: self
                .files
                .iter()
                .filter(|f| !f.approved.is_empty())
                .map(|f| Approved {
                    path: f.path.clone(),
                    sha256: f.approved.clone(),
                })
                .collect(),
            closed: self.closed.clone(),
            must: self.must.clone(),
        }
    }

    /// Files that wait for their owner.
    pub fn waiting(&self) -> impl Iterator<Item = &RulesFile> {
        self.files
            .iter()
            .filter(|f| matches!(f.state, RulesState::Waiting | RulesState::Changed))
    }

    /// What is settled now, with one of these files as it is at present.
    pub fn with(&self, rules: &mut Rules, path: &str) -> bool {
        let Some(file) = self
            .files
            .iter()
            .find(|f| f.path == path && !f.sha256.is_empty())
        else {
            return false;
        };
        let sha256 = file.sha256.clone();
        match rules.files.iter_mut().find(|f| f.path == path) {
            Some(known) => known.sha256 = sha256,
            None => rules.files.push(Approved {
                path: path.into(),
                sha256,
            }),
        }
        true
    }

    /// Closed folders and required checks the project proposes and its owner
    /// has not settled. A check that is not allowed cannot be required yet.
    pub fn news(&self) -> (Vec<String>, Vec<String>) {
        let Some(proposal) = &self.proposal else {
            return (vec![], vec![]);
        };
        (
            (proposal.closed.iter())
                .filter(|c| !self.closed.iter().any(|have| covers(have, c)))
                .cloned()
                .collect(),
            (proposal.must.iter())
                .filter(|m| !self.must.contains(m) && self.checks.contains(m))
                .cloned()
                .collect(),
        )
    }
}

fn once(list: &[String]) -> bool {
    list.iter().enumerate().all(|(i, x)| !list[..i].contains(x))
}

pub fn validate_rules(rules: &Rules) -> Result<(), &'static str> {
    let paths: Vec<String> = rules.files.iter().map(|f| f.path.clone()).collect();
    if paths.len() > MAX_RULES
        || !self::rules(&paths)
        || !once(&paths)
        || !rules.files.iter().all(|f| hex(&f.sha256, &[64]))
    {
        return Err("Follow at most 16 rules files, each once.");
    }
    if !self::rules(&rules.closed) || !once(&rules.closed) {
        return Err("Close at most 64 files or folders, by plain paths inside the project.");
    }
    if rules.must.len() > 16
        || !rules.must.iter().all(|m| valid_check_name(m))
        || !once(&rules.must)
    {
        return Err("Name up to 16 checks that must pass, each once.");
    }
    Ok(())
}

/// Whether a project's own file says something Formation can propose.
pub fn validate_project_file(file: &ProjectFile) -> Result<(), &'static str> {
    if file.schema != PROJECT_SCHEMA {
        return Err("its schema is not formation.project/1");
    }
    if file.rules.len() > MAX_RULES || !rules(&file.rules) || !once(&file.rules) {
        return Err("it names more than 16 rules files, or one that is not a plain path");
    }
    if !rules(&file.closed) || !once(&file.closed) {
        return Err("it closes more than 64 paths, or one that is not plain");
    }
    if file.must.len() > 16 || !file.must.iter().all(|m| valid_check_name(m)) || !once(&file.must) {
        return Err("it requires more than 16 checks, or one without a plain name");
    }
    let names: Vec<String> = file.checks.iter().map(|c| c.name.clone()).collect();
    if names.len() > 16 || !once(&names) {
        return Err("it proposes more than 16 checks, or two with one name");
    }
    for check in &file.checks {
        if !valid_check_name(&check.name)
            || check.command.trim().is_empty()
            || check.command.len() > 1024
            || check.command.chars().any(unseen)
            || check.command.contains(['\n', '\r', '\t'])
            || !check.folder.is_empty() && valid_path(&check.folder).is_err()
        {
            return Err("one of its checks has no plain name, command or folder");
        }
        if check.seconds.is_some_and(|s| !(1..=7200).contains(&s))
            || check.memory_mib.is_some_and(|m| !(64..=65536).contains(&m))
        {
            return Err("one of its checks asks for more time or memory than a check can have");
        }
    }
    Ok(())
}

/// Characters a reader does not see, and that could tell a model something
/// else than its owner read. Line breaks and tabs are fine.
pub fn unseen(c: char) -> bool {
    hidden(c) && !matches!(c, '\n' | '\r' | '\t')
        || matches!(c, '\u{ad}' | '\u{34f}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180e}' | '\u{200b}' | '\u{2028}' | '\u{2029}'
            | '\u{2060}'..='\u{2064}' | '\u{206a}'..='\u{206f}' | '\u{3164}' | '\u{feff}'
            | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

pub fn validate_policy(policy: &Policy) -> Result<(), &'static str> {
    validate_attached(&policy.attached)?;
    if !(1..=8).contains(&policy.attempts)
        || !(1..=MAX_EDITS as u32).contains(&policy.max_files)
        || !(1..=MAX_CHANGE_BYTES as u32).contains(&policy.max_bytes)
        || !rules(&policy.allow)
        || !rules(&policy.deny)
    {
        return Err(
            "A run allows 1 to 8 attempts within the supported change size, with plain paths.",
        );
    }
    if policy.parts as usize > MAX_SPLIT {
        return Err("A goal is split into at most 8 parts.");
    }
    let mut names = policy.must.iter().enumerate();
    if policy.must.len() > 16
        || !names.all(|(i, m)| valid_check_name(m) && !policy.must[..i].contains(m))
    {
        return Err("Name up to 16 checks that must pass, each once.");
    }
    let choosing = &policy.choosing;
    let mut among = choosing.among.iter().enumerate();
    if choosing.among.contains(&Client::Agent)
        || (choosing.fixed.iter()).any(|f| f.advisor.client == Client::Agent)
    {
        return Err("An automatic choice never asks an agent you added. Name the agent instead.");
    }
    if !among.all(|(i, c)| *c != Client::Auto && !choosing.among[..i].contains(c)) {
        return Err("Name each route an automatic choice may take once.");
    }
    let mut fixed = choosing.fixed.iter().enumerate();
    if !fixed.all(|(i, f)| {
        REQUESTS.contains(&f.request.as_str())
            && f.advisor.client != Client::Auto
            && f.advisor.valid()
            && choosing.fixed[..i].iter().all(|g| g.request != f.request)
    }) {
        return Err("Fix one exact model for each kind of request, each once.");
    }
    let mut prefer = choosing.prefer.iter().enumerate();
    if choosing.prefer.len() > 24
        || !prefer.all(|(i, p)| {
            let named = Advisor {
                client: Client::Grok,
                model: p.model.clone(),
            };
            REQUESTS.contains(&p.request.as_str())
                && !p.model.is_empty()
                && named.valid()
                && !choosing.prefer[..i].contains(p)
        })
    {
        return Err("Prefer a model for a kind of request by its plain name, each once.");
    }
    if !policy.race.is_empty() {
        let mut racers = policy.race.iter().enumerate();
        if !(2..=MAX_RACE).contains(&policy.race.len())
            || !racers.all(|(i, a)| {
                a.client != Client::Auto && a.valid() && !policy.race[..i].contains(a)
            })
        {
            return Err(
                "Name 2 to 4 exact models for a race, each once. An automatic choice cannot race.",
            );
        }
        if policy.parts > 0 || policy.shift.is_some() {
            return Err(
                "A race is for one change. Turn off splitting the goal and finding work first.",
            );
        }
        if policy.consults < policy.race_needs(policy.race.len()) {
            return Err(
                "Allow more model requests. A race needs two, and one for each model's change and for its review.",
            );
        }
    }
    let Some(shift) = policy.shift else {
        if policy.consults > MAX_CONSULTS {
            return Err("A run allows at most 64 model requests.");
        }
        return Ok(());
    };
    if policy.parts > 0 {
        return Err("A shift finds its own work. Turn off splitting the goal.");
    }
    if !(1..=MAX_SHIFT as u32).contains(&shift.most) || shift.minutes > MAX_SHIFT_MINUTES {
        return Err("A shift tries 1 to 24 improvements in at most 24 hours.");
    }
    if policy.consults > MAX_SHIFT_CONSULTS {
        return Err("A shift allows at most 256 model requests.");
    }
    // Two requests find the work, so fewer could only end with nothing.
    if (1..2 + SHIFT_PIECE).contains(&policy.consults) {
        return Err("A shift needs at least 6 model requests.");
    }
    if !policy.rehearse {
        return Err("A shift tries the checks on the untouched code first.");
    }
    Ok(())
}

pub fn validate_criteria(criteria: &Criteria) -> Result<(), &'static str> {
    if criteria.schema != CRITERIA_SCHEMA {
        return Err("Unknown criteria format.");
    }
    if criteria.statement.trim().is_empty()
        || criteria.statement.len() > 2000
        || criteria.statement.chars().any(|c| hidden(c) && c != '\n')
    {
        return Err("State the criteria in up to 2000 plain characters.");
    }
    if criteria.expect.is_empty() || criteria.expect.len() > 16 {
        return Err("Criteria name between 1 and 16 checks.");
    }
    let mut names: Vec<&str> = vec![];
    for expect in &criteria.expect {
        if !valid_check_name(&expect.check) || names.contains(&expect.check.as_str()) {
            return Err("Criteria name each check once.");
        }
        names.push(&expect.check);
    }
    if !rules(&criteria.protect) {
        return Err("Protected paths must be plain relative paths.");
    }
    for (i, views) in criteria.looks.iter().enumerate() {
        if !valid_check_name(&views.check)
            || criteria.looks[..i].iter().any(|v| v.check == views.check)
            || views.still.iter().any(|p| views.differ.contains(p))
        {
            return Err("Criteria name the pages of each check once.");
        }
        valid_pages(&views.pages)?;
    }
    if !criteria.tests.is_empty() {
        // The same limits as any change. The parent is filled in later.
        validate_change(&Change {
            schema: CHANGE_SCHEMA.into(),
            parent: "0".repeat(40),
            summary: "Acceptance tests".into(),
            edits: criteria.tests.clone(),
        })?;
    }
    Ok(())
}

/// A label for who answered: short, plain and on one line.
pub fn valid_label(by: &str) -> bool {
    !by.is_empty() && by.len() <= 80 && by.trim() == by && !by.chars().any(hidden)
}

/// Up to `most` goals of one plain line each, none repeated.
pub fn validate_parts(parts: &[String], most: usize) -> Result<(), &'static str> {
    if parts.len() > most.min(MAX_SPLIT) {
        return Err("That is more parts than this run allows.");
    }
    for (i, part) in parts.iter().enumerate() {
        if part.trim().is_empty() || part.trim() != part || !plain(part, 400) {
            return Err("Describe each part in one plain line of up to 400 characters.");
        }
        if parts[..i].contains(part) {
            return Err("Describe each part once.");
        }
    }
    Ok(())
}

/// Up to `most` improvements, each with a reason of one plain line.
pub fn validate_ideas(ideas: &[Idea], most: usize) -> Result<(), &'static str> {
    let goals: Vec<String> = ideas.iter().map(|i| i.goal.clone()).collect();
    validate_parts(&goals, most)?;
    if ideas
        .iter()
        .any(|i| i.why.trim().is_empty() || !plain(&i.why, 400))
    {
        return Err("Give each improvement a reason in one plain line of up to 400 characters.");
    }
    Ok(())
}

/// The most bytes in a goal or in a request for changes.
pub const MAX_GOAL: usize = 4000;

/// One question in plain text, on one line.
pub fn valid_question(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= MAX_QUESTION && !text.chars().any(hidden)
}

pub fn valid_goal(goal: &str) -> bool {
    !goal.trim().is_empty()
        && goal.len() <= MAX_GOAL
        && !goal.chars().any(|c| hidden(c) && c != '\n')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remark_quotes_exactly_the_lines_it_names() {
        let patch = "diff --git a/src/a.py b/src/a.py\n--- a/src/a.py\n+++ b/src/a.py\n@@ -1,3 +1,4 @@ def f():\n one\n-two\n+2\n+2.5\n three\n@@ -10,2 +11 @@\n--- not a header\n last\n\\ No newline at end of file\ndiff --git a/gone b/gone\ndeleted file mode 100644\n--- a/gone\n+++ /dev/null\n@@ -1 +0,0 @@\n-bye\n";
        let at = |path: &str, line, lines, removed| Remark {
            path: path.into(),
            line,
            lines,
            removed,
            text: "Why?".into(),
        };
        let q = |r: &Remark| quoted(patch, r);
        assert_eq!(q(&at("src/a.py", 2, 2, false)).as_deref(), Some("2\n2.5"));
        assert_eq!(q(&at("src/a.py", 2, 1, true)).as_deref(), Some("two"));
        assert_eq!(q(&at("src/a.py", 4, 1, false)).as_deref(), Some("three"));
        // A removed line that begins with two dashes is still a line.
        assert_eq!(
            q(&at("src/a.py", 10, 1, true)).as_deref(),
            Some("-- not a header")
        );
        assert_eq!(q(&at("gone", 1, 1, true)).as_deref(), Some("bye"));
        // Lines the change does not show, or not all of them, are refused.
        for bad in [
            at("src/a.py", 1, 1, true),
            at("src/a.py", 4, 3, false),
            at("src/a.py", 0, 1, false),
            at("src/a.py", 1, 0, false),
            at("src/a.py", u32::MAX, 2, false),
            at("other", 1, 1, false),
        ] {
            assert_eq!(q(&bad), None, "{bad:?}");
        }
        let said = quote(patch, &[at("src/a.py", 2, 2, false)]).unwrap();
        assert_eq!(
            with_remarks(" Shorter. ", &said),
            "Shorter.\n\nAbout src/a.py, lines 2 to 3:\n> 2\n> 2.5\nWhy?"
        );
        assert!(quote(patch, &[at("../a", 1, 1, false)]).is_err());
        assert!(quote(patch, &vec![at("src/a.py", 2, 1, false); MAX_REMARKS + 1]).is_err());
    }

    #[test]
    fn parts_are_a_few_plain_lines_that_each_differ() {
        let parts = |all: &[&str]| all.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>();
        let ok = |all: &[&str], most| validate_parts(&parts(all), most).is_ok();
        assert!(ok(&["Add triple.", "Add quadruple."], 2));
        assert!(ok(&[], 0));
        assert!(!ok(&["Add triple.", "Add quadruple."], 1));
        let nine: Vec<String> = (0..9).map(|n| format!("Part {n}.")).collect();
        assert!(validate_parts(&nine[..8], 20).is_ok());
        assert!(validate_parts(&nine, 20).is_err());
        let (fits, long) = ("x".repeat(400), "x".repeat(401));
        assert!(ok(&[&fits], 8));
        for bad in [
            "",
            " ",
            " Lead",
            "Trail ",
            "Two\nlines",
            "Hid\u{202e}den",
            &long,
        ] {
            assert!(!ok(&[bad], 8), "{bad:?}");
        }
        assert!(!ok(&["Same.", "Other.", "Same."], 8));
    }

    #[test]
    fn rules_cover_a_path_and_everything_beneath_it() {
        assert!(covers("tests", "tests"));
        assert!(covers("tests", "tests/unit/a.rs"));
        assert!(!covers("tests", "tests2/a.rs"));
        assert!(!covers("tests/a.rs", "tests/a.rs.bak"));
        assert!(!covers("src/lib.rs", "src"));
    }

    #[test]
    fn criteria_and_policy_are_bounded() {
        let good = Criteria {
            looks: vec![],
            schema: CRITERIA_SCHEMA.into(),
            statement: "Doubling saturates at the largest value.".into(),
            expect: vec![Expect {
                check: "unit".into(),
                before: Before::Fails,
            }],
            tests: vec![Edit::Write {
                path: "tests/saturate.py".into(),
                text: "assert True\n".into(),
                executable: None,
            }],
            protect: vec!["tests".into()],
        };
        assert_eq!(validate_criteria(&good), Ok(()));
        type Spoil = Box<dyn Fn(&mut Criteria)>;
        let cases: Vec<Spoil> = vec![
            Box::new(|c| c.schema = "formation.criteria/2".into()),
            Box::new(|c| c.statement = "  ".into()),
            Box::new(|c| c.expect.clear()),
            Box::new(|c| c.expect.push(c.expect[0].clone())),
            Box::new(|c| c.expect[0].check = "Unit Tests".into()),
            Box::new(|c| c.protect.push("../outside".into())),
            Box::new(|c| {
                c.tests = vec![Edit::Write {
                    path: ".git/hooks/pre-commit".into(),
                    text: String::new(),
                    executable: None,
                }]
            }),
        ];
        for (i, spoil) in cases.iter().enumerate() {
            let mut c = good.clone();
            spoil(&mut c);
            assert!(validate_criteria(&c).is_err(), "case {i}");
        }
        assert_eq!(validate_policy(&Policy::default()), Ok(()));
        for attempts in [0, 9] {
            let policy = Policy {
                attempts,
                ..Default::default()
            };
            assert!(validate_policy(&policy).is_err());
        }
        assert!(valid_label("role: reviewer") && !valid_label(" padded") && !valid_label(""));
        assert!(valid_goal("Make doubling safe.\nKeep the API.") && !valid_goal("\u{202e}"));
        for stage in Stage::ALL {
            assert_eq!(Stage::parse(stage.code()), Some(stage));
        }
        for state in RunState::ALL {
            assert_eq!(RunState::parse(state.code()), Some(state));
        }
    }

    fn runner() -> Runner {
        let root = format!("/nix/store/{}-cargo-1.99.1", "a".repeat(32));
        Runner {
            schema: RUNNER_SCHEMA.into(),
            path: vec![format!("{root}/bin")],
            roots: vec![root],
            env: BTreeMap::from([("CARGO_NET_OFFLINE".into(), "true".into())]),
            files: BTreeMap::from([(".cargo/config.toml".into(), "[net]\n".into())]),
            modules: String::new(),
            checks: vec![Check {
                look: None,
                name: "unit-tests".into(),
                argv: vec!["cargo".into(), "test".into(), "--offline".into()],
                folder: String::new(),
                cache: Cache::Fresh,
                limits: Limits {
                    seconds: 600,
                    memory_mib: 4096,
                    tasks: 512,
                    cpus: 8,
                    output_kib: 4096,
                    disk_mib: 4096,
                },
            }],
        }
    }

    #[test]
    fn runners_name_whole_store_paths_and_bare_programs() {
        assert_eq!(validate_runner(&runner()), Ok(()));
        assert_eq!(runner().reads(), "They can read 1 store path.");
        type Spoil = Box<dyn Fn(&mut Runner)>;
        let cases: Vec<Spoil> = vec![
            Box::new(|r| r.schema = "formation.runner/2".into()),
            Box::new(|r| r.roots = vec![]),
            Box::new(|r| r.roots.push("/home/someone".into())),
            Box::new(|r| r.roots.push("/".into())),
            Box::new(|r| r.roots.push("/etc".into())),
            Box::new(|r| r.roots.push("/usr/".into())),
            Box::new(|r| r.roots.push("/usr/../home".into())),
            Box::new(|r| r.roots.push("/home/someone/.rustup".into())),
            Box::new(|r| r.roots.push("/home/someone/.rustup/toolchains".into())),
            Box::new(|r| r.roots.push("/home/someone/.rustup/toolchains/..".into())),
            Box::new(|r| r.roots.push("/home/a:b/.rustup/toolchains/stable".into())),
            Box::new(|r| {
                r.roots
                    .push("/home/someone/workbench/packages/other".into())
            }),
            Box::new(|r| r.roots.push("/nix/store/abc/bin".into())),
            Box::new(|r| r.roots.push("/nix/store/..".into())),
            Box::new(|r| r.roots.push(r.roots[0].clone())),
            Box::new(|r| r.path = vec!["/usr/bin".into()]),
            Box::new(|r| r.path = vec![format!("{}/../../etc", r.roots[0])]),
            Box::new(|r| r.path = vec![format!("{}x/bin", r.roots[0])]),
            Box::new(|r| drop(r.env.insert("PATH".into(), "/bin".into()))),
            Box::new(|r| drop(r.env.insert("1X".into(), "v".into()))),
            Box::new(|r| drop(r.env.insert("A B".into(), "v".into()))),
            Box::new(|r| drop(r.files.insert("../escape".into(), "x".into()))),
            Box::new(|r| r.checks = vec![]),
            Box::new(|r| r.checks.push(r.checks[0].clone())),
            Box::new(|r| r.checks[0].name = "Unit Tests".into()),
            Box::new(|r| r.checks[0].argv = vec![]),
            Box::new(|r| r.checks[0].argv[0] = "/bin/sh".into()),
            Box::new(|r| r.checks[0].argv[0] = "../sh".into()),
            Box::new(|r| r.checks[0].argv[0] = "-c".into()),
            Box::new(|r| r.checks[0].folder = "../outside".into()),
            Box::new(|r| r.checks[0].limits.seconds = 0),
            Box::new(|r| r.checks[0].limits.memory_mib = 1),
            Box::new(|r| r.checks[0].limits.tasks = 100_000),
        ];
        for root in [
            "/usr",
            "/home/someone/.rustup/toolchains/stable-x86_64-unknown-linux-gnu",
            "/home/someone/.nvm/versions/node/v24.1.0",
            "/home/someone/.local/share/uv/python/cpython-3.13.1-linux-x86_64-gnu",
            "/home/someone/.local/share/formation/workbench/packages/formation-1-crates-ab",
        ] {
            let mut r = runner();
            r.roots = vec![root.into()];
            r.path = vec![format!("{root}/bin")];
            assert_eq!(validate_runner(&r), Ok(()), "{root}");
            assert!(!r.reads().contains("store path"), "{root}");
        }
        for (i, spoil) in cases.iter().enumerate() {
            let mut r = runner();
            spoil(&mut r);
            assert!(validate_runner(&r).is_err(), "case {i}");
        }
    }

    #[test]
    fn a_computer_is_named_without_options_or_shell_text() {
        let good = Reach {
            name: "Tower 2".into(),
            host: "tower.lan".into(),
            user: "_build".into(),
            port: 22,
            key_file: "/home/me/.ssh/id formation".into(),
            program: "/nix/store/abc-formation-local-0.1.0/bin/formation-local".into(),
        };
        assert_eq!(validate_reach(&good), Ok(()));
        for host in ["192.0.2.7", "::1", "fe80::1"] {
            let host = host.into();
            assert_eq!(
                validate_reach(&Reach {
                    host,
                    ..good.clone()
                }),
                Ok(())
            );
        }
        type Spoil = fn(&mut Reach);
        let cases: [Spoil; 14] = [
            |r| r.name = String::new(),
            |r| r.name = "../x".into(),
            |r| r.host = "-oProxyCommand=sh".into(),
            |r| r.host = "me@tower".into(),
            |r| r.host = "tower;sh".into(),
            |r| r.host = String::new(),
            |r| r.user = "-l".into(),
            |r| r.user = "a b".into(),
            |r| r.port = 0,
            |r| r.key_file = "~/.ssh/id".into(),
            |r| r.key_file = "/keys/%h".into(),
            |r| r.program = "formation-local".into(),
            |r| r.program = "/bin/sh -c true".into(),
            |r| r.program = "/opt/../bin/$(id)".into(),
        ];
        for (i, spoil) in cases.iter().enumerate() {
            let mut r = good.clone();
            spoil(&mut r);
            assert!(validate_reach(&r).is_err(), "case {i}");
        }
    }

    #[test]
    fn outcomes_round_trip_through_their_codes() {
        for outcome in Outcome::ALL {
            assert_eq!(Outcome::parse(outcome.code()), Some(outcome));
            assert_eq!(
                serde_json::to_string(&outcome).unwrap(),
                format!("\"{}\"", outcome.code())
            );
        }
        assert_eq!(Outcome::parse("skipped"), None);
    }

    fn write(path: &str, text: &str) -> Edit {
        Edit::Write {
            path: path.into(),
            text: text.into(),
            executable: None,
        }
    }

    fn change(edits: Vec<Edit>) -> Change {
        Change {
            schema: CHANGE_SCHEMA.into(),
            parent: "a".repeat(40),
            summary: "Tighten the parser".into(),
            edits,
        }
    }

    #[test]
    fn branches_have_plain_names() {
        let id = "0123456789abcdef0123456789abcdef";
        for goal in [
            "Add a triple function.",
            "../../etc --force",
            "\u{e9}\u{e9}",
            &"long ".repeat(80),
        ] {
            let name = branch_for(goal, id);
            assert!(valid_branch(&name) && name.len() < 64, "{name}");
        }
        assert_eq!(
            branch_for("Add a triple function.", id),
            "formation/add-a-triple-function-01234567"
        );
        for bad in [
            "", "HEAD", "a b", "a..b", "/a", "a/", "a//b", "-a", "a/.b", "a.lock", "a~1", "a:b",
            "a@{0}", "a.",
        ] {
            assert!(!valid_branch(bad), "{bad}");
        }
    }

    #[test]
    fn a_replaced_passage_occurs_exactly_once() {
        let part = |find: &str, with: &str| Part {
            find: find.into(),
            with: with.into(),
        };
        let swap = |text: &str, parts: &[Part]| swap("a.rs", text, parts);
        // Later parts see what earlier ones left.
        assert_eq!(
            swap("one two", &[part("one", "two é"), part("two é two", "x")]),
            Ok("x".into())
        );
        // Text that is put in is never read as a pattern.
        assert_eq!(swap("a.b", &[part(".b", "$0")]), Ok("a$0".into()));
        for (text, find, why) in [
            ("one", "two", "not in the file"),
            ("one one", "one", "more than once"),
            ("aaa", "aa", "more than once"),
            ("a\r\nb", "a\nb", "not in the file"),
        ] {
            assert!(swap(text, &[part(find, "")]).unwrap_err().contains(why));
        }
    }

    #[test]
    fn paths_stay_inside_the_copy() {
        for good in [
            "a",
            "src/main.rs",
            "docs/a b/c.md",
            ".github/x.yml",
            "a/.gitignore",
        ] {
            assert!(valid_path(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "/etc/passwd",
            "a//b",
            "a/",
            "./a",
            "a/../b",
            "..",
            ".git/config",
            "a/.GIT/hooks/x",
            "a/.git./x",
            "a/.git /x",
            "GIT~1/config",
            "a\\b",
            "a\"b",
            "a/\u{202e}b",
            "a/ b",
            "a\nb",
        ] {
            assert!(valid_path(bad).is_err(), "{bad:?}");
        }
        assert!(valid_path(&"a/".repeat(600)).is_err());
        assert!(valid_folder("").is_ok() && valid_folder("../x").is_err());
    }

    #[test]
    fn changes_are_bounded_and_unambiguous() {
        assert!(validate_change(&change(vec![write("a.rs", "fn a() {}\n")])).is_ok());
        let mut c = change(vec![write("a.rs", "x")]);
        c.schema = "formation.change/2".into();
        assert!(validate_change(&c).is_err());
        let mut c = change(vec![write("a.rs", "x")]);
        c.parent = "HEAD".into();
        assert!(validate_change(&c).is_err());
        for summary in ["", " padded", "two\nlines", &"x".repeat(201)] {
            let mut c = change(vec![write("a.rs", "x")]);
            c.summary = summary.into();
            assert!(validate_change(&c).is_err(), "{summary:?}");
        }
        assert!(validate_change(&change(vec![])).is_err());
        assert!(validate_change(&change(vec![write("a", "1"), write("a", "2")])).is_err());
        assert!(
            validate_change(&change(vec![
                write("a", "1"),
                write("a-b", "2"),
                write("a/b", "3")
            ]))
            .is_err()
        );
        assert!(
            validate_change(&change(vec![
                write("a", "1"),
                Edit::Delete {
                    path: "../b".into()
                }
            ]))
            .is_err()
        );
        assert!(validate_change(&change(vec![write("a", "bidi \u{202e} text")])).is_err());
        assert!(validate_change(&change(vec![write("a", "tab\tand\r\nline")])).is_ok());
        assert!(
            validate_change(&change(vec![write("a", &"x".repeat(MAX_FILE_BYTES + 1))])).is_err()
        );
        let many = (0..=MAX_EDITS)
            .map(|i| write(&format!("f{i}"), "x"))
            .collect();
        assert!(validate_change(&change(many)).is_err());
    }

    #[test]
    fn unknown_fields_and_edits_are_refused() {
        let ok = r#"{"v":1,"action":{"action":"apply","space":"s","change":{"schema":"formation.change/1","parent":"p","summary":"s","edits":[{"edit":"delete","path":"a"}]}}}"#;
        assert!(serde_json::from_str::<Request>(ok).is_ok());
        for bad in [
            ok.replace(r#""edit":"delete""#, r#""edit":"run""#),
            ok.replace(r#""path":"a""#, r#""path":"a","command":"sh""#),
            ok.replace(r#""summary":"s""#, r#""summary":"s","mode":"777""#),
        ] {
            assert!(serde_json::from_str::<Request>(&bad).is_err(), "{bad}");
        }
    }
}
