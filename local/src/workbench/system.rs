//! Tools from an ordinary Linux system, for a computer without Nix.
//!
//! Nix keeps each program in a folder of its own, so a check can be given
//! exactly what it needs. Other distributions keep them together in `/usr`,
//! which holds the system's software and no personal files. A check there gets
//! `/usr` whole and read-only, with the few links in `/` and files in `/etc`
//! that its programs expect. Language tools that install into the home folder
//! are given one version's folder at a time, never the home folder.
use super::space;
use crate::{Result, bench::*};
use std::{
    env, fs,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};

#[cfg(test)]
mod awake_tests;

const USR: &str = "/usr";
/// Links in `/` that lead into `/usr`.
const LINKS: [&str; 6] = ["/bin", "/sbin", "/lib", "/lib64", "/lib32", "/libx32"];
/// Which of several programs a name means, and where libraries are. The system
/// writes both and every account can read them.
const ALTERNATIVES: &str = "/etc/alternatives";
const LIBRARIES: &str = "/etc/ld.so.cache";

/// Where `/bin` and the others lead. `None` when this computer still keeps
/// programs outside `/usr`, which a check could then not run.
fn links() -> Option<Vec<(&'static str, String)>> {
    let mut out = vec![];
    for name in LINKS {
        let Ok(meta) = fs::symlink_metadata(name) else {
            continue;
        };
        let to = meta.is_symlink().then(|| fs::read_link(name).ok())??;
        let to = to.to_str()?.trim_start_matches('/').to_owned();
        if !to.starts_with("usr/") || to.contains("..") {
            return None;
        }
        out.push((name, to));
    }
    (out.iter().any(|(n, _)| *n == "/bin") && out.iter().any(|(n, _)| *n == "/lib")).then_some(out)
}

/// Whether a root a runner names is there and is what its name says.
pub(super) fn present(root: &str) -> bool {
    let at = Path::new(root);
    if store_path(root) {
        return fs::symlink_metadata(at).is_ok();
    }
    if root == USR {
        return links().is_some();
    }
    // SAFETY: getuid cannot fail and touches no memory.
    let user = unsafe { libc::getuid() };
    // A link could lead a permitted name to a folder that is not.
    fs::canonicalize(at).is_ok_and(|real| real == at)
        && fs::symlink_metadata(at)
            .is_ok_and(|m| m.is_dir() && (m.uid() == user || m.uid() == 0) && m.mode() & 0o002 == 0)
        && (!gathered(root)
            || space::home().is_ok_and(|h| {
                fs::canonicalize(h.join("packages")).is_ok_and(|p| at.parent() == Some(&p))
            }))
}

/// The part of a place that a runner can name, for tools outside Nix.
pub(super) fn root_of(at: &Path) -> Option<String> {
    let found = at
        .ancestors()
        .filter_map(Path::to_str)
        .find(|p| *p == USR || tool_folder(p))?;
    present(found).then(|| found.to_owned())
}

/// The sandbox arguments that show the roots, before anything else is placed.
pub(super) fn mounts(roots: &[String]) -> Vec<String> {
    let mut out = vec![];
    for root in roots {
        out.extend(["--ro-bind".to_owned(), root.clone(), root.clone()]);
    }
    if whole(roots) {
        for (name, to) in links().unwrap_or_default() {
            out.extend(["--symlink".to_owned(), to, name.to_owned()]);
        }
    }
    out
}

/// Whether the check sees the system's own programs.
pub(super) fn whole(roots: &[String]) -> bool {
    roots.iter().any(|r| r == USR)
}

/// Settings of the system's programs, as a path and whether it is a folder.
pub(super) fn settings(roots: &[String]) -> Vec<(&'static str, bool)> {
    if !whole(roots) {
        return vec![];
    }
    [(ALTERNATIVES, true), (LIBRARIES, false)]
        .into_iter()
        .filter(|(p, folder)| {
            fs::symlink_metadata(p)
                .is_ok_and(|m| m.uid() == 0 && if *folder { m.is_dir() } else { m.is_file() })
        })
        .collect()
}

/// A program of the system or of a language tool, under the name asked for.
pub(super) fn locate(dir: &Path, name: &str) -> Option<PathBuf> {
    // `/bin` is a link to `/usr/bin`, and a version folder may be reached
    // through a shorter name.
    let at = fs::canonicalize(dir).ok()?.join(name);
    let run = |p: &Path| fs::metadata(p).is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0);
    if !run(&at) {
        return None;
    }
    let real = fs::canonicalize(&at).ok()?;
    // Rustup puts one program under every name. It would look for the real
    // one in a home folder that a check does not have.
    let beside = at.with_file_name("rustup");
    if name != "rustup"
        && (real.file_name().is_some_and(|n| n == "rustup")
            || same(&real, &beside)
            || same(&real, &dir.join("rustup")))
    {
        let chosen = rustup()?.join("bin").join(name);
        return (run(&chosen) && root_of(&chosen).is_some()).then_some(chosen);
    }
    let root = root_of(&at)?;
    real.starts_with(&root).then_some(at)
}

fn same(a: &Path, b: &Path) -> bool {
    match (fs::metadata(a), fs::metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

/// The folder of Rustup's default version.
fn rustup() -> Option<PathBuf> {
    let base = env::var_os("RUSTUP_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(env::home_dir()?.join(".rustup")))?;
    let text = fs::read_to_string(base.join("settings.toml")).ok()?;
    let name = chosen(&text)?;
    let all = fs::canonicalize(base).ok()?.join("toolchains");
    let long = format!("{name}-{}-unknown-linux-gnu", env::consts::ARCH);
    [name.to_owned(), long]
        .into_iter()
        .map(|n| all.join(n))
        .find(|p| p.is_dir())
}

fn chosen(settings: &str) -> Option<&str> {
    let name = settings
        .lines()
        .find_map(|l| {
            l.strip_prefix("default_toolchain")?
                .trim_start()
                .strip_prefix('=')
        })?
        .trim()
        .trim_matches(['"', '\'']);
    let one = Path::new(name).components().collect::<Vec<_>>();
    matches!(one[..], [Component::Normal(_)]).then_some(name)
}

/// Keep gathered packages in Formation's own folder when there is no Nix.
/// Only this account can read them there.
pub(super) fn keep(from: &Path, folder: &Path, project: i64, name: &str) -> Result<String> {
    let to = fs::canonicalize(folder)?.join(format!(
        "formation-{project}-{name}-{}",
        crate::protocol::nonce()?
    ));
    fs::rename(from, &to)?;
    let text = to.to_str().map(str::to_owned);
    match text.filter(|t| gathered(t)) {
        Some(text) => Ok(text),
        None => {
            let _ = super::runner::wipe(&to);
            Err("Formation's own folder has a name that a check cannot use.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn rustup_names_one_folder() {
        let text = "version = \"12\"\ndefault_toolchain = \"stable-x86_64-unknown-linux-gnu\"\n";
        assert_eq!(chosen(text), Some("stable-x86_64-unknown-linux-gnu"));
        for bad in [
            "",
            "default_toolchain = \"../..\"",
            "default_toolchain = \"/a\"",
            "default_toolchain = \"\"",
        ] {
            assert_eq!(chosen(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_tool_folder_is_used_only_as_itself() {
        let home = fs::canonicalize(env::temp_dir())
            .unwrap()
            .join(format!("formation-system-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let one = home.join(".nvm/versions/node/v24.1.0");
        fs::create_dir_all(one.join("bin")).unwrap();
        let program = |at: &Path| {
            fs::write(at, "").unwrap();
            fs::set_permissions(at, fs::Permissions::from_mode(0o755)).unwrap();
        };
        program(&one.join("bin/node"));
        program(&home.join("private"));
        symlink(home.join("private"), one.join("bin/npm")).unwrap();
        fs::set_permissions(&one, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(locate(&one.join("bin"), "node"), Some(one.join("bin/node")));
        assert_eq!(root_of(&one.join("bin")).as_deref(), one.to_str());
        // A program that lies outside its folder is not in the sandbox.
        assert_eq!(locate(&one.join("bin"), "npm"), None);
        assert_eq!(locate(&home, "private"), None);
        // Another name for the folder is followed to the folder itself.
        let short = home.join(".nvm/versions/node/v24");
        symlink(&one, &short).unwrap();
        assert!(!present(short.to_str().unwrap()));
        assert_eq!(
            locate(&short.join("bin"), "node"),
            Some(one.join("bin/node"))
        );
        fs::set_permissions(&one, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(!present(one.to_str().unwrap()));
        fs::remove_dir_all(&home).unwrap();
    }
}
