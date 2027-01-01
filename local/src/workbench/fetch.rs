//! Packages a project's lock file names and this computer does not have. The
//! owner sees how many there are and where they come from, and agrees before
//! anything is downloaded.
//!
//! Only the language's own public registry is used, and only for packages the
//! lock file gives a checksum for. The package tool runs in a sandbox that has
//! the network and no home folder, sign-in or setting of the owner's. It reads
//! a copy of the linked commit. No script of the project or of a package runs.
//! What arrives is kept in Formation's own folder, never in the repository.
use super::{gitbox, outside, runner, space, system};
use crate::{Result, bench::*, tools::tools};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// The most one download may take on disk, and how long it may run.
const BYTES: u64 = 6 * 1024 * 1024 * 1024;
const SECONDS: u64 = 1200;
/// Where systems keep the certificates that programs trust.
const CERTIFICATES: [&str; 4] = [
    "/etc/ssl/certs/ca-bundle.crt",
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/cert.pem",
];
const TRUST: &str = "/etc/formation-certificates.crt";

/// One language whose packages can be downloaded.
struct Tool {
    kind: &'static str,
    lock: &'static str,
    programs: &'static [&'static str],
    from: &'static str,
    /// An owner's mirror of that registry, from Formation's own environment.
    mirror: &'static str,
}
const TOOLS: [Tool; 4] = [
    Tool {
        kind: "Node.js",
        lock: "package-lock.json",
        programs: &["npm", "node", "env", "sh"],
        from: "registry.npmjs.org",
        mirror: "FORMATION_NPM_MIRROR",
    },
    Tool {
        kind: "Rust",
        lock: "Cargo.lock",
        programs: &["cargo", "rustc"],
        from: "crates.io",
        mirror: "FORMATION_CRATES_MIRROR",
    },
    Tool {
        kind: "Go",
        lock: "go.sum",
        programs: &["go"],
        from: "proxy.golang.org",
        mirror: "FORMATION_GO_MIRROR",
    },
    Tool {
        kind: "Python",
        lock: "uv.lock",
        programs: &["uv", "python3"],
        from: "files.pythonhosted.org",
        mirror: "FORMATION_PYTHON_MIRROR",
    },
];

fn tool(kind: &str) -> Result<&'static Tool> {
    TOOLS
        .iter()
        .find(|t| t.kind == kind)
        .ok_or_else(|| "Formation does not download that kind of package.".into())
}

fn mirror(tool: &Tool) -> Option<String> {
    env::var(tool.mirror).ok().filter(|m| {
        (m.starts_with("https://") || m.starts_with("http://127.0.0.1:"))
            && m.len() < 512
            && m.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._~:/".contains(&b))
    })
}

fn under(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

/// What the lock file says, or why Formation leaves the download to the owner.
type Counted = std::result::Result<(u32, u32), String>;

fn elsewhere(what: &str) -> String {
    format!("Formation downloads only from the public registries, and {what}.")
}

/// Packages in an npm lock file, and how many of them want to run a script.
fn npm(lock: &str) -> Counted {
    let lock: serde_json::Value = serde_json::from_str(lock)
        .map_err(|_| "The project's package-lock.json could not be read.".to_owned())?;
    let all = lock["packages"]
        .as_object()
        .ok_or("The project's package-lock.json is from an old npm. Run npm install there once with a current one.")?;
    let (mut count, mut scripts) = (0, 0);
    for (place, package) in all {
        // The project itself, its own folders, and what another one contains.
        if !format!("/{place}").contains("/node_modules/")
            || package["link"] == true
            || package["inBundle"] == true
        {
            continue;
        }
        let from = package["resolved"].as_str().unwrap_or_default();
        let sealed = package["integrity"]
            .as_str()
            .is_some_and(|i| i.starts_with("sha"));
        if !from.starts_with("https://registry.npmjs.org/") || !sealed {
            return Err(elsewhere(&format!(
                "the lock file takes {} from somewhere else or without a checksum",
                place.rsplit("node_modules/").next().unwrap_or(place)
            )));
        }
        count += 1;
        scripts += u32::from(package["hasInstallScript"] == true);
    }
    Ok((count, scripts))
}

/// The values of one key in a file made of `[[package]]` tables.
fn packages(lock: &str) -> impl Iterator<Item = &str> {
    lock.split("\n[[package]]").skip(1)
}

fn value<'a>(table: &'a str, key: &str) -> Option<&'a str> {
    table.lines().find_map(|l| {
        l.strip_prefix(key)?
            .trim_start()
            .strip_prefix('=')
            .map(|v| v.trim().trim_matches('"'))
    })
}

fn cargo(lock: &str, seen: &mut BTreeSet<String>) -> std::result::Result<(), String> {
    for table in packages(lock) {
        let Some(source) = value(table, "source") else {
            continue;
        };
        let name = value(table, "name").unwrap_or_default();
        if ![
            "registry+https://github.com/rust-lang/crates.io-index",
            "sparse+https://index.crates.io/",
        ]
        .contains(&source)
            || value(table, "checksum").is_none()
        {
            return Err(elsewhere(&format!(
                "the lock file takes the crate {name} from somewhere else or without a checksum"
            )));
        }
        seen.insert(format!(
            "{name} {}",
            value(table, "version").unwrap_or_default()
        ));
    }
    Ok(())
}

fn go(sums: &str, seen: &mut BTreeSet<String>) {
    for line in sums.lines() {
        let mut words = line.split_whitespace();
        if let (Some(module), Some(version), Some(_)) = (words.next(), words.next(), words.next())
            && !version.ends_with("/go.mod")
        {
            seen.insert(format!("{module} {version}"));
        }
    }
}

fn python(lock: &str) -> Counted {
    let mut count = 0;
    let mut pytest = false;
    for table in packages(lock) {
        let source = value(table, "source").unwrap_or_default();
        let name = value(table, "name").unwrap_or_default();
        pytest |= name == "pytest";
        if ["editable", "virtual", "directory"]
            .iter()
            .any(|own| source.trim_start_matches(['{', ' ']).starts_with(own))
        {
            continue;
        }
        let files = table.split("url = \"").skip(1);
        if !source.contains("registry = \"https://pypi.org/simple\"")
            || files
                .clone()
                .any(|u| !u.starts_with("https://files.pythonhosted.org/"))
            || files.count() != table.matches("hash = \"sha256:").count()
        {
            return Err(elsewhere(&format!(
                "the lock file takes the Python package {name} from somewhere else or without a checksum"
            )));
        }
        count += 1;
    }
    if !pytest {
        return Err("The project's uv.lock does not name pytest, which its tests use.".into());
    }
    Ok((count, 0))
}

/// What could be downloaded for these folders. Nothing is contacted.
pub(super) fn plan(
    kind: &str,
    folders: &[&str],
    read: &dyn Fn(&str) -> Option<String>,
) -> std::result::Result<Fetch, String> {
    let tool = tool(kind).map_err(|e| e.to_string())?;
    let (mut packages, mut scripts) = (0, 0);
    let mut seen = BTreeSet::new();
    let mut code = Sha256::new();
    for folder in folders {
        let lock = read(&under(folder, tool.lock)).ok_or_else(|| {
            format!(
                "Formation downloads {kind} packages only for a project that commits its {}.",
                tool.lock
            )
        })?;
        code.update(format!("{folder}\0{}\0", lock.len()));
        code.update(&lock);
        match kind {
            "Node.js" => (packages, scripts) = npm(&lock)?,
            "Python" => (packages, scripts) = python(&lock)?,
            "Rust" => cargo(&lock, &mut seen)?,
            _ => go(&lock, &mut seen),
        }
    }
    packages += seen.len() as u32;
    if packages == 0 {
        return Err(format!("The project's {} names no packages.", tool.lock));
    }
    Ok(Fetch {
        kind: kind.into(),
        folders: folders.iter().map(|f| (*f).to_owned()).collect(),
        packages,
        scripts,
        // The owner hears the name of the place, not a whole address.
        from: mirror(tool)
            .and_then(|m| Some(m.split_once("://")?.1.split('/').next()?.to_owned()))
            .unwrap_or_else(|| tool.from.into()),
        lock: code.finalize().iter().map(|b| format!("{b:02x}")).collect(),
    })
}

fn place(project: i64, kind: &str) -> Result<PathBuf> {
    let name: String = kind
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    Ok(space::home()?
        .join("fetched")
        .join(format!("{project}-{name}")))
}

/// Packages downloaded earlier for exactly these lock files.
pub(super) fn kept(
    project: i64,
    kind: &str,
    folders: &[&str],
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<PathBuf> {
    let at = place(project, kind).ok()?;
    let held: Fetch = serde_json::from_slice(&fs::read(at.join("source.json")).ok()?).ok()?;
    let now = plan(kind, folders, read).ok()?;
    (held.lock == now.lock).then(|| at.join("kept"))
}

/// Let go of everything downloaded for a project.
pub(super) fn forget(project: i64) {
    for tool in &TOOLS {
        if let Ok(at) = place(project, tool.kind) {
            let _ = runner::wipe(&at);
        }
    }
}

/// One download at a time for a project. Its folder holds the lock while it
/// runs, and a file named `stop` beside it asks it to end.
fn running(project: i64) -> Result<PathBuf> {
    Ok(space::home()?
        .join("fetched")
        .join(format!("{project}-running")))
}

/// Ask a running download to end. Answers whether there was one.
pub(super) fn stop(project: i64) -> Result<bool> {
    let at = running(project)?;
    if !at.is_dir() || space::try_lock(&at)?.is_some() {
        return Ok(false);
    }
    fs::write(at.join("stop"), "")?;
    Ok(true)
}

/// The package tool with the network and nothing of the owner's.
fn sandbox(roots: &[String], path: &[String], dir: &Path, tree: &Path) -> Result<Command> {
    let bwrap = &tools().ok_or(gitbox::UNAVAILABLE)?.bwrap;
    let mut cmd = Command::new(bwrap);
    cmd.args([
        "--unshare-all",
        "--share-net",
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
    ]);
    cmd.args(system::mounts(roots));
    for (path, _) in system::settings(roots) {
        cmd.args(["--ro-bind", path, path]);
    }
    for name in ["/etc/resolv.conf", "/etc/hosts"] {
        if let Ok(at) = fs::canonicalize(name) {
            cmd.arg("--ro-bind").arg(at).arg(name);
        }
    }
    let trust = CERTIFICATES
        .iter()
        .find_map(|p| fs::canonicalize(p).ok())
        .ok_or("This computer has no list of trusted certificates, so nothing was downloaded.")?;
    cmd.arg("--ro-bind").arg(trust).arg(TRUST);
    for (from, to) in [("tmp", "/tmp"), ("out", "/out")] {
        cmd.arg("--bind").arg(dir.join(from)).arg(to);
    }
    cmd.arg("--ro-bind").arg(tree).arg("/work");
    for (key, value) in [
        ("HOME", "/tmp"),
        ("LANG", "C.UTF-8"),
        ("PATH", &path.join(":")),
        ("SSL_CERT_FILE", TRUST),
        ("NODE_EXTRA_CA_CERTS", TRUST),
        ("CARGO_HTTP_CAINFO", TRUST),
    ] {
        cmd.args(["--setenv", key, value]);
    }
    Ok(cmd)
}

/// Wait for a tool, within its time and its room on disk.
fn finish(mut cmd: Command, dir: &Path, stop: &Path, say: &mut dyn FnMut(u64, u64)) -> Result<()> {
    let log = dir.join("log");
    let to = fs::File::create(&log)?;
    let mut child = cmd
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::from(to.try_clone()?))
        .stderr(Stdio::from(to))
        .spawn()?;
    let began = Instant::now();
    let mut told = 0;
    let end = loop {
        if let Some(exit) = child.try_wait()? {
            break Ok(exit.success());
        }
        let seconds = began.elapsed().as_secs();
        if stop.exists() {
            break Err("The download was stopped. Nothing was kept from it.");
        }
        if seconds > SECONDS {
            break Err("The download took longer than 20 minutes, so it was stopped.");
        }
        if seconds >= told + 2 {
            told = seconds;
            let held = runner::usage(dir, BYTES).unwrap_or(0);
            if held > BYTES {
                break Err("The download needs more than 6 GiB, so it was stopped.");
            }
            say(seconds, held);
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    match end {
        Ok(true) => Ok(()),
        Ok(false) => {
            let said = runner::readable(&fs::read(&log).unwrap_or_default());
            let last = said
                .lines()
                .rev()
                .map(str::trim)
                .find(|l| {
                    (l.to_ascii_lowercase().contains("error") || l.contains(": "))
                        && !l.contains("complete log")
                })
                .unwrap_or("It gave no reason.");
            Err(format!(
                "The packages could not be downloaded. {}",
                last.chars().take(300).collect::<String>()
            )
            .into())
        }
        Err(why) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(why.into())
        }
    }
}

/// Only what npm reads to install: every package.json and the lock file. The
/// project's own npm settings could name another registry, so they stay out.
fn manifests(from: &Path, to: &Path, folder: &str, files: &[&str]) -> Result<bool> {
    let own = |f: &&&str| {
        let inside =
            folder.is_empty() || f.strip_prefix(folder).is_some_and(|r| r.starts_with('/'));
        inside && f.rsplit('/').next() == Some("package.json") && !f.contains("node_modules/")
    };
    let lock = under(folder, "package-lock.json");
    for file in files.iter().filter(own).copied().chain([lock.as_str()]) {
        // A link in the commit could lead anywhere.
        let at = from.join(file);
        if !fs::symlink_metadata(&at)?.is_file() || !fs::canonicalize(&at)?.starts_with(from) {
            continue;
        }
        let inside = file[folder.len()..].trim_start_matches('/');
        let place = to.join(inside);
        fs::create_dir_all(place.parent().ok_or("A package file has no folder.")?)?;
        fs::copy(&at, place)?;
    }
    let settings = from.join(under(folder, ".npmrc"));
    Ok(fs::read_to_string(settings).is_ok_and(|t| {
        t.lines()
            .any(|l| l.replace(' ', "") == "legacy-peer-deps=true")
    }))
}

/// Download what the owner agreed to. It must still be what the commit says.
pub(super) fn fetch(
    project: i64,
    root: &Path,
    files: &[&str],
    read: &dyn Fn(&str) -> Option<String>,
    search: &[PathBuf],
    wanted: &Fetch,
    say: &mut dyn FnMut(u64, u64),
) -> Result<()> {
    let tool = tool(&wanted.kind)?;
    let folders: Vec<&str> = wanted.folders.iter().map(String::as_str).collect();
    for folder in folders.iter().filter(|f| !f.is_empty()) {
        valid_path(folder)?;
    }
    if plan(&wanted.kind, &folders, read).as_ref() != Ok(wanted) {
        return Err("The project's lock file changed since you agreed. Nothing was downloaded. Read the build files again.".into());
    }
    let programs: Vec<String> = tool.programs.iter().map(|p| (*p).into()).collect();
    let View::Toolchain {
        roots,
        path,
        missing,
    } = runner::toolchain_in(search, &programs, &[])?
    else {
        return Err("The package tool could not be found.".into());
    };
    if let Some(name) = missing
        .iter()
        .find(|m| !["env", "sh"].contains(&m.as_str()))
    {
        return Err(format!(
            "Downloading {} packages needs {name}, which Formation did not find on this computer.",
            tool.kind
        )
        .into());
    }
    let held = running(project)?;
    outside::private(&held)?;
    let _lock =
        space::try_lock(&held)?.ok_or("Packages for this project are being downloaded already.")?;
    let stop = held.join("stop");
    let _ = fs::remove_file(&stop);
    let stage = outside::Stage::open(project, root)?;
    let dir = stage.folder("fetch")?;
    for part in ["tmp", "out", "project"] {
        fs::create_dir(dir.join(part))?;
    }
    let out = dir.join("out");
    let tree = fs::canonicalize(stage.tree())?;
    let ready = |tree: &Path| sandbox(&roots, &path, &dir, tree);
    let other = mirror(tool);
    match tool.kind {
        "Node.js" => {
            let project = dir.join("project");
            let legacy = manifests(&tree, &out, folders[0], files)?;
            let mut cmd = ready(&project)?;
            cmd.args(["--chdir", "/out", "--", "npm", "ci"]).args([
                "--ignore-scripts",
                "--no-audit",
                "--no-fund",
                "--no-update-notifier",
                "--install-links=false",
                "--userconfig=/dev/null",
                "--globalconfig=/tmp/none",
                "--cache=/tmp/npm",
            ]);
            if legacy {
                cmd.arg("--legacy-peer-deps");
            }
            cmd.arg(format!(
                "--registry={}",
                other.as_deref().unwrap_or("https://registry.npmjs.org/")
            ));
            finish(cmd, &dir, &stop, say)?;
        }
        "Rust" => {
            if let Some(other) = other {
                fs::write(
                    out.join("config.toml"),
                    format!(
                        "[source.crates-io]\nreplace-with = \"mirror\"\n\n[source.mirror]\nregistry = \"sparse+{other}\"\n"
                    ),
                )?;
            }
            for folder in &folders {
                let mut cmd = ready(&tree)?;
                cmd.args(["--setenv", "CARGO_HOME", "/out"])
                    // Outside the project, so its own settings are not read.
                    .args(["--chdir", "/tmp", "--", "cargo", "fetch", "--locked"])
                    .arg("--manifest-path")
                    .arg(format!("/work/{}", under(folder, "Cargo.toml")));
                finish(cmd, &dir, &stop, say)?;
            }
            let _ = runner::wipe(&out.join("registry/src"));
        }
        "Go" => {
            for folder in &folders {
                let mut cmd = ready(&tree)?;
                for (key, value) in [
                    ("GOMODCACHE", "/out"),
                    ("GOCACHE", "/tmp/go"),
                    ("GOPATH", "/tmp/gopath"),
                    ("GOENV", "off"),
                    ("GOWORK", "off"),
                    ("GOTOOLCHAIN", "local"),
                    ("GOFLAGS", "-modcacherw"),
                    ("GOVCS", "*:off"),
                    (
                        "GOPROXY",
                        other.as_deref().unwrap_or("https://proxy.golang.org"),
                    ),
                ] {
                    cmd.args(["--setenv", key, value]);
                }
                cmd.arg("--chdir")
                    .arg(format!("/work/{folder}"))
                    .args(["--", "go", "mod", "download"]);
                finish(cmd, &dir, &stop, say)?;
            }
            // The checks unpack the modules again from the downloaded files.
            for entry in fs::read_dir(&out)?.flatten() {
                if entry.file_name() != "cache" {
                    let _ = runner::wipe(&entry.path());
                }
            }
        }
        _ => {
            let project = dir.join("project");
            let lock = read(&under(folders[0], "uv.lock")).ok_or("The lock file is gone.")?;
            fs::write(
                project.join("uv.lock"),
                match &other {
                    // Each file is still checked against its checksum.
                    Some(other) => lock.replace(
                        "https://files.pythonhosted.org",
                        other.trim_end_matches('/'),
                    ),
                    None => lock,
                },
            )?;
            let settings = read(&under(folders[0], "pyproject.toml"))
                .ok_or("The project has no pyproject.toml.")?;
            fs::write(project.join("pyproject.toml"), settings)?;
            let mut cmd = ready(&project)?;
            for (key, value) in [
                ("UV_PROJECT_ENVIRONMENT", "/out/venv"),
                ("UV_CACHE_DIR", "/tmp/uv"),
                ("UV_LINK_MODE", "copy"),
                ("UV_PYTHON_DOWNLOADS", "never"),
                ("UV_PYTHON_PREFERENCE", "only-system"),
                ("UV_NO_PROGRESS", "1"),
            ] {
                cmd.args(["--setenv", key, value]);
            }
            cmd.args(["--chdir", "/work", "--", "uv", "sync", "--frozen"])
                .args([
                    "--no-install-project",
                    "--no-install-workspace",
                    "--no-build",
                ])
                .args(["--all-groups", "--all-extras"]);
            finish(cmd, &dir, &stop, say)?;
        }
    }
    let at = place(project, tool.kind)?;
    let parent = at.parent().ok_or("Formation's own folder is missing.")?;
    outside::private(parent)?;
    fs::write(
        dir.join("source.json"),
        serde_json::to_string_pretty(wanted)?,
    )?;
    let _ = runner::wipe(&at);
    outside::private(&at)?;
    fs::rename(&out, at.join("kept"))?;
    // Written last, so a folder without it is never used.
    fs::rename(dir.join("source.json"), at.join("source.json"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(name: &str, text: &str) -> impl Fn(&str) -> Option<String> {
        let (name, text) = (name.to_owned(), text.to_owned());
        move |path: &str| (path == name).then(|| text.clone())
    }

    #[test]
    fn npm_packages_come_only_sealed_and_from_the_registry() {
        let lock = |place: &str, from: &str, seal: &str| {
            serde_json::json!({"lockfileVersion": 3, "packages": {
                "": {"name": "app"},
                "parts/own": {"version": "1.0.0"},
                "node_modules/own": {"resolved": "parts/own", "link": true},
                place: {"resolved": from, "integrity": seal, "hasInstallScript": true},
            }})
            .to_string()
        };
        let good = "https://registry.npmjs.org/a/-/a-1.0.0.tgz";
        assert_eq!(npm(&lock("node_modules/a", good, "sha512-x")), Ok((1, 1)));
        for (from, seal) in [
            ("https://registry.npmjs.org.example/a.tgz", "sha512-x"),
            ("git+ssh://git@github.com/a/a.git#1", "sha512-x"),
            ("http://127.0.0.1/a.tgz", "sha512-x"),
            (good, ""),
        ] {
            let why = npm(&lock("node_modules/b/node_modules/a", from, seal)).unwrap_err();
            assert!(why.contains("takes a from"), "{why}");
        }
        assert!(npm(r#"{"lockfileVersion":1,"dependencies":{}}"#).is_err());
    }

    #[test]
    fn crates_modules_and_wheels_are_counted_once() {
        let table = |source: &str, seal: &str| {
            format!(
                "version = 4\n\n[[package]]\nname = \"app\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n{source}{seal}"
            )
        };
        let index = "source = \"registry+https://github.com/rust-lang/crates.io-index\"\n";
        let seal = "checksum = \"00\"\n";
        let read = {
            let text = table(index, seal);
            move |path: &str| path.ends_with("Cargo.lock").then(|| text.clone())
        };
        let plan = plan("Rust", &["", "tools"], &read).unwrap();
        assert_eq!((plan.packages, plan.from.as_str()), (1, "crates.io"));
        for bad in [
            table("source = \"git+https://example.com/a\"\n", seal),
            table(index, ""),
        ] {
            assert!(super::plan("Rust", &[""], &one("Cargo.lock", &bad)).is_err());
        }
        let sums = "example.com/a v1.0.0 h1:x=\nexample.com/a v1.0.0/go.mod h1:y=\nexample.com/b v1.0.0/go.mod h1:z=\n";
        assert_eq!(
            super::plan("Go", &[""], &one("go.sum", sums))
                .unwrap()
                .packages,
            1
        );
        let wheel = |from: &str| {
            format!(
                "version = 1\n\n[[package]]\nname = \"app\"\nsource = {{ editable = \".\" }}\n\n[[package]]\nname = \"pytest\"\nsource = {{ registry = \"https://pypi.org/simple\" }}\nwheels = [\n    {{ url = \"{from}/pytest.whl\", hash = \"sha256:00\", size = 1 }},\n]\n"
            )
        };
        assert_eq!(
            python(&wheel("https://files.pythonhosted.org/packages")),
            Ok((1, 0))
        );
        assert!(python(&wheel("https://example.com")).is_err());
        assert!(python("version = 1\n").unwrap_err().contains("pytest"));
    }

    #[test]
    fn another_lock_file_is_another_download() {
        let sums = |v: &str| format!("example.com/a {v} h1:x=\n");
        let (a, b) = (sums("v1.0.0"), sums("v1.0.1"));
        let first = plan("Go", &[""], &one("go.sum", &a)).unwrap();
        assert_ne!(
            first.lock,
            plan("Go", &[""], &one("go.sum", &b)).unwrap().lock
        );
        assert_eq!(first.label(), "1 Go package from proxy.golang.org");
        assert!(plan("Go", &[""], &|_| None).unwrap_err().contains("go.sum"));
    }
}
