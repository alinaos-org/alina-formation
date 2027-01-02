//! Going on without a window: the owner may ask this computer's own service
//! manager to wake Formation every quarter of an hour. Each time it does what
//! the owner already started or approved, and otherwise ends at once. It
//! needs no daemon of Formation's own, and turning it off removes it.
use super::Store;
use crate::{Result, bench::Background};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const SERVICE: &str = "formation-queue.service";
const TIMER: &str = "formation-queue.timer";
const MARK: &str =
    "# Written by Formation. Turn it off in the queue, or with the background request.";
const PROGRAMS: &[&str] = &["/run/current-system/sw/bin", "/usr/bin", "/bin"];
/// A check names a folder here. Units are then written to it and the service
/// manager is never asked, only noted, so a check cannot install anything.
const SYNTHETIC: &str = "FORMATION_SYNTHETIC_SERVICES";

fn folder() -> Result<PathBuf> {
    if let Some(dir) = env::var_os(SYNTHETIC) {
        return Ok(dir.into());
    }
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or("This computer names no settings folder for you.")?;
    Ok(config.join("systemd/user"))
}

fn manager(args: &[&str]) -> Result<()> {
    let refused = "This computer's service manager refused. Nothing runs in the background.";
    tell("systemctl", &[&["--user"], args].concat(), refused)
}

/// One call to the owner's desktop session.
pub(super) fn desktop(args: &[&str]) -> Result<()> {
    tell("busctl", args, "This desktop did not answer.")
}

/// One of this computer's own programs, never one from the owner's `PATH`.
pub(super) fn program(name: &str) -> Option<PathBuf> {
    PROGRAMS
        .iter()
        .map(|p| Path::new(p).join(name))
        .find(|p| p.exists())
}

/// In a check, note a request instead of making it.
pub(super) fn noted(request: &str) -> Result<bool> {
    let Some(dir) = env::var_os(SYNTHETIC) else {
        return Ok(false);
    };
    let mut log = fs::File::options()
        .append(true)
        .create(true)
        .open(PathBuf::from(dir).join("asked"))?;
    writeln!(log, "{request}")?;
    Ok(true)
}

/// In a check, what the outside would have answered.
pub(super) fn answer(name: &str) -> Result<Option<Vec<u8>>> {
    if !noted(&format!("ask {name}"))? {
        return Ok(None);
    }
    let dir = PathBuf::from(env::var_os(SYNTHETIC).unwrap_or_default());
    Ok(Some(fs::read(dir.join(name)).unwrap_or_default()))
}

fn tell(name: &str, args: &[&str], refused: &str) -> Result<()> {
    // The service manager's own calls are noted without its switch.
    if noted(&args.strip_prefix(&["--user"]).unwrap_or(args).join(" "))? {
        return Ok(());
    }
    let program = program(name).ok_or("This computer has no service manager Formation can use.")?;
    // SAFETY: a plain system call that cannot fail.
    let uid = unsafe { libc::getuid() };
    let done = Command::new(program)
        .env("XDG_RUNTIME_DIR", format!("/run/user/{uid}"))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !done.success() {
        return Err(refused.into());
    }
    Ok(())
}

/// The name this program is installed under, which an upgrade keeps, or the
/// program itself.
fn itself() -> Result<PathBuf> {
    let own = env::current_exe()?.canonicalize()?;
    let name = own.file_name().ok_or("This program has no name.")?;
    Ok(env::var_os("PATH")
        .into_iter()
        .flat_map(|p| env::split_paths(&p).collect::<Vec<_>>())
        .filter(|d| d.is_absolute() && !d.starts_with("/nix/store"))
        .map(|d| d.join(name))
        .find(|p| p.canonicalize().is_ok_and(|real| real == own))
        .unwrap_or(own))
}

/// One word of a unit file, where a few characters have a meaning of their own.
fn word(text: &str) -> Result<String> {
    if text.chars().any(char::is_control) {
        return Err("A folder name here holds characters a service cannot use.".into());
    }
    let text = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    Ok(format!("\"{text}\""))
}

fn units(program: &Path) -> Result<[(&'static str, String); 2]> {
    let program = program
        .to_str()
        .ok_or("This program's folder cannot be named.")?;
    if program.contains('$') {
        return Err("A folder name here holds characters a service cannot use.".into());
    }
    let mut environment = String::new();
    for name in ["PATH", "XDG_DATA_HOME"]
        .into_iter()
        .chain(crate::bench::TOOL_FOLDERS)
    {
        if let Ok(value) = env::var(name) {
            environment += &format!("Environment={}\n", word(&format!("{name}={value}"))?);
        }
    }
    let service = format!(
        "{MARK}
[Unit]
Description=Formation: go on with queued and repeated work

[Service]
Type=oneshot
ExecStart={} --workbench
StandardInput=data
StandardInputText={{\"v\":1,\"action\":{{\"action\":\"attend\"}}}}
StandardOutput=null
{environment}UMask=0077
Nice=10
IOSchedulingClass=idle
",
        word(program)?
    );
    let timer = format!(
        "{MARK}
[Unit]
Description=Formation: look for queued and repeated work

[Timer]
OnStartupSec=2min
OnCalendar=*:0/15
RandomizedDelaySec=30

[Install]
WantedBy=timers.target
"
    );
    Ok([(SERVICE, service), (TIMER, timer)])
}

/// What is installed. A file Formation did not write is never touched.
fn installed(path: &Path) -> Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
        Ok(meta) if !meta.is_file() || meta.len() > 64 * 1024 => {}
        Ok(_) => {
            let text = fs::read_to_string(path)?;
            if text.starts_with(MARK) {
                return Ok(Some(text));
            }
        }
    }
    Err("Another program or your own settings already define Formation's background service. Formation left it alone.".into())
}

pub(super) fn state() -> Background {
    let read = || -> Result<Background> {
        let dir = folder()?;
        let (service, timer) = (installed(&dir.join(SERVICE))?, installed(&dir.join(TIMER))?);
        let (Some(service), Some(_)) = (service, timer) else {
            return Ok(Background::default());
        };
        let there = service
            .lines()
            .find_map(|l| l.strip_prefix("ExecStart=\"")?.split('"').next())
            .is_some_and(|p| Path::new(&p.replace("%%", "%")).exists());
        Ok(Background {
            on: true,
            note: if there {
                String::new()
            } else {
                "The program it starts is gone, perhaps after an upgrade. Turn it off and on again."
                    .into()
            },
        })
    };
    read().unwrap_or_else(|e| Background {
        on: false,
        note: e.to_string(),
    })
}

pub(super) fn set(on: bool) -> Result<()> {
    let dir = folder()?;
    let paths = [dir.join(SERVICE), dir.join(TIMER)];
    for path in &paths {
        installed(path)?;
    }
    if !on {
        // Work in progress is not stopped by this. Stopping the queue does that.
        if paths[1].exists() {
            manager(&["disable", "--now", TIMER])?;
        }
        for path in &paths {
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        return manager(&["daemon-reload"]);
    }
    if env::var_os(SYNTHETIC).is_none() && !super::runner::contained() {
        return Err("This needs a service manager for your account, such as systemd.".into());
    }
    Store::private_root()?;
    fs::create_dir_all(&dir)?;
    for (name, text) in units(&itself()?)? {
        let new = dir.join(format!(".{name}.new"));
        let _ = fs::remove_file(&new);
        let mut file = fs::File::options()
            .write(true)
            .create_new(true)
            .mode(0o644)
            .open(&new)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&new, dir.join(name))?;
    }
    let started = manager(&["daemon-reload"]).and_then(|()| manager(&["enable", "--now", TIMER]));
    if started.is_err() {
        // Half of it would look as if it were on.
        for path in &paths {
            let _ = fs::remove_file(path);
        }
        let _ = manager(&["daemon-reload"]);
    }
    started
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_names_its_program_and_request_exactly() {
        assert_eq!(word("/a b/100%\"x").unwrap(), "\"/a b/100%%\\\"x\"");
        assert!(word("/a\nExecStart=/bin/sh").is_err());
        let [(_, service), (_, timer)] = units(Path::new("/opt/formation local")).unwrap();
        assert!(service.contains("ExecStart=\"/opt/formation local\" --workbench\n"));
        assert!(
            service.contains("StandardInputText={\"v\":1,\"action\":{\"action\":\"attend\"}}\n")
        );
        assert!(service.starts_with(MARK) && timer.starts_with(MARK));
        assert!(units(Path::new("/opt/$HOME/x")).is_err());
    }
}
