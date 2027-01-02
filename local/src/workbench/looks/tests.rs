use super::*;

/// A plain picture with boxes of other colours on it.
fn png(width: u32, height: u32, boxes: &[([u32; 4], [u8; 3])]) -> Vec<u8> {
    let mut dots = vec![255u8; (width * height * 3) as usize];
    for ([x, y, w, h], colour) in boxes {
        for row in *y..y + h {
            for col in *x..x + w {
                let i = ((row * width + col) * 3) as usize;
                dots[i..i + 3].copy_from_slice(colour);
            }
        }
    }
    let mut out = vec![];
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&dots)
        .unwrap();
    out
}

fn seen(role: &str, text: &str, at: [i32; 4]) -> Seen {
    Seen {
        role: role.into(),
        text: text.into(),
        at,
        ink: "000000".into(),
        fill: "ffffff".into(),
        size: 16,
    }
}

struct Bench(PathBuf);

impl Bench {
    fn new(name: &str) -> Self {
        let at =
            std::env::temp_dir().join(format!("formation-looks-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(&at).unwrap();
        Self(at)
    }
    fn shot(&self, png: &[u8], things: Vec<Seen>) -> Shot {
        let sha = snapshot::hash(png);
        assert_eq!(
            keep(&self.0, &BTreeMap::from([(sha.clone(), png.to_vec())])),
            [sha.as_str()]
        );
        Shot {
            page: "settings".into(),
            width: 200,
            height: 100,
            sha256: sha,
            seen: things,
            ..Default::default()
        }
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn record(shots: Vec<Shot>) -> Record {
    Record {
        id: 1,
        space: String::new(),
        checkpoint: String::new(),
        name: "pages".into(),
        command: String::new(),
        outcome: Outcome::Passed,
        detail: Detail::default(),
        output: String::new(),
        looks: shots,
        started: 0,
        finished: None,
        place: String::new(),
    }
}

fn look(still: bool) -> Look {
    Look {
        browser: "chromium".into(),
        port: 4173,
        pages: vec![Page {
            name: "settings".into(),
            path: "/settings".into(),
            steps: vec![],
            still,
        }],
        sizes: vec![Size {
            width: 390,
            height: 844,
        }],
    }
}

#[test]
fn a_change_is_told_by_place_amount_and_what_is_there() {
    let bench = Bench::new("told");
    let save = || seen("button", "Save", [10, 50, 40, 20]);
    let before = bench.shot(
        &png(200, 100, &[([10, 50, 40, 20], [200, 200, 200])]),
        vec![save(), seen("link", "Help", [100, 50, 30, 10])],
    );
    let mut moved = save();
    moved.at[1] = 74;
    moved.fill = "1a53ff".into();
    let after = bench.shot(
        &png(
            200,
            100,
            &[
                ([10, 74, 40, 20], [26, 83, 255]),
                ([160, 4, 30, 10], [0, 0, 0]),
            ],
        ),
        vec![moved, seen("button", "Dark mode", [160, 4, 30, 10])],
    );
    let (a, b) = (record(vec![before]), record(vec![after]));
    let got = compare(&bench.0, &look(false), &[], &a, &b).remove(0);
    assert_eq!(got.state, Seeing::Changed);
    assert_eq!(got.area, [10, 4, 180, 90]);
    assert!(got.part > 500 && got.fault.is_empty());
    for words in [
        "Settings at 200 by 100 changed over most of the page",
        "It now shows the button “Dark mode”.",
        "It no longer shows the link “Help”.",
        "The button “Save” changed the colour of its background from white to blue and moved down by 24.",
    ] {
        assert!(got.say.contains(words), "{words} is not in {}", got.say);
    }
    // The same change counts against a page that must stay as it is.
    let got = compare(&bench.0, &look(true), &[], &a, &b).remove(0);
    assert!(got.fault.contains("must stay the same"), "{}", got.fault);
}

#[test]
fn a_page_that_must_change_and_does_not_counts_against_the_change() {
    let bench = Bench::new("same");
    let shot = bench.shot(&png(200, 100, &[]), vec![]);
    let all = record(vec![shot]);
    let must = ["settings".to_owned()];
    let got = compare(&bench.0, &look(false), &must, &all, &all).remove(0);
    assert_eq!((got.state, got.part), (Seeing::Same, 0));
    assert!(got.say.contains("looks the same") && got.fault.contains("must look different"));
    // Without that it is fine, also where it has to stay the same.
    assert!(
        compare(&bench.0, &look(true), &[], &all, &all)[0]
            .fault
            .is_empty()
    );
}

#[test]
fn colours_a_screen_rounds_are_the_same_and_one_dot_is_not() {
    let bench = Bench::new("near");
    let plain = record(vec![bench.shot(&png(200, 100, &[]), vec![])]);
    let near = png(200, 100, &[([0, 0, 200, 100], [250, 251, 252])]);
    let near = record(vec![bench.shot(&near, vec![])]);
    let got = compare(&bench.0, &look(true), &[], &plain, &near).remove(0);
    assert!(got.state == Seeing::Same && got.fault.is_empty());
    let dot = png(200, 100, &[([199, 0, 1, 1], [255, 0, 0])]);
    let dot = record(vec![bench.shot(&dot, vec![])]);
    let got = compare(&bench.0, &look(true), &[], &plain, &dot).remove(0);
    assert_eq!((got.part, got.area), (1, [199, 0, 1, 1]));
    assert!(got.say.contains("at the top right, in less than 1 percent"));
    assert!(!got.fault.is_empty());
}

#[test]
fn missing_moving_and_damaged_pictures_prove_nothing() {
    let bench = Bench::new("missing");
    let now = bench.shot(
        &png(200, 100, &[]),
        vec![seen("heading", "Settings", [0; 4])],
    );
    let none = Shot {
        sha256: String::new(),
        fault: "the page answered 404".into(),
        ..now.clone()
    };
    let got = |a: &Shot, b: &Shot| {
        let (a, b) = (record(vec![a.clone()]), record(vec![b.clone()]));
        compare(&bench.0, &look(true), &[], &a, &b).remove(0)
    };
    let fresh = got(&none, &now);
    assert!(fresh.state == Seeing::Alone && !fresh.fault.is_empty());
    assert!(fresh.say.contains("It shows the heading “Settings”."));
    // It failed on its own account, and is not counted twice.
    let lost = got(&now, &none);
    assert!(lost.fault.is_empty() && lost.say.contains("answered 404"));
    let mut restless = bench.shot(&png(200, 100, &[([0, 0, 9, 9], [0; 3])]), vec![]);
    restless.moving = true;
    let got_ = got(&restless, &now);
    assert!(got_.state == Seeing::Unsteady && !got_.fault.is_empty());
    let other = bench.shot(&png(200, 100, &[([0, 0, 9, 9], [9; 3])]), vec![]);
    fs::write(
        bench.0.join("looks").join(format!("{}.png", other.sha256)),
        "x",
    )
    .unwrap();
    let damaged = got(&other, &now);
    assert!(damaged.state == Seeing::Alone && !damaged.fault.is_empty());
}

#[test]
fn only_whole_pictures_under_their_own_digest_are_kept() {
    let bench = Bench::new("keep");
    let good = png(20, 20, &[]);
    let sha = snapshot::hash(&good);
    let wrong = BTreeMap::from([
        ("0".repeat(64), good.clone()),
        ("../../escape".to_owned(), good.clone()),
        (snapshot::hash(b"no picture"), b"no picture".to_vec()),
    ]);
    assert!(keep(&bench.0, &wrong).is_empty());
    assert_eq!(fs::read_dir(bench.0.join("looks")).unwrap().count(), 0);
    keep(&bench.0, &BTreeMap::from([(sha.clone(), good.clone())]));
    assert_eq!(read(&bench.0, &sha).unwrap(), good);
    assert!(read(&bench.0, "../looks").is_none());
    // A picture that claims to be huge is refused before it is unpacked.
    assert!(decode(&png(5000, 1, &[])).is_none());
}

#[test]
fn what_a_page_says_cannot_steer_a_reader() {
    let shot = Shot {
        page: "home".into(),
        title: "A\u{202e}b\u{1b}[31m\nc".into(),
        sha256: "../../x".into(),
        seen: (0..400)
            .map(|i| {
                seen(
                    "button",
                    &format!("{i}\u{7}{}", "x".repeat(300)),
                    [i32::MAX; 4],
                )
            })
            .collect(),
        errors: vec!["e\n\u{9b}f".into(); 50],
        ..Default::default()
    };
    let got = safe(vec![shot; 99]);
    assert_eq!(got.len(), MAX_SHOTS);
    assert!(got[0].sha256.is_empty() && got[0].errors.len() == 8);
    assert_eq!((got[0].seen.len(), got[0].seen[0].at[0]), (150, 100_000));
    let text = serde_json::to_string(&got[0]).unwrap();
    assert!(!text.chars().any(hidden) && !text.contains("\\u"), "{text}");
}

#[test]
fn colours_have_plain_names() {
    for (hex, name) in [
        ("ffffff", "white"),
        ("111111", "black"),
        ("808080", "grey"),
        ("1a53ff", "blue"),
        ("c62828", "red"),
        ("2e7d32", "green"),
        ("ffb300", "orange"),
    ] {
        assert_eq!(named(hex), Some(name), "{hex}");
    }
    assert_eq!(named("nothex"), None);
}

#[test]
fn criteria_add_pages_and_hold_others_still() {
    let views = |still: &[&str], differ: &[&str]| Views {
        check: "pages".into(),
        pages: vec![Page {
            name: "dark".into(),
            path: "/settings".into(),
            steps: vec![Do::Click {
                on: "Dark mode".into(),
            }],
            still: false,
        }],
        still: still.iter().map(|s| (*s).into()).collect(),
        differ: differ.iter().map(|s| (*s).into()).collect(),
    };
    let got = looking(&look(false), &views(&["settings"], &["dark"])).unwrap();
    assert!(got.pages[0].still && got.pages.len() == 2 && !got.pages[1].still);
    assert!(looking(&look(false), &views(&["absent"], &[])).is_err());
    assert!(looking(&look(true), &views(&[], &["settings"])).is_err());
    let bad = |path: &str| {
        let mut look = look(false);
        look.pages[0].path = path.into();
        validate_look(&look).is_err()
    };
    for path in [
        "settings",
        "//example.com/",
        "/a b",
        "/\\example.com",
        "/\u{202e}",
    ] {
        assert!(bad(path), "{path}");
    }
    assert!(!bad("/a?b=c#d"));
}
