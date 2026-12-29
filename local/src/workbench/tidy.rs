//! Formats what a model wrote, before anything measures it.
//!
//! A model writes a good test and misses the project's line length, and a
//! granted formatting check then refuses the whole of it. Where the owner
//! granted such a check, the same program can also write the files. It runs in
//! the same sandbox under the same limits. Only files the model wrote are
//! taken from it, and only where the check passed on the untouched code, so
//! no other line of those files moves.

use super::{cycle::Run, remote, runner, space};
use crate::{Result, bench::*};
use rusqlite::Connection;
use std::{collections::BTreeMap, fs, path::Path};

/// The same command, writing where it only looked. Nothing for a command this
/// does not know well.
fn writing(argv: &[String]) -> Option<Vec<String>> {
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    let instead = match words[..] {
        ["cargo", "fmt", ..] | ["rustfmt", ..] | ["ruff", "format", ..] | ["black", ..] => None,
        ["prettier", ..] => Some("--write"),
        _ => return None,
    };
    // Anything else that only looks would leave the files as they are.
    if words.iter().filter(|w| **w == "--check").count() != 1 {
        return None;
    }
    Some(
        words
            .iter()
            .filter_map(|w| if *w == "--check" { instead } else { Some(*w) })
            .map(str::to_owned)
            .collect(),
    )
}

/// One file of the tree a check left, never through a link.
fn left(tree: &Path, path: &str) -> Option<String> {
    let mut at = tree.to_owned();
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        at.push(part);
        let seen = fs::symlink_metadata(&at).ok()?;
        let fits = if parts.peek().is_some() {
            seen.is_dir()
        } else {
            seen.is_file() && seen.len() <= MAX_FILE_BYTES as u64
        };
        if !fits {
            return None;
        }
    }
    fs::read_to_string(at).ok()
}

/// Format these files where a granted check can. Answers with the names of
/// the checks that did and how many files changed. The copy then stands at a
/// new checkpoint.
pub(super) fn format(
    db: &mut Connection,
    run: &Run,
    paths: &[String],
    stopping: &dyn Fn() -> bool,
) -> Result<Option<(String, usize)>> {
    let memo = &run.memo;
    if paths.is_empty()
        || memo.rehearsed_digest != memo.runner_digest
        || remote::place(db, run.project)?.is_some()
    {
        return Ok(None);
    }
    let Some(saved) = runner::saved(db, run.project)? else {
        return Ok(None);
    };
    let clean = |check: &Check| {
        let seen = memo.rehearsed.iter().find(|r| r.check == check.name);
        seen.is_some_and(|r| r.outcome == Outcome::Passed)
    };
    let tools: Vec<(String, Vec<String>)> = saved
        .runner
        .checks
        .iter()
        .filter(|c| clean(c))
        .filter_map(|c| Some((c.name.clone(), writing(&c.argv)?)))
        .collect();
    let (mut names, mut files) = (vec![], std::collections::BTreeSet::new());
    for (name, argv) in tools {
        if stopping() {
            break;
        }
        let writer = saved.writer(&name, argv);
        let title = writer.runner.checks[0].name.clone();
        let stop = space::dir(&run.space)?.join("stop");
        let mut found = BTreeMap::new();
        let record = runner::check_then(
            db,
            &run.space,
            &writer,
            &title,
            &mut |_, _| {
                // A stop for the run also ends this.
                if stopping() {
                    let _ = fs::write(&stop, "");
                }
            },
            &mut |tree| {
                found = paths
                    .iter()
                    .filter_map(|p| Some((p.clone(), left(tree, p)?)))
                    .collect();
            },
        )?;
        if record.outcome != Outcome::Passed || !record.detail.ended {
            continue;
        }
        let mut edits = vec![];
        for (path, text) in found {
            if let View::Source { text: before, .. } = space::read(db, &run.space, path.clone())?
                && before != text
            {
                files.insert(path.clone());
                edits.push(Edit::Write {
                    path,
                    text,
                    executable: None,
                });
            }
        }
        if edits.is_empty() {
            continue;
        }
        let change = Change {
            schema: CHANGE_SCHEMA.into(),
            parent: space::load(db, &run.space)?.head,
            summary: format!("Formatted by {name}"),
            edits,
        };
        match space::apply(db, &run.space, &change) {
            Ok(_) => names.push(name),
            // What the formatter made does not fit. The check then says so.
            Err(e) => {
                e.downcast::<space::Unfit>()?;
            }
        }
    }
    Ok((!names.is_empty()).then(|| (names.join(" and "), files.len())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_formatter_that_only_looks_is_told_to_write() {
        for (looks, writes) in [
            ("cargo fmt --check", Some("cargo fmt")),
            (
                "cargo fmt --check --manifest-path local/Cargo.toml",
                Some("cargo fmt --manifest-path local/Cargo.toml"),
            ),
            ("cargo fmt --all -- --check", Some("cargo fmt --all --")),
            ("ruff format --check .", Some("ruff format .")),
            ("black --check src", Some("black src")),
            ("prettier --check src", Some("prettier --write src")),
            ("cargo fmt", None),
            ("ruff check .", None),
            ("npm run --check", None),
            ("sh -c cargo fmt --check", None),
        ] {
            let argv: Vec<String> = looks.split(' ').map(str::to_owned).collect();
            let got = writing(&argv).map(|a| a.join(" "));
            assert_eq!(got.as_deref(), writes, "{looks}");
        }
    }

    #[test]
    fn a_link_in_the_tree_is_not_followed() {
        let base = std::env::temp_dir().join(format!("formation-tidy-{}", std::process::id()));
        fs::create_dir_all(base.join("tree/src")).unwrap();
        fs::write(base.join("secret"), "x").unwrap();
        fs::write(base.join("tree/src/a.rs"), "a").unwrap();
        std::os::unix::fs::symlink(base.join("secret"), base.join("tree/src/b.rs")).unwrap();
        std::os::unix::fs::symlink(&base, base.join("tree/out")).unwrap();
        let tree = base.join("tree");
        assert_eq!(left(&tree, "src/a.rs").as_deref(), Some("a"));
        for path in ["src/b.rs", "out/secret", "src", "missing"] {
            assert_eq!(left(&tree, path), None, "{path}");
        }
        fs::remove_dir_all(base).unwrap();
    }
}
