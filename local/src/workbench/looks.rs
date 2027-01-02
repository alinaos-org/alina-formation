//! Checks that look at a page.
//!
//! The command of such a check starts the project's own server. A browser
//! starts beside it in the same sandbox, so both share one loopback address
//! and neither has a network. Formation drives the browser from outside and
//! keeps a picture of each page with a list of what a person would find on
//! it. After a change the two are compared. A difference can count against
//! the change. It can never make up for a check that failed.
//!
//! The project's code runs beside the browser under the same limits. Code
//! that sets out to deceive could draw what it likes, as it could in a test.
use super::space;
use crate::{Result, bench::*, snapshot};
use base64::Engine;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

mod drive;
mod propose;
#[cfg(test)]
mod tests;
pub(super) use drive::drive;
pub(super) use propose::propose;

const PAGE: &str = include_str!("looks/page.js");
const STEADY: &str = include_str!("looks/steady.js");
/// The largest picture, and the most for one check.
const MAX_PICTURE: usize = 6 << 20;
const MAX_PICTURES: usize = 32 << 20;
/// The most pictures one private copy keeps, in bytes.
const MAX_KEPT: u64 = 1 << 30;
/// A colour that differs by no more than this in any channel is the same.
const NEAR: u8 = 12;
/// What one description names before it counts the rest.
const NAMED: usize = 4;

/// The pipes between Formation and the browser, as the sandbox sees them.
pub(super) const ASK: i32 = 8;
pub(super) const SAY: i32 = 9;
/// Written by the sandbox once the project's own command has ended. Only
/// whether it exists is ever asked.
pub(super) const ENDED: &str = ".formation-server-ended";

const START: &str = r#"b=$1; shift
( exec 8<&- 9>&- </dev/null; "$@"; echo "The project's command ended with exit code $?."; : >/tmp/.formation-server-ended ) &
cd /tmp || exit 125
exec "$b" --headless --no-sandbox --remote-debugging-pipe --user-data-dir=/tmp/formation-browser --no-first-run --no-default-browser-check --disable-gpu --disable-background-networking --disable-component-update --disable-sync --disable-extensions --disable-dev-shm-usage --mute-audio --hide-scrollbars --force-color-profile=srgb --font-render-hinting=none --lang=en-US about:blank 3<&8 4>&9 8<&- 9>&- >/tmp/.formation-browser-log 2>&1"#;

/// The whole command: a shell that starts the server and becomes the browser.
pub(super) fn command(shell: &str, browser: &str, server: Vec<String>) -> Vec<String> {
    let mut argv: Vec<String> = [shell, "-c", START, "formation-look", browser]
        .map(String::from)
        .to_vec();
    argv.extend(server);
    argv
}

/// Fonts for a browser that has only the runner's roots.
pub(super) fn fonts(roots: &[String]) -> String {
    let mut text = String::from(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"fonts.dtd\">\n<fontconfig>\n",
    );
    for root in roots {
        let at = format!("{root}/share/fonts");
        if Path::new(&at).is_dir() {
            text.push_str(&format!("<dir>{at}</dir>\n"));
        }
    }
    text.push_str(
        "<dir prefix=\"xdg\">fonts</dir>\n<cachedir>/tmp/.fonts</cachedir>\n</fontconfig>\n",
    );
    text
}

/// One line of text from a page, without anything that could steer a reader.
fn plain(text: &str, most: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words
        .join(" ")
        .chars()
        .filter(|c| !hidden(*c))
        .take(most)
        .collect()
}

fn colour(text: &str) -> bool {
    text.len() == 6 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// What a page said about itself, made safe to keep.
fn tidy(seen: Vec<Seen>) -> Vec<Seen> {
    seen.into_iter()
        .take(150)
        .map(|s| Seen {
            role: plain(&s.role, 20),
            text: plain(&s.text, 80),
            at: s.at.map(|n| n.clamp(-100_000, 100_000)),
            ink: if colour(&s.ink) { s.ink } else { String::new() },
            fill: if colour(&s.fill) {
                s.fill
            } else {
                String::new()
            },
            size: s.size.min(1000),
        })
        .collect()
}

/// Shots from anywhere, made safe to keep.
pub(super) fn safe(shots: Vec<Shot>) -> Vec<Shot> {
    shots
        .into_iter()
        .take(MAX_SHOTS)
        .map(|s| Shot {
            page: plain(&s.page, 64),
            width: s.width,
            height: s.height,
            sha256: if digest(&s.sha256) {
                s.sha256
            } else {
                String::new()
            },
            title: plain(&s.title, 120),
            seen: tidy(s.seen),
            errors: s.errors.iter().take(8).map(|e| plain(e, 200)).collect(),
            fault: plain(&s.fault, 300),
            ..s
        })
        .collect()
}

fn digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Where a page is, as a person would say it.
fn place(page: &str, width: u32, height: u32) -> String {
    format!("{page} at {width} by {height}")
}

/// What a check that looked at pages did, for its output and its reason.
pub(super) fn told(shots: &[Shot]) -> (String, Option<String>) {
    let mut lines = String::new();
    let mut faults = vec![];
    for s in shots {
        let at = place(&s.page, s.width, s.height);
        if s.fault.is_empty() {
            lines.push_str(&format!("Page {at}: a picture was taken.\n"));
        } else {
            lines.push_str(&format!("Page {at}: {}.\n", s.fault));
            faults.push(format!("Page {at}: {}.", s.fault));
        }
        for error in &s.errors {
            lines.push_str(&format!("Page {at} reported an error: {error}\n"));
        }
    }
    let fault = faults.first().map(|first| match faults.len() {
        1 => first.clone(),
        n => format!("{first} {} more did not do what was asked.", n - 1),
    });
    (lines, fault)
}

/// What the browser itself printed, for when it could not be driven. The
/// sandbox wrote this file, so a link is not followed and little is read.
pub(super) fn log(run: &Path) -> String {
    let mut bytes = vec![];
    let _ = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(run.join("tmp/.formation-browser-log"))
        .map(|f| f.take(4096).read_to_end(&mut bytes));
    let text = super::runner::readable(&bytes);
    if text.is_empty() {
        text
    } else {
        format!("The browser printed:\n{text}\n")
    }
}

// ------------------------------------------------------------------ keeping

fn folder(dir: &Path) -> PathBuf {
    dir.join("looks")
}

/// Keep pictures in a private copy's own folder, outside what its checks can
/// reach. A picture that is not what it says is left out. Returns the digests
/// that are there.
pub(super) fn keep(dir: &Path, pictures: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let at = folder(dir);
    if pictures.is_empty()
        || fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&at)
            .is_err()
    {
        return vec![];
    }
    let mut used: u64 = fs::read_dir(&at)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some(e.metadata().ok()?.len()))
        .sum();
    let mut kept = vec![];
    for (sha, bytes) in pictures {
        let to = at.join(format!("{sha}.png"));
        if !digest(sha) || bytes.len() > MAX_PICTURE || snapshot::hash(bytes) != *sha {
            continue;
        }
        if !to.exists() {
            if used + bytes.len() as u64 > MAX_KEPT || decode(bytes).is_none() {
                continue;
            }
            let new = at.join(format!("{sha}.{}.new", std::process::id()));
            let _ = fs::remove_file(&new);
            let wrote = File::options()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&new)
                .and_then(|mut f| f.write_all(bytes))
                .and_then(|()| fs::rename(&new, &to));
            if wrote.is_err() {
                let _ = fs::remove_file(&new);
                continue;
            }
            used += bytes.len() as u64;
        }
        kept.push(sha.clone());
    }
    kept
}

pub(super) fn read(dir: &Path, sha: &str) -> Option<Vec<u8>> {
    if !digest(sha) {
        return None;
    }
    let mut bytes = vec![];
    File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(folder(dir).join(format!("{sha}.png")))
        .ok()?
        .take(MAX_PICTURE as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (snapshot::hash(&bytes) == sha).then_some(bytes)
}

/// Keep the pictures of one private copy in another too.
pub(super) fn bring(from: &str, to: &str, sights: &[Sight]) -> Result<()> {
    let (from, to) = (space::dir(from)?, space::dir(to)?);
    let pictures = sights
        .iter()
        .flat_map(|s| [&s.before, &s.after])
        .filter_map(|sha| Some((sha.clone(), read(&from, sha)?)))
        .collect();
    keep(&to, &pictures);
    Ok(())
}

pub(super) fn picture(space: &str, sha: &str) -> Result<View> {
    let bytes = read(&space::dir(space)?, sha).ok_or("That picture is not kept here.")?;
    Ok(View::Picture {
        space: space.to_owned(),
        sha256: sha.to_owned(),
        png: base64::engine::general_purpose::STANDARD.encode(bytes),
    })
}

// ---------------------------------------------------------------- comparing

struct Picture {
    width: u32,
    height: u32,
    /// Red, green and blue of each dot.
    dots: Vec<u8>,
}

/// Read a PNG that came from the sandbox, within fixed bounds.
fn decode(bytes: &[u8]) -> Option<Picture> {
    let limits = png::Limits { bytes: 128 << 20 };
    let mut decoder = png::Decoder::new_with_limits(std::io::Cursor::new(bytes), limits);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width == 0 || height == 0 || width > 4096 || height > 8192 {
        return None;
    }
    let mut raw = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut raw).ok()?;
    let step = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => return None,
    };
    let mut dots = Vec::with_capacity(width as usize * height as usize * 3);
    for dot in raw.get(..info.buffer_size())?.chunks_exact(step) {
        dots.extend_from_slice(&dot[..3]);
    }
    (dots.len() == width as usize * height as usize * 3).then_some(Picture {
        width,
        height,
        dots,
    })
}

/// How much differs, in hundredths of a percent, and the box around it.
fn differ(a: &Picture, b: &Picture) -> (u32, [u32; 4]) {
    let (width, height) = (a.width.max(b.width), a.height.max(b.height));
    let dot = |p: &Picture, x: u32, y: u32| -> Option<[u8; 3]> {
        if x >= p.width || y >= p.height {
            return None;
        }
        let i = (y as usize * p.width as usize + x as usize) * 3;
        p.dots.get(i..i + 3)?.try_into().ok()
    };
    let mut count = 0u64;
    let (mut left, mut top, mut right, mut bottom) = (width, height, 0, 0);
    for y in 0..height {
        for x in 0..width {
            let same = match (dot(a, x, y), dot(b, x, y)) {
                (Some(a), Some(b)) => a.iter().zip(&b).all(|(a, b)| a.abs_diff(*b) <= NEAR),
                _ => false,
            };
            if !same {
                count += 1;
                left = left.min(x);
                top = top.min(y);
                right = right.max(x + 1);
                bottom = bottom.max(y + 1);
            }
        }
    }
    if count == 0 {
        return (0, [0; 4]);
    }
    let whole = width as u64 * height as u64;
    // Something that changed is never told as nothing.
    let part = (count * 10_000 / whole).max(1) as u32;
    (part, [left, top, right - left, bottom - top])
}

/// Where a box lies in a picture, in words.
fn corner(area: [u32; 4], width: u32, height: u32) -> &'static str {
    let [x, y, w, h] = area;
    if w * 10 > width * 7 && h * 10 > height * 7 {
        return "over most of the page";
    }
    let third = |at: u32, of: u32| (at * 3 / of.max(1)).min(2);
    let across = if w * 10 > width * 7 {
        1
    } else {
        third(x + w / 2, width)
    };
    let down = if h * 10 > height * 7 {
        1
    } else {
        third(y + h / 2, height)
    };
    match (down, across) {
        (0, 0) => "at the top left",
        (0, 1) => "at the top",
        (0, _) => "at the top right",
        (1, 0) => "on the left",
        (1, 1) => "in the middle",
        (1, _) => "on the right",
        (_, 0) => "at the bottom left",
        (_, 1) => "at the bottom",
        _ => "at the bottom right",
    }
}

fn share(part: u32) -> String {
    match part {
        0..=99 => "less than 1 percent".into(),
        n => format!("about {} percent", n / 100),
    }
}

/// A plain name for a colour.
fn named(hex: &str) -> Option<&'static str> {
    let n = u32::from_str_radix(hex, 16).ok().filter(|_| colour(hex))?;
    let [r, g, b] = [(n >> 16) as i32, (n >> 8 & 255) as i32, (n & 255) as i32];
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    if high - low < 24 {
        return Some(match high {
            0..=40 => "black",
            41..=110 => "dark grey",
            111..=200 => "grey",
            201..=244 => "light grey",
            _ => "white",
        });
    }
    let span = (high - low) as f32;
    let hue = if high == r {
        ((g - b) as f32 / span).rem_euclid(6.0)
    } else if high == g {
        (b - r) as f32 / span + 2.0
    } else {
        (r - g) as f32 / span + 4.0
    } * 60.0;
    let (light, dark) = (low > 150, high < 110);
    Some(match hue as u32 {
        0..=14 | 345..=360 if light => "light red",
        0..=14 | 345..=360 if dark => "dark red",
        0..=14 | 345..=360 => "red",
        15..=44 if dark => "brown",
        15..=44 => "orange",
        45..=69 => "yellow",
        70..=164 if light => "light green",
        70..=164 if dark => "dark green",
        70..=164 => "green",
        165..=194 => "teal",
        195..=254 if light => "light blue",
        195..=254 if dark => "dark blue",
        195..=254 => "blue",
        255..=289 => "purple",
        _ => "pink",
    })
}

fn called(s: &Seen) -> String {
    let role = match s.role.as_str() {
        "text" | "" => "words",
        other => other,
    };
    if s.text.is_empty() {
        format!("a {role} without a name")
    } else {
        format!("the {role} “{}”", s.text)
    }
}

fn listed(all: &[String]) -> String {
    let mut shown: Vec<String> = all.iter().take(NAMED).cloned().collect();
    if all.len() > NAMED {
        shown.push(format!("{} more", all.len() - NAMED));
    }
    match shown.len() {
        0 => String::new(),
        1 => shown.remove(0),
        n => format!("{} and {}", shown[..n - 1].join(", "), shown[n - 1]),
    }
}

/// How one thing that is on both pages differs.
fn altered(a: &Seen, b: &Seen) -> Option<String> {
    let mut did = vec![];
    for (what, from, to) in [("words", &a.ink, &b.ink), ("background", &a.fill, &b.fill)] {
        if from != to
            && let (Some(from), Some(to)) = (named(from), named(to))
        {
            did.push(if from == to {
                format!("has a slightly different colour of {what}")
            } else {
                format!("changed the colour of its {what} from {from} to {to}")
            });
        }
    }
    if a.size != b.size && a.size > 0 && b.size > 0 {
        let how = if b.size > a.size { "larger" } else { "smaller" };
        did.push(format!("has {how} letters"));
    }
    let moved = |i: usize, back: &str, on: &str| {
        let by = b.at[i] - a.at[i];
        (by.abs() > 2).then(|| {
            format!(
                "{} by {}",
                if by < 0 { back } else { on },
                by.unsigned_abs()
            )
        })
    };
    let went: Vec<String> = [moved(0, "left", "right"), moved(1, "up", "down")]
        .into_iter()
        .flatten()
        .collect();
    if !went.is_empty() {
        did.push(format!("moved {}", went.join(" and ")));
    }
    let (wide, high) = (b.at[2] - a.at[2], b.at[3] - a.at[3]);
    if wide.abs() > 2 || high.abs() > 2 {
        let grew =
            i64::from(b.at[2]) * i64::from(b.at[3]) > i64::from(a.at[2]) * i64::from(a.at[3]);
        did.push(if grew { "is larger" } else { "is smaller" }.into());
    }
    (!did.is_empty()).then(|| {
        let last = did.pop().unwrap_or_default();
        let most = did.join(", ");
        let and = if most.is_empty() { "" } else { " and " };
        format!("{} {most}{and}{last}", called(b))
    })
}

fn capital(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// What is different between two pages, from what each showed.
fn changes(a: &Shot, b: &Shot) -> Vec<String> {
    let mut out = vec![];
    let mut left: Vec<Option<&Seen>> = a.seen.iter().map(Some).collect();
    let mut pairs = vec![];
    let mut fresh = vec![];
    for now in &b.seen {
        let was = left
            .iter_mut()
            .find(|s| s.is_some_and(|s| s.role == now.role && s.text == now.text));
        match was.and_then(Option::take) {
            Some(was) => pairs.push((was, now)),
            None => fresh.push(called(now)),
        }
    }
    let lost: Vec<String> = left.into_iter().flatten().map(called).collect();
    if a.title != b.title && !b.title.is_empty() {
        out.push(format!("The title is now “{}”.", b.title));
    }
    if !fresh.is_empty() {
        out.push(format!("It now shows {}.", listed(&fresh)));
    }
    if !lost.is_empty() {
        out.push(format!("It no longer shows {}.", listed(&lost)));
    }
    let altered: Vec<String> = pairs.iter().filter_map(|(a, b)| altered(a, b)).collect();
    for one in altered.iter().take(NAMED) {
        out.push(format!("{}.", capital(one)));
    }
    if altered.len() > NAMED {
        out.push(format!(
            "{} other things moved or look different.",
            altered.len() - NAMED
        ));
    }
    if b.wide && !a.wide {
        out.push("The page is now wider than the screen, so it scrolls sideways.".into());
    }
    for error in b.errors.iter().filter(|e| !a.errors.contains(e)).take(2) {
        out.push(format!("The page reports a new error: {error}."));
    }
    out
}

/// What is on a page, when there is nothing to compare it with.
fn contents(shot: &Shot) -> String {
    let named: Vec<String> = shot
        .seen
        .iter()
        .filter(|s| s.role != "text" && !s.text.is_empty())
        .map(called)
        .collect();
    if named.is_empty() {
        let text: Vec<String> = shot.seen.iter().map(called).collect();
        return if text.is_empty() {
            "The page is empty.".into()
        } else {
            format!("It shows {}.", listed(&text))
        };
    }
    format!("It shows {}.", listed(&named))
}

/// Compare what one check saw before and after a change. `look` is what it
/// was asked to see, and `differ` names the pages that have to change.
pub(super) fn compare(
    dir: &Path,
    look: &Look,
    must: &[String],
    before: &Record,
    after: &Record,
) -> Vec<Sight> {
    after
        .looks
        .iter()
        .map(|now| {
            let was = before
                .looks
                .iter()
                .find(|s| (&s.page, s.width, s.height) == (&now.page, now.width, now.height));
            let page = look.pages.iter().find(|p| p.name == now.page);
            let mut sight = judge(dir, &after.name, was, now);
            let (still, must) = (page.is_some_and(|p| p.still), must.contains(&now.page));
            sight.fault = match sight.state {
                // It failed on its own account already.
                _ if !now.fault.is_empty() => String::new(),
                Seeing::Changed if still => {
                    "This page must stay the same, and it looks different.".into()
                }
                Seeing::Alone if still => {
                    "This page must stay the same, and there are not two pictures to compare."
                        .into()
                }
                Seeing::Unsteady if still => {
                    "This page must stay the same, and it never stands still long enough to compare."
                        .into()
                }
                Seeing::Same if must => "This page must look different, and it does not.".into(),
                Seeing::Unsteady if must => {
                    "This page must look different, and it never stands still long enough to compare."
                        .into()
                }
                _ => String::new(),
            };
            sight
        })
        .collect()
}

fn judge(dir: &Path, check: &str, was: Option<&Shot>, now: &Shot) -> Sight {
    let at = capital(&place(&now.page, now.width, now.height));
    let mut sight = Sight {
        check: check.to_owned(),
        page: now.page.clone(),
        width: now.width,
        height: now.height,
        state: Seeing::Alone,
        part: 0,
        area: [0; 4],
        before: was.map(|w| w.sha256.clone()).unwrap_or_default(),
        after: now.sha256.clone(),
        say: String::new(),
        fault: String::new(),
    };
    let went_wrong = if now.fault.is_empty() {
        String::new()
    } else {
        format!(" It did not do what was asked: {}.", now.fault)
    };
    let shot = |s: &Shot| read(dir, &s.sha256).and_then(|b| decode(&b));
    let Some(was) = was.filter(|w| !w.sha256.is_empty() && !now.sha256.is_empty()) else {
        sight.say = if now.sha256.is_empty() {
            format!("{at} has no picture after the change.{went_wrong}")
        } else {
            format!(
                "{at} has no picture from before the change.{went_wrong} {}",
                contents(now)
            )
        };
        return sight;
    };
    let words = changes(was, now);
    if was.sha256 == now.sha256 {
        // The same dots can still hide another title or error.
        sight.state = Seeing::Same;
        sight.say = format!("{at} looks the same.{went_wrong}");
        for extra in words {
            sight.say.push(' ');
            sight.say.push_str(&extra);
        }
        return sight;
    }
    let (Some(a), Some(b)) = (shot(was), shot(now)) else {
        sight.say = format!("{at} has a picture that could not be read.{went_wrong}");
        return sight;
    };
    (sight.part, sight.area) = differ(&a, &b);
    let size = (a.width.max(b.width), a.height.max(b.height));
    if sight.part == 0 {
        sight.state = Seeing::Same;
        sight.say = format!("{at} looks the same.{went_wrong}");
    } else if was.moving {
        sight.state = Seeing::Unsteady;
        sight.say = format!(
            "{at} kept moving before the change already, so the two pictures prove little.{went_wrong}"
        );
    } else {
        sight.state = Seeing::Changed;
        sight.say = format!(
            "{at} changed {}, in {} of the picture.{went_wrong}",
            corner(sight.area, size.0, size.1),
            share(sight.part)
        );
        if now.moving {
            sight.say.push_str(" It now keeps moving.");
        }
    }
    if words.is_empty() && sight.state == Seeing::Changed {
        sight.say.push_str(
            " The same words and controls are there, so a picture, a colour or a border changed.",
        );
    }
    for extra in words {
        sight.say.push(' ');
        sight.say.push_str(&extra);
    }
    sight
}

/// One line for the journal. It never repeats words from a page.
pub(super) fn said(sights: &[Sight]) -> String {
    let n = |state: Seeing| sights.iter().filter(|s| s.state == state).count();
    let faults = sights.iter().filter(|s| !s.fault.is_empty()).count();
    let mut text = format!(
        "Compared {}. {} changed.",
        super::cycle::count(sights.len(), "picture", "pictures"),
        match n(Seeing::Changed) {
            0 => "None".to_owned(),
            n => n.to_string(),
        }
    );
    if faults > 0 {
        text.push_str(&format!(
            " {} against the change.",
            super::cycle::count(faults, "counts", "count")
        ));
    }
    text
}
