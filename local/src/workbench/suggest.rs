//! A starting point for the owner's grant, read from the project's own build
//! files. Nothing here is saved, run or trusted. The names of files in the
//! current commit choose among a few fixed checks written below, so project
//! text never becomes part of a command. The owner reviews the result and
//! grants it with `save_runner`, or chooses a runner file instead.
use super::{
    gitbox::{Call, SOURCE},
    outside, runner,
};
use crate::{Result, bench::*};
use rusqlite::{Connection, OptionalExtension};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

const LISTING: usize = 8 * 1024 * 1024;
const MANIFEST: usize = 4 * 1024 * 1024;

/// Folders with their own build files that one grant covers.
const SITES: usize = 6;

/// One kind of project Formation knows fixed checks for.
struct Kind {
    /// What the owner hears it called.
    name: &'static str,
    programs: &'static [&'static str],
    env: &'static [(&'static str, &'static str)],
    checks: &'static [(&'static str, &'static [&'static str], Cache, u32)],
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

/// What a site needs from outside the repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Need {
    Nothing,
    Crates,
    /// Versions to choose first, because the project commits no lock file.
    Unlocked,
    Modules,
    /// pytest and whatever the tests import.
    Python,
    Node,
}

/// One folder of the project that has checks of one kind.
struct Site {
    folder: String,
    kind: &'static Kind,
    need: Need,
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

fn node_test(path: &str) -> bool {
    [".test.js", ".test.mjs", ".test.cjs"]
        .iter()
        .any(|end| path.ends_with(end))
}

/// The top folder, then folders up to two deep that have build files.
fn folders(files: &[&str]) -> Vec<String> {
    let mut found: Vec<String> = files
        .iter()
        .filter_map(|f| {
            let (folder, name) = f.rsplit_once('/')?;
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
    found
}

/// What the commit holds decides the sites. `read` returns one small file.
fn sites(files: &[&str], read: &dyn Fn(&str) -> Option<String>) -> (Vec<Site>, Vec<String>) {
    let (mut found, mut notes): (Vec<Site>, Vec<String>) = (vec![], vec![]);
    for folder in folders(files) {
        let at = |name: &str| {
            if folder.is_empty() {
                name.to_owned()
            } else {
                format!("{folder}/{name}")
            }
        };
        let has = |name: &str| files.contains(&at(name).as_str());
        let mut add = |kind, need| {
            found.push(Site {
                folder: folder.clone(),
                kind,
                need,
            });
        };
        if has("Cargo.toml") {
            match read(&at("Cargo.lock")) {
                None => add(&RUST_OPEN, Need::Unlocked),
                Some(lock) => add(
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
            let outside = read(&at("go.mod"))
                .is_none_or(|m| m.lines().any(|l| l.trim_start().starts_with("require")));
            add(
                &GO,
                if outside {
                    Need::Modules
                } else {
                    Need::Nothing
                },
            );
        }
        let own: Vec<&str> = files.iter().filter_map(|f| within(&folder, f)).collect();
        // A folder without its own Python settings belongs to the one above.
        let python = folder.is_empty() || has("pyproject.toml");
        if python {
            let pytest = has("pytest.ini")
                || own
                    .iter()
                    .any(|f| matches!(*f, "conftest.py" | "tests/conftest.py"))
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
            if tests && pytest {
                add(&PYTEST, Need::Python);
            } else if tests {
                add(&PYTHON, Need::Nothing);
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
                add(&NPM, need);
            } else if own.iter().any(|f| node_test(f)) {
                add(&NODE, need);
            }
        }
    }
    // One grant has one Python path and one node_modules folder.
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
fn limits(seconds: u32) -> Limits {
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

    fn cover(&mut self, site: &Site) {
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
            let base = named(&site.folder, name);
            // Two folders can shorten to one name.
            let name = std::iter::once(base.clone())
                .chain((2..10).map(|n| format!("{}{n}", &base[..base.len().min(39)])))
                .find(|n| !self.checks.iter().any(|c| c.name == *n))
                .unwrap_or(base);
            self.checks.push(Check {
                name,
                argv: argv.iter().map(|a| (*a).into()).collect(),
                folder: site.folder.clone(),
                cache: *cache,
                limits: limits(*seconds),
            });
        }
    }
}

pub(super) fn suggest(db: &Connection, project: i64, prepare: bool) -> Result<View> {
    let root: Option<String> = db
        .query_row("SELECT root FROM links WHERE project=?", [project], |r| {
            r.get(0)
        })
        .optional()?;
    let root = PathBuf::from(root.ok_or("Link a repository to this project first.")?);
    let listing = Call::new(&["ls-tree", "-r", "-z", "--name-only", "--full-tree", "HEAD"])
        .source(&root)
        .env(SOURCE)
        .seconds(60)
        .limit(LISTING)
        .run()
        .map_err(|_| "The linked repository could not be read.")?;
    let listing = String::from_utf8_lossy(&listing);
    let files: Vec<&str> = listing.split('\0').filter(|f| !f.is_empty()).collect();
    let read = |path: &str| -> Option<String> {
        files.contains(&path).then_some(())?;
        let object = format!("HEAD:{path}");
        Call::new(&["cat-file", "blob", &object])
            .source(&root)
            .env(SOURCE)
            .limit(MANIFEST)
            .run()
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
    };
    let (found, mut notes) = sites(&files, &read);
    let nothing = found.is_empty();
    let nix = runner::nix_store().is_ok();
    let shell = nix && files.contains(&"flake.nix");
    let place = if nix {
        "its Nix store, where every account on it can read them"
    } else {
        "Formation's own folder, where only your account can read them"
    };
    let mut search = runner::search();
    let mut draft = Draft::default();
    let mut stage = if prepare && !nothing {
        Some(outside::Stage::open(project, &root)?)
    } else {
        None
    };
    let mut extra: Vec<String> = vec![];
    if let Some(stage) = stage.as_ref().filter(|_| shell) {
        match stage.shell() {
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
    for site in &found {
        let mut search = search.clone();
        let mut own = None;
        let mut need = site.need;
        if need == Need::Python {
            own = outside::site(&root.join(&site.folder));
            if let Some(home) = own.as_ref().and_then(|s| s.home.clone()) {
                search.insert(0, home);
            }
            // The development shell or this computer may have pytest itself.
            if own.is_none() {
                if let Some(folder) =
                    runner::locate(&search, "pytest").and_then(|p| Some(p.parent()?.to_path_buf()))
                {
                    search.insert(0, folder);
                    need = Need::Nothing;
                } else {
                    more |= shell && !prepare;
                    notes.push(if nix {
                        "The Python tests use pytest, and Formation found no environment that has it. Create one in the project's .venv folder with Python from Nix, or add pytest to its Nix development shell."
                    } else {
                        "The Python tests use pytest, and Formation found no environment that has it. Create one in the project's .venv folder, or install pytest from your distribution."
                    }.into());
                    continue;
                }
            }
        }
        let programs: Vec<String> = site.kind.programs.iter().map(|p| (*p).into()).collect();
        let View::Toolchain {
            roots: needs,
            path: at,
            missing,
        } = runner::toolchain_in(&search, &programs, &extra)?
        else {
            continue;
        };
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
        let installed = root.join(&site.folder).join("node_modules");
        if need == Need::Node && !installed.is_dir() {
            notes.push("The Node.js project's packages are not installed. Run its install command once, then read the build files again.".into());
            continue;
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
                Need::Unlocked => match stage.lock(&needs, &at) {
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
                Need::Python => own.as_ref().map(|s| stage.site(&site.folder, s, &needs)),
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
        draft.cover(site);
    }
    if let Some(stage) = &mut stage {
        for (name, all) in [("Rust", &crates), ("Go", &sums)] {
            let Some((needs, at)) = tools.get(name).filter(|_| !all.is_empty()) else {
                continue;
            };
            let gained = if name == "Rust" {
                let folders: Vec<&str> = all.iter().map(|s| s.folder.as_str()).collect();
                stage.crates(&folders, needs, at).map(|(gained, missing)| {
                    for folder in missing {
                        held.retain(|s| s.kind.name != name || s.folder != folder);
                        notes.push(format!(
                            "The Rust project{} uses crates that are not on this computer, or its Cargo.lock is out of date. Run cargo fetch there once, then read the build files again.",
                            if folder.is_empty() { String::new() } else { format!(" in {folder}") }
                        ));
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
                stage.modules(&sums).map(Some)
            };
            match gained {
                Ok(None) => {}
                Ok(Some(more)) => {
                    draft.gain(more);
                    draft.roots.extend(needs.iter().cloned());
                    draft.path.extend(at.iter().cloned());
                    for site in held.iter().filter(|s| s.kind.name == name) {
                        draft.cover(site);
                    }
                }
                Err(e) => notes.push(e.to_string()),
            }
        }
        let saved = runner::saved(db, project)?.map_or_else(Vec::new, |s| s.runner.roots);
        stage.settle(&saved);
    }
    if nothing && notes.is_empty() {
        notes
            .push("Formation found no build files it has checks for. Choose a runner file.".into());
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
    })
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
            found(&["tests/unit/test_a.py"], ""),
            (top("Python", Need::Nothing), 0)
        );
        assert_eq!(
            found(&["src/test_a.py", "conftest.py"], ""),
            (top("Python", Need::Python), 0)
        );
        assert_eq!(found(&["src/test_a.py"], ""), (vec![], 0));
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
    fn every_fixed_check_is_one_an_owner_could_save() {
        for kind in [&RUST, &RUST_OPEN, &PYTHON, &PYTEST, &NODE, &NPM, &GO] {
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
