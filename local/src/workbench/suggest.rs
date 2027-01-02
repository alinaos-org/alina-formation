//! A starting point for the owner's grant, read from the project's own build
//! files. Nothing here is saved, run or trusted. The names of files in the
//! current commit choose among a few fixed checks written below. Project text
//! becomes part of a command in one case: the project's own formation.json
//! proposes its checks. A note then says so, and the owner reads each command
//! first. The owner reviews the result and grants it with `save_runner`, or
//! chooses a runner file instead.
use super::{
    fetch,
    gitbox::{Call, SOURCE},
    outside, repos, rules, runner,
};
use crate::{Result, bench::*};
use rusqlite::Connection;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

const LISTING: usize = 8 * 1024 * 1024;
const MANIFEST: usize = 4 * 1024 * 1024;

/// What the tests of real projects often run besides their own tools. Each is
/// granted when this computer has it from Nix, and never asked for.
const COMMON: &[&str] = &[
    "bash", "cat", "grep", "sed", "awk", "find", "xargs", "diff", "tar", "gzip", "which", "git",
];

/// Said of a project whose first tests a run will write.
const UNTESTED: &str = "{} has no tests that Formation found. A run writes the first ones for its goal, and this check runs them.";

/// Folders with their own build files that one grant covers.
const SITES: usize = 6;

/// One kind of project Formation knows fixed checks for.
pub(super) struct Kind {
    /// What the owner hears it called.
    pub(super) name: &'static str,
    programs: &'static [&'static str],
    env: &'static [(&'static str, &'static str)],
    pub(super) checks: &'static [(&'static str, &'static [&'static str], Cache, u32)],
}

const RUST: Kind = Kind {
    name: "Rust",
    programs: &[
        "cargo",
        "rustc",
        "cc",
        "ld",
        "rustfmt",
        "cargo-fmt",
        "clippy-driver",
        "cargo-clippy",
        "env",
        "sh",
    ],
    env: &[
        ("CARGO_TARGET_DIR", "/cache/target"),
        ("CARGO_NET_OFFLINE", "true"),
        ("CARGO_TERM_COLOR", "never"),
    ],
    checks: &[
        (
            "rust-tests",
            &["cargo", "test", "--locked", "--offline"],
            Cache::Kept,
            1800,
        ),
        (
            "rust-lint",
            &[
                "cargo",
                "clippy",
                "--locked",
                "--offline",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
            Cache::Kept,
            1800,
        ),
        (
            "rust-format",
            &["cargo", "fmt", "--check"],
            Cache::Fresh,
            120,
        ),
    ],
};
/// A library that commits no lock file. Its crates come only from the copy
/// made for the grant, which holds one version of each, so a check that writes
/// its own lock file gets the same versions every time.
const RUST_OPEN: Kind = Kind {
    checks: &[
        (
            "rust-tests",
            &["cargo", "test", "--offline"],
            Cache::Kept,
            1800,
        ),
        (
            "rust-lint",
            &[
                "cargo",
                "clippy",
                "--offline",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
            Cache::Kept,
            1800,
        ),
        RUST.checks[2],
    ],
    ..RUST
};
const PYTHON: Kind = Kind {
    name: "Python",
    programs: &["python3", "env", "sh"],
    env: &[("PYTHONDONTWRITEBYTECODE", "1")],
    checks: &[(
        "python-tests",
        &["python3", "-B", "-m", "unittest", "discover", "-s", "tests"],
        Cache::Fresh,
        600,
    )],
};
const PYTEST: Kind = Kind {
    name: "Python",
    programs: &["python3", "env", "sh"],
    env: &[("PYTHONDONTWRITEBYTECODE", "1")],
    checks: &[(
        "python-tests",
        &[
            "python3",
            "-B",
            "-m",
            "pytest",
            "-q",
            "-p",
            "no:cacheprovider",
        ],
        Cache::Fresh,
        900,
    )],
};
/// A project without tests. A run writes the first ones, so the check passes
/// until there are some. unittest ends with 5 when it finds none.
const PYTHON_FIRST: Kind = Kind {
    checks: &[(
        "python-tests",
        &[
            "sh",
            "-c",
            "[ -d tests ] || { echo 'No tests in the tests folder yet.'; exit 0; }; \"$@\"; code=$?; [ $code != 5 ] || exit 0; exit $code",
            "sh",
            "python3",
            "-B",
            "-m",
            "unittest",
            "discover",
            "-s",
            "tests",
        ],
        Cache::Fresh,
        600,
    )],
    ..PYTHON
};
/// Runs the project's own test script, inside the same limits.
const NPM: Kind = Kind {
    name: "Node.js",
    programs: &["npm", "node", "env", "sh"],
    env: &[
        ("CI", "true"),
        ("NPM_CONFIG_OFFLINE", "true"),
        ("NPM_CONFIG_UPDATE_NOTIFIER", "false"),
    ],
    checks: &[("node-tests", &["npm", "test"], Cache::Fresh, 900)],
};
const NODE: Kind = Kind {
    name: "Node.js",
    programs: &["node", "env", "sh"],
    env: &[],
    checks: &[("node-tests", &["node", "--test"], Cache::Fresh, 600)],
};
const GO: Kind = Kind {
    name: "Go",
    programs: &["go", "env", "sh"],
    env: &[
        ("CGO_ENABLED", "0"),
        ("GOCACHE", "/cache/go"),
        ("GOFLAGS", "-mod=readonly"),
        ("GOPROXY", "off"),
        ("GOTOOLCHAIN", "local"),
    ],
    checks: &[
        ("go-tests", &["go", "test", "./..."], Cache::Kept, 1200),
        ("go-vet", &["go", "vet", "./..."], Cache::Kept, 600),
    ],
};

/// A project that commits its packages in a vendor folder needs nothing else.
/// The flag stands on the command, because one grant can hold both kinds.
const GO_VENDORED: Kind = Kind {
    checks: &[
        (
            "go-tests",
            &["go", "test", "-mod=vendor", "./..."],
            Cache::Kept,
            1200,
        ),
        (
            "go-vet",
            &["go", "vet", "-mod=vendor", "./..."],
            Cache::Kept,
            600,
        ),
    ],
    ..GO
};
/// CTest configures, builds and tests in one command, outside the source.
const CMAKE: Kind = Kind {
    name: "CMake",
    programs: &[
        "ctest", "cmake", "make", "cc", "c++", "ld", "ar", "env", "sh",
    ],
    env: &[("MAKEFLAGS", "-j4")],
    checks: &[(
        "cmake-tests",
        &[
            "ctest",
            "--build-and-test",
            ".",
            "/cache/cmake",
            "--build-generator",
            "Unix Makefiles",
            "--build-options",
            "-DBUILD_TESTING=ON",
            "-DFETCHCONTENT_FULLY_DISCONNECTED=ON",
            "--test-command",
            "ctest",
            "--output-on-failure",
            "--no-tests=error",
        ],
        Cache::Kept,
        1800,
    )],
};

/// Tools that check style. A Rust project can be tested without them.
const STYLE: &[&str] = &["rustfmt", "cargo-fmt", "clippy-driver", "cargo-clippy"];

/// What an owner's own command often runs. Each is granted when it is here.
const USUAL: &[&str] = &[
    "make", "cc", "c++", "ld", "ar", "cmake", "ctest", "python3", "node", "npm", "go", "cargo",
    "rustc",
];

/// Words at the start of a command that are the shell's own.
const SHELL: &[&str] = &[
    "cd", "test", "[", "export", "set", "exec", "for", "if", "while", "{", "(", "!",
];

/// What a site needs from outside the repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Need {
    Nothing,
    Crates,
    /// Versions to choose first, because the project commits no lock file.
    Unlocked,
    Modules,
    /// pytest and whatever the tests import.
    Python,
    /// Whatever the code imports, when the project has an environment.
    Imports,
    Node,
}

/// One folder of the project that has checks of one kind.
pub(super) struct Site {
    pub(super) folder: String,
    pub(super) kind: &'static Kind,
    pub(super) need: Need,
    /// The folder whose Cargo.lock a Rust site builds with.
    lock: String,
    /// A version file that the project's build writes and its commit lacks.
    version: Option<String>,
}

/// A folder of a repository that sits in the folder `top`.
fn at(top: &str, folder: &str) -> String {
    if folder.is_empty() {
        top.to_owned()
    } else {
        under(top, folder)
    }
}

pub(super) fn under(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

/// The folder whose Cargo.lock a crate builds with: its own, or that of the
/// workspace it belongs to. A crate below another one that is in no workspace
/// builds alone.
fn lock_folder<'a>(
    files: &[&str],
    read: &dyn Fn(&str) -> Option<String>,
    folder: &'a str,
) -> &'a str {
    let workspace = |at: &str| {
        let text = read(&under(at, "Cargo.toml"))?;
        let from = text
            .lines()
            .position(|l| l.trim_start().starts_with("[workspace"))?;
        Some(text.lines().skip(from).collect::<Vec<_>>().join("\n"))
    };
    if files.contains(&under(folder, "Cargo.lock").as_str()) || workspace(folder).is_some() {
        return folder;
    }
    let mut at = folder;
    while !at.is_empty() {
        at = at.rsplit_once('/').map_or("", |(above, _)| above);
        let Some(text) = workspace(at) else { continue };
        let left_out = text.split_once("exclude").is_some_and(|(_, rest)| {
            let list = rest.split(']').next().unwrap_or(rest);
            within(at, folder).is_some_and(|name| {
                list.split(['"', '\''])
                    .any(|e| !e.is_empty() && Path::new(name).starts_with(e))
            })
        });
        let locked = files.contains(&under(at, "Cargo.lock").as_str());
        return if locked && !left_out { at } else { folder };
    }
    folder
}

fn within<'a>(folder: &str, path: &'a str) -> Option<&'a str> {
    if folder.is_empty() {
        Some(path)
    } else {
        path.strip_prefix(folder)?.strip_prefix('/')
    }
}

/// Compiled packages can still work without a library some of them name.
fn lacking(names: &[String]) -> String {
    const SHOWN: usize = 6;
    let more = match names.len().saturating_sub(SHOWN) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    let names: Vec<&str> = names.iter().take(SHOWN).map(String::as_str).collect();
    format!(
        "Some Python packages ask for {}{more}, which this Python does not come with. Tests that use them may fail. If they do, install the library, or add it to the project's Nix development shell.",
        names.join(", ")
    )
}

/// A Python file unittest would load from the tests folder.
fn python_test(path: &str) -> bool {
    path.starts_with("tests/")
        && path
            .rsplit('/')
            .next()
            .is_some_and(|n| n.starts_with("test") && n.ends_with(".py"))
}

/// A file that shows or feeds something else, and says nothing of the project.
fn sample(path: &str) -> bool {
    path.split('/')
        .any(|part| matches!(part, "example" | "examples" | "fixtures" | "testdata"))
}

/// CTest finds tests only when the top file turns it on. CMake reads the names
/// of its commands without regard to case.
fn declares_tests(text: &str) -> bool {
    text.lines().any(|line| {
        let line: String = line
            .split('#')
            .next()
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();
        line.starts_with("enable_testing(") || line.starts_with("include(ctest")
    })
}

/// The Python file that setuptools-scm or hatch-vcs writes at build time. The
/// name goes into a command, so only plain characters count.
fn version_file(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        matches!(key.trim(), "version-file" | "version_file" | "write_to").then_some(())?;
        let value = value.trim();
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let file = value[1..].split(quote).next()?;
        let plain = file.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with(['.', '-'])
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        });
        (plain && file.ends_with(".py")).then(|| file.to_owned())
    })
}

/// The check, after a step that writes the version file. The check's own words
/// stay last, so tests can still be left out by adding to them.
fn with_version(file: &str, argv: Vec<String>) -> Vec<String> {
    let step = format!(
        "printf '%s\\n' '__version__ = version = \"0.0.0\"' '__version_tuple__ = version_tuple = (0, 0, 0)' > {file} && exec \"$@\""
    );
    ["sh".into(), "-c".into(), step, "sh".into()]
        .into_iter()
        .chain(argv)
        .collect()
}

fn node_test(path: &str) -> bool {
    [".test.js", ".test.mjs", ".test.cjs"]
        .iter()
        .any(|end| path.ends_with(end))
}

/// The top folder of a repository, then folders up to two deep in it that have
/// build files.
fn folders(top: &str, files: &[&str]) -> Vec<String> {
    let mut found: Vec<String> = files
        .iter()
        .filter_map(|f| {
            let (folder, name) = within(top, f)?.rsplit_once('/')?;
            (matches!(
                name,
                "Cargo.lock" | "go.mod" | "package.json" | "pyproject.toml"
            ) && folder.split('/').count() <= 2
                && !folder.split('/').any(|p| {
                    matches!(
                        p,
                        "node_modules" | "vendor" | "testdata" | "fixtures" | "examples"
                    ) || p.starts_with('.')
                }))
            .then(|| folder.to_owned())
        })
        .collect();
    found.sort_unstable_by(|a, b| (a.split('/').count(), a).cmp(&(b.split('/').count(), b)));
    found.dedup();
    found.insert(0, String::new());
    found.iter().map(|f| at(top, f)).collect()
}

#[cfg(test)]
pub(super) fn sites(
    files: &[&str],
    read: &dyn Fn(&str) -> Option<String>,
) -> (Vec<Site>, Vec<String>) {
    sites_with(&[String::new()], files, read, &|_| true)
}

/// What the commits hold decides the sites. `tops` are the folders of the
/// repositories a goal may change, and the files are theirs. `read` returns one small file.
/// `installed` says whether a folder's Node.js packages are on this computer.
fn sites_with(
    tops: &[String],
    files: &[&str],
    read: &dyn Fn(&str) -> Option<String>,
    installed: &dyn Fn(&str) -> bool,
) -> (Vec<Site>, Vec<String>) {
    let (mut found, mut notes): (Vec<Site>, Vec<String>) = (vec![], vec![]);
    let mut untested: Vec<(String, &str)> = vec![];
    let mut all: Vec<(String, String)> = vec![];
    for top in tops {
        all.extend(folders(top, files).into_iter().map(|f| (top.clone(), f)));
    }
    // A repository can sit in a folder of another. It is looked at once.
    let mut seen: Vec<String> = vec![];
    all.retain(|(top, folder)| {
        let own = tops
            .iter()
            .filter(|t| *t == folder || within(t, folder).is_some())
            .max_by_key(|t| t.len());
        let keep = own == Some(top) && !seen.contains(folder);
        seen.push(folder.clone());
        keep
    });
    for (top, folder) in all {
        let first = folder == top;
        let at = |name: &str| under(&folder, name);
        let has = |name: &str| files.contains(&at(name).as_str());
        let lock = lock_folder(files, read, &folder);
        let add = |found: &mut Vec<Site>, kind, need| {
            found.push(Site {
                folder: folder.clone(),
                kind,
                need,
                lock: lock.to_owned(),
                version: None,
            });
        };
        if has("Cargo.toml") {
            match read(&under(lock, "Cargo.lock")) {
                None => add(&mut found, &RUST_OPEN, Need::Unlocked),
                Some(lock) => add(
                    &mut found,
                    &RUST,
                    if outside::outside_crates(&lock) {
                        Need::Crates
                    } else {
                        Need::Nothing
                    },
                ),
            }
        }
        if has("go.mod") {
            let vendored = has("vendor/modules.txt");
            let outside = !vendored
                && read(&at("go.mod"))
                    .is_none_or(|m| m.lines().any(|l| l.trim_start().starts_with("require")));
            add(
                &mut found,
                if vendored { &GO_VENDORED } else { &GO },
                if outside {
                    Need::Modules
                } else {
                    Need::Nothing
                },
            );
        }
        // One build folder is kept, so only the project at the top gets it.
        if first
            && !found.iter().any(|s| s.kind.name == "CMake")
            && let Some(text) = read(&at("CMakeLists.txt"))
        {
            if declares_tests(&text) {
                add(&mut found, &CMAKE, Need::Nothing);
            } else {
                notes.push("The CMake project does not turn on CTest in its top CMakeLists.txt, so Formation has no check for it. Give the command that tests it, or choose a runner file.".into());
            }
        }
        let own: Vec<&str> = files.iter().filter_map(|f| within(&folder, f)).collect();
        let compiled = has("Cargo.toml") || has("go.mod");
        let mut version = None;
        // A folder without its own Python settings belongs to the one above.
        let python = first || has("pyproject.toml");
        if python {
            let pytest = has("pytest.ini")
                || own
                    .iter()
                    .any(|f| f.rsplit('/').next() == Some("conftest.py") && !sample(f))
                || [
                    "pyproject.toml",
                    "requirements.txt",
                    "requirements-dev.txt",
                    "setup.cfg",
                    "tox.ini",
                ]
                .iter()
                .any(|f| read(&at(f)).is_some_and(|t| t.contains("pytest")));
            let tests = own.iter().any(|f| {
                python_test(f)
                    || pytest
                        && f.rsplit('/').next().is_some_and(|n| {
                            n.ends_with(".py")
                                && (n.starts_with("test_") || n.ends_with("_test.py"))
                        })
            });
            // The Python files of a C project drive its built program, and
            // those of any other project are its helpers.
            let package = [
                "pyproject.toml",
                "setup.py",
                "setup.cfg",
                "requirements.txt",
            ]
            .iter()
            .any(|f| has(f));
            let native = ["CMakeLists.txt", "configure.ac", "meson.build"]
                .iter()
                .any(|f| has(f));
            if native && !package {
                if tests {
                    notes.push("The Python tests of this C or C++ project probably need its built program, so Formation has no check for them. Give the command that builds and tests it.".into());
                }
            } else if tests && pytest {
                add(&mut found, &PYTEST, Need::Python);
            } else if tests {
                add(&mut found, &PYTHON, Need::Nothing);
            } else if first
                && !pytest
                && (package || !compiled)
                && own.iter().any(|f| f.ends_with(".py"))
            {
                // The check at the top finds the tests of every folder.
                untested.push((folder.clone(), "Python"));
                add(&mut found, &PYTHON_FIRST, Need::Imports);
            }
            if tests
                && (package || !native)
                && let Some(file) = read(&at("pyproject.toml"))
                    .as_deref()
                    .and_then(version_file)
                && !has(&file)
            {
                notes.push(format!("The project's build writes {file}, which its commit lacks. The Python check writes one with the version 0.0.0 into its private copy."));
                version = Some(file);
            }
        }
        if let Some(text) = read(&at("package.json")) {
            let manifest: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            let uses = ["dependencies", "devDependencies", "optionalDependencies"]
                .iter()
                .any(|k| manifest[k].as_object().is_some_and(|o| !o.is_empty()));
            let need = if uses { Need::Node } else { Need::Nothing };
            let script = manifest["scripts"]["test"]
                .as_str()
                .is_some_and(|s| !s.contains("no test specified"));
            if script {
                add(&mut found, &NPM, need);
            } else if own.iter().any(|f| node_test(f)) {
                add(&mut found, &NODE, need);
            } else if !has("tsconfig.json")
                && own
                    .iter()
                    .any(|f| [".js", ".mjs", ".cjs"].iter().any(|end| f.ends_with(end)))
            {
                // Node.js passes when it finds no test file.
                untested.push((folder.clone(), "Node.js"));
                add(&mut found, &NODE, need);
            }
        }
        if version.is_some()
            && let Some(site) = found
                .iter_mut()
                .rfind(|s| s.folder == folder && s.kind.name == "Python")
        {
            site.version = version;
        }
    }
    // A check without tests is a way to start. A project that has other checks
    // can start with those.
    let empty = |s: &Site| {
        untested
            .iter()
            .any(|(f, n)| *f == s.folder && *n == s.kind.name)
    };
    if !found.iter().all(empty) {
        found.retain(|s| !empty(s));
        untested.clear();
    }
    for (folder, name) in untested {
        let what = if folder.is_empty() {
            format!("The {name} project")
        } else {
            format!("The {name} project in {folder}")
        };
        notes.push(UNTESTED.replace("{}", &what));
    }
    // One grant has one Python path and one node_modules folder. A folder
    // whose packages are here comes before one whose packages are not.
    let outside = |s: &Site| s.kind.name == "Node.js" && s.need != Need::Nothing;
    if let Some(ready) = found
        .iter()
        .position(|s| outside(s) && installed(&s.folder))
        && let Some(first) = found.iter().position(outside)
    {
        found[first..=ready].rotate_right(1);
    }
    for name in ["Python", "Node.js"] {
        let mut first = true;
        found.retain(|s| {
            let keep = s.kind.name != name || s.need == Need::Nothing || std::mem::take(&mut first);
            if !keep {
                notes.push(format!("Only one folder with outside {name} packages fits in a grant, so {} was left out.", s.folder));
            }
            keep
        });
    }
    if found.len() > SITES {
        notes.push(format!(
            "This project has many parts. The first {SITES} are covered."
        ));
        found.truncate(SITES);
    }
    (found, notes)
}

/// A check's name, led by its folder when it is not at the top.
fn named(folder: &str, check: &str) -> String {
    if folder.is_empty() {
        return check.to_owned();
    }
    let mut lead: String = folder
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    lead.truncate(39 - check.len());
    let lead = lead.trim_matches('-');
    if lead.is_empty() {
        check.to_owned()
    } else {
        format!("{lead}-{check}")
    }
}

/// Fixed ceilings. The owner can change them in a runner file.
pub(super) fn limits(seconds: u32) -> Limits {
    Limits {
        seconds,
        memory_mib: 4096,
        tasks: 1024,
        cpus: 4,
        output_kib: 1024,
        disk_mib: 4096,
    }
}

/// The grant being put together.
#[derive(Default)]
struct Draft {
    names: Vec<String>,
    roots: Vec<String>,
    path: Vec<String>,
    env: BTreeMap<String, String>,
    files: BTreeMap<String, String>,
    modules: String,
    checks: Vec<Check>,
}

impl Draft {
    fn gain(&mut self, more: outside::Gained) {
        self.roots.extend(more.roots);
        self.env.extend(more.env);
        self.files.extend(more.files);
        if !more.modules.is_empty() {
            self.modules = more.modules;
        }
    }

    /// `bare` leaves out the checks that need a tool for style.
    fn cover(&mut self, site: &Site, bare: bool) {
        if !self.names.iter().any(|n| n == site.kind.name) {
            self.names.push(site.kind.name.to_owned());
        }
        // What a package step set, such as Go's proxy, stands.
        for (key, value) in site.kind.env {
            self.env
                .entry((*key).into())
                .or_insert_with(|| (*value).into());
        }
        for (name, argv, cache, seconds) in site.kind.checks {
            if bare && !name.ends_with("-tests") {
                continue;
            }
            let base = named(&site.folder, name);
            // Two folders can shorten to one name.
            let name = std::iter::once(base.clone())
                .chain((2..10).map(|n| format!("{}{n}", &base[..base.len().min(39)])))
                .find(|n| !self.checks.iter().any(|c| c.name == *n))
                .unwrap_or(base);
            let mut argv: Vec<String> = argv.iter().map(|a| (*a).into()).collect();
            if let Some(file) = &site.version {
                argv = with_version(file, argv);
            }
            self.checks.push(Check {
                name,
                argv,
                folder: site.folder.clone(),
                cache: *cache,
                limits: limits(*seconds),
                look: None,
            });
        }
    }
}

/// The repositories a goal may change and the files of their current commits,
/// each named by its place in a private copy.
pub(super) struct Ground {
    /// The folder of each in the copy, and where it is on this computer.
    pub(super) parts: Vec<(String, PathBuf)>,
    files: Vec<String>,
}

impl Ground {
    pub(super) fn open(db: &Connection, project: i64) -> Result<Self> {
        let parts: Vec<(String, PathBuf)> = repos::linked(db, project)?
            .into_iter()
            .filter(|l| !l.read_only)
            .map(|l| (l.at, l.root))
            .collect();
        let mut files = vec![];
        for (top, root) in &parts {
            let listing = Call::new(&["ls-tree", "-r", "-z", "--name-only", "--full-tree", "HEAD"])
                .source(root)
                .env(SOURCE)
                .seconds(60)
                .limit(LISTING)
                .run()
                .map_err(|_| "The linked repository could not be read.")?;
            files.extend(
                String::from_utf8_lossy(&listing)
                    .split('\0')
                    .filter(|f| !f.is_empty())
                    .map(|f| under(top, f)),
            );
        }
        Ok(Self { parts, files })
    }

    pub(super) fn files(&self) -> Vec<&str> {
        self.files.iter().map(String::as_str).collect()
    }

    /// The repository that holds a folder, as its own folder and its root.
    fn part(&self, folder: &str) -> Option<&(String, PathBuf)> {
        self.parts
            .iter()
            .filter(|(top, _)| top == folder || within(top, folder).is_some())
            .max_by_key(|(top, _)| top.len())
    }

    /// Where a folder of the copy is on this computer.
    fn place(&self, folder: &str) -> Option<(&str, &Path, PathBuf)> {
        let (top, root) = self.part(folder)?;
        let rest = if top == folder {
            ""
        } else {
            within(top, folder)?
        };
        Some((
            top,
            root,
            if rest.is_empty() {
                root.clone()
            } else {
                root.join(rest)
            },
        ))
    }

    /// A Python environment, with the folders it names by their place in the
    /// copy.
    fn python(&self, folder: &str, kept: Option<PathBuf>, pytest: bool) -> Option<outside::Site> {
        let (top, root, here) = self.place(folder)?;
        let mut site = match kept {
            None => outside::site(root, &here, pytest),
            Some(at) => outside::environment(root, &at.join("venv"), pytest),
        }?;
        for own in &mut site.own {
            *own = under(top, own);
        }
        Some(site)
    }
}

/// One small file of those commits.
pub(super) fn blob(ground: &Ground, files: &[&str], path: &str) -> Option<String> {
    files.contains(&path).then_some(())?;
    let (top, root) = ground.part(path)?;
    let object = format!("HEAD:{}", within(top, path)?);
    Call::new(&["cat-file", "blob", &object])
        .source(root)
        .env(SOURCE)
        .limit(MANIFEST)
        .run()
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
}

/// Download what the owner agreed to, and propose checks with it.
pub(super) fn fetched(
    db: &Connection,
    project: i64,
    wanted: &[Fetch],
    command: &str,
    say: &mut dyn FnMut(&str, u64, u64),
) -> Result<View> {
    if wanted.is_empty() || wanted.len() > SITES {
        return Err("Name the packages to download.".into());
    }
    let ground = Ground::open(db, project)?;
    let files = ground.files();
    let read = |path: &str| blob(&ground, &files, path);
    for one in wanted {
        fetch::fetch(
            db,
            project,
            &files,
            &read,
            &runner::search(),
            one,
            &mut |seconds, bytes| say(&one.kind, seconds, bytes),
        )?;
    }
    suggest(db, project, true, command)
}

pub(super) fn suggest(db: &Connection, project: i64, prepare: bool, command: &str) -> Result<View> {
    let command = command.trim();
    if command.len() > 1024 || command.chars().any(char::is_control) {
        return Err("Give the command on one line of at most 1024 characters.".into());
    }
    let ground = Ground::open(db, project)?;
    let files = ground.files();
    let read = |path: &str| blob(&ground, &files, path);
    let kept = |kind: &str, folders: &[&str]| fetch::kept(project, kind, folders, &read);
    let installed = |folder: &str| {
        (ground.place(folder)).is_some_and(|(_, _, at)| at.join("node_modules").is_dir())
            || kept("Node.js", &[folder]).is_some()
    };
    let mut fetch: Vec<Fetch> = vec![];
    let tops: Vec<String> = ground.parts.iter().map(|(top, _)| top.clone()).collect();
    let (found, mut notes) = sites_with(&tops, &files, &read, &installed);
    let own = if command.is_empty() {
        let mut said = vec![];
        let own = rules::checks(db, project, &mut said)?;
        if !own.is_empty() {
            // They speak of checks that the project's own replace.
            notes.clear();
            said.push(format!(
                "These checks come from {PROJECT_FILE} in the project. Read each command before you allow it."
            ));
        }
        notes.splice(0..0, said);
        own
    } else {
        // They speak of checks that the command replaces.
        notes.clear();
        vec![ProposedCheck {
            name: "own-tests".into(),
            command: command.into(),
            folder: String::new(),
            seconds: None,
            memory_mib: None,
        }]
    };
    let nothing = found.is_empty();
    let nix = runner::nix_store().is_ok();
    // One grant has one set of tools, so the first repository with a shell
    // gives it.
    let flake = (tops.iter()).find(|t| files.contains(&under(t, "flake.nix").as_str()));
    let shell = nix && flake.is_some();
    let place = if nix {
        "its Nix store, where every account on it can read them"
    } else {
        "Formation's own folder, where only your account can read them"
    };
    let mut search = runner::search();
    let mut draft = Draft::default();
    let mut stage = if prepare && !nothing {
        Some(outside::Stage::open(db, project)?)
    } else {
        None
    };
    let mut extra: Vec<String> = vec![];
    if let Some(stage) = stage.as_ref().filter(|_| shell) {
        match stage.shell(flake.map_or("", String::as_str)) {
            Ok(own) => {
                draft.path = own
                    .search
                    .iter()
                    .filter_map(|p| p.to_str().map(str::to_owned))
                    .take(48)
                    .collect();
                draft.env = own.env;
                extra = own.roots;
                search.splice(0..0, own.search);
            }
            Err(e) => notes.push(e.to_string()),
        }
    }
    // Asking again with `prepare` would bring in what is left out here.
    let mut more = false;
    let (mut crates, mut sums): (Vec<&Site>, Vec<&Site>) = (vec![], vec![]);
    let mut held: Vec<&Site> = vec![];
    let mut tools: BTreeMap<&'static str, (Vec<String>, Vec<String>)> = BTreeMap::new();
    let mut bare: Vec<&str> = vec![];
    for site in &found {
        let mut search = search.clone();
        let mut own = None;
        let mut need = site.need;
        if matches!(need, Need::Python | Need::Imports) {
            let pytest = need == Need::Python;
            own = ground.python(&site.folder, None, pytest).or_else(|| {
                let at = kept("Python", &[&site.folder])?;
                ground.python(&site.folder, Some(at), pytest)
            });
            if let Some(home) = own.as_ref().and_then(|s| s.home.clone()) {
                search.insert(0, home);
            }
            // The development shell or this computer may have pytest itself.
            if own.is_none() && need == Need::Imports {
                need = Need::Nothing;
            } else if own.is_none() {
                if let Some(folder) =
                    runner::locate(&search, "pytest").and_then(|p| Some(p.parent()?.to_path_buf()))
                {
                    search.insert(0, folder);
                    need = Need::Nothing;
                } else {
                    more |= shell && !prepare;
                    if let Ok(plan) = fetch::plan("Python", &[&site.folder], &read) {
                        notes.push(offered(&plan));
                        fetch.push(plan);
                        continue;
                    }
                    notes.push(if nix {
                        "The Python tests use pytest, and Formation found no environment that has it. Create one in the project's .venv folder with Python from Nix, or add pytest to its Nix development shell."
                    } else {
                        "The Python tests use pytest, and Formation found no environment that has it. Create one in the project's .venv folder, or install pytest from your distribution."
                    }.into());
                    continue;
                }
            }
        }
        // The project's own tools come first on the path.
        let common = COMMON
            .iter()
            .filter(|p| runner::locate(&search, p).is_some_and(|at| at.starts_with("/nix/store")));
        let programs: Vec<String> = site
            .kind
            .programs
            .iter()
            .chain(common)
            .map(|p| (*p).into())
            .collect();
        let View::Toolchain {
            roots: needs,
            path: at,
            mut missing,
        } = runner::toolchain_in(&search, &programs, &extra)?
        else {
            continue;
        };
        if !missing.is_empty()
            && missing.iter().all(|m| STYLE.contains(&m.as_str()))
            && (prepare || !shell)
        {
            notes.push("Formation did not find both rustfmt and Clippy, so it proposes the Rust tests without the checks of format and lint. To add those, install both and read the build files again.".into());
            bare.push(&site.folder);
            missing.clear();
        }
        if !missing.is_empty() {
            more |= shell && !prepare;
            notes.push(format!(
                "The {} checks need {}, which Formation did not find {}. {}",
                site.kind.name,
                missing.join(", "),
                if nix { "in the Nix store" } else { "on this computer" },
                if shell && !prepare {
                    "The project's own Nix development shell may have them."
                } else if !nix {
                    "Install them from your distribution, or with rustup, nvm or uv, and start Formation again."
                } else {
                    "Start Formation where those programs are available, or choose a runner file."
                }
            ));
            continue;
        }
        if let Some(own) = &own
            && !at.iter().any(|p| {
                Path::new(p)
                    .parent()
                    .is_some_and(|p| p.join("lib").join(&own.version).is_dir())
            })
        {
            notes.push(format!("The project's Python environment was made for {}, and Formation found no matching Python that a check can use.", own.version));
            continue;
        }
        let Some((_, _, here)) = ground.place(&site.folder) else {
            continue;
        };
        let mut installed = here.join("node_modules");
        if need == Need::Node && !installed.is_dir() {
            if let Some(at) = kept("Node.js", &[&site.folder]) {
                installed = at.join("node_modules");
            } else {
                match fetch::plan("Node.js", &[&site.folder], &read) {
                    Ok(plan) => {
                        notes.push(offered(&plan));
                        fetch.push(plan);
                    }
                    Err(why) => notes.push(format!("The Node.js project's packages are not installed. Run its install command once, then read the build files again. {why}")),
                }
                continue;
            }
        }
        tools.insert(site.kind.name, (needs.clone(), at.clone()));
        if need != Need::Nothing {
            let Some(stage) = &mut stage else {
                more = true;
                if need == Need::Unlocked {
                    notes.push(format!("The Rust project has no Cargo.lock in its last commit. Formation can choose versions from the crates on this computer and copy them into {place}. Nothing is downloaded, and your repository does not change."));
                    continue;
                }
                notes.push(format!(
                    "The {} checks{} use packages from outside the repository. Formation can copy them from this computer into {place}. Nothing is downloaded.",
                    site.kind.name,
                    if site.folder.is_empty() { String::new() } else { format!(" in {}", site.folder) },
                ));
                continue;
            };
            let gained = match need {
                Need::Unlocked => match stage.lock(&site.folder, &needs, &at) {
                    Ok(Some(outside)) => {
                        notes.push("The Rust project has no Cargo.lock in its last commit, so its checks use the versions Formation chose from this computer.".into());
                        if outside {
                            crates.push(site);
                            held.push(site);
                            continue;
                        }
                        Some(Ok(outside::Gained::default()))
                    }
                    Ok(None) => Some(Err("The Rust project has no Cargo.lock in its last commit, and a crate it names is not on this computer. Run cargo fetch there once, then read the build files again.".into())),
                    Err(e) => Some(Err(e)),
                },
                // These two are gathered once for every folder.
                Need::Crates => {
                    crates.push(site);
                    held.push(site);
                    continue;
                }
                Need::Modules => {
                    sums.push(site);
                    held.push(site);
                    continue;
                }
                Need::Python | Need::Imports => own.as_ref().map(|s| stage.site(&site.folder, s, &needs)),
                _ => Some(stage.node(&installed)),
            };
            match gained {
                Some(Ok(more)) => {
                    if !more.missing.is_empty() {
                        notes.push(lacking(&more.missing));
                    }
                    draft.gain(more);
                }
                Some(Err(e)) => {
                    notes.push(e.to_string());
                    continue;
                }
                None => continue,
            }
        }
        draft.roots.extend(needs);
        draft.path.extend(at);
        draft.cover(site, bare.contains(&site.folder.as_str()));
    }
    if let Some(stage) = &mut stage {
        for (name, all) in [("Rust", &crates), ("Go", &sums)] {
            let Some((needs, at)) = tools.get(name).filter(|_| !all.is_empty()) else {
                continue;
            };
            let gained = if name == "Rust" {
                let mut folders: Vec<&str> = all.iter().map(|s| s.lock.as_str()).collect();
                folders.sort_unstable();
                folders.dedup();
                let here = kept("Rust", &folders);
                stage.crates(&folders, needs, at, here.as_deref()).map(|(gained, missing)| {
                    // One folder of crates serves every lock file, so all are
                    // downloaded together.
                    let plan = (!missing.is_empty() && here.is_none())
                        .then(|| fetch::plan("Rust", &folders, &read).ok())
                        .flatten();
                    for folder in missing {
                        held.retain(|s| s.kind.name != name || s.lock != folder);
                        notes.push(format!(
                            "The Rust project{} uses crates that are not on this computer, or its Cargo.lock is out of date. {}",
                            if folder.is_empty() { String::new() } else { format!(" in {folder}") },
                            if plan.is_some() { "" } else { "Run cargo fetch there once, then read the build files again." }
                        ).trim_end().to_owned());
                    }
                    if let Some(plan) = plan {
                        notes.push(offered(&plan));
                        fetch.push(plan);
                    }
                    gained
                })
            } else {
                let sums: Vec<String> = all
                    .iter()
                    .filter_map(|s| {
                        read(&if s.folder.is_empty() {
                            "go.sum".to_owned()
                        } else {
                            format!("{}/go.sum", s.folder)
                        })
                    })
                    .collect();
                let folders: Vec<&str> = all.iter().map(|s| s.folder.as_str()).collect();
                let here = kept("Go", &folders);
                match stage.modules(&sums, here.as_deref()) {
                    Err(e) => match fetch::plan("Go", &folders, &read) {
                        Ok(plan) if here.is_none() => {
                            notes.push(offered(&plan));
                            fetch.push(plan);
                            Ok(None)
                        }
                        _ => Err(e),
                    },
                    gained => gained.map(Some),
                }
            };
            match gained {
                Ok(None) => {}
                Ok(Some(more)) => {
                    draft.gain(more);
                    draft.roots.extend(needs.iter().cloned());
                    draft.path.extend(at.iter().cloned());
                    for site in held.iter().filter(|s| s.kind.name == name) {
                        draft.cover(site, bare.contains(&site.folder.as_str()));
                    }
                }
                Err(e) => notes.push(e.to_string()),
            }
        }
        let saved = runner::saved(db, project)?.map_or_else(Vec::new, |s| s.runner.roots);
        stage.settle(&saved);
    }
    if !own.is_empty() {
        own_commands(&mut draft, &search, &extra, &own, &mut notes)?;
    } else if nothing && notes.is_empty() {
        notes.push("Formation found no project it has checks for. It knows Rust, Go, Python, Node.js, and C and C++ with CMake. For anything else, give the command that tests it, or choose a runner file.".into());
    }
    draft.roots.sort_unstable();
    draft.roots.dedup();
    let mut seen: Vec<String> = vec![];
    draft.path.retain(|p| {
        let new = !seen.contains(p);
        seen.push(p.clone());
        new
    });
    notes.dedup();
    let runner = (!draft.checks.is_empty()).then(|| {
        Box::new(Runner {
            schema: RUNNER_SCHEMA.into(),
            roots: draft.roots,
            path: draft.path,
            env: draft.env,
            files: draft.files,
            modules: draft.modules,
            checks: draft.checks,
        })
    });
    if let Some(runner) = &runner {
        validate_runner(runner)?;
    }
    Ok(View::Suggested {
        project,
        kinds: draft.names,
        notes,
        prepare: more,
        runner,
        fetch,
    })
}

/// What the owner is asked before a download.
fn offered(plan: &Fetch) -> String {
    let folders: Vec<&str> = plan
        .folders
        .iter()
        .map(String::as_str)
        .filter(|f| !f.is_empty())
        .collect();
    format!(
        "The {} checks{} need packages this computer does not have. Formation can download {} into its own folder, each checked against the lock file. Nothing in them runs during the download{}.",
        plan.kind,
        if folders.is_empty() {
            String::new()
        } else {
            format!(" in {}", folders.join(", "))
        },
        plan.label(),
        match plan.scripts {
            0 => String::new(),
            1 => ", and 1 of them has an install script that will not run".into(),
            n => format!(", and {n} of them have install scripts that will not run"),
        }
    )
}

/// The programs a command of its owner may need: the first word, and each
/// usual tool or other word that names a program on this computer.
pub(super) fn words(search: &[PathBuf], command: &str) -> Vec<String> {
    let mut programs: Vec<String> = vec![];
    let plain = |w: &str| {
        w.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.+".contains(&b))
            && !w.starts_with(['-', '.'])
    };
    let first = command.split_whitespace().next().unwrap_or_default();
    if plain(first) && !SHELL.contains(&first) {
        programs.push(first.into());
    }
    for name in USUAL
        .iter()
        .chain(COMMON)
        .copied()
        .chain(command.split_whitespace().filter(|w| plain(w)))
    {
        if programs.len() < 58
            && !matches!(name, "sh" | "env")
            && !programs.iter().any(|p| p == name)
            && runner::locate(search, name).is_some()
        {
            programs.push(name.into());
        }
    }
    programs
}

/// The owner's command, or those the project proposes, in place of the checks
/// that were found. The packages and settings those would have used stay.
fn own_commands(
    draft: &mut Draft,
    search: &[PathBuf],
    extra: &[String],
    own: &[ProposedCheck],
    notes: &mut Vec<String>,
) -> Result<()> {
    draft.checks.clear();
    let mut programs: Vec<String> = ["sh", "env"].map(String::from).to_vec();
    for name in own.iter().flat_map(|c| words(search, &c.command)) {
        if programs.len() < 60 && !programs.contains(&name) {
            programs.push(name);
        }
    }
    let View::Toolchain {
        roots,
        path,
        missing,
    } = runner::toolchain_in(search, &programs, extra)?
    else {
        return Ok(());
    };
    if !missing.is_empty() {
        notes.push(format!(
            "Formation did not find {} on this computer. Install it from your distribution, and {}.",
            missing.join(", "),
            if own.iter().any(|c| c.name == "own-tests") {
                "give the command again"
            } else {
                "read the project again, or give your own command"
            }
        ));
        return Ok(());
    }
    draft.roots.extend(roots);
    draft.path.extend(path);
    for check in own {
        let usual = limits(check.seconds.unwrap_or(1800));
        draft.checks.push(Check {
            name: check.name.clone(),
            argv: vec!["sh".into(), "-c".into(), check.command.clone()],
            folder: check.folder.clone(),
            cache: Cache::Kept,
            limits: Limits {
                memory_mib: check.memory_mib.unwrap_or(usual.memory_mib),
                ..usual
            },
            look: None,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(files: &[&str], text: &str) -> (Vec<(String, &'static str, Need)>, usize) {
        let (sites, notes) = sites(files, &|path| {
            files.contains(&path).then(|| text.to_owned())
        });
        (
            sites
                .into_iter()
                .map(|s| (s.folder, s.kind.name, s.need))
                .collect(),
            notes.len(),
        )
    }

    #[test]
    fn file_names_choose_fixed_checks_and_outside_code_is_named() {
        let top = |kind, need| vec![(String::new(), kind, need)];
        assert_eq!(found(&["README.md"], ""), (vec![], 0));
        let lock = "[[package]]\nname = \"a\"\n";
        assert_eq!(
            found(&["Cargo.toml", "Cargo.lock", "src/lib.rs"], lock),
            (top("Rust", Need::Nothing), 0)
        );
        let outside = "[[package]]\nsource = \"registry+https://example.invalid\"\n";
        assert_eq!(
            found(&["Cargo.toml", "Cargo.lock"], outside),
            (top("Rust", Need::Crates), 0)
        );
        assert_eq!(found(&["Cargo.toml"], ""), (top("Rust", Need::Unlocked), 0));
        assert_eq!(
            found(&["app/Cargo.toml", "app/Cargo.lock", "a/b/c/go.mod"], ""),
            (vec![("app".into(), "Rust", Need::Nothing)], 0)
        );
        assert_eq!(
            found(&["go.mod"], "module a\n\ngo 1.25\n"),
            (top("Go", Need::Nothing), 0)
        );
        assert_eq!(
            found(&["go.mod"], "module a\nrequire b v1.0.0\n"),
            (top("Go", Need::Modules), 0)
        );
        assert_eq!(
            found(
                &["go.mod", "vendor/modules.txt"],
                "module a\nrequire b v1.0.0\n"
            ),
            (top("Go", Need::Nothing), 0)
        );
        assert_eq!(
            found(
                &["CMakeLists.txt"],
                "if(TESTS)\n  Enable_Testing ()\nendif()\n"
            ),
            (top("CMake", Need::Nothing), 0)
        );
        assert_eq!(
            found(&["CMakeLists.txt"], "# enable_testing()\n"),
            (vec![], 1)
        );
        assert_eq!(
            found(&["tests/unit/test_a.py"], ""),
            (top("Python", Need::Nothing), 0)
        );
        assert_eq!(
            found(&["src/test_a.py", "conftest.py"], ""),
            (top("Python", Need::Python), 0)
        );
        assert_eq!(
            found(&["tests/http/test_a.py", "tests/http/conftest.py"], ""),
            (top("Python", Need::Python), 0)
        );
        assert_eq!(
            found(&["tests/test_a.py", "examples/conftest.py"], ""),
            (top("Python", Need::Nothing), 0)
        );
        // Tests that drive a built C program, and a helper beside Rust.
        let curl = [
            "CMakeLists.txt",
            "tests/http/test_a.py",
            "tests/http/conftest.py",
        ];
        assert_eq!(found(&curl, ""), (vec![], 2));
        assert_eq!(found(&["CMakeLists.txt", "a.py"], ""), (vec![], 1));
        assert_eq!(
            found(&["Cargo.toml", "Cargo.lock", "tool.py"], lock),
            (top("Rust", Need::Nothing), 0)
        );
        // Packages without tests beside one that has them add nothing.
        let three = [
            "tests/test_a.py",
            "b/pyproject.toml",
            "b/b.py",
            "c/package.json",
            "c/c.js",
        ];
        assert_eq!(found(&three, "{}"), (top("Python", Need::Nothing), 0));
        assert_eq!(
            found(&["b/pyproject.toml", "b/b.py"], ""),
            (top("Python", Need::Imports), 1)
        );
        // The first tests are still to be written.
        assert_eq!(
            found(&["src/test_a.py"], ""),
            (top("Python", Need::Imports), 1)
        );
        assert_eq!(
            found(&["package.json", "a.js"], "{}"),
            (top("Node.js", Need::Nothing), 1)
        );
        assert_eq!(found(&["package.json"], "{}"), (vec![], 0));
        assert_eq!(
            found(&["package.json", "a.test.mjs"], "{}"),
            (top("Node.js", Need::Nothing), 0)
        );
        let vite = r#"{"scripts":{"test":"vitest run"},"devDependencies":{"vitest":"1"}}"#;
        assert_eq!(
            found(&["package.json", "web/package.json"], vite),
            (top("Node.js", Need::Node), 1)
        );
    }

    #[test]
    fn a_node_folder_whose_packages_are_here_is_chosen_first() {
        let files = [
            "a/package.json",
            "a/package-lock.json",
            "a/x.test.js",
            "b/package.json",
            "b/package-lock.json",
            "b/x.test.js",
        ];
        let read = |path: &str| {
            (path.ends_with("package.json") && files.contains(&path)).then(|| {
                r#"{"scripts":{"test":"vitest run"},"devDependencies":{"vitest":"5"}}"#.to_owned()
            })
        };
        let chosen = |here: &str| {
            let (found, notes) =
                sites_with(&[String::new()], &files, &read, &|folder| folder == here);
            let other = if here == "b" { "so a was" } else { "so b was" };
            assert!(notes.iter().any(|n| n.contains(other)), "{notes:?}");
            found.into_iter().map(|s| s.folder).collect::<Vec<_>>()
        };
        assert_eq!(chosen("b"), ["b"]);
        assert_eq!(chosen("a"), ["a"]);
        assert_eq!(chosen("neither"), ["a"]);
    }

    #[test]
    fn a_folder_leads_the_name_of_its_checks() {
        assert_eq!(named("", "go-vet"), "go-vet");
        assert_eq!(named("desktop/GPUI", "rust-lint"), "desktop-gpui-rust-lint");
        let long = named(
            "a-very-long-folder-name/with-another-inside",
            "python-tests",
        );
        assert!(valid_check_name(&long), "{long}");
        assert_eq!(named("__", "go-vet"), "go-vet");
    }

    #[test]
    fn a_version_file_the_build_writes_is_named_and_written() {
        let text = "[tool.hatch.build.hooks.vcs]\nversion-file = \"geo/_version.py\"\n";
        assert_eq!(version_file(text).as_deref(), Some("geo/_version.py"));
        assert_eq!(
            version_file("write_to = 'a/v.py' # made").as_deref(),
            Some("a/v.py")
        );
        for bad in ["../v.py", "/v.py", "a;b.py", "a b.py", "v.txt", "-v.py", ""] {
            assert_eq!(version_file(&format!("write_to = \"{bad}\"")), None);
        }
        let read = |path: &str| (path == "pyproject.toml").then(|| text.to_owned());
        let made = ["pyproject.toml", "tests/test_a.py"];
        let (sites_, notes) = sites(&made, &read);
        assert_eq!(sites_[0].version.as_deref(), Some("geo/_version.py"));
        assert_eq!(notes.len(), 1);
        let held = ["pyproject.toml", "tests/test_a.py", "geo/_version.py"];
        assert!(sites(&held, &read).0[0].version.is_none());
        // The step runs, and then the check's own words do.
        let dir = std::env::temp_dir().join(format!("formation-version-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("geo")).unwrap();
        let argv = with_version(
            "geo/_version.py",
            vec!["cat".into(), "geo/_version.py".into()],
        );
        let out = std::process::Command::new(&argv[0])
            .args(&argv[1..])
            .current_dir(&dir)
            .output()
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let out = String::from_utf8(out.stdout).unwrap();
        assert!(out.starts_with("__version__ = version = \"0.0.0\"\n__version_tuple__"));
    }

    #[test]
    fn every_fixed_check_is_one_an_owner_could_save() {
        for kind in [
            &RUST,
            &RUST_OPEN,
            &PYTHON,
            &PYTHON_FIRST,
            &PYTEST,
            &NODE,
            &NPM,
            &GO,
            &GO_VENDORED,
            &CMAKE,
        ] {
            let runner = Runner {
                schema: RUNNER_SCHEMA.into(),
                roots: vec!["/nix/store/tool".into()],
                path: vec!["/nix/store/tool/bin".into()],
                env: kind
                    .env
                    .iter()
                    .map(|(k, v)| ((*k).into(), (*v).into()))
                    .collect(),
                files: BTreeMap::new(),
                modules: String::new(),
                checks: kind
                    .checks
                    .iter()
                    .map(|(name, argv, cache, seconds)| Check {
                        look: None,
                        name: (*name).into(),
                        argv: argv.iter().map(|a| (*a).into()).collect(),
                        folder: String::new(),
                        cache: *cache,
                        limits: limits(*seconds),
                    })
                    .collect(),
            };
            assert_eq!(validate_runner(&runner), Ok(()), "{}", kind.name);
            assert!(kind.checks.iter().all(|c| kind.programs.contains(&c.1[0])));
        }
    }
}
