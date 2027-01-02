//! Packages a project uses from outside its repository. A check has no
//! network and sees only named folders, so they are copied from what this
//! computer already has into its Nix store, or into Formation's own folder
//! when there is no Nix. Nothing is downloaded, and no project code runs while
//! they are gathered. The owner asks for this step
//! and reviews the grant it leads to.
use super::{
    gitbox::{self, Call, SOURCE},
    repos, runner, shared, space, system,
};
use crate::{Result, bench::*, protocol::nonce, tools::tools};
use rusqlite::Connection;
use std::{
    collections::BTreeMap,
    env, fs,
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
};

const NIX: &[&str] = &[
    "/run/current-system/sw/bin/nix",
    "/nix/var/nix/profiles/default/bin/nix",
    "/usr/bin/nix",
];
/// The most one kind of package may take.
const BYTES: u64 = 3 * 1024 * 1024 * 1024;
const ENTRIES: usize = 400_000;

/// What the grant gains from one step.
#[derive(Default)]
pub(super) struct Gained {
    pub roots: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub files: BTreeMap<String, String>,
    pub modules: String,
    /// Shared libraries the packages name and the grant does not have.
    pub missing: Vec<String>,
}

/// A private folder for one preparation, removed when it ends.
pub(super) struct Stage {
    dir: PathBuf,
    links: PathBuf,
    /// Links this preparation renewed. The project's others are dropped.
    kept: Vec<String>,
    project: i64,
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = runner::wipe(&self.dir);
    }
}

pub(super) fn private(dir: &Path) -> Result<()> {
    Ok(fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?)
}

impl Stage {
    /// Write out the linked commit. Ignored and unsaved files are not in it.
    pub(super) fn open(db: &Connection, project: i64) -> Result<Self> {
        let home = space::home()?;
        let stage = Self {
            dir: home.join(format!("prepare-{}", nonce()?)),
            links: home.join("packages"),
            kept: vec![],
            project,
        };
        private(&stage.links)?;
        private(&stage.dir.join("out"))?;
        if repos::several(db, project)? {
            repos::sketch(db, project, &stage.dir)?;
            return Ok(stage);
        }
        for part in ["git", "tree"] {
            private(&stage.dir.join(part))?;
        }
        Call::new(&["--work-tree=/tree", "read-tree", "--reset", "-u", "HEAD"])
            .source(&space::root(db, project)?)
            .space(&stage.dir)
            .env(&[SOURCE[0], ("GIT_INDEX_FILE", "/tmp/index")])
            .seconds(120)
            .run()
            .map_err(|_| "The linked commit could not be read.")?;
        Ok(stage)
    }

    pub(super) fn tree(&self) -> PathBuf {
        self.dir.join("tree")
    }

    /// One more folder of this stage, for a step that is not kept.
    pub(super) fn folder(&self, name: &str) -> Result<PathBuf> {
        let at = self.dir.join(name);
        private(&at)?;
        Ok(at)
    }

    /// Add a gathered folder to the store and hold it there for this project.
    fn store(&mut self, name: &str) -> Result<String> {
        const FAILED: &str = "Nix could not add the outside packages to its store.";
        let from = self.dir.join("out").join(name);
        let Ok(nix) = runner::nix_store() else {
            let path = system::keep(&from, &self.links, self.project, name)?;
            self.kept.extend(path.rsplit('/').next().map(str::to_owned));
            return Ok(path);
        };
        let run = |args: &[&std::ffi::OsStr]| -> Result<String> {
            let child = Command::new(nix)
                .env_clear()
                .env("HOME", "/var/empty")
                .args(args)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .stdout(Stdio::piped())
                .spawn()?;
            let (ok, out) = gitbox::collect(child, 64 * 1024, 900)?;
            if !ok {
                return Err(FAILED.into());
            }
            Ok(String::from_utf8(out)?.trim().to_owned())
        };
        let path = run(&["--add".as_ref(), from.as_os_str()])?;
        if !store_path(&path) {
            return Err(FAILED.into());
        }
        let link = format!("{}-{name}", self.project);
        run(&[
            "--realise".as_ref(),
            path.as_ref(),
            "--add-root".as_ref(),
            self.links.join(&link).as_os_str(),
        ])?;
        self.kept.push(link);
        Ok(path)
    }

    /// Let go of packages an earlier grant used and this one does not. Those
    /// the saved grant names stay until its owner saves another.
    pub(super) fn settle(&self, saved: &[String]) {
        let prefix = format!("{}-", self.project);
        let own = format!("formation-{prefix}");
        for entry in fs::read_dir(&self.links).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name.starts_with(&own)
                && !self.kept.iter().any(|k| k == name)
                && !saved.iter().any(|r| r.ends_with(&format!("/{name}")))
            {
                let _ = runner::wipe(&entry.path());
            }
            if name.starts_with(&prefix)
                && !self.kept.iter().any(|k| k == name)
                && entry.path().is_symlink()
            {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    /// The crates in each folder's lock file, from Cargo's own cache, and the
    /// folders whose crates are not all there.
    pub(super) fn crates<'a>(
        &mut self,
        folders: &[&'a str],
        roots: &[String],
        path: &[String],
        fetched: Option<&Path>,
    ) -> Result<(Option<Gained>, Vec<&'a str>)> {
        let mut left = vec![];
        let mut settings = self.vendor(folders, roots, path, fetched)?;
        if settings.is_none() && folders.len() > 1 {
            let mut whole = vec![];
            for folder in folders {
                if self.vendor(&[folder], roots, path, fetched)?.is_some() {
                    whole.push(*folder);
                } else {
                    left.push(*folder);
                }
            }
            if !whole.is_empty() {
                settings = self.vendor(&whole, roots, path, fetched)?;
            }
        }
        let Some(settings) = settings else {
            return Ok((None, folders.to_vec()));
        };
        let store = self.store("crates")?;
        let settings = settings.replace("\"/out/vendor\"", &format!("\"{store}/vendor\""));
        Ok((
            Some(Gained {
                roots: vec![store],
                files: BTreeMap::from([(".cargo/config.toml".into(), settings)]),
                ..Gained::default()
            }),
            left,
        ))
    }

    /// Write a lock file for a library that commits none, in this stage's own
    /// copy, from the versions already on this computer. Answers whether the
    /// project uses crates from outside, or nothing when one is missing.
    pub(super) fn lock(
        &self,
        folder: &str,
        roots: &[String],
        path: &[String],
    ) -> Result<Option<bool>> {
        let mut cmd = self.cargo(roots, path, true, None)?;
        cmd.args(["generate-lockfile", "--offline", "--manifest-path"]);
        let child = cmd
            .arg(Path::new("/work").join(folder).join("Cargo.toml"))
            .env_clear()
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        let (ok, _) = gitbox::collect(child, 64 * 1024, 120)?;
        // The project chose what is in this folder, so a link is not followed.
        let made = self.tree().join(folder).join("Cargo.lock");
        if !ok || !fs::symlink_metadata(&made).is_ok_and(|m| m.is_file()) {
            return Ok(None);
        }
        Ok(Some(outside_crates(&fs::read_to_string(made)?)))
    }

    /// Cargo with no network and no project settings. It sees this computer's
    /// downloaded crates and this stage's copy of the commit. Crates downloaded for this project stand in for the computer's.
    fn cargo(
        &self,
        roots: &[String],
        path: &[String],
        write: bool,
        fetched: Option<&Path>,
    ) -> Result<Command> {
        let cache = match fetched {
            Some(at) => at.to_owned(),
            None => under("CARGO_HOME", ".cargo")?,
        };
        let bwrap = &tools().ok_or(gitbox::UNAVAILABLE)?.bwrap;
        let out = self.dir.join("out/crates");
        let _ = runner::wipe(&out);
        private(&out)?;
        let mut cmd = Command::new(bwrap);
        cmd.args([
            "--unshare-all",
            "--unshare-user",
            "--disable-userns",
            "--die-with-parent",
            "--new-session",
            "--clearenv",
            "--cap-drop",
            "ALL",
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--tmpfs",
            "/tmp",
            "--dir",
            "/tmp/cargo/registry/src",
            "--dir",
            "/tmp/cargo/git/checkouts",
        ]);
        cmd.args(system::mounts(roots));
        for (path, _) in system::settings(roots) {
            cmd.args(["--ro-bind", path, path]);
        }
        for part in ["registry/cache", "registry/index", "git/db"] {
            let from = cache.join(part);
            if from.is_dir() {
                cmd.arg("--ro-bind")
                    .arg(from)
                    .arg(format!("/tmp/cargo/{part}"));
            }
        }
        // Formation wrote this one, to name the registry it downloaded from.
        let settings = cache.join("config.toml");
        if fetched.is_some() && settings.is_file() {
            cmd.arg("--ro-bind")
                .arg(settings)
                .arg("/tmp/cargo/config.toml");
        }
        cmd.arg(if write { "--bind" } else { "--ro-bind" })
            .arg(self.tree())
            .arg("/work");
        cmd.arg("--bind").arg(&out).arg("/out");
        for (key, value) in [
            ("HOME", "/tmp"),
            ("CARGO_HOME", "/tmp/cargo"),
            ("CARGO_NET_OFFLINE", "true"),
            ("PATH", &path.join(":")),
        ] {
            cmd.args(["--setenv", key, value]);
        }
        // Outside the project, so its own Cargo settings are not read.
        cmd.args(["--chdir", "/tmp", "--", "cargo"]);
        Ok(cmd)
    }

    /// Unpack the crates of these folders together. Cargo answers with the
    /// settings that point at them, or not at all when one is missing.
    fn vendor(
        &self,
        folders: &[&str],
        roots: &[String],
        path: &[String],
        fetched: Option<&Path>,
    ) -> Result<Option<String>> {
        let mut cmd = self.cargo(roots, path, false, fetched)?;
        let manifest = |folder: &str| {
            if folder.is_empty() {
                "/work/Cargo.toml".to_owned()
            } else {
                format!("/work/{folder}/Cargo.toml")
            }
        };
        cmd.args([
            "vendor",
            "--locked",
            "--offline",
            "--manifest-path",
            &manifest(folders[0]),
        ]);
        if fetched.is_some() {
            // They are filed under the registry they came from.
            cmd.arg("--respect-source-config");
        }
        for folder in &folders[1..] {
            cmd.args(["--sync", &manifest(folder)]);
        }
        let child = cmd
            .arg("/out/vendor")
            .env_clear()
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        let (ok, out) = gitbox::collect(child, 64 * 1024, 600)?;
        let settings = String::from_utf8(out)?;
        Ok((ok && settings.contains("\"/out/vendor\"")).then_some(settings))
    }

    /// The modules each go.sum names, from Go's own download cache. Go
    /// checks each one against go.sum again when it builds.
    pub(super) fn modules(&mut self, sums: &[String], fetched: Option<&Path>) -> Result<Gained> {
        const MISSING: &str = "The Go project's modules are not on this computer yet. Run go mod download in it once, then read the build files again.";
        let cache = match fetched
            .map(Path::to_path_buf)
            .or_else(|| env::var_os("GOMODCACHE").map(PathBuf::from))
        {
            Some(dir) if dir.is_absolute() => dir,
            _ => under("GOPATH", "go")?.join("pkg/mod"),
        }
        .join("cache/download");
        let out = self.dir.join("out/modules");
        let mut left = Budget::default();
        let mut whole = 0;
        for line in sums.iter().flat_map(|s| s.lines()) {
            let mut words = line.split_whitespace();
            let (Some(module), Some(version)) = (words.next(), words.next()) else {
                continue;
            };
            let (version, code) = match version.strip_suffix("/go.mod") {
                Some(v) => (v, false),
                None => (version, true),
            };
            let place = format!("{}/@v/{}", escaped(module), escaped(version));
            if valid_path(&place).is_err() {
                continue;
            }
            for end in if code {
                &["info", "mod", "zip"][..]
            } else {
                &["info", "mod"][..]
            } {
                let from = cache.join(format!("{place}.{end}"));
                let to = out.join(format!("{place}.{end}"));
                if !from.is_file() || to.exists() {
                    continue;
                }
                private(to.parent().ok_or(MISSING)?)?;
                left.take(from.metadata()?.len())?;
                fs::copy(&from, &to)?;
                whole += usize::from(*end == "zip");
            }
        }
        if whole == 0 {
            return Err(MISSING.into());
        }
        let store = self.store("modules")?;
        Ok(Gained {
            env: BTreeMap::from([
                ("GOPROXY".into(), format!("file://{store}")),
                ("GOSUMDB".into(), "off".into()),
                ("GOMODCACHE".into(), "/cache/gomod".into()),
            ]),
            roots: vec![store],
            ..Gained::default()
        })
    }

    /// The packages in a project's own Python environment, with links to the
    /// shared libraries they name in the store paths the check is granted.
    pub(super) fn site(&mut self, folder: &str, found: &Site, roots: &[String]) -> Result<Gained> {
        // No package can be imported by this name, so it hides none.
        const LIBRARIES: &str = ".formation-libraries";
        let out = self.dir.join("out/python");
        gather(&found.packages, &out, &mut Budget::default())?;
        let shared = shared::needed(&out, roots)?;
        if !shared.have.is_empty() {
            let place = out.join(LIBRARIES);
            fs::DirBuilder::new().mode(0o755).create(&place)?;
            for (name, at) in &shared.have {
                std::os::unix::fs::symlink(at, place.join(name))?;
            }
        }
        let store = self.store("python")?;
        let work = Path::new("/work").join(folder);
        let work = work.to_string_lossy();
        let work = work.trim_end_matches('/');
        // The project's own source comes before any installed copy of it.
        let own: String = found.own.iter().map(|p| format!("/work/{p}:")).collect();
        let mut env = BTreeMap::from([(
            "PYTHONPATH".into(),
            format!("{work}/src:{work}:{own}{store}"),
        )]);
        if !shared.have.is_empty() {
            env.insert("LD_LIBRARY_PATH".into(), format!("{store}/{LIBRARIES}"));
        }
        Ok(Gained {
            env,
            missing: shared.missing,
            roots: vec![store],
            ..Gained::default()
        })
    }

    /// The packages installed beside a package.json.
    pub(super) fn node(&mut self, installed: &Path) -> Result<Gained> {
        let out = self.dir.join("out/node");
        private(&out)?;
        gather(installed, &out.join("node_modules"), &mut Budget::default())?;
        let store = self.store("node")?;
        Ok(Gained {
            modules: format!("{store}/node_modules"),
            roots: vec![store],
            ..Gained::default()
        })
    }

    /// The programs and settings of the project's Nix development shell. Its
    /// start-up script does not run. Nix still downloads a flake's inputs when
    /// it is told to be offline, so it runs where there is no network. It asks
    /// the Nix service to build nothing, because that service has one.
    pub(super) fn shell(&self, folder: &str) -> Result<Shell> {
        const FAILED: &str = "The project's Nix development shell could not be read without the network. Run nix develop in it once, then read the build files again.";
        let nix = NIX
            .iter()
            .find(|p| Path::new(p).is_file())
            .ok_or("This needs Nix.")?;
        let bwrap = &tools().ok_or(gitbox::UNAVAILABLE)?.bwrap;
        let mut cmd = Command::new(bwrap);
        cmd.args(["--unshare-net", "--die-with-parent", "--new-session"])
            .args(["--dev-bind", "/", "/", "--", nix]);
        cmd.env_clear().envs(
            ["HOME", "USER", "XDG_CACHE_HOME", "NIX_REMOTE"]
                .iter()
                .filter_map(|k| Some((k, env::var_os(k)?))),
        );
        let child = cmd
            .env("PATH", "/run/current-system/sw/bin:/usr/bin:/bin")
            .args([
                "--extra-experimental-features",
                "nix-command flakes",
                "print-dev-env",
                "--json",
                "--offline",
                "--no-write-lock-file",
                "--no-update-lock-file",
                "--option",
                "accept-flake-config",
                "false",
                "--option",
                "allow-import-from-derivation",
                "false",
                "--option",
                "max-jobs",
                "0",
                "--option",
                "builders",
                "",
            ])
            .arg(format!("path:{}", self.tree().join(folder).display()))
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        let (ok, out) = gitbox::collect(child, 8 * 1024 * 1024, 300)?;
        if !ok {
            return Err(FAILED.into());
        }
        shell(&serde_json::from_slice(&out)?).ok_or_else(|| FAILED.into())
    }
}

/// Whether a lock file names a crate from outside the repository.
pub(super) fn outside_crates(lock: &str) -> bool {
    lock.lines()
        .any(|l| l.trim_start().starts_with("source = "))
}

/// A tool's folder from its setting, or its usual place in the home folder.
fn under(setting: &str, usual: &str) -> Result<PathBuf> {
    env::var_os(setting)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(env::home_dir()?.join(usual)))
        .ok_or_else(|| "No home folder was found.".into())
}

/// Go writes a capital letter in its cache as `!` and the small letter.
fn escaped(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_uppercase() {
            out.push('!');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

pub(super) struct Shell {
    pub search: Vec<PathBuf>,
    pub env: BTreeMap<String, String>,
    /// Store paths the search folders and settings name.
    pub roots: Vec<String>,
}

fn mentioned(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split("/nix/store/").skip(1).filter_map(|rest| {
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || "+-._?=".contains(c)))
            .unwrap_or(rest.len());
        let path = format!("/nix/store/{}", &rest[..end]);
        store_path(&path).then_some(path)
    })
}

fn shell(document: &serde_json::Value) -> Option<Shell> {
    const SETTINGS: [&str; 16] = [
        "AR",
        "CC",
        "CMAKE_INCLUDE_PATH",
        "CMAKE_LIBRARY_PATH",
        "CMAKE_PREFIX_PATH",
        "CXX",
        "LD",
        "LIBCLANG_PATH",
        "NIX_BINTOOLS",
        "NIX_CC",
        "NIX_CFLAGS_COMPILE",
        "NIX_LDFLAGS",
        "NIXPKGS_CMAKE_PREFIX_PATH",
        "PKG_CONFIG_PATH",
        "PROTOC",
        "RUST_SRC_PATH",
    ];
    let variables = document["variables"].as_object()?;
    let exported = |v: &serde_json::Value| {
        (v["type"] == "exported")
            .then(|| v["value"].as_str().map(str::to_owned))
            .flatten()
    };
    let search: Vec<PathBuf> = env::split_paths(&exported(variables.get("PATH")?)?)
        .filter(|p| p.starts_with("/nix/store") && p.is_dir())
        .collect();
    let mut roots: Vec<String> = search
        .iter()
        .filter_map(|p| p.to_str())
        .flat_map(mentioned)
        .collect();
    let mut env = BTreeMap::new();
    for (key, value) in variables {
        let wanted = SETTINGS.contains(&key.as_str())
            || (key.starts_with("NIX_") && key.contains("_WRAPPER_TARGET_"));
        // Where the shell itself was built is not part of the settings.
        if let Some(value) = exported(value).filter(|v| {
            wanted
                && !v.is_empty()
                && v.len() <= 4096
                && !v.contains("/build/")
                && !v.contains('\n')
        }) {
            roots.extend(mentioned(&value));
            env.insert(key.clone(), value);
        }
    }
    roots.retain(|r| Path::new(r).exists());
    roots.sort_unstable();
    roots.dedup();
    (!search.is_empty()).then_some(Shell { search, env, roots })
}

/// A project's own Python environment.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Site {
    pub packages: PathBuf,
    /// Its interpreter's folder, when a check can use it.
    pub home: Option<PathBuf>,
    /// Such as `python3.13`.
    pub version: String,
    /// Folders of this project that were installed by name, not copied.
    pub own: Vec<String>,
}

/// An editable install leaves a `.pth` file with the folder of the source.
/// Only folders inside the linked checkout count, and only their names are
/// used. Python itself would also run code in these files. This does not.
fn editable(packages: &Path, root: &Path) -> Vec<String> {
    const FOLDERS: usize = 16;
    let Ok(root) = root.canonicalize() else {
        return vec![];
    };
    let mut own: Vec<String> = fs::read_dir(packages)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "pth"))
        .filter(|e| e.metadata().is_ok_and(|m| m.is_file() && m.len() < 65536))
        .filter_map(|e| fs::read_to_string(e.path()).ok())
        .flat_map(|text| text.lines().map(str::to_owned).collect::<Vec<_>>())
        .filter_map(|line| {
            let at = packages.join(line.trim()).canonicalize().ok()?;
            let inside = at.strip_prefix(&root).ok()?.to_str()?;
            let fits = at.is_dir() && !packages.starts_with(&at) && !inside.contains(':');
            (fits && valid_path(inside).is_ok()).then(|| inside.to_owned())
        })
        .collect();
    own.sort_unstable();
    own.dedup();
    own.truncate(FOLDERS);
    own
}

/// The environment in a folder of a linked checkout, if it has pytest.
/// `pytest` says that only one with pytest will do.
pub(super) fn site(root: &Path, folder: &Path, pytest: bool) -> Option<Site> {
    [".venv", "venv"]
        .iter()
        .find_map(|name| environment(root, &folder.join(name), pytest))
}

/// One Python environment, if it has what is asked for.
pub(super) fn environment(root: &Path, at: &Path, pytest: bool) -> Option<Site> {
    let version = fs::read_dir(at.join("lib"))
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .find(|n| n.starts_with("python3."))?;
    let packages = at.join("lib").join(&version).join("site-packages");
    (!pytest || packages.join("pytest").is_dir()).then_some(())?;
    let home = fs::read_to_string(at.join("pyvenv.cfg"))
        .ok()?
        .lines()
        .find_map(|l| {
            Some(PathBuf::from(
                l.strip_prefix("home")?
                    .trim_start()
                    .strip_prefix('=')?
                    .trim(),
            ))
        })
        .and_then(|p| {
            if p.starts_with("/nix/store") {
                return p.join("python3").exists().then_some(p);
            }
            Some(system::locate(&p, "python3")?.parent()?.to_path_buf())
        });
    Some(Site {
        own: editable(&packages, root),
        packages,
        home,
        version,
    })
}

struct Budget {
    bytes: u64,
    entries: usize,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            bytes: BYTES,
            entries: ENTRIES,
        }
    }
}

impl Budget {
    fn take(&mut self, bytes: u64) -> Result<()> {
        const LARGE: &str = "The project's outside packages are too large to copy.";
        self.bytes = self.bytes.checked_sub(bytes).ok_or(LARGE)?;
        self.entries = self.entries.checked_sub(1).ok_or(LARGE)?;
        Ok(())
    }
}

/// Copy packages. A link that leaves the folder is left out, because what it
/// points to was never part of the packages.
fn gather(from: &Path, to: &Path, left: &mut Budget) -> Result<()> {
    fn inside(depth: usize, target: &Path) -> bool {
        let mut at = depth as i64;
        for part in target.components() {
            match part {
                Component::ParentDir => at -= 1,
                Component::Normal(_) => at += 1,
                Component::CurDir => {}
                _ => return false,
            }
            if at < 0 {
                return false;
            }
        }
        true
    }
    if !fs::symlink_metadata(from)?.is_dir() {
        return Err("The project's packages are not in an ordinary folder.".into());
    }
    let mut folders = vec![(from.to_path_buf(), to.to_path_buf(), 0)];
    while let Some((from, to, depth)) = folders.pop() {
        fs::DirBuilder::new().mode(0o755).create(&to)?;
        for entry in fs::read_dir(&from)? {
            let entry = entry?;
            let (meta, name) = (entry.metadata()?, entry.file_name());
            let place = to.join(&name);
            if meta.is_dir() {
                if name != "__pycache__" && name != ".cache" {
                    left.take(0)?;
                    folders.push((entry.path(), place, depth + 1));
                }
            } else if meta.is_symlink() {
                let target = fs::read_link(entry.path())?;
                if inside(depth, &target) {
                    left.take(0)?;
                    std::os::unix::fs::symlink(target, place)?;
                }
            } else if meta.is_file() {
                left.take(meta.len())?;
                fs::copy(entry.path(), &place)?;
                let run = if meta.mode() & 0o111 != 0 {
                    0o755
                } else {
                    0o644
                };
                fs::set_permissions(&place, fs::Permissions::from_mode(run))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn packages_are_copied_without_what_lies_outside_them() {
        let root = env::temp_dir().join(format!("formation-gather-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let from = root.join("node_modules");
        fs::create_dir_all(from.join(".bin")).unwrap();
        fs::create_dir_all(from.join("a/__pycache__")).unwrap();
        fs::write(root.join("private"), "no").unwrap();
        fs::write(from.join("a/tool.js"), "yes").unwrap();
        fs::set_permissions(from.join("a/tool.js"), fs::Permissions::from_mode(0o700)).unwrap();
        symlink("../a/tool.js", from.join(".bin/tool")).unwrap();
        symlink("../../private", from.join("a/up")).unwrap();
        symlink(root.join("private"), from.join("a/far")).unwrap();
        let to = root.join("copy");
        gather(&from, &to, &mut Budget::default()).unwrap();
        assert_eq!(fs::read_to_string(to.join(".bin/tool")).unwrap(), "yes");
        assert_eq!(
            to.join("a/tool.js").metadata().unwrap().mode() & 0o777,
            0o755
        );
        for gone in ["a/up", "a/far", "a/__pycache__"] {
            assert!(fs::symlink_metadata(to.join(gone)).is_err(), "{gone}");
        }
        let mut small = Budget {
            bytes: 2,
            entries: 9,
        };
        assert!(gather(&from, &root.join("again"), &mut small).is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn source_installed_by_name_is_found_only_inside_the_project() {
        let base = env::temp_dir().join(format!("formation-editable-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("project");
        let packages = root.join(".venv/lib/python3.13/site-packages");
        for dir in [&packages, &root.join("core/src"), &base.join("other")] {
            fs::create_dir_all(dir).unwrap();
        }
        let text = format!(
            "import os; os.system('no')\n{0}/core/src\n{0}\n{1}/other\n{0}/gone\n",
            root.display(),
            base.display()
        );
        fs::write(packages.join("_core.pth"), &text).unwrap();
        fs::write(
            packages.join("notes.txt"),
            text.replace("core/src", ".venv"),
        )
        .unwrap();
        assert_eq!(editable(&packages, &root), ["core/src"]);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_shell_gives_only_store_programs_and_known_settings() {
        let value = |v: &str| serde_json::json!({"type": "exported", "value": v});
        let read = shell(&serde_json::json!({"variables": {
            "PATH": value("/usr/bin:/home/someone/bin"),
        }}));
        assert!(read.is_none());
        assert_eq!(
            escaped("github.com/BurntSushi/toml"),
            "github.com/!burnt!sushi/toml"
        );
        let found: Vec<_> = mentioned("-L/nix/store/abc/lib -I/usr/include").collect();
        assert!(found.iter().all(|p| store_path(p)));
    }
}
