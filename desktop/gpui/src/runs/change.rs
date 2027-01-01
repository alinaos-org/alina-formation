//! A change, laid out for someone deciding whether to keep it, who can comment
//! on its lines. Git's patch is read as data here. The patch itself stays as
//! it was.
use super::*;
use std::collections::HashMap;
use view::{hint, spoken};

/// Lines shown before the owner opens more files.
const FIRST: usize = 400;
/// Lines shown of one file. Longer ones are read on the branch.
const MOST: usize = 1200;
/// Characters of one place in a file that a screen reader is given.
const SPOKEN: usize = 4000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Side {
    Same,
    Added,
    Removed,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Line {
    pub side: Side,
    /// Where the line is, in the new file or, if it was removed, in the old.
    pub number: usize,
    pub text: String,
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Place {
    /// The function or section Git found around it.
    pub within: String,
    pub lines: Vec<Line>,
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct File {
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
pub(crate) fn read(patch: &str) -> Vec<File> {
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

/// What can be done to a change on screen.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Mark {
    /// Open or close one file.
    File(usize),
    /// Write a comment in this file.
    Comment(usize),
    /// Comment on this line: file, place and line. Extended, it covers every
    /// line from the one before.
    Line(usize, usize, usize, bool),
    Add,
    Close,
    Drop(usize),
}

/// A page that shows a change.
pub(crate) trait Reader: Sized + 'static {
    fn review(&mut self) -> &mut Review;
    /// Its comments changed.
    fn remarked(&mut self) {}
}

/// A change being read, and what the owner says about its lines.
pub(crate) struct Review {
    patch: String,
    pub(crate) files: Vec<File>,
    /// Files of it the owner opened or closed.
    pub(crate) turned: Vec<usize>,
    /// Comments that have not been sent.
    pub(crate) remarks: Vec<wb::Remark>,
    pub(crate) writing: bool,
    place: Entity<Editor>,
    text: Entity<Editor>,
    /// Why a comment could not be added.
    wrong: &'static str,
}

/// What goes below one line: comments by number, and the form.
#[derive(Default)]
struct Below {
    remarks: Vec<usize>,
    form: bool,
}

impl Review {
    pub(crate) fn new<T: 'static>(cx: &mut Context<T>) -> Self {
        let place = cx.new(|cx| {
            let mut e = Editor::new("src/file.rs:12 or src/file.rs:12-20", 1, 1100, cx);
            e.entry(1, "Lines to comment on");
            e
        });
        let text = cx.new(|cx| {
            let mut e = Editor::new("What about these lines?", 3, 4000, cx);
            e.entry(3, "Comment");
            e
        });
        cx.observe(&place, |_, _, cx| cx.notify()).detach();
        cx.observe(&text, |_, _, cx| cx.notify()).detach();
        Self {
            patch: String::new(),
            files: vec![],
            turned: vec![],
            remarks: vec![],
            writing: false,
            place,
            text,
            wrong: "",
        }
    }

    /// Show this patch. Comments are about the one before, so they go.
    pub(crate) fn set(&mut self, patch: &str) {
        if patch == self.patch {
            return;
        }
        // A file stays open or closed while the change around it grows.
        let fit = fits(&self.files);
        let chosen: HashMap<String, bool> = self
            .turned
            .iter()
            .filter_map(|i| Some((self.files.get(*i)?.path.clone(), !fit[*i])))
            .collect();
        self.patch = patch.to_owned();
        self.files = read(patch);
        let fit = fits(&self.files);
        self.turned = (0..self.files.len())
            .filter(|i| {
                chosen
                    .get(&self.files[*i].path)
                    .is_some_and(|open| *open != fit[*i])
            })
            .collect();
        self.remarks.clear();
        self.writing = false;
    }

    pub(crate) fn clear(&mut self) {
        self.set("");
        self.turned.clear();
    }

    /// Comments on exactly this patch are being written.
    pub(crate) fn held(&self) -> bool {
        self.writing || !self.remarks.is_empty()
    }

    /// The comments are on their way.
    pub(crate) fn sent(&mut self) {
        self.remarks.clear();
    }

    fn open(&self, i: usize) -> bool {
        fits(&self.files)[i] != self.turned.contains(&i)
    }

    /// The comment a line stands for, or the one being written up to it.
    fn up_to(
        &self,
        (i, n, l): (usize, usize, usize),
        extend: bool,
        cx: &App,
    ) -> Option<wb::Remark> {
        let file = self.files.get(i)?;
        let line = file.places.get(n)?.lines.get(l)?;
        let number = u32::try_from(line.number).ok()?;
        let one = wb::Remark {
            path: file.path.clone(),
            line: number,
            lines: 1,
            removed: line.side == Side::Removed,
            text: String::new(),
        };
        let before = wb::Remark::at(self.place.read(cx).value(), "")
            .filter(|b| extend && b.path == one.path && b.removed == one.removed);
        let Some(before) = before else {
            return Some(one);
        };
        let first = before.line.min(number);
        let last = number.max(before.line.saturating_add(before.lines - 1));
        Some(wb::Remark {
            line: first,
            lines: (last - first + 1).min(wb::MAX_QUOTED),
            ..one
        })
    }

    fn mark(&mut self, mark: Mark, window: &mut Window, cx: &mut App) {
        self.wrong = "";
        match mark {
            Mark::File(i) => {
                if let Some(at) = self.turned.iter().position(|t| *t == i) {
                    self.turned.remove(at);
                } else {
                    self.turned.push(i);
                }
            }
            Mark::Comment(i) => {
                let Some(file) = self.files.get(i) else {
                    return;
                };
                // The first line that changed is the likeliest one.
                let changed = file.places.iter().enumerate().find_map(|(n, p)| {
                    let l = p.lines.iter().position(|l| l.side != Side::Same)?;
                    Some((i, n, l))
                });
                if let Some(at) = changed.and_then(|at| self.up_to(at, false, cx)) {
                    self.place.update(cx, |e, cx| e.set(&at.spot(), cx));
                }
                self.writing = true;
                self.place.read(cx).focus.clone().focus(window, cx);
            }
            Mark::Line(i, n, l, extend) => {
                if let Some(at) = self.up_to((i, n, l), extend, cx) {
                    self.place.update(cx, |e, cx| e.set(&at.spot(), cx));
                    self.writing = true;
                    self.text.read(cx).focus.clone().focus(window, cx);
                }
            }
            Mark::Add => {
                let said = self.text.read(cx).value().to_owned();
                let remark = wb::Remark::at(self.place.read(cx).value(), &said);
                self.wrong = match remark {
                    None => "Write the lines as path:12 or path:12-20, up to 40 lines.",
                    Some(_) if self.remarks.len() >= wb::MAX_REMARKS => {
                        "Send these comments first. There is no room for more."
                    }
                    Some(r) if r.text.is_empty() => "Write a comment first.",
                    Some(r) => match wb::quote(&self.patch, std::slice::from_ref(&r)) {
                        Err(_) => "Those lines are not in this change, or the comment is too long.",
                        Ok(_) => {
                            self.remarks.push(r);
                            self.writing = false;
                            self.text.update(cx, |e, cx| e.set("", cx));
                            ""
                        }
                    },
                };
            }
            Mark::Close => self.writing = false,
            Mark::Drop(i) => {
                if self.writing && !self.text.read(cx).value().trim().is_empty() {
                    self.wrong = "Add this comment first, or press Not now.";
                } else if i < self.remarks.len() {
                    // It goes back into the form, so nothing typed is lost.
                    let r = self.remarks.remove(i);
                    self.place.update(cx, |e, cx| e.set(&r.spot(), cx));
                    self.text.update(cx, |e, cx| e.set(&r.text, cx));
                    self.writing = true;
                    self.text.read(cx).focus.clone().focus(window, cx);
                }
            }
        }
    }

    /// What the keys mean while a comment is being written.
    pub(crate) fn key(&self, e: &KeyDownEvent) -> Option<Mark> {
        let k = &e.keystroke;
        match k.key.as_str() {
            "enter" if self.writing && (k.modifiers.control || k.modifiers.platform) => {
                Some(Mark::Add)
            }
            "escape" if self.writing => Some(Mark::Close),
            _ => None,
        }
    }

    /// Below which line each comment and the form belong. What has no line on
    /// screen stays at the top.
    fn anchors(&self, cx: &App) -> (HashMap<(usize, usize, usize), Below>, Below) {
        let mut at: HashMap<(usize, usize, usize), Below> = HashMap::new();
        let mut top = Below::default();
        let find = |r: &wb::Remark| {
            let last = (r.line + (r.lines - 1)) as usize;
            let (i, file) = self
                .files
                .iter()
                .enumerate()
                .find(|(_, f)| f.path == r.path)?;
            if !self.open(i) {
                return None;
            }
            file.places.iter().enumerate().find_map(|(n, p)| {
                let same = |l: &Line| l.number == last && (l.side == Side::Removed) == r.removed;
                Some((i, n, p.lines.iter().position(same)?))
            })
        };
        for (n, r) in self.remarks.iter().enumerate() {
            match find(r) {
                Some(key) => at.entry(key).or_default().remarks.push(n),
                None => top.remarks.push(n),
            }
        }
        if self.writing {
            let here = wb::Remark::at(self.place.read(cx).value(), "");
            match here.as_ref().and_then(find) {
                Some(key) => at.entry(key).or_default().form = true,
                None => top.form = true,
            }
        }
        (at, top)
    }

    fn below<T: Reader>(&self, below: &Below, window: &Window, cx: &Context<T>) -> Div {
        let mut out = col()
            .w_full()
            .px_3()
            .py_2()
            .gap_2()
            .font_family(theme::sans());
        for n in &below.remarks {
            let r = &self.remarks[*n];
            out = out.child(spoken(
                card()
                    .px_3()
                    .py_2()
                    .child(
                        row().child(hint(r.place())).child(spacer()).child(
                            press(cx, ("change-drop", *n), "Change", Mark::Drop(*n))
                                .aria_label(format!("Change the comment on {}", r.place())),
                        ),
                    )
                    .child(label(&r.text, 14., INK)),
                ("change-remark", *n),
                format!("Your comment on {}: {}", r.place(), r.text),
            ));
        }
        if below.form {
            out = out.child(
                card()
                    .p_3()
                    .gap_2()
                    .child(views::field(&self.place, window, cx))
                    .child(views::field(&self.text, window, cx))
                    .when(!self.wrong.is_empty(), |c| {
                        c.child(
                            div()
                                .id("change-wrong")
                                .role(Role::Status)
                                .aria_label(self.wrong)
                                .child(label(self.wrong, 13., view::WARN)),
                        )
                    })
                    .child(
                        row()
                            .child(
                                mark_on(
                                    cx,
                                    control(
                                        row().id("change-add"),
                                        "Add comment   Ctrl Enter",
                                        Look::Primary,
                                    ),
                                    Mark::Add,
                                )
                                .aria_keyshortcuts("Control+Enter"),
                            )
                            .child(press(cx, "change-close", "Not now", Mark::Close)),
                    ),
            );
        }
        out
    }

    /// Every file of the change. With `comments`, its lines take them.
    pub(crate) fn show<T: Reader>(&self, comments: bool, window: &Window, cx: &Context<T>) -> Div {
        let mut out = col().w_full().gap_3();
        let (below, top) = if comments {
            self.anchors(cx)
        } else {
            Default::default()
        };
        if top.form || !top.remarks.is_empty() {
            out = out.child(self.below(&top, window, cx));
        }
        for (i, file) in self.files.iter().enumerate() {
            let open = self.open(i);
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
                    .when(file.len() > 0 && comments, |r| {
                        r.child(
                            press(cx, ("change-comment", i), "Comment", Mark::Comment(i))
                                .aria_label(format!("Comment on lines of {}", file.path)),
                        )
                    })
                    .when(file.len() > 0, |r| {
                        let word = if open { "Hide" } else { "Show" };
                        r.child(
                            press(cx, ("change-file", i), word, Mark::File(i))
                                .aria_label(format!("{word} {}", file.path)),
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
                    for (l, line) in place.lines.iter().take(left).enumerate() {
                        let shown = shown(line);
                        part = if comments {
                            let id = gpui::SharedString::from(format!("change-{i}-{n}-{l}"));
                            part.child(shown.id(id).cursor_pointer().on_click(cx.listener(
                                move |this, e: &gpui::ClickEvent, window, cx| {
                                    let more = e.modifiers().shift;
                                    this.review().mark(Mark::Line(i, n, l, more), window, cx);
                                    this.remarked();
                                    cx.notify();
                                },
                            )))
                        } else {
                            part.child(shown)
                        };
                        if let Some(below) = below.get(&(i, n, l)) {
                            part = part.child(self.below(below, window, cx));
                        }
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

    /// How much changed, in one sentence.
    pub(crate) fn about(&self) -> String {
        let (added, removed) = self
            .files
            .iter()
            .fold((0, 0), |(a, r), f| (a + f.added, r + f.removed));
        format!(
            "{} {}, {} added and {} removed.",
            self.files.len(),
            if self.files.len() == 1 {
                "file"
            } else {
                "files"
            },
            lines(added),
            lines(removed)
        )
    }
}

/// Do one thing to the change a page shows.
pub(crate) fn mark<T: Reader>(this: &mut T, mark: Mark, window: &mut Window, cx: &mut Context<T>) {
    this.review().mark(mark, window, cx);
    this.remarked();
    cx.notify();
}

fn mark_on<T: Reader>(cx: &Context<T>, button: Stateful<Div>, what: Mark) -> Stateful<Div> {
    button.on_click(cx.listener(move |this, _, window, cx| mark(this, what, window, cx)))
}

fn press<T: Reader>(
    cx: &Context<T>,
    id: impl Into<gpui::ElementId>,
    text: &str,
    what: Mark,
) -> Stateful<Div> {
    mark_on(cx, control(row().id(id), text, Look::Quiet), what)
}

impl Reader for Panel {
    fn review(&mut self) -> &mut Review {
        &mut self.review
    }
    /// A comment is a request for changes, so that card opens with it.
    fn remarked(&mut self) {
        if !self.review.remarks.is_empty() && !self.revising {
            self.revising = true;
            self.delivering = false;
            self.removing = false;
            self.leaving.clear();
        }
    }
}

impl Panel {
    /// The change, who made it and what the reviewer said, by file.
    pub(super) fn change(
        &self,
        bundle: &wb::Bundle,
        comments: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        if bundle.patch.is_empty() {
            let said = "No change stands in the private copy.";
            return col()
                .gap_1()
                .child(heading("The change", 17.))
                .child(spoken(col().child(hint(said)), "runs-patch", said.into()));
        }
        let mut about = self.review.about();
        if comments {
            about.push_str(" Press a line to comment on it, and Shift for more lines.");
        }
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
        out.child(self.review.show(comments, window, cx))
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
