//! The sandbox and the Git that Formation brings with it.
//!
//! The Nix package fixes their store paths at build time. The download for
//! other Linux systems carries static copies in `libexec/formation`, beside the
//! `bin` folder this program runs from. Neither uses a program of the same name
//! from the computer. A plain Cargo build has none, and the features that need
//! them say so.
use std::{fs, os::unix::fs::MetadataExt, path::Path, sync::OnceLock};

pub(crate) struct Tools {
    pub bwrap: String,
    /// Starts a client with no network, to read its sign-in state.
    pub unshare: String,
    /// Where Git appears inside its sandbox.
    pub git: String,
    /// Everything Git needs, as a path here and a path in the sandbox.
    pub mounts: Vec<(String, String)>,
}

const INSIDE: &str = "/formation/git";

pub(crate) fn tools() -> Option<&'static Tools> {
    static TOOLS: OnceLock<Option<Tools>> = OnceLock::new();
    TOOLS
        .get_or_init(|| {
            if let (Some(bwrap), Some(git), Some(roots)) = (
                option_env!("FORMATION_REPO_BWRAP"),
                option_env!("FORMATION_REPO_GIT"),
                option_env!("FORMATION_REPO_ROOTS"),
            ) {
                return packaged(bwrap, git, &fs::read_to_string(roots).ok()?);
            }
            let own = std::env::current_exe().ok()?.canonicalize().ok()?;
            carried(&own.parent()?.parent()?.join("libexec/formation"))
        })
        .as_ref()
}

fn packaged(bwrap: &str, git: &str, roots: &str) -> Option<Tools> {
    let mounts = roots
        .lines()
        .map(|p| {
            let entry = p.strip_prefix("/nix/store/")?;
            (!entry.is_empty() && !entry.contains('/')).then(|| (p.to_owned(), p.to_owned()))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Tools {
        bwrap: bwrap.into(),
        unshare: option_env!("FORMATION_UNSHARE").unwrap_or("unshare").into(),
        git: git.into(),
        mounts,
    })
}

/// Only files that nobody but the owner or the system could have replaced.
fn carried(dir: &Path) -> Option<Tools> {
    // SAFETY: getuid cannot fail and touches no memory.
    let user = unsafe { libc::getuid() };
    let kept = |path: &Path, folder: bool| {
        fs::symlink_metadata(path).is_ok_and(|m| {
            (if folder { m.is_dir() } else { m.is_file() })
                && (m.uid() == user || m.uid() == 0)
                && m.mode() & 0o022 == 0
                && m.mode() & 0o100 != 0
        })
    };
    let (bwrap, unshare, git) = (dir.join("bwrap"), dir.join("unshare"), dir.join("git"));
    if !(kept(dir, true)
        && kept(&bwrap, false)
        && kept(&unshare, false)
        && kept(&git, true)
        && kept(&git.join("git"), false))
    {
        return None;
    }
    Some(Tools {
        bwrap: bwrap.to_str()?.into(),
        unshare: unshare.to_str()?.into(),
        git: format!("{INSIDE}/git"),
        mounts: vec![(git.to_str()?.into(), INSIDE.into())],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn only_whole_store_paths_are_mounted_for_the_packaged_git() {
        let found = packaged("/b", "/g", "/nix/store/a-git\n/nix/store/b-zlib\n").unwrap();
        assert_eq!(found.mounts.len(), 2);
        assert!(found.mounts.iter().all(|(here, there)| here == there));
        for bad in [
            "/usr",
            "/nix/store/",
            "/nix/store/a/bin",
            "/nix/store/a\n/home",
        ] {
            assert!(packaged("/b", "/g", bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn carried_tools_are_refused_when_another_account_could_have_changed_them() {
        let dir = std::env::temp_dir().join(format!("formation-tools-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("git")).unwrap();
        let mode =
            |path: &Path, m| fs::set_permissions(path, fs::Permissions::from_mode(m)).unwrap();
        mode(&dir, 0o755);
        mode(&dir.join("git"), 0o755);
        assert!(carried(&dir).is_none());
        for name in ["bwrap", "unshare", "git/git"] {
            fs::write(dir.join(name), "").unwrap();
            mode(&dir.join(name), 0o755);
        }
        let found = carried(&dir).unwrap();
        assert_eq!(found.git, "/formation/git/git");
        assert_eq!(found.mounts[0].1, "/formation/git");
        for name in ["", "git", "bwrap", "unshare", "git/git"] {
            let path = dir.join(name);
            mode(&path, 0o775);
            assert!(carried(&dir).is_none(), "{name}");
            mode(&path, 0o755);
        }
        fs::rename(dir.join("bwrap"), dir.join("other")).unwrap();
        symlink(dir.join("other"), dir.join("bwrap")).unwrap();
        assert!(carried(&dir).is_none());
        fs::remove_dir_all(&dir).unwrap();
    }
}
