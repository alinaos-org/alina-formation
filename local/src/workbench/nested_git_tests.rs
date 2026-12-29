//! A `.git` planted below the top of a copy's tree must not outlive a restore.
use super::space;
use crate::protocol::nonce;
use std::{fs, os::unix::fs::symlink, path::Path};

fn present(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

#[test]
fn restoring_a_copy_removes_every_nested_git_entry_without_following_links() {
    let root = std::env::temp_dir().join(format!("formation-planted-{}", nonce().unwrap()));
    let dir = root.join("copy");
    let tree = dir.join("tree");
    let outside = root.join("outside");
    for folder in [
        "git",
        "tree/src/.git/objects",
        "tree/src/deep/er",
        "tree/linked",
        "tree/.github",
    ] {
        fs::create_dir_all(dir.join(folder)).unwrap();
    }
    fs::create_dir_all(outside.join(".git")).unwrap();
    fs::write(outside.join(".git/HEAD"), "theirs\n").unwrap();
    fs::write(tree.join(".git"), "gitdir: /elsewhere\n").unwrap();
    fs::write(tree.join("src/.git/HEAD"), "planted\n").unwrap();
    fs::write(tree.join("src/deep/er/.git"), "gitdir: /elsewhere\n").unwrap();
    symlink(&outside, tree.join("linked/.git")).unwrap();
    symlink(&outside, tree.join("out")).unwrap();
    let kept = ["src/lib.rs", "src/.gitignore", ".github/ci.yml"];
    for file in kept {
        fs::write(tree.join(file), "kept\n").unwrap();
    }
    // Planted entries go before Git, so this holds whether or not Git can run here.
    let _ = space::restore(&dir, &"0".repeat(40));
    let planted = [".git", "src/.git", "src/deep/er/.git", "linked/.git"];
    let left: Vec<_> = planted
        .into_iter()
        .filter(|p| present(&tree.join(p)))
        .collect();
    let lost: Vec<_> = kept
        .into_iter()
        .filter(|f| fs::read_to_string(tree.join(f)).ok().as_deref() != Some("kept\n"))
        .collect();
    let theirs = fs::read_to_string(outside.join(".git/HEAD"));
    let link = present(&tree.join("out"));
    fs::remove_dir_all(&root).unwrap();
    assert!(left.is_empty(), "still there: {left:?}");
    assert!(lost.is_empty(), "lost: {lost:?}");
    assert_eq!(theirs.unwrap(), "theirs\n");
    assert!(link, "a link that is not named .git was removed");
}
