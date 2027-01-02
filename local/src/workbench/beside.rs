//! Granted checks that the criteria leave out, run again after a change.
//!
//! They never decide whether a run is verified. A check that already failed
//! cannot say by its result that a change made it worse, so its output is
//! compared with what it printed on the code the run started from.
use crate::bench::*;
use std::collections::HashMap;

/// Lines kept for each check, and the characters kept of each.
const LINES: usize = 12;
const WIDTH: usize = 200;

/// A line without its numbers. Positions, counts and times move when nothing
/// is wrong, so two lines that differ only there are the same line.
fn key(line: &str) -> String {
    let mut key = String::with_capacity(line.len());
    for c in line.trim().chars() {
        if !c.is_ascii_digit() {
            key.push(c);
        } else if !key.ends_with('#') {
            key.push('#');
        }
    }
    key
}

/// Lines printed after the change more often than before it, in order, and
/// how many more there were than are kept.
fn added(before: &str, after: &str) -> (Vec<String>, u32) {
    let mut known: HashMap<String, usize> = HashMap::new();
    for line in before.lines() {
        *known.entry(key(line)).or_default() += 1;
    }
    let (mut lines, mut more) = (vec![], 0);
    for line in after.lines().filter(|l| !l.trim().is_empty()) {
        match known.get_mut(&key(line)) {
            Some(left) if *left > 0 => *left -= 1,
            _ if lines.len() < LINES => {
                lines.push(line.trim_end().chars().take(WIDTH).collect());
            }
            _ => more += 1,
        }
    }
    (lines, more)
}

/// What a check outside the criteria did before and after the change.
pub(super) fn compare(before: &Record, after: &Record) -> Aside {
    let (added, more) = if after.outcome == Outcome::Passed {
        (vec![], 0)
    } else {
        added(&before.output, &after.output)
    };
    let cut = |r: &Record| r.detail.output_bytes > OUTPUT_TAIL as u64;
    Aside {
        check: after.name.clone(),
        before: before.outcome,
        after: after.outcome,
        added,
        more,
        partial: cut(before) || cut(after),
        before_result: Some(before.id),
        after_result: Some(after.id),
    }
}

/// A page that had to stay the same looks different. That makes a check that
/// passed one that did not.
pub(super) fn worsen(aside: &mut Aside, fault: &str) {
    if aside.after == Outcome::Passed {
        aside.after = Outcome::Failed;
    }
    for line in fault.lines() {
        if aside.added.len() < LINES {
            aside.added.push(line.chars().take(4 * WIDTH).collect());
        } else {
            aside.more += 1;
        }
    }
}

/// One line for the journal. It never repeats output.
pub(super) fn said(aside: &Aside) -> String {
    let name = &aside.check;
    let new = aside.added.len() + aside.more as usize;
    match (aside.before, aside.after) {
        (_, Outcome::Passed) => format!("Outside the criteria, check {name} passed."),
        (Outcome::Failed, Outcome::Failed) if new == 0 => {
            format!("Outside the criteria, check {name} still fails as it did before the change.")
        }
        (Outcome::Failed, Outcome::Failed) => format!(
            "Outside the criteria, check {name} still fails, and printed {} it did not print before the change.",
            super::cycle::count(new, "line", "lines")
        ),
        (before, after) => format!(
            "Outside the criteria, check {name} {}. Before the change it {}.",
            after.said(),
            before.said()
        ),
    }
}

/// Why a check outside the criteria deserves another look, for whoever
/// corrects the change.
pub(super) fn lesson(aside: &Aside) -> Feedback {
    Feedback {
        kind: "beside".into(),
        name: aside.check.clone(),
        detail: if aside.before == Outcome::Passed {
            "This check is not in the criteria. It passed before the change and does not now."
        } else {
            "This check is not in the criteria and already failed. These lines are new since the change."
        }
        .into(),
        output: aside.added.join("\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: i64, outcome: Outcome, output: &str) -> Record {
        Record {
            id,
            space: String::new(),
            checkpoint: String::new(),
            name: "lint".into(),
            command: String::new(),
            outcome,
            detail: Detail {
                output_bytes: output.len() as u64,
                ..Default::default()
            },
            output: output.into(),
            started: 0,
            finished: None,
            looks: vec![],
            place: String::new(),
        }
    }

    const OLD: &str = "src/a.rs:10:5: unused variable `x`\nsrc/b.rs:7:1: missing docs\n\nFound 2 problems in 0.31s\n";

    #[test]
    fn a_fault_that_only_moved_is_not_new() {
        let moved = "src/b.rs:9:1: missing docs\nsrc/a.rs:112:5: unused variable `x`\nFound 2 problems in 1.07s\n";
        let same = compare(
            &record(1, Outcome::Failed, OLD),
            &record(2, Outcome::Failed, moved),
        );
        assert!(same.added.is_empty() && same.more == 0 && !same.partial && !same.worse());
        assert!(said(&same).contains("still fails as it did"));
    }

    #[test]
    fn a_new_fault_and_a_second_one_of_the_same_kind_are_shown() {
        let more = "src/a.rs:10:5: unused variable `x`\nsrc/a.rs:20:5: unused variable `x`\nsrc/b.rs:7:1: missing docs\nsrc/c.rs:1:1: unreachable\nFound 4 problems in 0.31s\n";
        let worse = compare(
            &record(1, Outcome::Failed, OLD),
            &record(2, Outcome::Failed, more),
        );
        assert_eq!(
            worse.added,
            [
                "src/a.rs:20:5: unused variable `x`",
                "src/c.rs:1:1: unreachable"
            ]
        );
        assert!(worse.worse() && said(&worse).contains("printed 2 lines it did not print"));
        assert!(!said(&worse).contains("src/"));
        assert!(lesson(&worse).output.contains("unreachable"));
    }

    #[test]
    fn results_count_even_without_new_output() {
        for (before, after, worse) in [
            (Outcome::Passed, Outcome::Failed, true),
            (Outcome::Passed, Outcome::Passed, false),
            (Outcome::Failed, Outcome::Passed, false),
            (Outcome::Failed, Outcome::Failed, false),
            (Outcome::Failed, Outcome::TimedOut, true),
        ] {
            let seen = compare(&record(1, before, ""), &record(2, after, ""));
            assert_eq!(seen.worse(), worse, "{before:?} {after:?}");
        }
    }

    #[test]
    fn long_output_is_cut_and_says_so() {
        let many: String = (0..40)
            .map(|i| format!("{} {}\n", "é".repeat(300), "x".repeat(i)))
            .collect();
        let mut long = record(2, Outcome::Failed, &many);
        long.detail.output_bytes = OUTPUT_TAIL as u64 + 1;
        let seen = compare(&record(1, Outcome::Failed, ""), &long);
        assert_eq!((seen.added.len(), seen.more), (LINES, 40 - LINES as u32));
        assert!(seen.partial && seen.added.iter().all(|l| l.chars().count() == WIDTH));
    }
}
