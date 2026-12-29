//! A branch that a bisect started from is in use, though HEAD has left it.
use super::space;
use crate::protocol::nonce;
use std::fs;

const BRANCH: &str = "refs/heads/formation/fix";
const DETACHED: &str = "0123456789012345678901234567890123456789\n";

/// Whether the branch counts as in use in a checkout that holds these files.
fn used(files: &[(&str, &str)]) -> bool {
    let git = std::env::temp_dir().join(format!("formation-bisect-{}", nonce().unwrap()));
    fs::create_dir_all(&git).unwrap();
    for (file, text) in files {
        let path = git.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let used = space::in_use(&git, BRANCH);
    fs::remove_dir_all(&git).unwrap();
    used.unwrap()
}

#[test]
fn a_bisect_in_the_checkout_keeps_its_branch() {
    let start = ("BISECT_START", "formation/fix\n");
    assert!(used(&[("HEAD", DETACHED), start]));
}

#[test]
fn a_bisect_in_a_worktree_keeps_its_branch() {
    let start = ("worktrees/other/BISECT_START", "formation/fix\n");
    assert!(used(&[("HEAD", "ref: refs/heads/main\n"), start]));
}

#[test]
fn a_bisect_from_somewhere_else_does_not() {
    for from in ["formation/fix-2\n", "formation\n", "fix\n", DETACHED] {
        let start = ("BISECT_START", from);
        assert!(!used(&[("HEAD", DETACHED), start]), "{from}");
    }
}
