//! The parts every page is built from: text, blocks, controls and icons.
use crate::theme::{self, Tone, corner, rgb, text};
use gpui::{
    AnyElement, AssetSource, Div, FontWeight, SharedString, Stateful, Svg, div, prelude::*, px, svg,
};
use std::borrow::Cow;

/// Mark text that has the keys for reading. The ring is drawn inside, so it is
/// never cut off and nothing moves.
pub(crate) fn reading(text: gpui::StyleRefinement) -> gpui::StyleRefinement {
    text.bg(rgb(Tone::AccentSoft)).shadow(vec![gpui::BoxShadow {
        color: rgb(Tone::Focus).into(),
        offset: gpui::point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(2.),
        inset: true,
    }])
}

pub(crate) fn row() -> Div {
    div().flex().flex_row().items_center().gap_2()
}
pub(crate) fn col() -> Div {
    div().flex().flex_col()
}
/// Facts on one line are kept apart by one dot. Some pages write wide gaps.
fn tidy(words: String) -> String {
    if !words.contains("  ·  ") && !words.contains("   /   ") {
        return words;
    }
    let mut out = String::with_capacity(words.len());
    for (i, part) in words.replace("   /   ", "  ·  ").split("  ·  ").enumerate() {
        if i > 0 {
            out.push_str(" · ");
        }
        out.push_str(part.trim());
    }
    out
}
pub(crate) fn label(words: impl Into<String>, size: f32, color: Tone) -> Div {
    let height = if size >= 17. { 1.35 } else { 1.5 };
    div()
        .text_size(text(size))
        .line_height(text(size) * height)
        .text_color(rgb(color))
        .child(tidy(words.into()))
}
pub(crate) fn heading(words: impl Into<String>, size: f32) -> Div {
    label(words, size, Tone::Ink).font_weight(if size >= 17. {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::MEDIUM
    })
}
/// Names a group of rows or blocks.
pub(crate) fn caption(words: impl Into<String>) -> Div {
    label(words, 12., Tone::Muted).font_weight(FontWeight::MEDIUM)
}
pub(crate) fn card() -> Div {
    col()
        .bg(rgb(Tone::Panel))
        .border_1()
        .border_color(rgb(Tone::Edge))
        .rounded(corner(1.6))
}
/// A short fact beside a name. A state has its own tint.
pub(crate) fn tag(words: impl Into<String>, color: Tone) -> Div {
    let soft = match color {
        Tone::Accent => Tone::AccentSoft,
        Tone::Good => Tone::GoodSoft,
        Tone::Warn => Tone::WarnSoft,
        Tone::Bad => Tone::BadSoft,
        Tone::Info => Tone::InfoSoft,
        _ => Tone::Raised,
    };
    label(words, 12., color)
        .px_2()
        .py(px(1.))
        .bg(rgb(soft))
        .rounded(corner(0.8))
}
/// Where something stands, small enough to scan down a list.
pub(crate) fn dot(color: Tone) -> Div {
    div()
        .size(px(7.))
        .flex_shrink_0()
        .rounded_full()
        .bg(rgb(color))
}
pub(crate) fn spacer() -> Div {
    div().flex_1()
}
pub(crate) fn separator() -> Div {
    div().h(px(1.)).w_full().bg(rgb(Tone::Edge))
}
/// The keys that press a control.
pub(crate) fn keycap(keys: &str) -> Div {
    label(keys, 11., Tone::Muted)
        .px(px(5.))
        .border_1()
        .border_color(rgb(Tone::Edge))
        .rounded(corner(0.7))
        .flex_shrink_0()
}

macro_rules! icons {
    ($($kind:ident $name:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Icon { $($kind),* }
        impl Icon {
            fn path(self) -> &'static str {
                match self { $(Self::$kind => concat!("icons/", $name, ".svg")),* }
            }
        }
        /// The icons travel inside the program.
        pub(crate) struct Assets;
        impl AssetSource for Assets {
            fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
                Ok(match path {
                    $(concat!("icons/", $name, ".svg") => Some(Cow::Borrowed(
                        &include_bytes!(concat!("../icons/", $name, ".svg"))[..],
                    )),)*
                    _ => None,
                })
            }
            fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
                Ok(vec![$(concat!("icons/", $name, ".svg").into()),*])
            }
        }
    };
}
icons! {
    Home "home", Runs "runs", Live "live", Chat "chat", Team "team", Decision "decision",
    Voice "voice", Assistant "assistant", Look "look", Search "search",
    Plus "plus", Check "check", Left "left", Right "right",
    Down "down", Up "up", Arrow "arrow", Panel "panel", Folder "folder",
    Refresh "refresh", Sample "sample", List "list", Mark "mark",
}

pub(crate) fn icon(kind: Icon, color: Tone) -> Svg {
    svg()
        .path(kind.path())
        .size(px(15.) * theme::scale())
        .flex_shrink_0()
        .text_color(rgb(color))
}

/// The height of the bar above a page, at the standard text size.
pub(crate) const BAR: f32 = 46.;

struct Tip(SharedString);
impl gpui::Render for Tip {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div().font_family(theme::sans()).child(
            label(self.0.to_string(), 12., Tone::Ink)
                .px_2()
                .py_1()
                .bg(rgb(Tone::Raised))
                .border_1()
                .border_color(rgb(Tone::EdgeStrong))
                .rounded(corner(1.)),
        )
    }
}
/// The name of a control that shows only an icon.
pub(crate) fn tip(
    name: &'static str,
) -> impl Fn(&mut gpui::Window, &mut gpui::App) -> gpui::AnyView + 'static {
    move |_, cx| cx.new(|_| Tip(name.into())).into()
}

/// How a control looks at rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// Words alone, for rows and bars that hold many.
    Quiet,
    /// The usual control.
    Plain,
    /// A choice that is on.
    Chosen,
    /// The one thing a page wants pressed.
    Primary,
    /// It stops or removes something.
    Danger,
}

impl Look {
    /// How a control that has no weight of its own looks: chosen, or marked
    /// as one that ends or removes something.
    pub(crate) fn usual(line: &str, chosen: bool) -> Self {
        let first = line.split(' ').next().unwrap_or_default();
        match first {
            _ if chosen => Self::Chosen,
            "Stop" | "Delete" | "Remove" | "Discard" => Self::Danger,
            _ => Self::Plain,
        }
    }
    fn ink(self) -> Tone {
        match self {
            Self::Quiet => Tone::Body,
            Self::Plain | Self::Chosen => Tone::Ink,
            Self::Primary => Tone::OnPrimary,
            Self::Danger => Tone::Bad,
        }
    }
}

/// Give a control its shape and states. Names, roles and actions stay with
/// the caller.
pub(crate) fn dress(surface: Stateful<Div>, look: Look) -> Stateful<Div> {
    let (fill, edge, over) = match look {
        Look::Quiet => (None, None, Tone::Hover),
        Look::Plain | Look::Danger => (Some(Tone::Raised), Some(Tone::Edge), Tone::Hover),
        Look::Chosen => (Some(Tone::Selected), Some(Tone::EdgeStrong), Tone::Selected),
        Look::Primary => (Some(Tone::Primary), Some(Tone::Primary), Tone::PrimaryHover),
    };
    surface
        .px(gpui::rems(0.625))
        .py(gpui::rems(0.25))
        .gap(gpui::rems(0.375))
        .border_1()
        .border_color(edge.map_or(gpui::transparent_black(), |e| rgb(e).into()))
        .rounded(corner(1.))
        .text_size(text(13.))
        .line_height(text(13.) * 1.6)
        .text_color(rgb(look.ink()))
        .when(look != Look::Quiet, |b| b.font_weight(FontWeight::MEDIUM))
        .when_some(fill, |b, fill| b.bg(rgb(fill)))
        .cursor_pointer()
        .hover(move |b| b.bg(rgb(over)))
        .focus_visible(|b| b.border_color(rgb(Tone::Focus)))
}

/// What a control's words are made of. Pages write them as one line, such as
/// "+   New chat   Ctrl N", which is also what a screen reader is told.
#[derive(Debug, PartialEq, Eq)]
struct Words<'a> {
    before: Option<Icon>,
    name: &'a str,
    after: Option<Icon>,
    keys: Option<&'a str>,
}

fn sign(c: char) -> Option<Icon> {
    Some(match c {
        '+' => Icon::Plus,
        '‹' => Icon::Left,
        '›' => Icon::Right,
        '→' => Icon::Arrow,
        '↑' => Icon::Up,
        '↻' => Icon::Refresh,
        '✓' => Icon::Check,
        '▾' => Icon::Down,
        '▸' => Icon::Right,
        '☰' => Icon::Panel,
        _ => return None,
    })
}

fn words(line: &str) -> Words<'_> {
    let mut name = line.trim();
    let mut keys = None;
    if let Some((start, end)) = name.rsplit_once("   ")
        && ["Ctrl", "Alt", "Shift", "Esc"]
            .iter()
            .any(|k| end.starts_with(k))
            | (end.starts_with('F') && end[1..].parse::<u8>().is_ok())
    {
        (name, keys) = (start.trim(), Some(end));
    } else if let Some(start) = name.strip_suffix("  ↵") {
        (name, keys) = (start.trim(), Some("↵"));
    }
    let mut end = |at_start: bool| {
        let mark = if at_start {
            name.chars().next()
        } else {
            name.chars().next_back()
        }?;
        let found = sign(mark)?;
        let rest = if at_start {
            &name[mark.len_utf8()..]
        } else {
            &name[..name.len() - mark.len_utf8()]
        };
        let apart = if at_start {
            rest.starts_with(' ')
        } else {
            rest.ends_with(' ')
        };
        if !apart && !rest.is_empty() {
            return None;
        }
        name = rest.trim();
        Some(found)
    };
    let (before, after) = (end(true), end(false));
    Words {
        before,
        name,
        after,
        keys,
    }
}

/// The parts of a control's words, drawn in its color.
pub(crate) fn spell(line: &str, color: Tone) -> Vec<AnyElement> {
    let w = words(line);
    let mut parts = vec![];
    if let Some(kind) = w.before {
        parts.push(icon(kind, color).into_any_element());
    }
    if !w.name.is_empty() {
        parts.push(w.name.to_owned().into_any_element());
    }
    if let Some(kind) = w.after {
        parts.push(icon(kind, color).into_any_element());
    }
    if let Some(keys) = w.keys.filter(|_| theme::keys()) {
        let mut cap = keycap(keys);
        if color == Tone::OnPrimary {
            // On the filled control the outline would be louder than the name.
            cap = cap
                .text_color(rgb(color))
                .opacity(0.75)
                .border_color(gpui::transparent_black());
        }
        parts.push(cap.into_any_element());
    }
    parts
}

/// A control with its words, shape and spoken name.
pub(crate) fn control(
    surface: Stateful<Div>,
    line: impl Into<String>,
    look: Look,
) -> Stateful<Div> {
    let line = line.into();
    dress(surface, look)
        .focusable()
        .tab_stop(true)
        .role(gpui::Role::Button)
        // A row without a line draws its own words.
        .when(!line.is_empty(), |b| {
            b.aria_label(line.clone())
                .children(spell(&line, look.ink()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_taken_apart() {
        let all = |line| {
            let w = words(line);
            (
                w.before,
                w.name.to_owned(),
                w.after,
                w.keys.map(str::to_owned),
            )
        };
        let plain = |s: &str| s.to_owned();
        assert_eq!(
            all("Queue   Ctrl J"),
            (None, plain("Queue"), None, Some(plain("Ctrl J")))
        );
        assert_eq!(
            all("+   New thread"),
            (Some(Icon::Plus), plain("New thread"), None, None)
        );
        assert_eq!(
            all("+ New task"),
            (Some(Icon::Plus), plain("New task"), None, None)
        );
        assert_eq!(
            all("Open  →"),
            (None, plain("Open"), Some(Icon::Arrow), None)
        );
        assert_eq!(
            all("Send  ↵"),
            (None, plain("Send"), None, Some(plain("↵")))
        );
        assert_eq!(all("‹"), (Some(Icon::Left), String::new(), None, None));
        assert_eq!(all("Project goals   F7").3, Some(plain("F7")));
        // Words that only look like signs or keys stay words.
        assert_eq!(all("C++").1, "C++");
        assert_eq!(all("Plan   ·   Fast").1, "Plan   ·   Fast");
        assert_eq!(all("a   Files").1, "a   Files");
    }

    #[test]
    fn every_icon_is_present() {
        for path in Assets.list("").unwrap() {
            let data = Assets.load(&path).unwrap().unwrap();
            assert!(data.starts_with(b"<svg"), "{path}");
        }
        assert!(Assets.load("icons/none.svg").unwrap().is_none());
    }
}
