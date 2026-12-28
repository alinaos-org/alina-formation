//! A replacement leaves the rest of its file as it was. What that rest holds
//! is not the change's doing, so only what a change asks to write is refused
//! for hidden characters. The size limits still hold for what it comes to.
use super::space;
use crate::bench::*;
use serde_json::json;

const MARKED: [&str; 2] = ["\u{c}", "\u{202e}"];

fn change(edits: Vec<Edit>) -> Change {
    Change {
        schema: CHANGE_SCHEMA.into(),
        parent: "a".repeat(40),
        summary: "Edit a page".into(),
        edits,
    }
}

fn replace(with: &str) -> Edit {
    serde_json::from_value(json!({
        "edit": "replace",
        "path": "src/page.txt",
        "parts": [{"find": "old", "with": with}],
    }))
    .unwrap()
}

fn write(text: &str) -> Edit {
    Edit::Write {
        path: "src/page.txt".into(),
        text: text.into(),
        executable: None,
    }
}

/// What `asked` comes to when its one file then reads `text`.
fn made(asked: &Change, text: &str) -> crate::Result<Change> {
    let edit = write(text);
    space::whole(asked, |_| Ok(vec![edit]))
}

#[test]
fn a_replacement_beside_a_hidden_character_is_accepted() {
    for mark in MARKED {
        let text = format!("{mark}\nnew\n");
        let whole = made(&change(vec![replace("new")]), &text).unwrap();
        let [Edit::Write { text: kept, .. }] = &whole.edits[..] else {
            panic!("the replacement was not resolved");
        };
        assert_eq!(*kept, text);
    }
}

#[test]
fn a_hidden_character_the_change_would_write_is_refused() {
    for mark in MARKED {
        let text = format!("{mark}new\n");
        for edit in [replace(&text), write(&text)] {
            let asked = change(vec![edit]);
            let refused = space::whole(&asked, |_| panic!("a refused change was resolved"));
            assert!(refused.err().is_some_and(|e| e.is::<space::Unfit>()));
        }
    }
}

#[test]
fn the_size_limits_hold_for_what_a_replacement_comes_to() {
    let asked = change(vec![replace("new")]);
    let refused = made(&asked, &"x".repeat(1024 * 1024 + 1));
    assert!(refused.err().is_some_and(|e| e.is::<space::Unfit>()));
}
