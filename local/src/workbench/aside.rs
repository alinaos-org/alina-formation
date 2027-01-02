//! Tests that already fail before anyone changes anything. One of them makes
//! a whole check fail, and then the check can say nothing about a change.
//! When the owner asks, Formation runs the granted test checks on a private
//! copy, reads which tests fail and proposes the same commands without them.
//! It proposes only what then passed. The owner reads it and grants it.
use super::{cycle, fetch, runner, space};
use crate::{Result, bench::*};
use rusqlite::Connection;

/// Many failures mean that the setup is wrong, not the tests.
const MOST: usize = 40;
/// In a large suite whole files are left out instead, if at least this many
/// tests pass for each one that fails.
const PASS_FOR_EACH: usize = 2;
/// A check has at most 64 words.
const WORDS: usize = 64;
/// Some tools stop at the first group of tests that fails.
const ROUNDS: usize = 8;
const SHOWN: usize = 6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Tool {
    Pytest,
    Cargo,
    Go,
    CTest,
    /// Node's own test runner.
    Node,
    /// Its failures are left out by whole files.
    Vitest,
}

/// Node reads its own options only before the first file it is given.
fn node_runs_tests(options: &[&str]) -> bool {
    options.contains(&"--test") && options.iter().all(|w| w.starts_with('-') && *w != "--")
}

/// The tool that a test script runs, when words added after it reach that tool.
fn scripted(script: &str) -> Option<Tool> {
    if script.contains(|c: char| "&|;<>$`()\\\"'#\n".contains(c)) {
        return None;
    }
    let words: Vec<&str> = script.split_whitespace().collect();
    match words[..] {
        ["vitest", "run", ..] | ["vitest"] => Some(Tool::Vitest),
        ["vitest", ref rest @ ..] if rest.iter().all(|w| w.starts_with('-')) => Some(Tool::Vitest),
        ["node", ref rest @ ..] if node_runs_tests(rest) => Some(Tool::Node),
        _ => None,
    }
}

/// `script` is the project's own test script, which only `npm test` runs.
fn tool(argv: &[String], script: Option<&str>) -> Option<Tool> {
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    match words[..] {
        ["npm", "test"] | ["npm", "test", "--", ..] => scripted(script?),
        ["node", ref rest @ ..] if node_runs_tests(rest) => Some(Tool::Node),
        ["cargo", "test", ..] => Some(Tool::Cargo),
        ["go", "test", ..] => Some(Tool::Go),
        ["ctest", ..] => Some(Tool::CTest),
        ["pytest", ..] => Some(Tool::Pytest),
        _ if words.windows(2).any(|w| w == ["-m", "pytest"]) => Some(Tool::Pytest),
        _ => None,
    }
}

/// The project's own test script beside an `npm test` check.
fn script(db: &Connection, copy: &str, check: &Check) -> Option<String> {
    if check.argv[0] != "npm" {
        return None;
    }
    let path = match check.folder.as_str() {
        "" => "package.json".to_owned(),
        folder => format!("{folder}/package.json"),
    };
    let Ok(View::Source { text, .. }) = space::read(db, copy, path) else {
        return None;
    };
    let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(manifest["scripts"]["test"].as_str()?.to_owned())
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

/// The file in a line of vitest's closing report, ` FAIL  a.test.ts > suite > test`
/// or ` FAIL  a.test.ts [ a.test.ts ]`. A label in bars can come first.
fn vitest_file(line: &str) -> Option<&str> {
    let mut rest = line.strip_prefix(" FAIL ")?.trim_start();
    if let Some(label) = rest.strip_prefix('|') {
        rest = label.split_once('|')?.1.trim_start();
    }
    let end = [" > ", " [ "].iter().filter_map(|m| rest.find(m)).min()?;
    // The name becomes a pattern, so one with pattern characters is not used.
    let file = &rest[..end];
    (!file.contains(|c: char| "*?[]{}()!+@|\\".contains(c))).then_some(file)
}

/// The failed tests in Node's TAP report. A test that failed only because one
/// inside it did is not named, nor a file that could not be loaded.
fn node_names(output: &str) -> Vec<String> {
    let mut names = vec![];
    let mut lines = output.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(name) = line
            .trim_start()
            .strip_prefix("not ok ")
            .and_then(|l| l.split_once(" - "))
            .filter(|(n, _)| n.bytes().all(|b| b.is_ascii_digit()))
            .map(|(_, name)| name)
        else {
            continue;
        };
        let mut own = false;
        while let Some(more) = lines.next_if(|l| {
            let l = l.trim_start();
            l != "..." && !l.starts_with("ok ") && !l.starts_with("not ok ")
        }) {
            let more = more.trim();
            own |= matches!(
                more,
                "failureType: 'testCodeFailure'"
                    | "failureType: 'testTimeoutFailure'"
                    | "failureType: 'uncaughtException'"
                    | "failureType: 'unhandledRejection'"
            );
            // A file's own entry carries the exit code of its process.
            if more.starts_with("exitCode: ") {
                own = false;
                break;
            }
        }
        if own {
            names.push(name.replace("\\#", "#").replace("\\\\", "\\"));
        }
    }
    names
}

/// What Python could not find, from pytest's reports about files it could not load.
fn absent(output: &str) -> Vec<String> {
    let mut names: Vec<String> = output
        .lines()
        .filter_map(|l| {
            let name = l
                .strip_prefix("E ")?
                .trim_start()
                .strip_prefix("ModuleNotFoundError: No module named '")?
                .split('\'')
                .next()?;
            let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.');
            (!name.is_empty() && name.len() <= 100 && name.bytes().all(plain))
                .then(|| name.to_owned())
        })
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// What CMake stopped for, from its error about something it could not find.
fn unfound(output: &str) -> Vec<String> {
    let mut names = vec![];
    let mut error = false;
    for line in output.lines() {
        if line.starts_with("CMake Error at ") {
            error = true;
        } else if error && !line.trim().is_empty() {
            error = false;
            let name = line.trim_start().strip_prefix("Could NOT find ");
            if let Some(name) = name.and_then(|l| l.split(' ').next())
                && !name.is_empty()
                && name.len() <= 100
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.+".contains(&b))
            {
                names.push(name.to_owned());
            }
        }
    }
    names
}

/// The number of tests that passed, from pytest's last line.
fn passed(output: &str) -> usize {
    let line = output.lines().rev().find(|l| l.contains(" passed"));
    line.and_then(|l| {
        l.split(" passed")
            .next()?
            .rsplit([' ', '='])
            .next()?
            .parse()
            .ok()
    })
    .unwrap_or(0)
}

/// The files of these pytest tests, and whole folders where that is still more
/// than `most`. The folder with the most failing files goes first.
fn widened(names: &[String], most: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for name in names {
        let file = name.split("::").next().unwrap_or(name);
        if !out.iter().any(|o| o == file) {
            out.push(file.to_owned());
        }
    }
    while out.len() > most {
        let folder = |n: &str| n.rsplit_once('/').map(|(f, _)| f.to_owned());
        let mut counted: Vec<(usize, String)> = vec![];
        for at in out.iter().filter_map(|n| folder(n)) {
            match counted.iter_mut().find(|(_, f)| *f == at) {
                Some((count, _)) => *count += 1,
                None => counted.push((1, at)),
            }
        }
        let Some((count, at)) = counted.into_iter().max() else {
            break;
        };
        if count < 2 {
            break;
        }
        let inside = format!("{at}/");
        out.retain(|n| !n.starts_with(&inside));
        out.push(at);
    }
    out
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
    if tool == Tool::Node {
        for name in node_names(output) {
            keep(&mut names, &name);
        }
        return names;
    }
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
            Tool::Vitest => vitest_file(line),
            Tool::Node => None,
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

/// npm hands words after `--` to the script. Node's own options come first there
/// too, because `scripted` accepts no script that names files.
fn hand(argv: &mut Vec<String>, more: impl Iterator<Item = String>) {
    if argv[0] == "npm" && !argv.iter().any(|a| a == "--") {
        argv.push("--".into());
    }
    argv.extend(more);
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
        Tool::Vitest => hand(&mut argv, names.iter().map(|n| format!("--exclude={n}"))),
        Tool::Node => hand(
            &mut argv,
            names.iter().map(|n| {
                let name = literal(n).replace('{', "\\{").replace('}', "\\}");
                format!("--test-skip-pattern=/^{name}$/")
            }),
        ),
        Tool::Go => argv.insert(2, format!("-skip=^({})$", names.join("|"))),
    }
    argv
}

/// The command that finds the failing tests. pytest leaves its long reports out,
/// because many of them end a check at its output limit before the list of names.
/// Node writes the report that names every failure and its kind.
fn trying(tool: Tool, argv: &[String], names: &[String]) -> Vec<String> {
    let mut argv = if names.is_empty() {
        argv.to_vec()
    } else {
        without(tool, argv, names)
    };
    match tool {
        Tool::Pytest => argv.push("--tb=no".into()),
        Tool::Node => hand(&mut argv, ["--test-reporter=tap".into()].into_iter()),
        _ => {}
    }
    argv
}

fn listed(names: &[String], most: usize) -> String {
    let shown: Vec<&str> = names.iter().take(most).map(String::as_str).collect();
    let more = match names.len().saturating_sub(most) {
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
    let (changed, known, mut notes) = tried?;
    closed?;
    if notes.is_empty() {
        notes.push(if known {
            "The granted tests pass, so there is nothing to leave out.".into()
        } else {
            "Formation can leave out single tests only from pytest, cargo test, go test, ctest, vitest and Node's own test runner. No granted check runs one of those directly.".into()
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
        fetch: vec![],
    })
}

/// Ask what is running in this project's copies to end. A development run has
/// its own stop, and its checks are left alone.
pub(super) fn stop(db: &Connection, project: i64) -> Result<View> {
    if fetch::stop(project)? {
        return Ok(View::Stopping {
            space: String::new(),
            requested: true,
        });
    }
    let running: Vec<String> = db
        .prepare(
            "SELECT DISTINCT s.id FROM spaces s JOIN checks c ON c.space=s.id
             WHERE s.project=? AND c.outcome='running'",
        )?
        .query_map([project], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut asked = None;
    for space in running {
        if !cycle::owns(db, &space)? && !super::talk::owns(db, &space)? && runner::stop(db, &space)?
        {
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
) -> Result<(bool, bool, Vec<String>)> {
    let (mut changed, mut known, mut notes) = (false, false, vec![]);
    for at in 0..saved.runner.checks.len() {
        let granted = saved.runner.checks[at].argv.clone();
        let name = saved.runner.checks[at].name.clone();
        let script = script(db, copy, &saved.runner.checks[at]);
        let Some(tool) = tool(&granted, script.as_deref()) else {
            continue;
        };
        known = true;
        let mut out: Vec<String> = vec![];
        let (mut seen, mut unread): (Vec<String>, Vec<String>) = (vec![], vec![]);
        let (mut good, mut lacks) = (0, String::new());
        let wide = |seen: &[String]| tool == Tool::Pytest && seen.len() > MOST;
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
                    Outcome::Passed => {
                        good = passed(&record.output);
                        break 'tries (wide(&seen) && good < seen.len() * PASS_FOR_EACH).then(|| {
                            format!(
                                "{} of its tests or test files fail and only {good} tests pass without them, so its setup may be wrong.",
                                seen.len()
                            )
                        });
                    }
                    Outcome::Failed => {}
                    Outcome::Stopped => return Err("Stopped on request. Nothing changed.".into()),
                    _ => break 'tries Some(record.detail.reason),
                }
                let before = seen.len();
                for test in failed(tool, &record.output) {
                    if !seen.contains(&test) {
                        if tool == Tool::Pytest && !test.contains("::") {
                            unread.push(test.clone());
                        }
                        seen.push(test);
                    }
                }
                if seen.len() == before {
                    let lost = unfound(&record.output);
                    if tool == Tool::CTest && !lost.is_empty() {
                        break 'tries Some(format!(
                            "CMake did not find {}. A library of the system has to come from the project's Nix development shell.",
                            listed(&lost, SHOWN)
                        ));
                    }
                    break 'tries Some("Its output names no test that could be left out.".into());
                }
                let room = WORDS.saturating_sub(granted.len() + 2);
                out = if wide(&seen) {
                    widened(&seen, room)
                } else {
                    seen.clone()
                };
                if out.len() > if wide(&seen) { room } else { MOST } {
                    break 'tries Some(format!(
                        "More than {MOST} of its tests fail, so its setup may be wrong."
                    ));
                }
                saved.runner.checks[at].argv = trying(tool, &granted, &out);
            }
            Some("New tests failed each time.".into())
        };
        // A file that cannot be loaded says why. The tries above only count them.
        if !unread.is_empty() {
            let mut argv = granted.clone();
            argv.extend(["--collect-only".into(), "--tb=line".into()]);
            argv.extend(
                unread
                    .iter()
                    .take(WORDS.saturating_sub(granted.len() + 2))
                    .cloned(),
            );
            saved.runner.checks[at].argv = argv;
            let record = runner::check_with(db, copy, saved, &name, &mut |s, b| {
                progress(&name, s, b);
            })?;
            if !record.detail.ended {
                return Err(runner::UNCONFIRMED.into());
            }
            if record.outcome == Outcome::Stopped {
                return Err("Stopped on request. Nothing changed.".into());
            }
            let modules = absent(&record.output);
            if !modules.is_empty() {
                lacks = format!(
                    " Python did not find {}, which some test files need. If they are packages, install them with the project's own tool, then read the build files again.",
                    listed(&modules, 2 * SHOWN)
                );
            }
        }
        saved.runner.checks[at].argv = granted.clone();
        if let Some(why) = why {
            notes.push(format!("The check {name} still fails. {why}{lacks}"));
        } else if !out.is_empty() {
            changed = true;
            saved.runner.checks[at].argv = without(tool, &granted, &out);
            let (count, verb, them) = match (tool, out.len()) {
                (_, n) if wide(&seen) => (
                    format!(
                        "{n} whole test files or folders, where {} tests or files",
                        seen.len()
                    ),
                    "fail",
                    "them",
                ),
                (Tool::Vitest, 1) => ("1 test file".to_owned(), "fails", "it"),
                (Tool::Vitest, n) => (format!("{n} test files"), "fail", "them"),
                (_, 1) => (
                    "1 test".to_owned(),
                    "fails",
                    "it, or to tests whose names contain its name",
                ),
                (_, n) => (
                    format!("{n} tests"),
                    "fail",
                    "them, or to tests whose names contain theirs",
                ),
            };
            notes.push(format!(
                "Without {count} that already {verb}, the check {name} passes{}: {}. Formation will not see what a change does to {them}.{lacks}",
                if wide(&seen) {
                    format!(" with {good} tests")
                } else {
                    String::new()
                },
                listed(&out, SHOWN)
            ));
        }
    }
    Ok((changed, known, notes))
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
        let tool_ = tool(&argv, None).unwrap();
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
            tool(&argv, None).unwrap(),
            "test a::b ... ok\ntest a::c ... FAILED\n",
        );
        assert_eq!(
            without(Tool::Cargo, &argv, &names),
            words("cargo test --locked -- --skip=a::c")
        );
        let argv = words("go test ./...");
        let names = failed(
            tool(&argv, None).unwrap(),
            "--- FAIL: TestA (0.00s)\n    --- FAIL: TestA/sub (0.00s)\n--- FAIL: TestB (0.01s)\nFAIL\n",
        );
        assert_eq!(
            without(Tool::Go, &argv, &names),
            words("go test -skip=^(TestA|TestB)$ ./...")
        );
        let argv = words("ctest --build-and-test . /cache/cmake --test-command ctest");
        let names = failed(
            tool(&argv, None).unwrap(),
            "3/4 Test #3: a+b ...***Failed\nThe following tests FAILED:\n\t  3 - a+b (Failed)          slow\n\t  4 - two words (x) (SEGFAULT)\n  a - b (Failed)\nErrors while running CTest\n",
        );
        assert_eq!(names, ["a+b", "two words (x)"]);
        assert_eq!(
            without(Tool::CTest, &argv, &names)[6..],
            ["-E", "^(a\\+b|two words \\(x\\))$"]
        );
        assert_eq!(tool(&words("cargo clippy"), None), None);
    }

    #[test]
    fn only_a_test_script_that_passes_words_on_can_leave_tests_out() {
        let npm = words("npm test");
        assert_eq!(tool(&npm, None), None);
        for (script, found) in [
            ("vitest run", Some(Tool::Vitest)),
            ("vitest", Some(Tool::Vitest)),
            ("vitest --run --coverage", Some(Tool::Vitest)),
            ("node --test", Some(Tool::Node)),
            ("node --import=tsx --test", Some(Tool::Node)),
            // Words after a file are more files to Node.
            ("node --test test/", None),
            ("node scripts/run.js", None),
            ("vitest run && eslint .", None),
            ("vitest watch", None),
            ("tsc; vitest run", None),
        ] {
            assert_eq!(tool(&npm, Some(script)), found, "{script}");
        }
        // What was granted before can be tried again.
        let argv = without(Tool::Node, &words("node --test"), &["a (b) {2}".into()]);
        assert_eq!(argv[2], "--test-skip-pattern=/^a \\(b\\) \\{2\\}$/");
        assert_eq!(tool(&argv, None), Some(Tool::Node));
        assert_eq!(
            trying(Tool::Node, &npm, &["a".into()])[2..],
            ["--", "--test-skip-pattern=/^a$/", "--test-reporter=tap"]
        );
    }

    #[test]
    fn vitest_failures_name_their_files() {
        let output = " FAIL  test/b.test.ts [ test/b.test.ts ]\nError: x\n FAIL  test/a.test.ts > g > in > side\n FAIL  |web| ui/c.test.tsx > d\n FAIL  test/a.test.ts > other\n FAIL  app/[id].test.ts > e\nFAIL  no\n";
        let names = failed(Tool::Vitest, output);
        assert_eq!(names, ["test/b.test.ts", "test/a.test.ts", "ui/c.test.tsx"]);
        assert_eq!(
            without(Tool::Vitest, &words("npm test"), &names[..1]),
            words("npm test -- --exclude=test/b.test.ts")
        );
        assert_eq!(
            without(
                Tool::Vitest,
                &words("npm test -- --exclude=test/b.test.ts"),
                &names[1..2]
            ),
            words("npm test -- --exclude=test/b.test.ts --exclude=test/a.test.ts")
        );
    }

    #[test]
    fn node_names_the_tests_that_failed_themselves() {
        let output = "    # Subtest: sub \\# 1\n    not ok 1 - sub \\# 1\n      ---\n      duration_ms: 1.2\n      type: 'test'\n      failureType: 'testCodeFailure'\n      error: 'no'\n      ...\n    1..1\nnot ok 1 - parent\n  ---\n  type: 'test'\n  failureType: 'subtestsFailed'\n  ...\nok 2 - fine\n  ---\n  duration_ms: 0.1\n  ...\nnot ok 3 - test/b.test.js\n  ---\n  failureType: 'testCodeFailure'\n  exitCode: 1\n  signal: ~\n  ...\n";
        assert_eq!(failed(Tool::Node, output), ["sub # 1"]);
    }

    #[test]
    fn missing_python_modules_are_named_once() {
        let output = "tests/a.py:1: in <module>\nE   ModuleNotFoundError: No module named 'psutil'\nE   ModuleNotFoundError: No module named 'a.b'; 'a' is not a package\nE   ModuleNotFoundError: No module named 'psutil'\nE   ModuleNotFoundError: No module named 'x y'\nE   ImportError: cannot import name 'z'\n";
        assert_eq!(absent(output), ["a.b", "psutil"]);
    }

    #[test]
    fn a_large_suite_leaves_out_files_and_then_folders() {
        let names: Vec<String> = [
            "a/x.py::t1",
            "a/x.py::t2",
            "b/y.py",
            "b/c/z.py::t",
            "b/w.py::t",
        ]
        .map(str::to_owned)
        .into();
        assert_eq!(
            widened(&names, 9),
            ["a/x.py", "b/y.py", "b/c/z.py", "b/w.py"]
        );
        // A folder takes what is in the folders inside it.
        assert_eq!(widened(&names, 3), ["a/x.py", "b"]);
        // Nothing is left to join, so the caller sees that it is still too long.
        assert_eq!(widened(&names, 1), ["a/x.py", "b"]);
        assert_eq!(
            passed("x\n2551 passed, 4 skipped in 73.94s (0:01:13)\n"),
            2551
        );
        assert_eq!(passed("==== 3 failed, 12 passed in 1s ====\n"), 12);
        assert_eq!(passed("======= 12 passed in 1s ====\n"), 12);
        assert_eq!(passed("no tests ran in 1s\n"), 0);
    }

    #[test]
    fn cmake_names_what_it_stopped_for() {
        let output = "Could NOT find PkgConfig (missing: X)\nCMake Error at /nix/a.cmake:290 (message):\n  Could NOT find Ogg (missing: OGG_LIBRARY)\nCall Stack\nCMake Error at b:1 (x):\n\n  Something else\n  Could NOT find Later (y)\n";
        assert_eq!(unfound(output), ["Ogg"]);
    }
}
