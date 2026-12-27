//! Acceptance tests for the options a person types. Synthetic data only.
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Output, Stdio},
};

const USAGES: [&str; 4] = [
    "--workbench",
    "--support [FILE.json]",
    "--backup FILE",
    "--restore FILE",
];

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let id = std::process::id();
        let dir = format!("formation-options-{name}-{id}");
        let path = std::env::temp_dir().join(dir);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_formation-local"));
        command
            .args(args)
            .current_dir(&self.0)
            .env_clear()
            .env("HOME", &self.0)
            .env("XDG_DATA_HOME", self.0.join("data"));
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn history(&self) -> Value {
        let mut command = self.command(&[]);
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = command.spawn().unwrap();
        let request = r#"{"v":1,"command":{"op":"history","id":null}}"#;
        writeln!(child.stdin.take().unwrap(), "{request}").unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        serde_json::from_slice(&output.stdout).unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// What a call that must succeed prints.
fn printed(home: &Home, arg: &str) -> String {
    let output = home.run(&[arg]);
    assert!(output.status.success(), "{arg} failed");
    assert!(output.stderr.is_empty(), "{arg} wrote to stderr");
    String::from_utf8(output.stdout).unwrap()
}

/// The message of the single error event that a refused call prints.
fn refused(home: &Home, args: &[&str]) -> String {
    let output = home.run(args);
    assert!(!output.status.success(), "{args:?} succeeded");
    assert!(output.stderr.is_empty(), "{args:?} wrote to stderr");
    let event: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(event["event"], "error", "{args:?}");
    event["message"].as_str().unwrap().to_owned()
}

#[test]
fn help_lists_what_a_person_can_run() {
    let home = Home::new("help");
    let text = printed(&home, "--help");
    assert_eq!(printed(&home, "-h"), text);
    assert!(!text.trim_start().starts_with('{'), "{text}");
    assert!(text.lines().count() <= 20, "{text}");
    for usage in USAGES {
        let described = text.lines().any(|line| {
            let line = line.trim_start();
            let line = line.strip_prefix("formation-local ").unwrap_or(line);
            line.strip_prefix(usage)
                .is_some_and(|rest| rest.split_whitespace().count() >= 2)
        });
        assert!(described, "no line describes {usage}: {text}");
    }
    for internal in ["--interaction", "--workbench-guard"] {
        assert!(!text.contains(internal), "{text}");
    }
    assert!(!home.0.join("data").exists());
}

#[test]
fn version_is_one_line() {
    let home = Home::new("version");
    let expected = format!("formation-local {}\n", env!("CARGO_PKG_VERSION"));
    for arg in ["--version", "-V"] {
        assert_eq!(printed(&home, arg), expected);
    }
    assert!(!home.0.join("data").exists());
}

#[test]
fn an_unknown_option_points_to_help_without_repeating_itself() {
    let home = Home::new("unknown");
    let calls: [&[&str]; 4] = [
        &["--Typed7Secret"],
        &["-Q"],
        &["--Typed7Secret", "Value9Secret"],
        &["--Typed7Secret", "Value9Secret", "More5Secret"],
    ];
    for args in calls {
        let message = refused(&home, args);
        assert!(message.contains("--help"), "{args:?}: {message}");
        for typed in args {
            assert!(!message.contains(typed), "{message}");
        }
    }
}

#[test]
fn existing_options_work_as_before() {
    let home = Home::new("existing");
    let usage = "Use --backup FILE or --restore FILE";
    assert_eq!(refused(&home, &["--backup"]), usage);
    assert_eq!(refused(&home, &["--restore"]), usage);
    let message = refused(&home, &["--support", "a", "b"]);
    assert_eq!(message, "Use --support [FILE.json]");
    assert_eq!(home.history()["event"], "history");
    let summary: Value = serde_json::from_str(&printed(&home, "--support")).unwrap();
    assert_eq!(summary["format"], "formation-support/v1");
    let copy = home.0.join("copy.sqlite3");
    let copy = copy.to_str().unwrap();
    assert!(home.run(&["--backup", copy]).status.success());
    let fresh = Home::new("restored");
    assert!(fresh.run(&["--restore", copy]).status.success());
    assert_eq!(fresh.history()["event"], "history");
}
