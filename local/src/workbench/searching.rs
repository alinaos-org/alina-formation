//! Tests that search the project's code instead of running it.
//!
//! Such a test fails before a change and passes after it, like a good one,
//! and it goes on passing whatever the code does. A model writes one when it
//! sees no way to run what it changes. Formation asks once for a better test.
//! If one stays, the reviewer and the owner hear of it.
use crate::bench::*;

/// Ways the usual languages read a file as text.
const READS: &[&str] = &[
    "include_str!",
    "include_bytes!",
    "read_to_string(",
    "fs::read(",
    "File::open(",
    "readFile(",
    "readFileSync(",
    ".text()",
    ".read_text(",
    ".read_bytes(",
    ".read()",
    "open(",
    "ReadFile(",
    "readString(",
    "readAllLines(",
    "readAllBytes(",
    "readlines(",
    "file_get_contents(",
    "File.read(",
];

/// These hand over a function's own text without naming a file.
const SOURCES: &[&str] = &["inspect.getsource(", "inspect.getsourcelines("];

/// Text that is read and then run is a test of what it does. The first three
/// are also names of ways to match a pattern, as in `re.compile(`.
const RUNS: &[&str] = &["exec(", "eval(", "compile("];
const RUNS_ANYWHERE: &[&str] = &[
    "new Function(",
    "runInContext(",
    "runInNewContext(",
    "runInThisContext(",
    "vm.Script(",
    "transpile(",
];

const CODE: &[&str] = &[
    "rs", "py", "pyx", "js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx", "go", "c", "h", "cc",
    "cpp", "hpp", "java", "kt", "swift", "rb", "php", "cs", "ex", "exs", "lua", "vue", "svelte",
    "zig", "hs", "scala", "sh",
];

/// Whether a call of this name is in the line. `re.compile(` and
/// `reopen(` are other names than `compile(` and `open(`.
fn calls(line: &str, name: &str) -> bool {
    line.match_indices(name).any(|(at, _)| {
        name.starts_with('.')
            || !line[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
            || name.contains(['.', ':'])
            || line[..at].ends_with("fs.")
            || line[..at].ends_with("os.")
            || line[..at].ends_with("io.")
            || line[..at].ends_with("Files.")
    })
}

/// The quoted passages of a line.
fn quoted(line: &str) -> Vec<&str> {
    let (mut found, mut from) = (vec![], None::<(usize, char)>);
    for (at, c) in line.char_indices() {
        match from {
            Some((start, mark)) if c == mark => {
                found.push(&line[start..at]);
                from = None;
            }
            None if matches!(c, '"' | '\'' | '`') => from = Some((at + 1, c)),
            _ => {}
        }
    }
    found
}

/// Whether a quoted path is one of the project's own code files. Only its end
/// is compared, since a test names a file from where it stands.
fn code(quoted: &str, names: &[String]) -> bool {
    let end = quoted
        .rsplit("../")
        .next()
        .unwrap_or(quoted)
        .trim_start_matches("./")
        .trim_start_matches('/');
    let known = end
        .rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && CODE.contains(&ext));
    known
        && names.iter().any(|name| {
            name.strip_suffix(end)
                .is_some_and(|left| left.is_empty() || left.ends_with('/'))
        })
}

/// The first line of these that reads the project's code as text.
fn found(lines: &[&str], names: &[String]) -> Option<String> {
    if lines
        .iter()
        .any(|l| RUNS.iter().any(|r| calls(l, r)) || RUNS_ANYWHERE.iter().any(|r| l.contains(r)))
    {
        return None;
    }
    let shown = |line: &str| -> String {
        let line = line.trim().chars().filter(|c| !hidden(*c));
        line.take(200).collect()
    };
    lines.iter().enumerate().find_map(|(i, line)| {
        if SOURCES.iter().any(|s| line.contains(s)) {
            return Some(shown(line));
        }
        let quoted = quoted(line);
        // Opening a file to write it makes a new one.
        if !quoted.iter().any(|q| code(q, names))
            || quoted.iter().any(|q| matches!(*q, "w" | "wb" | "a" | "x"))
        {
            return None;
        }
        // The name and the call can stand on neighbouring lines.
        lines[i.saturating_sub(1)..lines.len().min(i + 2)]
            .iter()
            .any(|l| READS.iter().any(|r| calls(l, r)))
            .then(|| shown(line))
    })
}

/// Test files among these edits that search the project's code, each with the
/// line that does. `names` are the project's files, and `old` gives the text a
/// file had before, whose lines are not this run's.
pub(super) fn among(
    tests: &[Edit],
    names: &[String],
    old: impl Fn(&str) -> Option<String>,
) -> Vec<(String, String)> {
    tests
        .iter()
        .filter_map(|edit| {
            let (new, before) = match edit {
                Edit::Write { path, text, .. } => (
                    text.clone(),
                    names
                        .contains(path)
                        .then(|| old(path))
                        .flatten()
                        .unwrap_or_default(),
                ),
                Edit::Replace { parts, .. } => {
                    let join = |f: fn(&Part) -> &str| {
                        parts.iter().map(f).collect::<Vec<_>>().join("\n\n\n")
                    };
                    (join(|p| &p.with), join(|p| &p.find))
                }
                Edit::Delete { .. } => return None,
            };
            let before: std::collections::HashSet<&str> = before.lines().map(str::trim).collect();
            let lines: Vec<&str> = new
                .lines()
                .map(|l| if before.contains(l.trim()) { "" } else { l })
                .collect();
            Some((edit.path().to_owned(), found(&lines, names)?))
        })
        .collect()
}

/// What to tell whoever wrote such tests.
pub(super) fn lesson(found: &[(String, String)]) -> Feedback {
    Feedback {
        kind: "refused".into(),
        name: "tests".into(),
        detail: "A test reads the project's code as text, so it passes whatever the code does. Write tests that run the code and look at the result. If what the goal asks for cannot be reached from a test, move that decision into a function and test it, or say in the criteria that this change makes it reachable. Send the same tests again only if nothing can run the code. They are then kept and marked for the owner.".into(),
        output: found
            .iter()
            .map(|(path, line)| format!("{path}: {line}"))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &str, text: &str) -> Edit {
        Edit::Write {
            path: path.into(),
            text: text.into(),
            executable: None,
        }
    }

    fn marked(text: &str) -> bool {
        let names = [
            "src/calc.py",
            "src/runs/mod.rs",
            "lib/ipaddr.js",
            "pkg/calc.go",
            "tests/data.json",
        ]
        .map(String::from);
        !among(&[write("tests/new", text)], &names, |_| None).is_empty()
    }

    #[test]
    fn a_test_that_searches_the_code_is_found() {
        for text in [
            "let source = include_str!(\"mod.rs\");",
            "let s = include_str!(\n    \"../src/runs/mod.rs\"\n);",
            "let s = std::fs::read_to_string(\"src/runs/mod.rs\").unwrap();",
            "let s = read_to_string(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/runs/mod.rs\"));",
            "text = open('src/calc.py').read()",
            "text = (ROOT / \"src\" / \"calc.py\").read_text()",
            "with open(\"calc.py\") as f:\n    assert 'triple' in f.read()",
            "const s = fs.readFileSync('../lib/ipaddr.js', 'utf8');",
            "const s = await readFile(new URL('../lib/ipaddr.js', import.meta.url));",
            "b, err := os.ReadFile(\"calc.go\")",
            "assert 'n * 3' in inspect.getsource(calc.triple)",
            "assert.ok(/triple/.exec(fs.readFileSync('lib/ipaddr.js', 'utf8')));",
        ] {
            assert!(marked(text), "{text}");
        }
    }

    #[test]
    fn a_test_that_runs_the_code_is_left_alone() {
        for text in [
            "assert calc.triple(4) == 12",
            "const ipaddr = require('../lib/ipaddr.js');",
            "import ipaddr from '../lib/ipaddr.js';",
            "subprocess.run(['python', 'src/calc.py'], check=True)",
            // Data is what a test may read.
            "data = json.load(open('tests/data.json'))",
            // A file of its own making.
            "with open('calc.py', 'w') as f:\n    f.write(text)",
            "text = open('made_here.py').read()",
            // Read and then run.
            "exec(open('src/calc.py').read(), scope)",
            "vm.runInContext(fs.readFileSync('lib/ipaddr.js', 'utf8'), box);",
            "#[path = \"../src/runs/mod.rs\"]\nmod runs;",
        ] {
            assert!(!marked(text), "{text}");
        }
        // A pattern is not a program.
        assert!(marked(
            "text = open('src/calc.py').read()\nassert re.compile('n').search(text)"
        ));
    }

    #[test]
    fn lines_that_were_already_there_are_not_this_runs() {
        let names = ["tests/test_style.py", "src/calc.py"].map(String::from);
        let old = "text = open('src/calc.py').read()\n";
        let new = format!("{old}assert calc.triple(4) == 12\n");
        let kept = |_: &str| Some(old.to_owned());
        assert!(among(&[write("tests/test_style.py", &new)], &names, kept).is_empty());
        let part = |find: &str, with: &str| Edit::Replace {
            path: "tests/test_style.py".into(),
            parts: vec![Part {
                find: find.into(),
                with: with.into(),
            }],
        };
        assert!(among(&[part(old, &new)], &names, kept).is_empty());
        let found = among(&[part("import calc\n", old)], &names, kept);
        assert_eq!(found[0].0, "tests/test_style.py");
        assert!(lesson(&found).output.contains("open('src/calc.py')"));
    }
}
