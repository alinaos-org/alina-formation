//! The development workbench. A project links one source repository and
//! Formation changes private copies only. Each copy starts at a pinned commit.
//! Every accepted change is a checkpoint with one exact parent. Nothing in
//! this contract dispatches a model, spends, publishes or writes the checkout.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VERSION: u8 = 1;
pub const RUNNER_SCHEMA: &str = "formation.runner/1";
/// Bytes of combined output kept with each result. The rest is counted only.
pub const OUTPUT_TAIL: usize = 64 * 1024;
pub const CHANGE_SCHEMA: &str = "formation.change/1";
pub const MAX_EDITS: usize = 64;
pub const MAX_FILE_BYTES: usize = 1024 * 1024;
pub const MAX_CHANGE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_PATCH_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_SPACES: usize = 8;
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
}

impl Edit {
    pub fn path(&self) -> &str {
        match self {
            Self::Write { path, .. } | Self::Delete { path } => path,
        }
    }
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
    Unlink {
        project: i64,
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
    /// The owner's grant of exact commands. No change or model reply can
    /// alter it. `previous` is the revision the owner last saw, 0 for none.
    SaveRunner {
        project: i64,
        previous: i64,
        runner: Box<Runner>,
    },
    /// Resolve named programs on the worker's search path and list the Nix
    /// store paths they need. Nothing is saved or run in the project.
    Toolchain {
        programs: Vec<String>,
        #[serde(default)]
        extra: Vec<String>,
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
}

/// Everything a check may see besides the copy: read-only store paths, a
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
    pub started: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished: Option<i64>,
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
    Desk {
        project: i64,
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        repository: Option<Repository>,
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
}

/// Newline-delimited output. `say` is one short sentence suitable for speech
/// or a compact card. It never contains source text, paths outside the copy or
/// identifiers that must be read aloud to continue.
#[derive(Serialize, Deserialize)]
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
        if let Edit::Write { text, .. } = edit {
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
        || !runner.roots.iter().all(|r| store_path(r))
    {
        return Err("A runner lists between 1 and 4096 whole Nix store paths.");
    }
    let mut roots: Vec<&str> = runner.roots.iter().map(String::as_str).collect();
    roots.sort_unstable();
    if roots.windows(2).any(|w| w[0] == w[1]) {
        return Err("A runner lists each store path once.");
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
        return Err("Each search path entry is a folder inside a listed store path.");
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
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runner() -> Runner {
        let root = format!("/nix/store/{}-cargo-1.99.1", "a".repeat(32));
        Runner {
            schema: RUNNER_SCHEMA.into(),
            path: vec![format!("{root}/bin")],
            roots: vec![root],
            env: BTreeMap::from([("CARGO_NET_OFFLINE".into(), "true".into())]),
            files: BTreeMap::from([(".cargo/config.toml".into(), "[net]\n".into())]),
            checks: vec![Check {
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
        type Spoil = Box<dyn Fn(&mut Runner)>;
        let cases: Vec<Spoil> = vec![
            Box::new(|r| r.schema = "formation.runner/2".into()),
            Box::new(|r| r.roots = vec![]),
            Box::new(|r| r.roots.push("/home/someone".into())),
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
        for (i, spoil) in cases.iter().enumerate() {
            let mut r = runner();
            spoil(&mut r);
            assert!(validate_runner(&r).is_err(), "case {i}");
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
