//! A starting point for the owner's grant, read from the project's own build
//! files. Nothing here is saved, run or trusted. The names of files in the
//! current commit choose among a few fixed checks written below, so project
//! text never becomes part of a command. The owner reviews the result and
//! grants it with `save_runner`, or chooses a runner file instead.
use super::{
    gitbox::{Call, SOURCE},
    runner,
};
use crate::{Result, bench::*};
use rusqlite::{Connection, OptionalExtension};
use std::{collections::BTreeMap, path::PathBuf};

const LISTING: usize = 8 * 1024 * 1024;
const MANIFEST: usize = 4 * 1024 * 1024;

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

/// What the commit holds decides the kinds. `read` returns one small file.
fn kinds(
    files: &[&str],
    read: &dyn Fn(&str) -> Option<String>,
) -> (Vec<&'static Kind>, Vec<String>) {
    let has = |name: &str| files.contains(&name);
    let (mut found, mut notes): (Vec<&'static Kind>, Vec<String>) = (vec![], vec![]);
    if has("Cargo.toml") {
        // A check has no network and sees only store paths. A crate from a
        // registry or a remote must already be in one.
        match read("Cargo.lock") {
            None => notes.push("The Rust project has no Cargo.lock at its top, so its checks cannot be repeated. Commit one, or choose a runner file.".into()),
            Some(lock) if lock.lines().any(|l| l.trim_start().starts_with("source = ")) => notes.push("The Rust project uses crates from outside the repository. Checks run with no network, so it needs a runner file that lists vendored crates.".into()),
            Some(_) => found.push(&RUST),
        }
    }
    if files.iter().any(|f| python_test(f)) {
        found.push(&PYTHON);
    }
    if has("package.json") && files.iter().any(|f| node_test(f)) {
        found.push(&NODE);
    }
    if has("go.mod") {
        match read("go.mod") {
            Some(module) if !module.lines().any(|l| l.trim_start().starts_with("require")) => {
                found.push(&GO)
            }
            _ => notes.push("The Go project uses modules from outside the repository. Checks run with no network, so it needs a runner file.".into()),
        }
    }
    (found, notes)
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

pub(super) fn suggest(db: &Connection, project: i64) -> Result<View> {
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
    let (found, mut notes) = kinds(&files, &read);
    let mut names = vec![];
    let (mut roots, mut path): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let (mut env, mut checks) = (BTreeMap::new(), vec![]);
    for kind in found {
        let programs: Vec<String> = kind.programs.iter().map(|p| (*p).into()).collect();
        let View::Toolchain {
            roots: needs,
            path: at,
            missing,
        } = runner::toolchain(&programs, &[])?
        else {
            continue;
        };
        if !missing.is_empty() {
            notes.push(format!(
                "The {} checks need {}, which Formation did not find in the Nix store. Start Formation where those programs are available, or choose a runner file.",
                kind.name,
                missing.join(", ")
            ));
            continue;
        }
        names.push(kind.name.to_owned());
        roots.extend(needs);
        path.extend(at);
        env.extend(kind.env.iter().map(|(k, v)| ((*k).into(), (*v).into())));
        checks.extend(
            kind.checks
                .iter()
                .map(|(name, argv, cache, seconds)| Check {
                    name: (*name).into(),
                    argv: argv.iter().map(|a| (*a).into()).collect(),
                    folder: String::new(),
                    cache: *cache,
                    limits: limits(*seconds),
                }),
        );
    }
    if names.is_empty() && notes.is_empty() {
        notes
            .push("Formation found no build files it has checks for. Choose a runner file.".into());
    }
    roots.sort_unstable();
    roots.dedup();
    let mut seen: Vec<String> = vec![];
    path.retain(|p| {
        let new = !seen.contains(p);
        seen.push(p.clone());
        new
    });
    let runner = (!checks.is_empty()).then(|| {
        Box::new(Runner {
            schema: RUNNER_SCHEMA.into(),
            roots,
            path,
            env,
            files: BTreeMap::new(),
            checks,
        })
    });
    if let Some(runner) = &runner {
        validate_runner(runner)?;
    }
    Ok(View::Suggested {
        project,
        kinds: names,
        notes,
        runner,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(files: &[&str], lock: &str) -> (Vec<&'static str>, usize) {
        let (kinds, notes) = kinds(files, &|path| {
            files.contains(&path).then(|| lock.to_owned())
        });
        (kinds.iter().map(|k| k.name).collect(), notes.len())
    }

    #[test]
    fn file_names_choose_fixed_checks_and_outside_code_is_never_guessed() {
        assert_eq!(found(&["README.md"], ""), (vec![], 0));
        assert_eq!(
            found(
                &["Cargo.toml", "Cargo.lock", "src/lib.rs"],
                "[[package]]\nname = \"a\"\n"
            ),
            (vec!["Rust"], 0)
        );
        // A registry crate cannot be fetched inside a check.
        let outside = "[[package]]\nsource = \"registry+https://example.invalid\"\n";
        assert_eq!(found(&["Cargo.toml", "Cargo.lock"], outside), (vec![], 1));
        assert_eq!(found(&["Cargo.toml"], ""), (vec![], 1));
        assert_eq!(
            found(&["app/Cargo.toml", "app/Cargo.lock"], ""),
            (vec![], 0)
        );
        assert_eq!(
            found(&["tests/unit/test_a.py", "package.json", "a.test.mjs"], ""),
            (vec!["Python", "Node.js"], 0)
        );
        assert_eq!(found(&["src/test_a.py", "package.json"], ""), (vec![], 0));
        assert_eq!(found(&["go.mod"], "module a\n\ngo 1.25\n"), (vec!["Go"], 0));
        assert_eq!(
            found(&["go.mod"], "module a\nrequire b v1.0.0\n"),
            (vec![], 1)
        );
    }

    #[test]
    fn every_fixed_check_is_one_an_owner_could_save() {
        for kind in [&RUST, &PYTHON, &NODE, &GO] {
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
