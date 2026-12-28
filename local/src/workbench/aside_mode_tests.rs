//! Cargo shows a mode label beside some test names. It is not part of the name.
use super::aside::{Tool, failed};

#[test]
fn a_failed_cargo_test_is_named_without_its_mode_label() {
    let output = concat!(
        "test tests::plain ... FAILED\n",
        "test tests::panics - should panic ... FAILED\n",
        "test src/lib.rs - Thing (line 3) ... FAILED\n",
        "test src/lib.rs - Thing (line 9) - compile fail ... FAILED\n",
    );
    assert_eq!(
        failed(Tool::Cargo, output),
        [
            "tests::plain",
            "tests::panics",
            "src/lib.rs - Thing (line 3)",
            "src/lib.rs - Thing (line 9)",
        ]
    );
}
