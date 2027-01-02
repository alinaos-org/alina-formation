//! The official interactive client owns sign-in and generation. Only a local
//! status check and a bounded read of one explicitly selected session run here.
use crate::{Result, subscriptions::valid_uuid};
use serde_json::Value;
use std::{
    env, fs,
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const SETUP: &str = "Set up the personal Claude Code client with formation-claude connect first";
const MOVED: &str = "Claude Code moved, as it does after an update. Run formation-claude connect to connect the installed one. Your sign-in is kept.";
const LOGIN: &str = "Use formation-claude login with a personal Claude subscription";
const INVALID: &str = "Choose one finished, text-only Claude Code session with this exact question and no tool actions";

fn directory(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path).map_err(|_| SETUP)?;
    if !meta.is_dir() || meta.mode() & 0o022 != 0 {
        return Err(SETUP.into());
    }
    Ok(())
}

pub fn check() -> Result<PathBuf> {
    Ok(check_account(false)?.home)
}

// In-memory comparison only. Never derive Debug or serialize these fields.
#[derive(PartialEq)]
pub struct Account {
    pub home: PathBuf,
    identity: Option<(String, String, String)>,
}
pub fn check_account(require_plan: bool) -> Result<Account> {
    let home = crate::store::ProfileHandle::Claude
        .directory()
        .map_err(|_| SETUP)?;
    let config = home.join("config");
    for path in [&home, &config] {
        directory(path)?;
        if fs::symlink_metadata(path)?.mode() & 0o077 != 0 {
            return Err(SETUP.into());
        }
    }
    let cli = home.join("claude");
    if !cli.is_symlink() || !fs::read_link(&cli)?.is_absolute() {
        return Err(SETUP.into());
    }
    if !cli.exists() {
        return Err(MOVED.into());
    }
    let path = env::var_os("PATH").ok_or(SETUP)?;
    let mut child = Command::new(crate::native::TIMEOUT)
        .args([
            "-k",
            "2",
            "12",
            crate::native::unshare(),
            "-Un",
            "--map-current-user",
            "--keep-caps",
        ])
        .arg(cli)
        .args(["auth", "status", "--json"])
        .env_clear()
        .env(
            "PATH",
            env::join_paths(env::split_paths(&path).filter(|p| p.is_absolute()))?,
        )
        .env("HOME", &home)
        .env("CLAUDE_CONFIG_DIR", &config)
        .current_dir("/")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut data = Vec::new();
    let result = child
        .stdout
        .take()
        .unwrap()
        .take(65537)
        .read_to_end(&mut data);
    let exit = child.wait()?;
    if result.is_err() || data.len() > 65536 || !matches!(exit.code(), Some(0 | 1)) {
        return Err(
            "Claude Code status unavailable. Check the installation and Linux network namespaces."
                .into(),
        );
    }
    let status: Value = serde_json::from_slice(&data).map_err(|_| SETUP)?;
    if let Some(expiry) = status.get("loginExpiresAt").filter(|v| !v.is_null()) {
        let valid = rusqlite::Connection::open_in_memory()?.query_row(
            "SELECT coalesce(unixepoch(?1) > unixepoch('now'),0)",
            [expiry.as_str().ok_or(LOGIN)?],
            |r| r.get::<_, bool>(0),
        )?;
        if !valid {
            return Err(LOGIN.into());
        }
    }
    if require_plan && !matches!(status["subscriptionType"].as_str(), Some("pro" | "max")) {
        return Err("Check your Claude Pro or Max subscription before sending.".into());
    }
    if !exit.success()
        || status["loggedIn"] != true
        || status["authMethod"] != "claude.ai"
        || status["apiProvider"] != "firstParty"
        || status["configDirectory"].as_str().map(Path::new) != Some(&config)
    {
        return Err(LOGIN.into());
    }
    let identity = if require_plan {
        let field = |key: &str| {
            status[key]
                .as_str()
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
                .ok_or(LOGIN)
        };
        Some((field("email")?, field("orgId")?, field("subscriptionType")?))
    } else {
        None
    };
    Ok(Account { home, identity })
}

pub fn read(id: &str, prompt: &str) -> Result<(String, String)> {
    if !valid_uuid(id) {
        return Err("Enter a Claude Code session UUID".into());
    }
    let home = check()?;
    let work = home.join("work");
    directory(&work)?;
    let projects = home.join("config/projects");
    let slug: String = work
        .to_str()
        .ok_or(SETUP)?
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let folder = projects.join(slug);
    directory(&projects)?;
    directory(&folder)?;
    let path = folder.join(format!("{id}.jsonl"));
    let meta = fs::symlink_metadata(&path)
        .map_err(|_| "No matching Claude Code session in the dedicated profile")?;
    if !meta.is_file() || meta.nlink() != 1 || meta.len() > 4 * 1024 * 1024 {
        return Err(INVALID.into());
    }
    let file = fs::File::open(path)?;
    let opened = file.metadata()?;
    if opened.dev() != meta.dev() || opened.ino() != meta.ino() {
        return Err(INVALID.into());
    }
    let mut data = Vec::new();
    file.take(4 * 1024 * 1024 + 1).read_to_end(&mut data)?;
    if data.len() as u64 != meta.len() {
        return Err(INVALID.into());
    }
    extract(&data, id, prompt, &work)
}

fn extract(data: &[u8], id: &str, prompt: &str, work: &Path) -> Result<(String, String)> {
    let mut login_route = false;
    let mut asked = false;
    let mut answer = None;
    let mut response_id = None;
    for line in data.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        let entry: Value = serde_json::from_slice(line).map_err(|_| INVALID)?;
        if entry.get("sessionId").is_some_and(|v| v != id) || entry["isSidechain"] == true {
            return Err(INVALID.into());
        }
        let kind = entry["type"].as_str().ok_or(INVALID)?;
        match kind {
            "user" | "assistant" => {
                if entry["sessionId"] != id
                    || entry["cwd"].as_str().map(Path::new) != Some(work)
                    || entry["isMeta"] == true
                    || entry["isApiErrorMessage"] == true
                    || entry["message"]["role"] != kind
                    || answer.is_some()
                {
                    return Err(INVALID.into());
                }
            }
            "api-request-route" => {
                // Claude Code 2.1.351 records the source category, separate
                // from the current login reported by auth status.
                if entry["provider"] != "anthropic" || entry["credential"] != "login" {
                    return Err(INVALID.into());
                }
                login_route = true;
                continue;
            }
            "attachment" => match entry["attachment"]["type"].as_str() {
                Some(
                    "environment" | "model" | "session_context" | "date" | "prompt_snapshot"
                    | "credential_org",
                ) => {
                    continue;
                }
                _ => return Err(INVALID.into()),
            },
            // Signed-in Claude Code writes additional session bookkeeping.
            // Never copy these records or organization metadata into the comparison.
            "session-owner"
            | "data-flow-records"
            | "queue-operation"
            | "atis-latch"
            | "api-request-shape"
            | "api-request-blob"
            | "api-request"
            | "last-prompt"
            | "cost-state"
            | "file-history-snapshot"
            | "mode"
            | "permission-mode"
            | "custom-title"
            | "ai-title"
            | "agent-name"
            | "summary-note"
            | "pr-link"
            | "worktree-state" => continue,
            "system"
                if matches!(
                    entry["subtype"].as_str(),
                    Some("turn_duration" | "stop_hook_summary")
                ) =>
            {
                continue;
            }
            _ => return Err(INVALID.into()),
        }
        let message = &entry["message"];
        let content = &message["content"];
        if kind == "user" {
            let text = match content.as_array().map(Vec::as_slice) {
                Some([part]) if part["type"] == "text" => part["text"].as_str(),
                _ => content.as_str(),
            };
            if asked || text != Some(prompt) {
                return Err(INVALID.into());
            }
            asked = true;
            continue;
        }
        let mid = message["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(INVALID)?;
        if !asked || response_id.as_deref().is_some_and(|other| other != mid) {
            return Err(INVALID.into());
        }
        response_id = Some(mid.to_owned());
        let mut text = String::new();
        for block in content.as_array().ok_or(INVALID)? {
            match block["type"].as_str() {
                Some("thinking" | "redacted_thinking") => (),
                Some("text") => text.push_str(block["text"].as_str().ok_or(INVALID)?),
                _ => return Err(INVALID.into()),
            }
        }
        if message["stop_reason"] == "end_turn" && !text.trim().is_empty() {
            let model = message["model"]
                .as_str()
                .filter(|v| v.starts_with("claude-"))
                .ok_or(INVALID)?;
            answer = Some((model.to_owned(), text))
        } else if !text.is_empty() || !message["stop_reason"].is_null() {
            return Err(INVALID.into());
        }
    }
    if !login_route {
        return Err(INVALID.into());
    }
    answer.ok_or_else(|| INVALID.into())
}
