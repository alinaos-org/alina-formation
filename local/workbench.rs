//! The development workbench. A project links one source repository and
//! Formation changes private copies only. Each copy starts at a pinned commit.
//! Every accepted change is a checkpoint with one exact parent. Nothing in
//! this contract dispatches a model, spends, publishes or writes the checkout.
use serde::{Deserialize, Serialize};

pub const VERSION: u8 = 1;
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
}

/// Newline-delimited output. `say` is one short sentence suitable for speech
/// or a compact card. It never contains source text, paths outside the copy or
/// identifiers that must be read aloud to continue.
#[derive(Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    View { v: u8, say: String, view: Box<View> },
    Error { message: String },
}

fn hidden(c: char) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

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
