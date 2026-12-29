//! Tests that already fail before anyone changes anything. One of them makes
//! a whole check fail, and then the check can say nothing about a change.
//! When the owner asks, Formation runs the granted test checks on a private
//! copy, reads which tests fail and proposes the same commands without them.
//! It proposes only what then passed. The owner reads it and grants it.
use super::{cycle, runner, space};
use crate::{Result, bench::*};
use rusqlite::Connection;

/// Many failures mean that the setup is wrong, not the tests.
const MOST: usize = 40;
/// Some tools stop at the first group of tests that fails.
const ROUNDS: usize = 8;
const SHOWN: usize = 6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Tool {
    Pytest,
    Cargo,
    Go,
    CTest,
}

fn tool(argv: &[String]) -> Option<Tool> {
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    match words[..] {
        ["cargo", "test", ..] => Some(Tool::Cargo),
        ["go", "test", ..] => Some(Tool::Go),
        ["ctest", ..] => Some(Tool::CTest),
        ["pytest", ..] => Some(Tool::Pytest),
        _ if words.windows(2).any(|w| w == ["-m", "pytest"]) => Some(Tool::Pytest),
        _ => None,
    }
}

/// A pytest line without its ` - message`. A parameter in brackets can hold
/// ` - ` too, so only one outside every bracket ends the name.
fn pytest_name(line: &str) -> &str {
    let mut open = 0usize;
    for (at, c) in line.char_indices() {
        match c {
            '[' => open += 1,
            ']' => open = open.saturating_sub(1),
            ' ' if open == 0 && line[at..].starts_with(" - ") => return &line[..at],
            _ => {}
        }
    }
    if open == 0 {
        return line;
    }
    // A parameter can hold a bracket that never closes.
    line.split(" - ").next().unwrap_or(line)
}

/// The name in a line of CTest's closing list, such as `  3 - name (Failed)`.
/// A label can follow the reason. Nothing else in its output has this shape
/// with two or more spaces or a tab before the number.
fn ctest_name(line: &str) -> Option<&str> {
    let rest = line
        .strip_prefix('\t')
        .or_else(|| line.strip_prefix("  "))?;
    let (number, rest) = rest.trim_start().split_once(" - ")?;
    let known = [
        "(Failed)",
        "(Timeout)",
        "(SEGFAULT)",
        "(ILLEGAL)",
        "(NUMERICAL)",
        "(OTHER_FAULT)",
        "(Subprocess ",
        "(Exit code ",
        "(Not Run)",
    ];
    let end = known
        .iter()
        .filter_map(|r| rest.rfind(&format!(" {r}")))
        .max()?;
    (number.bytes().all(|b| b.is_ascii_digit()) && !number.is_empty()).then(|| rest[..end].trim())
}

/// A name as a pattern that matches only itself.
fn literal(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if "\\^$.[]|()*+?".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The names in libtest's closing list: `failures:`, names indented by four
/// spaces, a blank line, then the failed result. Other indented text that a
/// test printed does not have all of these around it.
fn closing_list(output: &str) -> Vec<&str> {
    let lines: Vec<&str> = output.lines().collect();
    let mut names = vec![];
    for (end, pair) in lines.windows(2).enumerate() {
        if !pair[0].is_empty() || !pair[1].starts_with("test result: FAILED.") {
            continue;
        }
        let before = &lines[..end];
        if let Some(head) = before.iter().rposition(|l| !l.starts_with("    "))
            && before[head] == "failures:"
        {
            names.extend(before[head + 1..].iter().copied());
        }
    }
    names
}

/// Add a name once, if it can be one.
fn keep(names: &mut Vec<String>, name: &str) {
    let name = name.trim();
    let good = !name.is_empty() && name.len() <= 400 && !name.chars().any(char::is_control);
    if good && !names.iter().any(|n| n == name) {
        names.push(name.to_owned());
    }
}

/// The tests a tool reports as failed, in its own names for them.
pub(super) fn failed(tool: Tool, output: &str) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for line in output.lines() {
        let name = match tool {
            Tool::Pytest => line
                .strip_prefix("FAILED ")
                .or_else(|| line.strip_prefix("ERROR "))
                .map(pytest_name)
                // A log line can start with the same word.
                .filter(|n| n.contains("::") || n.ends_with(".py")),
            Tool::Cargo => line
                .strip_prefix("test ")
                .and_then(|l| l.strip_suffix(" ... FAILED"))
                // libtest shows a mode beside some names. It is not part of them.
                .map(|l| {
                    l.strip_suffix(" - should panic")
                        .or_else(|| l.strip_suffix(" - compile fail"))
                        .unwrap_or(l)
                }),
            Tool::Go => line
                .strip_prefix("--- FAIL: ")
                .and_then(|l| l.split(' ').next()),
            Tool::CTest => ctest_name(line),
        };
        if let Some(name) = name {
            keep(&mut names, name);
        }
    }
    if tool == Tool::Cargo {
        for name in closing_list(output) {
            keep(&mut names, name);
        }
    }
    names
}

/// The same command without these tests.
fn without(tool: Tool, argv: &[String], names: &[String]) -> Vec<String> {
    let mut argv = argv.to_vec();
    match tool {
        Tool::Pytest => argv.extend(names.iter().map(|n| {
            // A file that cannot be loaded has no tests to name.
            let how = if n.contains("::") {
                "deselect"
            } else {
                "ignore"
            };
            format!("--{how}={n}")
        })),
        Tool::Cargo => {
            if !argv.iter().any(|a| a == "--") {
                argv.push("--".into());
            }
            argv.extend(names.iter().map(|n| format!("--skip={n}")));
        }
        // The words after `--test-command` belong to the inner ctest.
        Tool::CTest => {
            let names: Vec<String> = names.iter().map(|n| literal(n)).collect();
            argv.extend(["-E".into(), format!("^({})$", names.join("|"))]);
        }
        Tool::Go => argv.insert(2, format!("-skip=^({})$", names.join("|"))),
    }
    argv
}

/// The command that finds the failing tests. pytest leaves its long reports out,
/// because many of them end a check at its output limit before the list of names.
fn trying(tool: Tool, argv: &[String], names: &[String]) -> Vec<String> {
    let mut argv = if names.is_empty() {
        argv.to_vec()
    } else {
        without(tool, argv, names)
    };
    if tool == Tool::Pytest {
        argv.push("--tb=no".into());
    }
    argv
}

fn listed(names: &[String]) -> String {
    let shown: Vec<&str> = names.iter().take(SHOWN).map(String::as_str).collect();
    let more = match names.len().saturating_sub(SHOWN) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    format!("{}{more}", shown.join(", "))
}

/// A grant whose test checks leave out what already fails. Nothing is saved.
pub(super) fn set_aside(
    db: &mut Connection,
    project: i64,
    progress: &mut dyn FnMut(&str, u64, u64),
) -> Result<View> {
    let mut saved = runner::saved(db, project)?
        .ok_or("Grant this project's checks first. Then Formation can try them.")?;
    let copy = space::open(db, project, None)?.id;
    let tried = attempt(db, &copy, &mut saved, progress);
    // A copy that something may still be using is kept.
    if !runner::settle(db, &copy)? {
        return Err(runner::UNCONFIRMED.into());
    }
    let closed = space::close(db, &copy, true);
    let (changed, mut notes) = tried?;
    closed?;
    if notes.is_empty() {
        let known = saved.runner.checks.iter().any(|c| tool(&c.argv).is_some());
        notes.push(if known {
            "The granted tests pass, so there is nothing to leave out.".into()
        } else {
            "Formation can leave out single tests only from pytest, cargo test, go test and ctest. No granted check runs one of those.".into()
        });
    }
    if changed {
        validate_runner(&saved.runner)?;
    }
    Ok(View::Suggested {
        project,
        kinds: vec![],
        notes,
        prepare: false,
        runner: changed.then(|| Box::new(saved.runner)),
    })
}

/// Ask what is running in this project's copies to end. A development run has
/// its own stop, and its checks are left alone.
pub(super) fn stop(db: &Connection, project: i64) -> Result<View> {
    let running: Vec<String> = db
        .prepare(
            "SELECT DISTINCT s.id FROM spaces s JOIN checks c ON c.space=s.id
             WHERE s.project=? AND c.outcome='running'",
        )?
        .query_map([project], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut asked = None;
    for space in running {
        if !cycle::owns(db, &space)? && runner::stop(db, &space)? {
            asked = Some(space);
        }
    }
    let space = asked.ok_or("None of this project's own copies is running a check now.")?;
    Ok(View::Stopping {
        space,
        requested: true,
    })
}

fn attempt(
    db: &mut Connection,
    copy: &str,
    saved: &mut runner::Saved,
    progress: &mut dyn FnMut(&str, u64, u64),
) -> Result<(bool, Vec<String>)> {
    let (mut changed, mut notes) = (false, vec![]);
    for at in 0..saved.runner.checks.len() {
        let granted = saved.runner.checks[at].argv.clone();
        let name = saved.runner.checks[at].name.clone();
        let Some(tool) = tool(&granted) else { continue };
        let mut out: Vec<String> = vec![];
        saved.runner.checks[at].argv = trying(tool, &granted, &out);
        let why = 'tries: {
            for _ in 0..ROUNDS {
                let record = runner::check_with(db, copy, saved, &name, &mut |s, b| {
                    progress(&name, s, b);
                })?;
                if !record.detail.ended {
                    return Err(runner::UNCONFIRMED.into());
                }
                match record.outcome {
                    Outcome::Passed => break 'tries None,
                    Outcome::Failed => {}
                    Outcome::Stopped => return Err("Stopped on request. Nothing changed.".into()),
                    _ => break 'tries Some(record.detail.reason),
                }
                let before = out.len();
                for test in failed(tool, &record.output) {
                    if !out.contains(&test) {
                        out.push(test);
                    }
                }
                if out.len() == before {
                    break 'tries Some("Its output names no test that could be left out.".into());
                }
                if out.len() > MOST {
                    break 'tries Some(format!(
                        "More than {MOST} of its tests fail, so its setup may be wrong."
                    ));
                }
                saved.runner.checks[at].argv = trying(tool, &granted, &out);
            }
            Some("New tests failed each time.".into())
        };
        saved.runner.checks[at].argv = granted.clone();
        if let Some(why) = why {
            notes.push(format!("The check {name} still fails. {why}"));
        } else if !out.is_empty() {
            changed = true;
            saved.runner.checks[at].argv = without(tool, &granted, &out);
            let (count, verb, them) = match out.len() {
                1 => (
                    "1 test".to_owned(),
                    "fails",
                    "it, or to tests whose names contain its name",
                ),
                n => (
                    format!("{n} tests"),
                    "fail",
                    "them, or to tests whose names contain theirs",
                ),
            };
            notes.push(format!(
                "Without {count} that already {verb}, the check {name} passes: {}. Formation will not see what a change does to {them}.",
                listed(&out)
            ));
        }
    }
    Ok((changed, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn each_tool_names_its_failed_tests_and_leaves_them_out() {
        let argv = words("python3 -B -m pytest -q");
        let tool_ = tool(&argv).unwrap();
        let names = failed(
            tool_,
            "FAILED tests/a.py::test_x[one two] - assert 1 == 2 - no\nFAILED tests/a.py::test_x[one two]\nERROR tests/b.py - ModuleNotFoundError\nERROR root: a log line\n1 failed\n",
        );
        assert_eq!(names, ["tests/a.py::test_x[one two]", "tests/b.py"]);
        assert_eq!(
            without(tool_, &argv, &names)[5..],
            [
                "--deselect=tests/a.py::test_x[one two]",
                "--ignore=tests/b.py"
            ]
        );
        // Only the tries leave the reports out, not the command offered.
        assert_eq!(
            trying(tool_, &argv, &[]),
            words("python3 -B -m pytest -q --tb=no")
        );
        let argv = words("cargo test --locked");
        let names = failed(
            tool(&argv).unwrap(),
            "test a::b ... ok\ntest a::c ... FAILED\n",
        );
        assert_eq!(
            without(Tool::Cargo, &argv, &names),
            words("cargo test --locked -- --skip=a::c")
        );
        let argv = words("go test ./...");
        let names = failed(
            tool(&argv).unwrap(),
            "--- FAIL: TestA (0.00s)\n    --- FAIL: TestA/sub (0.00s)\n--- FAIL: TestB (0.01s)\nFAIL\n",
        );
        assert_eq!(
            without(Tool::Go, &argv, &names),
            words("go test -skip=^(TestA|TestB)$ ./...")
        );
        let argv = words("ctest --build-and-test . /cache/cmake --test-command ctest");
        let names = failed(
            tool(&argv).unwrap(),
            "3/4 Test #3: a+b ...***Failed\nThe following tests FAILED:\n\t  3 - a+b (Failed)          slow\n\t  4 - two words (x) (SEGFAULT)\n  a - b (Failed)\nErrors while running CTest\n",
        );
        assert_eq!(names, ["a+b", "two words (x)"]);
        assert_eq!(
            without(Tool::CTest, &argv, &names)[6..],
            ["-E", "^(a\\+b|two words \\(x\\))$"]
        );
        assert_eq!(tool(&words("npm test")), None);
        assert_eq!(tool(&words("cargo clippy")), None);
    }
}
