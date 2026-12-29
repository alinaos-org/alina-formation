//! A reply may name a file more than once. Its evidence is read, counted and
//! kept once.
use super::cycle;
use crate::bench::*;

fn excerpt(path: String, bytes: usize) -> Excerpt {
    Excerpt {
        path,
        text: "x".repeat(bytes),
        sha256: String::new(),
    }
}

#[test]
fn a_repeated_path_is_read_and_kept_once_in_the_order_first_named() {
    let paths = ["b.rs", "a.rs", "b.rs", "a.rs"].map(String::from);
    let mut read = vec![];
    let got = cycle::gather(paths.into(), |path| {
        read.push(path.clone());
        Ok(excerpt(path, 1))
    });
    let kept: Vec<String> = got.unwrap().0.into_iter().map(|e| e.path).collect();
    assert_eq!(kept, ["b.rs", "a.rs"]);
    assert_eq!(read, ["b.rs", "a.rs"]);
}

#[test]
fn a_repeated_file_counts_once_toward_the_size_limit() {
    let paths = vec!["big.rs".to_owned(); 3];
    let got = cycle::gather(paths, |path| Ok(excerpt(path, MAX_EVIDENCE_BYTES)));
    assert_eq!(got.unwrap().0.len(), 1);
}

#[test]
fn a_file_past_the_size_limit_is_left_out_and_the_rest_are_kept() {
    let paths = ["a.rs", "b.rs", "b.rs", "small.rs"].map(String::from);
    let (kept, large) = cycle::gather(paths.into(), |path| {
        let bytes = if path == "small.rs" {
            1
        } else {
            MAX_EVIDENCE_BYTES / 2 + 1
        };
        Ok(excerpt(path, bytes))
    })
    .unwrap();
    let kept: Vec<String> = kept.into_iter().map(|e| e.path).collect();
    assert_eq!(kept, ["a.rs", "small.rs"]);
    assert_eq!(large, 1);
}

#[test]
fn evidence_of_which_nothing_fits_is_refused() {
    let whole = MAX_EVIDENCE_BYTES + 1;
    let got = cycle::gather(vec!["a.rs".into()], |path| Ok(excerpt(path, whole)));
    let why = got.err().map(|e| e.to_string());
    assert!(why.is_some_and(|w| w.contains("512 KiB")));
}

#[test]
fn a_file_that_cannot_be_read_refuses_the_evidence() {
    let got = cycle::gather(vec!["gone.rs".into()], |_| Err("No such file.".into()));
    assert!(got.is_err());
}
