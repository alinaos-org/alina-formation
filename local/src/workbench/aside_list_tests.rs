//! Cargo names its failed tests again in a closing list. Quiet output, and a
//! line split by what a test printed, leave only that list to read.
use super::aside::{Tool, failed};

fn named(output: &str) -> Vec<String> {
    let mut names = failed(Tool::Cargo, output);
    names.sort();
    names
}

#[test]
fn quiet_cargo_output_names_its_failed_tests_from_the_closing_list() {
    let output = concat!(
        "\n",
        "running 3 tests\n",
        ".FF\n",
        "failures:\n",
        "\n",
        "---- tests::breaks stdout ----\n",
        "thread 'tests::breaks' panicked at src/lib.rs:9:9:\n",
        "boom\n",
        "\n",
        "\n",
        "failures:\n",
        "    src/lib.rs - Thing (line 3)\n",
        "    tests::breaks\n",
        "\n",
        "test result: FAILED. 1 passed; 2 failed; 0 ignored\n",
        "\n",
        "error: test failed, to rerun pass `--lib`\n",
    );
    assert_eq!(
        named(output),
        ["src/lib.rs - Thing (line 3)", "tests::breaks"]
    );
}

#[test]
fn each_failed_cargo_test_is_named_once_across_lines_and_lists() {
    let output = concat!(
        "test tests::whole ... FAILED\n",
        "test tests::split ... printed by the test\n",
        "FAILED\n",
        "\n",
        "failures:\n",
        "    tests::split\n",
        "    tests::whole\n",
        "\n",
        "test result: FAILED. 0 passed; 2 failed; 0 ignored\n",
        "\n",
        "running 2 tests\n",
        "FF\n",
        "failures:\n",
        "    other::also\n",
        "    tests::whole\n",
        "\n",
        "test result: FAILED. 0 passed; 2 failed; 0 ignored\n",
    );
    assert_eq!(
        named(output),
        ["other::also", "tests::split", "tests::whole"]
    );
}

#[test]
fn indented_text_a_cargo_test_printed_is_not_taken_for_a_name() {
    let output = concat!(
        "running 1 test\n",
        "F\n",
        "failures:\n",
        "\n",
        "---- tests::real stdout ----\n",
        "    indented_by_the_test\n",
        "\n",
        "failures:\n",
        "    no_result_follows\n",
        "\n",
        "some other text\n",
        "failures:\n",
        "    in_a_passing_report\n",
        "\n",
        "test result: ok. 1 passed; 0 failed\n",
        "    more_indented_text\n",
        "\n",
        "\n",
        "failures:\n",
        "    tests::real\n",
        "\n",
        "test result: FAILED. 0 passed; 1 failed; 0 ignored\n",
    );
    assert_eq!(named(output), ["tests::real"]);
}
