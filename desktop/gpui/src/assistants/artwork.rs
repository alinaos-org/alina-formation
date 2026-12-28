//! No remote image sources, image paths from documents or account avatars.
//! Decorative images share the parent control's text and accessible name.
use super::*;
use gpui::{Image, ImageFormat, img};
use std::sync::{Arc, OnceLock};

type Artwork = Option<Arc<Image>>;
static ICONS: OnceLock<[Artwork; 5]> = OnceLock::new();

fn load_icons() -> [Artwork; 5] {
    let package = std::env::current_exe().ok().and_then(|exe| {
        Some(
            exe.parent()?
                .parent()?
                .join("share/formation/assistant-icons"),
        )
    });
    [Muse, Duet, Dots, Bot, Gemini].map(|dest| {
        let (source, format) = match dest {
            Muse => (package.as_ref()?.join("muse.webp"), ImageFormat::Webp),
            Duet => (package.as_ref()?.join("duet.svg"), ImageFormat::Svg),
            Dots => (package.as_ref()?.join("iggy.webp"), ImageFormat::Webp),
            Bot => (
                "/run/current-system/sw/share/icons/hicolor/128x128/apps/grok-bot.png".into(),
                ImageFormat::Png,
            ),
            Gemini => (package.as_ref()?.join("gemini.png"), ImageFormat::Png),
            _ => return None,
        };
        let meta = std::fs::metadata(&source).ok()?;
        if !meta.is_file() || meta.len() > 128 * 1024 {
            return None;
        }
        let image = std::fs::read(source).ok()?;
        Some(Arc::new(Image::from_bytes(format, image)))
    })
}

pub(super) fn icon(dest: Destination, side: f32) -> Div {
    let frame = row()
        .size(px(side))
        .flex_shrink_0()
        .justify_center()
        .gap_0()
        .rounded(px(side * 0.28))
        .overflow_hidden();
    if let Some(Some(data)) = ICONS.get_or_init(load_icons).get(dest as usize) {
        // The Duet tile includes a full tile's worth of lavender margins.
        let size = if dest == Duet { side * 2.05 } else { side };
        return frame.child(img(Arc::clone(data)).size(px(size)).flex_shrink_0());
    }
    let (glyph, bg, fg) = match dest {
        Muse => ("M", 0xe1d8c5, 0x4d4134),
        Duet => ("D", 0xe0dbf2, 0x633f58),
        Dots => ("●", 0x462039, 0xff9de8),
        Bot => ("••", 0xf4f5f5, 0x14151a),
        Gemini => ("✦", 0x242549, 0xb3c1ff),
        Other => ("+", 0x303742, 0xc2cad5),
        Build | Code => ("›_", 0x30343a, 0xe6e8ea),
    };
    frame
        // These are the products' own colors, so they stay as they are.
        .bg(gpui::rgb(bg))
        .child(
            div()
                .text_size(px(side * 0.54))
                .text_color(gpui::rgb(fg))
                .font_weight(FontWeight::BOLD)
                .child(glyph),
        )
}
