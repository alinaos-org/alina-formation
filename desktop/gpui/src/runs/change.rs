//! The change a run ended with, laid out for someone deciding whether to keep
//! it. Git's patch is read as data here. The patch itself stays as it was.
use super::*;
use view::{hint, quiet, spoken};

/// Lines shown before the owner opens more files.
const FIRST: usize = 400;
/// Lines shown of one file. Longer ones are read on the branch.
const MOST: usize = 1200;
/// Characters of one place in a file that a screen reader is given.
const SPOKEN: usize = 4000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Side {
    Same,
    Added,
    Removed,
}

#[derive(Debug, PartialEq)]
pub(super) struct Line {
    pub side: Side,
    /// Where the line is, in the new file or, if it was removed, in the old.
    pub number: usize,
    pub text: String,
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Place {
    /// The function or section Git found around it.
    pub within: String,
    pub lines: Vec<Line>,
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct File {
    pub path: String,
    /// What happened to it besides changed lines.
    pub note: String,
    pub added: usize,
    pub removed: usize,
    pub places: Vec<Place>,
}

impl File {
    fn len(&self) -> usize {
        self.places.iter().map(|p| p.lines.len()).sum()
    }

    fn said(&self) -> String {
        let mut said = self.path.clone();
        if !self.note.is_empty() {
            said.push_str(&format!(". {}", self.note));
        }
        said.push_str(&format!(
            ". {} added, {} removed.",
            lines(self.added),
            lines(self.removed)
        ));
        said
    }
}

fn lines(n: usize) -> String {
    format!("{n} {}", if n == 1 { "line" } else { "lines" })
}

/// A path as Git writes it in a header, without its side and its quotes.
fn path(raw: &str) -> Option<String> {
    let raw = raw.trim_end_matches('\t');
    let quoted = raw.strip_prefix('"').and_then(|r| r.strip_suffix('"'));
    let raw = quoted.unwrap_or(raw);
    if raw == "/dev/null" {
        return None;
    }
    let raw = raw
        .strip_prefix("a/")
        .or_else(|| raw.strip_prefix("b/"))
        .unwrap_or(raw);
    Some(raw.to_owned())
}

/// Where a hunk begins in the old and the new file, and how long it is.
fn span(header: &str) -> Option<([usize; 2], [usize; 2], &str)> {
    let (old, rest) = header.strip_prefix("@@ -")?.split_once(" +")?;
    let (new, within) = rest.split_once(" @@")?;
    let pair = |s: &str| -> Option<[usize; 2]> {
        let (at, long) = s.split_once(',').unwrap_or((s, "1"));
        Some([at.parse().ok()?, long.parse().ok()?])
    };
    Some((pair(old)?, pair(new)?, within.trim()))
}

/// Read a patch in Git's format. How long each hunk is decides where it ends,
/// so a changed line that looks like a header stays a line.
pub(super) fn read(patch: &str) -> Vec<File> {
    let mut files: Vec<File> = Vec::new();
    let (mut old, mut new) = ([0usize; 2], [0usize; 2]);
    // Only a line feed ends a line here. A carriage return is part of it.
    for raw in patch.strip_suffix('\n').unwrap_or(patch).split('\n') {
        if old[1] > 0 || new[1] > 0 {
            let Some(file) = files.last_mut() else { break };
            let Some(place) = file.places.last_mut() else {
                break;
            };
            let text = raw.get(1..).unwrap_or_default().to_owned();
            let (side, number) = match raw.as_bytes().first() {
                Some(b'+') => {
                    file.added += 1;
                    (Side::Added, new[0])
                }
                Some(b'-') => {
                    file.removed += 1;
                    (Side::Removed, old[0])
                }
                Some(b'\\') => continue,
                _ => (Side::Same, new[0]),
            };
            if side != Side::Added {
                old = [old[0] + 1, old[1].saturating_sub(1)];
            }
            if side != Side::Removed {
                new = [new[0] + 1, new[1].saturating_sub(1)];
            }
            place.lines.push(Line { side, number, text });
            continue;
        }
        if let Some(both) = raw.strip_prefix("diff --git ") {
            // Without changed lines, this is the only place with the name.
            let half = both.len() / 2;
            let named = both.is_char_boundary(half).then(|| both.split_at(half).0);
            files.push(File {
                path: named.and_then(path).unwrap_or_else(|| both.to_owned()),
                ..File::default()
            });
            continue;
        }
        let Some(file) = files.last_mut() else {
            continue;
        };
        if let Some((from, to, within)) = span(raw) {
            (old, new) = (from, to);
            file.places.push(Place {
                within: within.to_owned(),
                lines: vec![],
            });
        } else if let Some(name) = raw.strip_prefix("--- ").or(raw.strip_prefix("+++ ")) {
            if let Some(name) = path(name) {
                file.path = name;
            }
        } else if raw.starts_with("new file") {
            file.note = "New file".into();
        } else if raw.starts_with("deleted file") {
            file.note = "Deleted".into();
        } else if let Some(from) = raw.strip_prefix("rename from ") {
            file.note = format!("Renamed from {}", path(from).unwrap_or_default());
        } else if let Some(to) = raw.strip_prefix("rename to ") {
            file.path = path(to).unwrap_or_default();
        } else if raw.starts_with("new mode") {
            file.note = "Its permissions changed".into();
        } else if raw.starts_with("Binary files") || raw.starts_with("GIT binary patch") {
            file.note = "Not text, so it is not shown".into();
        }
    }
    files
}

/// Which files are open at first: in order, while they fit.
fn fits(files: &[File]) -> Vec<bool> {
    let mut left = FIRST;
    files
        .iter()
        .map(|f| {
            let fits = f.len() <= left;
            left = left.saturating_sub(f.len());
            fits
        })
        .collect()
}

/// What a screen reader says for one place in a file.
fn aloud(place: &Place) -> String {
    let mut said = String::new();
    let mut last = None;
    for line in place.lines.iter().filter(|l| !l.text.trim().is_empty()) {
        if last != Some(line.side) {
            last = Some(line.side);
            said.push_str(&match line.side {
                Side::Same => format!("Line {}, unchanged: ", line.number),
                Side::Added => format!("Line {}, added: ", line.number),
                Side::Removed => format!("Line {}, removed: ", line.number),
            });
        }
        said.push_str(line.text.trim());
        said.push_str(". ");
        if said.len() > SPOKEN {
            said.push_str("The rest is on the branch.");
            break;
        }
    }
    said
}

fn shown(line: &Line) -> Div {
    let (mark, ink, back) = match line.side {
        Side::Same => (" ", Tone::Body, None),
        Side::Added => ("+", Tone::Good, Some(Tone::GoodSoft)),
        Side::Removed => ("-", Tone::Bad, Some(Tone::BadSoft)),
    };
    row()
        .items_start()
        .px_3()
        .gap_2()
        .when_some(back, |r, back| r.bg(rgb(back)))
        .child(
            label(line.number.to_string(), 12., Tone::Muted)
                .w(px(38.) * theme::scale())
                .flex_shrink_0()
                .text_right(),
        )
        .child(label(mark, 12., ink).flex_shrink_0())
        .child(
            label(
                if line.text.is_empty() {
                    " "
                } else {
                    &line.text
                },
                12.,
                Tone::Ink,
            )
            .min_w_0()
            .flex_1(),
        )
}

impl Panel {
    /// The change, who made it and what the reviewer said, by file.
    pub(super) fn change(&self, bundle: &wb::Bundle, cx: &Context<Self>) -> Div {
        if bundle.patch.is_empty() {
            let said = "No change stands in the private copy.";
            return col()
                .gap_1()
                .child(heading("The change", 17.))
                .child(spoken(col().child(hint(said)), "runs-patch", said.into()));
        }
        let files = &self.changed;
        let (added, removed) = files
            .iter()
            .fold((0, 0), |(a, r), f| (a + f.added, r + f.removed));
        let about = format!(
            "{} {}, {} added and {} removed.",
            files.len(),
            if files.len() == 1 { "file" } else { "files" },
            lines(added),
            lines(removed)
        );
        let mut out = col().gap_3().child(spoken(
            col()
                .gap_1()
                .child(heading("The change", 17.))
                .child(hint(&about)),
            "runs-patch",
            format!("The change. {about}"),
        ));
        let stood = bundle
            .attempts
            .iter()
            .rev()
            .find(|a| a.standing == wb::Standing::Verified);
        if let Some(a) = stood.filter(|a| !a.summary.is_empty()) {
            let said = format!("{}: {}", a.by, a.summary);
            out = out.child(spoken(
                div().child(label(&said, 14., INK)),
                "runs-summary",
                said.clone(),
            ));
        }
        let fit = fits(files);
        for (i, file) in files.iter().enumerate() {
            let open = fit[i] != self.turned.contains(&i);
            let mut block = card().w_full().min_w_0().overflow_hidden().child(spoken(
                row()
                    .w_full()
                    .flex_wrap()
                    .px_3()
                    .py_2()
                    .gap_2()
                    .child(
                        label(&file.path, 13., INK)
                            .font_family(theme::mono())
                            .min_w_0(),
                    )
                    .when(!file.note.is_empty(), |r| r.child(hint(&file.note)))
                    .child(spacer())
                    .child(label(format!("+{}", file.added), 13., GOOD))
                    .child(label(format!("-{}", file.removed), 13., Tone::Bad))
                    .when(file.len() > 0, |r| {
                        r.child(
                            quiet(
                                cx,
                                ("change-file", i),
                                if open { "Hide" } else { "Show" },
                                Tap::File(i),
                            )
                            .aria_label(format!(
                                "{} {}",
                                if open { "Hide" } else { "Show" },
                                file.path
                            )),
                        )
                    }),
                ("change-name", i),
                file.said(),
            ));
            if open && file.len() > 0 {
                let mut text = col()
                    .w_full()
                    .py_2()
                    .bg(rgb(Tone::Field))
                    .font_family(theme::mono());
                let mut left = MOST;
                for (n, place) in file.places.iter().enumerate() {
                    if left == 0 {
                        break;
                    }
                    if n > 0 || !place.within.is_empty() {
                        text = text.child(row().px_3().py_1().child(label(
                            format!("… {}", place.within),
                            12.,
                            Tone::Info,
                        )));
                    }
                    let mut part = col().w_full();
                    for line in place.lines.iter().take(left) {
                        part = part.child(shown(line));
                    }
                    left = left.saturating_sub(place.lines.len());
                    text = text.child(spoken(
                        part,
                        gpui::SharedString::from(format!("change-{i}-{n}")),
                        aloud(place),
                    ));
                }
                if file.len() > MOST {
                    text = text.child(div().px_3().child(hint(format!(
                        "These are the first {MOST} of {}. Put the change on a branch to read the rest.",
                        lines(file.len())
                    ))));
                }
                block = block.child(text);
            }
            out = out.child(block);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATCH: &str = "diff --git a/src/calc.py b/src/calc.py
index 0f70ece..caf99f3 100644
--- a/src/calc.py
+++ b/src/calc.py
@@ -1,3 +1,4 @@ def double(n):
 def double(n):
-    return n + n
+    return 2 * n
+
 # end
@@ -10,2 +11,1 @@
--- not a header
 last
\\ No newline at end of file
diff --git a/old name.txt b/new name.txt
similarity index 100%
rename from old name.txt
rename to new name.txt
diff --git a/logo.png b/logo.png
new file mode 100644
index 0000000..1111111
Binary files /dev/null and b/logo.png differ
diff --git a/gone.txt b/gone.txt
deleted file mode 100644
--- a/gone.txt
+++ /dev/null
@@ -1 +0,0 @@
-bye
";

    #[test]
    fn a_patch_is_read_by_file_and_place() {
        let files = read(PATCH);
        let names: Vec<_> = files
            .iter()
            .map(|f| (f.path.as_str(), f.note.as_str(), f.added, f.removed))
            .collect();
        assert_eq!(
            names,
            [
                ("src/calc.py", "", 2, 2),
                ("new name.txt", "Renamed from old name.txt", 0, 0),
                ("logo.png", "Not text, so it is not shown", 0, 0),
                ("gone.txt", "Deleted", 0, 1),
            ]
        );
        let [first, second] = &files[0].places[..] else {
            panic!("two places")
        };
        assert_eq!(first.within, "def double(n):");
        let numbers: Vec<_> = first.lines.iter().map(|l| (l.side, l.number)).collect();
        assert_eq!(
            numbers,
            [
                (Side::Same, 1),
                (Side::Removed, 2),
                (Side::Added, 2),
                (Side::Added, 3),
                (Side::Same, 4),
            ]
        );
        // A removed line that begins with two dashes is still a line.
        assert_eq!(second.lines[0].text, "-- not a header");
        assert_eq!(second.lines[0].side, Side::Removed);
        assert_eq!(second.lines[1].number, 11);
    }

    #[test]
    fn a_large_file_waits_and_later_small_ones_do_not_hide_it() {
        let of = |n: usize| File {
            places: vec![Place {
                within: String::new(),
                lines: (0..n)
                    .map(|i| Line {
                        side: Side::Added,
                        number: i + 1,
                        text: String::new(),
                    })
                    .collect(),
            }],
            ..File::default()
        };
        assert_eq!(
            fits(&[of(FIRST), of(1), of(0)]),
            [true, false, true],
            "only what fits is open"
        );
        assert_eq!(fits(&[of(FIRST + 1), of(10)]), [false, false]);
    }

    #[test]
    fn a_change_can_be_heard() {
        let files = read(PATCH);
        let said = aloud(&files[0].places[0]);
        assert!(said.contains("Line 2, removed: return n + n."), "{said}");
        assert!(
            said.contains("Line 2, added: return 2 * n. Line 4, unchanged"),
            "a blank line was read out: {said}"
        );
        assert_eq!(
            files[0].said(),
            "src/calc.py. 2 lines added, 2 lines removed."
        );
    }

    #[test]
    fn broken_patches_are_harmless() {
        for text in [
            "",
            "@@ -1 +1 @@\n+x",
            "diff --git \n@@ -9999999999999999999999 +1 @@\n",
            "diff --git é b\n@@ -1,5 +1,5 @@ é\né\n+",
            "diff --git a/x b/x\n@@ -1,2 +1,2 @@\n",
        ] {
            read(text);
        }
    }
}
