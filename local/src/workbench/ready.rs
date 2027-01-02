//! What this computer and profile still need before a run can go from a goal
//! to a verified change. It reads folders and the ledger, and asks Ollama on
//! this computer which models it has. It starts no client, contacts nobody
//! else and never opens a credential file.
use super::{agents, gitbox::Call, own, runner};
use crate::{Result, Store, bench::*, meter};
use rusqlite::Connection;
use std::{fs, os::unix::fs::MetadataExt, path::Path};

fn program(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0)
}

fn on_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path)
            .filter(|dir| dir.is_absolute())
            .any(|dir| program(&dir.join(name)))
    })
}

fn item(key: &str, title: &str, done: bool, detail: &str, command: &str) -> Need {
    Need {
        key: key.into(),
        title: title.into(),
        done,
        detail: detail.into(),
        command: if done { "" } else { command }.into(),
    }
}

/// Claude Code uses its own profile, so its sign-in never mixes with the
/// owner's other sessions.
fn claude(root: &Path) -> Need {
    let (link, known) = (
        root.join("claude/claude"),
        root.join("claude/config/.credentials.json").is_file(),
    );
    let (done, detail) = match (program(&link), known) {
        (true, true) => (
            true,
            "Claude Code is connected. Formation checks the sign-in again before each request.",
        ),
        (true, false) => (
            false,
            "Claude Code was found and has no sign-in for Formation yet.",
        ),
        (false, _) if link.is_symlink() => (
            false,
            "Claude Code moved, as it does after an update. Connect it again.",
        ),
        (false, _) => (
            false,
            "Connect Claude Code to use your Claude subscription.",
        ),
    };
    item(
        "claude",
        "Claude Code",
        done,
        detail,
        "formation-claude connect",
    )
}

/// Whether a subscription client is installed and has a sign-in kept for
/// Formation. The client checks that sign-in again before each request.
pub(super) fn connected(root: &Path, client: Client) -> bool {
    match client {
        Client::Claude => claude(root).done,
        Client::Codex => on_path("codex") && root.join("codex/auth.json").is_file(),
        Client::Gemini => on_path("agy") && root.join("antigravity/.gemini").is_dir(),
        Client::Grok => on_path("grok") && root.join("grok/config/auth.json").is_file(),
        _ => false,
    }
}

/// Ubuntu lets a program set up a sandbox only when a rule of the system names
/// it. The download's own installer adds that rule. Returns its command, or
/// nothing where that would not help.
fn allow_sandbox() -> Option<String> {
    let limited = fs::read_to_string("/proc/sys/kernel/apparmor_restrict_unprivileged_userns")
        .is_ok_and(|v| v.trim() == "1");
    let own = std::env::current_exe().ok()?;
    let installer = own.parent()?.parent()?.join("install.sh");
    if !limited || installer.starts_with("/usr") || !program(&installer) {
        return None;
    }
    let name = installer.to_str()?;
    let quoted = if name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
    {
        name.to_owned()
    } else {
        format!("'{}'", name.replace('\'', "'\\''"))
    };
    Some(format!("sudo {quoted} --system"))
}

pub(super) fn ready(db: &Connection) -> Result<View> {
    let root = Store::private_root()?;
    let sandbox = Call::new(&["version"]).run().is_ok();
    let manager = runner::contained();
    let allow = if sandbox { None } else { allow_sandbox() };
    let (linked, granted): (i64, i64) = db.query_row(
        "SELECT (SELECT count(*) FROM links),
           (SELECT count(*) FROM links l JOIN runners r ON r.project=l.project)",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    // A profile with no library yet has no accounts either.
    let api = matches!(meter::accounts(), Ok(View::Accounts { accounts, .. })
        if accounts.iter().any(|a| a.enabled && a.blocked.is_empty()));
    let codex = connected(&root, Client::Codex);
    let grok = connected(&root, Client::Grok);
    let claude = claude(&root);
    let own = own::models();
    let agents = agents::all(db)?;
    let agent = agents.iter().any(|a| a.here);
    let answers = claude.done || codex || grok || api || own.is_ok() || agent;
    let mut needs = vec![
        item(
            "computer",
            "This computer",
            sandbox && manager,
            match (sandbox, manager) {
                (false, _) if allow.is_some() => {
                    "This system lets Formation set up its sandbox only once it is installed for everyone."
                }
                (true, true) => "Checks can run here with no network and with enforced limits.",
                (false, _) => {
                    "Checks need Linux user namespaces, and this computer does not allow them."
                }
                (true, false) => {
                    "Checks need a systemd user session to enforce limits, and none was found."
                }
            },
            match &allow {
                Some(command) => command,
                None if sandbox => "loginctl enable-linger",
                None => "",
            },
        ),
        item(
            "repository",
            "A linked repository",
            linked > 0,
            if linked > 0 {
                "A project is linked to its repository."
            } else {
                "Choose the folder of a Git repository you want to improve."
            },
            "",
        ),
        item(
            "checks",
            "Checks you allow",
            granted > 0,
            if granted > 0 {
                "A linked project has checks Formation may run."
            } else {
                "Allow the build and test commands that prove a change works."
            },
            "",
        ),
        item(
            "model",
            "Someone to answer",
            answers,
            if answers {
                "Formation has a model to ask once you say so."
            } else {
                "Connect a subscription client, turn on an API account, or start Ollama with a model."
            },
            if answers {
                ""
            } else {
                "formation-claude connect"
            },
        ),
    ];
    let next = needs.iter().find(|n| !n.done).map(|n| n.detail.clone());
    // Each route by name. None of these is needed once another one works.
    needs.push(claude);
    needs.push(item(
        "codex",
        "Codex",
        codex,
        if codex {
            "Codex is installed and has a sign-in for Formation."
        } else if on_path("codex") {
            "Codex is installed and has no sign-in for Formation yet."
        } else {
            "Codex was not found."
        },
        if on_path("codex") {
            "formation-codex login"
        } else {
            ""
        },
    ));
    needs.push(item(
        "grok",
        "Grok Build",
        grok,
        if grok {
            "Grok Build is installed and has a sign-in for Formation. One plan offers models of several makers."
        } else if on_path("grok") {
            "Grok Build is installed and has no sign-in for Formation yet."
        } else {
            "Grok Build was not found."
        },
        if on_path("grok") {
            "formation-grok connect"
        } else {
            ""
        },
    ));
    needs.push(item(
        "api",
        "API accounts",
        api,
        if api {
            "An API account is on, under the monthly ceiling you set."
        } else {
            "No API account is on. Each request to one costs money."
        },
        "",
    ));
    needs.push(item(
        "ollama",
        "A model on this computer",
        own.is_ok(),
        &match own {
            Ok(models) if models.len() == 1 => format!("Ollama has {}.", models[0]),
            Ok(models) => format!("Ollama has {} models.", models.len()),
            Err(_) => "Ollama has no model to offer here. It is optional.".into(),
        },
        "",
    ));
    // Most people need none, so one is named only once it is there.
    if let Some(first) = agents.first() {
        needs.push(item(
            "agent",
            "Another coding agent",
            agent,
            &match agents.len() {
                _ if !agent => "The program of no agent you added is where it was.".into(),
                1 => format!("{} can answer when you name it.", first.agent.name),
                n => format!("{n} agents can answer when you name them."),
            },
            "formation agent",
        ));
    }
    Ok(View::Ready { needs, next })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn a_client_is_connected_only_with_a_program_and_a_sign_in() {
        let root = std::env::temp_dir().join(format!("formation-ready-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("claude/config")).unwrap();
        assert!(claude(&root).detail.starts_with("Connect Claude Code"));
        symlink(root.join("client"), root.join("claude/claude")).unwrap();
        assert!(claude(&root).detail.contains("moved"));
        fs::write(root.join("client"), "").unwrap();
        fs::set_permissions(root.join("client"), fs::Permissions::from_mode(0o700)).unwrap();
        let found = claude(&root);
        assert!(!found.done && found.command == "formation-claude connect");
        fs::write(root.join("claude/config/.credentials.json"), "").unwrap();
        let found = claude(&root);
        assert!(found.done && found.command.is_empty());
        fs::remove_dir_all(&root).unwrap();
    }
}
