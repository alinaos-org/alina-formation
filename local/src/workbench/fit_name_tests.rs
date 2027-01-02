use super::consult::fit;
use crate::{Result, bench::*};

fn file(path: &str) -> Excerpt {
    Excerpt {
        path: path.into(),
        text: String::new(),
        sha256: String::new(),
    }
}

/// A request here is as long as the number of files it shows, so a limit of
/// one holds one file.
fn one_each(ask: &Ask, _: &[String]) -> Result<String> {
    let mut ask = ask.clone();
    let shown = ask.evidence().map_or(0, |files| files.len());
    Ok("x".repeat(shown))
}

/// The files left out when only one of `paths` fits.
fn left_out(goal: &str, paths: [&str; 2]) -> Vec<String> {
    let ask = Ask::Split {
        goal: goal.into(),
        evidence: paths.map(file).to_vec(),
        checks: vec![],
        most: 2,
        bounds: Bounds::default(),
    };
    fit(&ask, 1, one_each).unwrap().1
}

#[test]
fn the_tail_of_a_longer_name_does_not_name_a_file() {
    for (goal, named) in [
        ("Keep src/schema.rs right.", "src/schema.rs"),
        ("Keep src/my_a.rs right.", "src/my_a.rs"),
        ("Keep src/my-a.rs right.", "src/my-a.rs"),
    ] {
        assert_eq!(left_out(goal, ["a.rs", named]), ["a.rs"], "{goal}");
    }
}

#[test]
fn the_start_of_a_longer_name_does_not_name_a_file() {
    let unseen = left_out("Update a.rsx and b.rs", ["a.rs", "b.rs"]);
    assert_eq!(unseen, ["a.rs"]);
}

#[test]
fn a_whole_name_still_names_a_file() {
    for goal in [
        "a.rs gives a wrong result",
        "Mend this:\na.rs gives a wrong result",
        "The fault is in a.rs.",
        "The fault is in a.rs. Mend it",
        "Mend `a.rs` and nothing else",
        "Mend src/a.rs",
        "Mend these:\r\n\ta.rs\tfirst",
        "修复a.rs的错误",
        "Compare schema.rs with a.rs",
    ] {
        let unseen = left_out(goal, ["z.rs", "src/a.rs"]);
        assert_eq!(unseen, ["z.rs"], "{goal}");
    }
}

#[test]
fn the_criteria_name_a_file_the_same_way() {
    let ask = Ask::Change {
        goal: "Mend the fault.".into(),
        evidence: vec![file("a.rs"), file("src/schema.rs")],
        criteria: Box::new(Criteria {
            looks: vec![],
            schema: CRITERIA_SCHEMA.into(),
            statement: "It holds.\nschema.rs is mended.".into(),
            expect: vec![],
            tests: vec![],
            protect: vec![],
        }),
        attempt: 1,
        attempts: 3,
        feedback: vec![],
        bounds: Bounds::default(),
    };
    let (_, unseen) = fit(&ask, 1, one_each).unwrap();
    assert_eq!(unseen, ["a.rs"]);
}
