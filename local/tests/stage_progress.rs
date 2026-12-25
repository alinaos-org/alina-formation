//! Acceptance test for spoken stage progress. Shared protocol only.
#[allow(dead_code)]
#[path = "../workbench.rs"]
mod bench;

use bench::Stage;

#[test]
fn every_stage_says_how_far_along_it_is() {
    for (index, stage) in Stage::ALL.into_iter().enumerate() {
        assert_eq!(stage.number(), index + 1);
        assert_eq!(stage.progress(), format!("stage {} of 13", index + 1));
    }
    assert_eq!(Stage::Understand.progress(), "stage 1 of 13");
    assert_eq!(Stage::Test.progress(), "stage 7 of 13");
    assert_eq!(Stage::Prepare.progress(), "stage 13 of 13");
}
