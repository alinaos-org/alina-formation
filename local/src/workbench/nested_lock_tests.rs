//! A crate without its own lock file, below a workspace that commits a lock.
use super::suggest::{Need, sites};

const INSIDE: &str = "[[package]]\nname = \"a\"\n";
const OUTSIDE: &str = "[[package]]\nsource = \"registry+https://example.invalid\"\n";

/// What one folder's Rust site needs, and whether its checks are locked.
fn rust(files: &[&str], lock: &str, folder: &str) -> (Need, bool) {
    below(files, lock, folder, "[workspace]\nmembers = [\"*\"]\n")
}

/// The same, where the first manifest says `top`.
fn below(files: &[&str], lock: &str, folder: &str, top: &str) -> (Need, bool) {
    let first = files.iter().find(|f| f.ends_with("Cargo.toml"));
    let read = |path: &str| {
        files.contains(&path).then(|| {
            if path.ends_with("Cargo.lock") {
                lock.to_owned()
            } else if first == Some(&path) {
                top.to_owned()
            } else {
                String::new()
            }
        })
    };
    let (found, _) = sites(files, &read);
    let site = found
        .iter()
        .find(|s| s.folder == folder && s.kind.name == "Rust")
        .unwrap();
    let checks = &site.kind.checks[..2];
    let locked = checks.iter().all(|c| c.1.contains(&"--locked"));
    (site.need, locked)
}

#[test]
fn a_lock_above_stands_for_a_crate_without_its_own() {
    let top = [
        "Cargo.toml",
        "Cargo.lock",
        "py/Cargo.toml",
        "py/pyproject.toml",
    ];
    assert_eq!(rust(&top, OUTSIDE, "py"), (Need::Crates, true));
    assert_eq!(rust(&top, INSIDE, "py"), (Need::Nothing, true));
    let below = [
        "app/Cargo.toml",
        "app/Cargo.lock",
        "app/web/Cargo.toml",
        "app/web/package.json",
    ];
    assert_eq!(rust(&below, OUTSIDE, "app/web"), (Need::Crates, true));
    assert_eq!(rust(&below, INSIDE, "app/web"), (Need::Nothing, true));
}

#[test]
fn only_a_crate_above_with_a_committed_lock_counts() {
    let no_manifest = ["Cargo.lock", "py/Cargo.toml", "py/pyproject.toml"];
    assert_eq!(rust(&no_manifest, OUTSIDE, "py"), (Need::Unlocked, false));
    let no_lock = ["Cargo.toml", "py/Cargo.toml", "py/pyproject.toml"];
    assert_eq!(rust(&no_lock, OUTSIDE, "py"), (Need::Unlocked, false));
    let sibling = [
        "app/Cargo.toml",
        "app/Cargo.lock",
        "apple/Cargo.toml",
        "apple/pyproject.toml",
    ];
    assert_eq!(rust(&sibling, OUTSIDE, "apple"), (Need::Unlocked, false));
}

#[test]
fn a_crate_outside_the_workspace_above_builds_alone() {
    let files = [
        "Cargo.toml",
        "Cargo.lock",
        "py/Cargo.toml",
        "py/pyproject.toml",
    ];
    for (top, member) in [
        ("[package]\nname = \"a\"\n", false),
        ("[workspace]\nexclude = [\"fuzz\", \"py\"]\n", false),
        (
            "[workspace]\nexclude = [\"pyre\"]\nmembers = [\"py\"]\n",
            true,
        ),
        ("[package]\nname = \"a\"\n\n[workspace]\n", true),
    ] {
        assert_eq!(below(&files, OUTSIDE, "py", top).1, member, "{top}");
    }
}
