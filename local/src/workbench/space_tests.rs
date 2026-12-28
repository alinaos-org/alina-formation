//! What a killed Git leaves behind must not refuse the next change.
use super::space;
use crate::protocol::nonce;
use std::fs;

#[test]
fn restoring_a_copy_removes_a_stale_lock_on_the_next_checkpoint_ref() {
    let dir = std::env::temp_dir().join(format!("formation-unstick-{}", nonce().unwrap()));
    for folder in ["git/refs/formation", "git/refs/heads", "tree"] {
        fs::create_dir_all(dir.join(folder)).unwrap();
    }
    let lock = dir.join("git/refs/formation/next.lock");
    let kept = dir.join("git/refs/formation/next");
    fs::write(&lock, "").unwrap();
    fs::write(&kept, "kept\n").unwrap();
    // Stale locks go first, so this holds whether or not Git can run here.
    let _ = space::restore(&dir, &"0".repeat(40));
    let locked = lock.exists();
    let text = fs::read_to_string(&kept).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    assert!(!locked, "the stale lock is still there");
    assert_eq!(text, "kept\n");
}
