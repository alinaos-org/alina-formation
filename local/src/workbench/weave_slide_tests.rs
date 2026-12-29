//! A hunk that means the same in several places stays between the other hunks
//! of its own side.
use super::weave::{Hunk, lines, weave};

fn hunk(at: usize, to: usize, with: &str) -> Hunk {
    Hunk {
        at,
        to,
        with: lines(with),
    }
}

fn five() -> Vec<String> {
    lines("x\nx\nx\nx\nx\n")
}

#[test]
fn a_deletion_of_theirs_does_not_pass_their_own_rewrite() {
    let ours = [hunk(3, 5, "z\nw\n")];
    let theirs = [hunk(2, 3, "y\n"), hunk(4, 5, "")];
    assert_eq!(weave(&five(), &ours, &theirs), None);
}

#[test]
fn a_deletion_of_ours_does_not_pass_our_own_rewrite() {
    let ours = [hunk(2, 3, "y\n"), hunk(4, 5, "")];
    let theirs = [hunk(3, 5, "z\nw\n")];
    assert_eq!(weave(&five(), &ours, &theirs), None);
}

#[test]
fn a_deletion_still_slides_when_it_passes_no_hunk() {
    let two = [hunk(0, 1, "y\n"), hunk(4, 5, "")];
    let one = [hunk(3, 5, "z\nw\n")];
    let made = Some("y\nx\nz\nw\n".to_owned());
    assert_eq!(weave(&five(), &one, &two), made);
    assert_eq!(weave(&five(), &two, &one), made);
}
