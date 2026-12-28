//! A pytest parameter can hold the same ` - ` that starts the message.
use super::aside::{Tool, failed};

#[test]
fn a_failed_pytest_test_keeps_its_whole_parameter_and_loses_the_message() {
    let output = concat!(
        "FAILED tests/a.py::test_x[a - b] - assert 1 == 2\n",
        "FAILED tests/a.py::test_x[c - d - e]\n",
        "ERROR tests/a.py::TestY::test_y[f - g] - fixture broke - twice\n",
        "FAILED tests/a.py::test_n[x[0] - y] - assert False\n",
        "FAILED tests/a.py::test_z[one] - assert [1] - [2]\n",
        "FAILED tests/a.py::test_plain - KeyError: [k] - missing\n",
        "ERROR tests/b.py - ImportError: [name] - gone\n",
    );
    assert_eq!(
        failed(Tool::Pytest, output),
        [
            "tests/a.py::test_x[a - b]",
            "tests/a.py::test_x[c - d - e]",
            "tests/a.py::TestY::test_y[f - g]",
            "tests/a.py::test_n[x[0] - y]",
            "tests/a.py::test_z[one]",
            "tests/a.py::test_plain",
            "tests/b.py",
        ]
    );
}
