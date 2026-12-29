//! Put two changes to one file together, line by line. Git calls it a
//! conflict when two changes touch neighbouring lines. When one of them is an
//! improvement being taken out, neighbours are common and rarely related: two
//! functions added at the end of a file, or two names in a list. Here only
//! changes to the same lines conflict. The checks then judge the whole.

/// Lines `at..to` of the old file become `with`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Hunk {
    pub at: usize,
    pub to: usize,
    pub with: Vec<String>,
}

pub(super) fn lines(text: &str) -> Vec<String> {
    text.split_inclusive('\n').map(str::to_owned).collect()
}

/// The hunks of a Git diff without context, with their text from the new file.
pub(super) fn hunks(diff: &str, new: &[String]) -> Option<Vec<Hunk>> {
    let range = |text: &str| -> Option<(usize, usize)> {
        let (start, count) = text.split_once(',').unwrap_or((text, "1"));
        let (start, count): (usize, usize) = (start.parse().ok()?, count.parse().ok()?);
        // An empty range names the line before it.
        let from = if count == 0 {
            start
        } else {
            start.checked_sub(1)?
        };
        Some((from, from + count))
    };
    let mut found = vec![];
    for line in diff.lines().filter(|l| l.starts_with("@@ -")) {
        let mut parts = line.split(' ').skip(1);
        let (at, to) = range(parts.next()?.strip_prefix('-')?)?;
        let (from, end) = range(parts.next()?.strip_prefix('+')?)?;
        found.push(Hunk {
            at,
            to,
            with: new.get(from..end)?.to_vec(),
        });
    }
    Some(found)
}

/// Every place where a pure addition or removal means the same. Between equal
/// lines a diff can put it in more than one.
fn slides(old: &[String], hunk: &Hunk) -> Vec<Hunk> {
    let mut all = vec![hunk.clone()];
    let adds = hunk.at == hunk.to;
    if !adds && !hunk.with.is_empty() {
        return all;
    }
    let mut one = hunk.clone();
    while one.at > 0 {
        let above = &old[one.at - 1];
        let last = if adds {
            one.with.last()
        } else {
            old.get(one.to - 1)
        };
        if last != Some(above) {
            break;
        }
        if adds {
            one.with.rotate_right(1);
        }
        (one.at, one.to) = (one.at - 1, one.to - 1);
        all.push(one.clone());
    }
    one = hunk.clone();
    while let Some(below) = old.get(one.to) {
        let first = if adds {
            one.with.first()
        } else {
            old.get(one.at)
        };
        if first != Some(below) {
            break;
        }
        if adds {
            one.with.rotate_left(1);
        }
        (one.at, one.to) = (one.at + 1, one.to + 1);
        all.push(one.clone());
    }
    all
}

/// Whether two hunks can both be made, in one clear order. Where they touch
/// and both bring text, which comes first would be a guess, unless each only
/// rewrites its own lines one for one.
fn apart(a: &Hunk, b: &Hunk) -> bool {
    if a.to < b.at || b.to < a.at {
        return true;
    }
    let even = |h: &Hunk| h.at < h.to && h.with.len() == h.to - h.at;
    (a.to == b.at || b.to == a.at) && (a.with.is_empty() || b.with.is_empty() || even(a) && even(b))
}

/// The old file with both changes, or nothing if they meet.
pub(super) fn weave(old: &[String], ours: &[Hunk], theirs: &[Hunk]) -> Option<String> {
    let mut all: Vec<Hunk> = vec![];
    let mut ours = ours.to_vec();
    // Those of ours that theirs made too.
    let mut twice = vec![];
    // Where the last of theirs ended up.
    let mut end = 0;
    // A slid hunk passes none of its own side.
    let within = |h: &Hunk, from: usize, till: usize| from <= h.at && h.to <= till;
    for (number, hunk) in theirs.iter().enumerate() {
        // One change made on both sides is made once.
        if let Some(same) = ours.iter().position(|o| o == hunk) {
            twice.push(same);
            all.push(hunk.clone());
            end = hunk.to;
            continue;
        }
        let next = theirs.get(number + 1).map_or(old.len(), |h| h.at);
        let fits = slides(old, hunk).into_iter().find_map(|moved| {
            // It stays between its own neighbours.
            if !within(&moved, end, next) || !all.iter().all(|t| apart(t, &moved)) {
                return None;
            }
            let mut placed = ours.clone();
            for at in 0..placed.len() {
                if apart(&placed[at], &moved) {
                    continue;
                }
                let from = at.checked_sub(1).map_or(0, |i| placed[i].to);
                let till = placed.get(at + 1).map_or(old.len(), |h| h.at);
                let better = slides(old, &placed[at]).into_iter().find(|s| {
                    let others = placed.iter().enumerate().filter(|(i, _)| *i != at);
                    within(s, from, till)
                        && apart(s, &moved)
                        && others.map(|(_, o)| o).chain(&all).all(|o| apart(o, s))
                });
                placed[at] = better?;
            }
            Some((moved, placed))
        });
        let (moved, placed) = fits?;
        ours = placed;
        end = moved.to;
        all.push(moved);
    }
    let rest = ours.into_iter().enumerate();
    all.extend(rest.filter(|(i, _)| !twice.contains(i)).map(|(_, h)| h));
    // An addition goes before a change that starts at the same line.
    all.sort_by_key(|h| (h.at, h.to));
    if all.windows(2).any(|w| w[0].to > w[1].at) {
        return None;
    }
    let mut made: Vec<&String> = vec![];
    let mut next = 0;
    for hunk in &all {
        made.extend(&old[next..hunk.at]);
        made.extend(&hunk.with);
        next = hunk.to;
    }
    made.extend(&old[next..]);
    // Only the last line may lack its end.
    let whole = made.len().saturating_sub(1);
    if made[..whole].iter().any(|l| !l.ends_with('\n')) {
        return None;
    }
    Some(made.into_iter().map(String::as_str).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hunks of a plain longest-common-subsequence diff.
    fn diff(old: &[String], new: &[String]) -> Vec<Hunk> {
        let (n, m) = (old.len(), new.len());
        let mut long = vec![vec![0usize; m + 1]; n + 1];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                long[i][j] = if old[i] == new[j] {
                    long[i + 1][j + 1] + 1
                } else {
                    long[i + 1][j].max(long[i][j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        let mut found: Vec<Hunk> = vec![];
        while i < n || j < m {
            if i < n && j < m && old[i] == new[j] {
                (i, j) = (i + 1, j + 1);
                continue;
            }
            let (at, from) = (i, j);
            while (i < n || j < m) && !(i < n && j < m && old[i] == new[j]) {
                if j == m || i < n && long[i + 1][j] >= long[i][j + 1] {
                    i += 1;
                } else {
                    j += 1;
                }
            }
            found.push(Hunk {
                at,
                to: i,
                with: new[from..j].to_vec(),
            });
        }
        found
    }

    fn put(old: &str, ours: &str, theirs: &str) -> Option<String> {
        let [old, ours, theirs] = [old, ours, theirs].map(lines);
        weave(&old, &diff(&old, &ours), &diff(&old, &theirs))
    }

    #[test]
    fn neighbours_go_together_and_the_same_lines_do_not() {
        // The first of two additions at the end of a file goes away.
        assert_eq!(put("a\nb\n", "a\n", "a\nb\nc\n").unwrap(), "a\nc\n");
        // Two names in a list, each below the same kind of line.
        let old = "x\n#t\nmod r;\ny\n";
        for theirs in [
            "x\n#t\nmod p;\n#t\nmod r;\ny\n",
            "x\n#t\nmod r;\n#t\nmod p;\ny\n",
        ] {
            assert_eq!(put(old, "x\ny\n", theirs).unwrap(), "x\n#t\nmod p;\ny\n");
        }
        // A change to lines that go away has nowhere to be.
        assert_eq!(put("a\nb\nc\n", "a\nc\n", "a\nB\nc\n"), None);
        assert_eq!(put("a\nb\nc\n", "a\nX\nc\n", "a\nY\nc\n"), None);
        // Two different additions in one place have no order.
        assert_eq!(put("a\nc\n", "a\nx\nc\n", "a\ny\nc\n"), None);
        // The same change on both sides is made once.
        assert_eq!(put("a\nb\n", "a\nX\n", "a\nX\n").unwrap(), "a\nX\n");
        // A file without a last line end cannot be joined in its middle.
        assert_eq!(
            put("a\nb", "a\nb\nc\n", "z\na\nb"),
            Some("z\na\nb\nc\n".into())
        );
        assert_eq!(put("", "", "a\n").unwrap(), "a\n");
    }

    #[test]
    fn taking_out_the_first_of_two_changes_leaves_the_second() {
        // Each line is unique, so the right answer is known. The first change
        // edits some lines and the second others, however close they are.
        let mut seed = 7u64;
        let mut roll = |most: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % most
        };
        let mut right = 0;
        for _ in 0..3000 {
            let size = roll(9) as usize + 1;
            let pick: Vec<u64> = (0..size).map(|_| roll(7)).collect();
            let text = |first: bool, second: bool| -> String {
                let mut out = String::new();
                for (i, p) in pick.iter().enumerate() {
                    match (p, first, second) {
                        (0, true, _) => out += &format!("first {i}\n"),
                        (1, _, true) => out += &format!("second {i}\n"),
                        (2, true, _) | (3, _, true) => {}
                        (4, true, _) => out += &format!("line {i}\nadded first {i}\n"),
                        (5, _, true) => out += &format!("line {i}\nadded second {i}\n"),
                        _ => out += &format!("line {i}\n"),
                    }
                }
                out
            };
            let (first, both) = (text(true, false), text(true, true));
            let (none, second) = (text(false, false), text(false, true));
            if let Some(made) = put(&first, &none, &both) {
                assert_eq!(made, second, "{pick:?}");
                right += 1;
            }
        }
        // Most can be separated, however close they are.
        assert!(right > 1900, "{right}");
    }
}
