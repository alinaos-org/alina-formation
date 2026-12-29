use super::{intent::validate, *};

fn hear(text: &str) -> Answer<Intent> {
    validate(Intent::Transcript { text: text.into() }, Access::Projects)
}

#[test]
fn a_full_stop_and_a_space_are_a_pause_when_asking_for_changes() {
    for (text, note, result) in [
        (
            "Ask for changes. Name the wrong value.",
            "Name the wrong value.",
            None,
        ),
        (
            "Ask for changes to result two. Keep 3 lines.",
            "Keep 3 lines.",
            Some(2),
        ),
        (
            "ask for changes to Result 2. keep it short",
            "keep it short",
            Some(2),
        ),
        (
            "Ask for changes. To result two. Keep 3 lines.",
            "Keep 3 lines.",
            Some(2),
        ),
        (
            "Ask for changes. .env stays ignored.",
            ".env stays ignored.",
            None,
        ),
        (
            "Ask for changes to result two: .env stays ignored.",
            ".env stays ignored.",
            Some(2),
        ),
    ] {
        let wanted = Intent::AskChanges {
            note: note.into(),
            result,
        };
        assert!(matches!(hear(text), Ok(heard) if heard == wanted), "{text}");
    }
}

#[test]
fn a_full_stop_without_a_space_or_a_note_stays_refused() {
    for text in [
        "ask for changes.",
        "ask for changes. ",
        "ask for changes.name it",
        "ask for changes to result 2.",
        "ask for changes to result 2.name it",
        "ask for changes to result 2.5 lines",
    ] {
        assert!(hear(text).is_err(), "{text}");
    }
}
