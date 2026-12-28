//! What the interface is drawn with. A theme is a handful of seed colors.
//! Every other color is mixed from them, then moved until it can be read.
//!
//! Views name a role, never a color. The palette in force belongs to the
//! interface thread, so a page can be drawn without passing it around.
use gpui::{App, Pixels, Rgba, SharedString, WindowAppearance, px};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::HashSet, io::Read, path::Path};

/// What a color is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Tone {
    /// The page.
    Bg,
    /// Navigation, a step behind the page.
    Rail,
    /// A block that stands on the page.
    Panel,
    /// A control at rest, or a menu.
    Raised,
    /// Where text is typed or code is shown.
    Field,
    Hover,
    /// The row or choice that is open.
    Selected,
    Edge,
    EdgeStrong,
    Ink,
    /// Long text.
    Body,
    Muted,
    /// Marks that repeat what is said elsewhere.
    Faint,
    Accent,
    AccentSoft,
    AccentEdge,
    /// The one control a page wants pressed.
    Primary,
    PrimaryHover,
    OnPrimary,
    Focus,
    Good,
    GoodSoft,
    Warn,
    WarnSoft,
    Bad,
    BadSoft,
    Info,
    InfoSoft,
    Violet,
    Warm,
    /// Behind selected text.
    Selection,
}
const TONES: usize = Tone::Selection as usize + 1;
type Palette = [u32; TONES];

/// The seeds of one theme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Theme {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub dark: bool,
    #[serde(with = "hex")]
    pub bg: u32,
    #[serde(with = "hex")]
    pub rail: u32,
    #[serde(with = "hex")]
    pub ink: u32,
    #[serde(with = "hex")]
    pub accent: u32,
    #[serde(with = "hex")]
    pub good: u32,
    #[serde(with = "hex")]
    pub warn: u32,
    #[serde(with = "hex")]
    pub bad: u32,
    #[serde(with = "hex")]
    pub info: u32,
    #[serde(with = "hex")]
    pub violet: u32,
    #[serde(with = "hex")]
    pub warm: u32,
    /// The main control takes the accent instead of the ink.
    #[serde(default)]
    pub vivid: bool,
}

/// Colors in a theme file are written "#1e1e2e".
mod hex {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    pub fn serialize<S: Serializer>(c: &u32, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("#{c:06x}"))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
        let text = String::deserialize(d)?;
        text.strip_prefix('#')
            .filter(|t| t.len() == 6 && t.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|t| u32::from_str_radix(t, 16).ok())
            .ok_or_else(|| D::Error::custom("write a color as #rrggbb"))
    }
}

/// id, name, dark, [bg, rail, ink, accent, good, warn, bad, info, violet, warm]
type Seed = (&'static str, &'static str, bool, [u32; 10]);

/// The first of each kind is the default. The later ones follow published
/// palettes, which are credited in the documentation.
const SEEDS: [Seed; 22] = [
    (
        "graphite",
        "Graphite",
        true,
        [
            0x121213, 0x0c0c0d, 0xededee, 0x7f9cf5, 0x5cb88a, 0xd9a650, 0xe5736b, 0x6ea8e8,
            0xa693ea, 0xdd9468,
        ],
    ),
    (
        "ember",
        "Ember",
        true,
        [
            0x171412, 0x100e0c, 0xf0ebe4, 0xe0946a, 0x86b37a, 0xd9ab5b, 0xe07a68, 0x86a9c9,
            0xb79ccf, 0xe0946a,
        ],
    ),
    (
        "midnight",
        "Midnight",
        true,
        [
            0x000000, 0x070708, 0xf2f2f3, 0x6ea8fe, 0x4fc08d, 0xe0ad4e, 0xf0716a, 0x6ea8fe,
            0xab97f5, 0xe89a68,
        ],
    ),
    (
        "harbor",
        "Harbor",
        true,
        [
            0x15191f, 0x0f1217, 0xe3e8ef, 0x62a8c9, 0x68b69a, 0xd6ab62, 0xdd7a78, 0x6ba6dc,
            0x9f9ae0, 0xd99a72,
        ],
    ),
    (
        "mint",
        "Mint",
        true,
        [
            0x101317, 0x15191e, 0xe8edf3, 0x80e0c7, 0x80e0c7, 0xffce94, 0xffaf9c, 0x94bcff,
            0xc6acff, 0xffbd92,
        ],
    ),
    (
        "one-dark",
        "One Dark",
        true,
        [
            0x282c33, 0x21252b, 0xdce0e5, 0x74ade8, 0xa1c181, 0xdec184, 0xd07277, 0x74ade8,
            0xb477cf, 0xbf956a,
        ],
    ),
    (
        "mocha",
        "Catppuccin Mocha",
        true,
        [
            0x1e1e2e, 0x181825, 0xcdd6f4, 0xb4befe, 0xa6e3a1, 0xf9e2af, 0xf38ba8, 0x89b4fa,
            0xcba6f7, 0xfab387,
        ],
    ),
    (
        "gruvbox-dark",
        "Gruvbox Dark",
        true,
        [
            0x282828, 0x1d2021, 0xebdbb2, 0xfabd2f, 0xb8bb26, 0xfabd2f, 0xfb4934, 0x83a598,
            0xd3869b, 0xfe8019,
        ],
    ),
    (
        "rose-pine",
        "Rosé Pine",
        true,
        [
            0x191724, 0x13111c, 0xe0def4, 0xc4a7e7, 0x9ccfd8, 0xf6c177, 0xeb6f92, 0x9ccfd8,
            0xc4a7e7, 0xebbcba,
        ],
    ),
    (
        "nord",
        "Nord",
        true,
        [
            0x2e3440, 0x272c36, 0xeceff4, 0x88c0d0, 0xa3be8c, 0xebcb8b, 0xbf616a, 0x81a1c1,
            0xb48ead, 0xd08770,
        ],
    ),
    (
        "tokyo-night",
        "Tokyo Night",
        true,
        [
            0x1a1b26, 0x16161e, 0xc0caf5, 0x7aa2f7, 0x9ece6a, 0xe0af68, 0xf7768e, 0x7dcfff,
            0xbb9af7, 0xff9e64,
        ],
    ),
    (
        "solarized-dark",
        "Solarized Dark",
        true,
        [
            0x002b36, 0x00242d, 0xeee8d5, 0x2aa198, 0x859900, 0xb58900, 0xdc322f, 0x268bd2,
            0x6c71c4, 0xcb4b16,
        ],
    ),
    (
        "contrast-dark",
        "High Contrast Dark",
        true,
        [
            0x000000, 0x000000, 0xffffff, 0xffd60a, 0x5dff9b, 0xffd60a, 0xff8a80, 0x7cc4ff,
            0xd6b3ff, 0xffb070,
        ],
    ),
    (
        "paper",
        "Paper",
        false,
        [
            0xffffff, 0xf7f7f6, 0x1b1b1d, 0x4f66d8, 0x2c8559, 0x96690d, 0xc4423a, 0x2a6fbf,
            0x7452c4, 0xb1592a,
        ],
    ),
    (
        "sand",
        "Sand",
        false,
        [
            0xfaf8f4, 0xf2eee7, 0x2a2622, 0xb35c34, 0x4d7a45, 0x91690f, 0xb8463a, 0x3f6f97,
            0x7d5a9c, 0xb35c34,
        ],
    ),
    (
        "mist",
        "Mist",
        false,
        [
            0xf7f9fb, 0xeceff4, 0x1e2530, 0x2f7391, 0x2f7d62, 0x8d6714, 0xba4545, 0x3069b0,
            0x6659bb, 0xa85c33,
        ],
    ),
    (
        "one-light",
        "One Light",
        false,
        [
            0xfafafa, 0xebebec, 0x242529, 0x5c78e2, 0x669f59, 0xa48819, 0xd36151, 0x5c78e2,
            0x984ea5, 0xad6e25,
        ],
    ),
    (
        "latte",
        "Catppuccin Latte",
        false,
        [
            0xeff1f5, 0xe6e9ef, 0x4c4f69, 0x7287fd, 0x40a02b, 0xdf8e1d, 0xd20f39, 0x1e66f5,
            0x8839ef, 0xfe640b,
        ],
    ),
    (
        "gruvbox-light",
        "Gruvbox Light",
        false,
        [
            0xfbf1c7, 0xf2e5bc, 0x3c3836, 0xaf3a03, 0x79740e, 0xb57614, 0x9d0006, 0x076678,
            0x8f3f71, 0xaf3a03,
        ],
    ),
    (
        "rose-pine-dawn",
        "Rosé Pine Dawn",
        false,
        [
            0xfaf4ed, 0xf2e9e1, 0x575279, 0x907aa9, 0x56949f, 0xea9d34, 0xb4637a, 0x286983,
            0x907aa9, 0xd7827e,
        ],
    ),
    (
        "solarized-light",
        "Solarized Light",
        false,
        [
            0xfdf6e3, 0xeee8d5, 0x073642, 0x268bd2, 0x859900, 0xb58900, 0xdc322f, 0x268bd2,
            0x6c71c4, 0xcb4b16,
        ],
    ),
    (
        "contrast-light",
        "High Contrast Light",
        false,
        [
            0xffffff, 0xffffff, 0x000000, 0x0033cc, 0x00592b, 0x6b4500, 0xa30000, 0x0033cc,
            0x5a189a, 0x8a3300,
        ],
    ),
];

/// Accents an owner can put on any theme, for dark and for light pages.
pub(crate) const ACCENTS: [(&str, u32, u32); 8] = [
    ("Blue", 0x6ea8fe, 0x2563c9),
    ("Indigo", 0x8f9cf7, 0x4f55d1),
    ("Violet", 0xb299f5, 0x7446cf),
    ("Pink", 0xee8fbd, 0xbd3578),
    ("Red", 0xf0857c, 0xc23a33),
    ("Orange", 0xeb9f63, 0xb0540f),
    ("Green", 0x74c794, 0x26804c),
    ("Teal", 0x62c7c0, 0x12777a),
];

impl From<Seed> for Theme {
    fn from((id, name, dark, c): Seed) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            dark,
            bg: c[0],
            rail: c[1],
            ink: c[2],
            accent: c[3],
            good: c[4],
            warn: c[5],
            bad: c[6],
            info: c[7],
            violet: c[8],
            warm: c[9],
            vivid: id == "mint",
        }
    }
}

fn channels(c: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| ((c >> shift) & 255) as f32 / 255.)
}
fn linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
/// Oklab, where equal steps look equal.
fn lab(c: u32) -> [f32; 3] {
    let [r, g, b] = channels(c).map(linear);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}
fn unlab([l, a, b]: [f32; 3]) -> u32 {
    let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
        -1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z,
        -0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z,
    ]
    .into_iter()
    .fold(0, |sum, v| {
        let v = v.clamp(0., 1.);
        let v = if v <= 0.003_130_8 {
            12.92 * v
        } else {
            1.055 * v.powf(1. / 2.4) - 0.055
        };
        (sum << 8) | (v * 255.).round() as u32
    })
}
fn mix(from: u32, to: u32, part: f32) -> u32 {
    let (a, b) = (lab(from), lab(to));
    unlab([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * part))
}
fn luminance(c: u32) -> f32 {
    let [r, g, b] = channels(c).map(linear);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
/// The WCAG contrast ratio of two colors.
pub(crate) fn contrast(a: u32, b: u32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
/// Move a color toward `to` until it reads against every one of `on`.
fn legible(color: u32, to: u32, on: &[u32], ratio: f32) -> u32 {
    (0..=25)
        .map(|step| mix(color, to, step as f32 / 25.))
        .find(|c| on.iter().all(|bg| contrast(*c, *bg) >= ratio))
        .unwrap_or(to)
}

/// How strong lines and quiet text are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Contrast {
    Soft,
    #[default]
    Standard,
    High,
}

impl Theme {
    pub fn palette(&self, accent: Option<usize>, level: Contrast) -> Palette {
        let pole = if self.dark { 0xffffff } else { 0x000000 };
        // Light pages need smaller steps than dark ones to look as far apart.
        let step =
            |dark: f32, light: f32| mix(self.bg, self.ink, if self.dark { dark } else { light });
        let (line, quiet) = match level {
            Contrast::Soft => (0.75, 4.5),
            Contrast::Standard => (1., 5.),
            Contrast::High => (2.6, 7.),
        };
        // High-contrast themes always draw strong lines.
        let line = if self.id.starts_with("contrast-") {
            line * 2.8
        } else {
            line
        };
        let panel = step(0.035, 0.018);
        let raised = step(0.085, 0.045);
        let selected = step(0.125, 0.075);
        let accent = accent
            .and_then(|i| ACCENTS.get(i))
            .map_or(self.accent, |a| if self.dark { a.1 } else { a.2 });
        let soft = |c: u32| mix(self.bg, c, if self.dark { 0.16 } else { 0.11 });
        let surfaces = [self.bg, self.rail, panel, raised];
        // A state is read on its own tint as well as on the page.
        let state = |c: u32| legible(c, pole, &[self.bg, self.rail, panel, raised, soft(c)], 4.5);
        let accent_ink = legible(
            accent,
            pole,
            &[self.bg, self.rail, panel, raised, soft(accent)],
            4.5,
        );
        let ink = legible(self.ink, pole, &surfaces, 7.);
        let vivid = self.vivid || accent != self.accent;
        let primary = if vivid { accent } else { ink };
        let on_primary = [self.bg, 0x000000, 0xffffff]
            .into_iter()
            .find(|c| contrast(*c, primary) >= 4.5)
            .unwrap_or(0x000000);
        let mut p = [0; TONES];
        for (tone, color) in [
            (Tone::Bg, self.bg),
            (Tone::Rail, self.rail),
            (Tone::Panel, panel),
            (Tone::Raised, raised),
            (
                Tone::Field,
                if self.dark {
                    mix(self.bg, 0x000000, 0.22)
                } else {
                    mix(self.bg, 0xffffff, 0.7)
                },
            ),
            (Tone::Hover, step(0.105, 0.06)),
            (Tone::Selected, selected),
            (Tone::Edge, step(0.13 * line, 0.105 * line)),
            (Tone::EdgeStrong, step(0.22 * line, 0.19 * line)),
            (Tone::Ink, ink),
            (
                Tone::Body,
                legible(mix(ink, self.bg, 0.1), pole, &surfaces, 7.),
            ),
            (
                Tone::Muted,
                legible(
                    mix(ink, self.bg, 0.38),
                    ink,
                    &[self.bg, self.rail, panel, raised, selected],
                    quiet,
                ),
            ),
            (
                Tone::Faint,
                legible(mix(ink, self.bg, 0.55), ink, &surfaces, 3.),
            ),
            (Tone::Accent, accent_ink),
            (Tone::AccentSoft, soft(accent)),
            (Tone::AccentEdge, mix(self.bg, accent, 0.5)),
            (Tone::Primary, primary),
            (Tone::PrimaryHover, mix(primary, self.bg, 0.12)),
            (Tone::OnPrimary, on_primary),
            (Tone::Focus, legible(accent, pole, &surfaces, 3.)),
            (Tone::Good, state(self.good)),
            (Tone::GoodSoft, soft(self.good)),
            (Tone::Warn, state(self.warn)),
            (Tone::WarnSoft, soft(self.warn)),
            (Tone::Bad, state(self.bad)),
            (Tone::BadSoft, soft(self.bad)),
            (Tone::Info, state(self.info)),
            (Tone::InfoSoft, soft(self.info)),
            (Tone::Violet, state(self.violet)),
            (Tone::Warm, state(self.warm)),
            (Tone::Selection, mix(self.bg, accent, 0.32)),
        ] {
            p[tone as usize] = color;
        }
        p
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mode {
    #[default]
    System,
    Light,
    Dark,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Density {
    Compact,
    #[default]
    Standard,
    Roomy,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Corners {
    Square,
    #[default]
    Soft,
    Round,
}

pub(crate) const SANS: &str = "Formation Sans";
pub(crate) const MONO: &str = "JetBrains Mono";
/// Text sizes on offer, in percent.
pub(crate) const SIZES: [u16; 6] = [90, 100, 110, 125, 150, 175];

/// The owner's choices. Unknown or missing parts of the file fall back to the
/// defaults one by one, so an older or newer file never stops the window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Appearance {
    pub mode: Mode,
    pub dark: String,
    pub light: String,
    /// One of `ACCENTS` by name. Empty keeps the theme's own.
    pub accent: String,
    pub contrast: Contrast,
    pub density: Density,
    pub corners: Corners,
    pub text: u16,
    pub font: String,
    pub code_font: String,
    /// Show the keys beside the controls they press.
    pub keys: bool,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            mode: Mode::default(),
            dark: "graphite".into(),
            light: "paper".into(),
            accent: String::new(),
            contrast: Contrast::default(),
            density: Density::default(),
            corners: Corners::default(),
            text: 100,
            font: SANS.into(),
            code_font: MONO.into(),
            keys: true,
        }
    }
}

/// More than any settings or theme file needs.
const MAX_FILE: u64 = 64 * 1024;
const MAX_THEMES: usize = 64;

fn read(path: &Path) -> Option<String> {
    let mut text = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_FILE + 1)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() as u64 <= MAX_FILE).then_some(text)
}

impl Appearance {
    fn parse(text: &str) -> Self {
        let mut all = serde_json::to_value(Self::default()).unwrap_or_default();
        let given = serde_json::from_str(text).unwrap_or_default();
        if let (Some(all), serde_json::Value::Object(given)) = (all.as_object_mut(), given) {
            for (key, value) in given {
                // Take each part only if the whole still reads with it.
                let Some(old) = all.get(&key).cloned() else {
                    continue;
                };
                all.insert(key.clone(), value);
                if serde_json::from_value::<Self>(all.clone().into()).is_err() {
                    all.insert(key, old);
                }
            }
        }
        let mut read: Self = serde_json::from_value(all).unwrap_or_default();
        read.text = read.text.clamp(SIZES[0], SIZES[SIZES.len() - 1]);
        read
    }
    fn save(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        let whole = folder.join("appearance.json");
        // The file may be a link that a dotfile manager keeps. Change what it
        // leads to, or fail if that is read-only, and leave the link in place.
        let whole = whole.canonicalize().unwrap_or(whole);
        let part = whole.with_file_name(format!(".appearance.{}", std::process::id()));
        std::fs::write(&part, serde_json::to_string_pretty(self)? + "\n")?;
        std::fs::rename(&part, whole).inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })
    }
}

/// What one frame is drawn with.
struct Look {
    chosen: Appearance,
    themes: Vec<Theme>,
    palette: Palette,
    dark: bool,
    /// The system asks for a dark page.
    system_dark: bool,
}
impl Look {
    fn new(chosen: Appearance, themes: Vec<Theme>) -> Self {
        let mut look = Self {
            chosen,
            themes,
            palette: [0; TONES],
            dark: true,
            system_dark: true,
        };
        look.settle();
        look
    }
    fn theme(&self, dark: bool) -> &Theme {
        let (id, fallback) = if dark {
            (&self.chosen.dark, "graphite")
        } else {
            (&self.chosen.light, "paper")
        };
        let find = |id: &str| self.themes.iter().find(|t| t.dark == dark && t.id == id);
        find(id)
            .or_else(|| find(fallback))
            .expect("the built-in themes are always present")
    }
    fn settle(&mut self) {
        // A file written by hand may use the name shown on the page.
        for wanted in [&mut self.chosen.dark, &mut self.chosen.light] {
            if let Some(t) = self.themes.iter().find(|t| t.called(wanted)) {
                *wanted = t.id.clone();
            }
        }
        self.dark = match self.chosen.mode {
            Mode::System => self.system_dark,
            Mode::Light => false,
            Mode::Dark => true,
        };
        let accent = ACCENTS.iter().position(|a| a.0 == self.chosen.accent);
        self.palette = self.theme(self.dark).palette(accent, self.chosen.contrast);
    }
}

impl Theme {
    /// Whether these words name this theme, in any case and with spaces or
    /// hyphens. Its short name counts too.
    fn called(&self, words: &str) -> bool {
        let plain = |s: &str| s.trim().to_lowercase().replace(' ', "-");
        self.id == words || plain(&self.name) == plain(words)
    }
}

thread_local! {
    static LOOK: RefCell<Look> =
        RefCell::new(Look::new(Appearance::default(), built_in()));
}

fn built_in() -> Vec<Theme> {
    SEEDS.into_iter().map(Theme::from).collect()
}

fn folder() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(std::env::home_dir()?.join(".config")))
        .map(|p| p.join("formation"))
}

/// The built-in themes and those in the owner's folder. A file that does not
/// read is left out. An owner's theme never replaces a built-in one.
fn gather(folder: &Path) -> Vec<Theme> {
    let mut themes = built_in();
    let mut files: Vec<_> = std::fs::read_dir(folder.join("themes"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    let mut seen: HashSet<String> = themes.iter().map(|t| t.id.clone()).collect();
    for path in files.into_iter().take(MAX_THEMES) {
        let Some(mut theme) = read(&path).and_then(|t| serde_json::from_str::<Theme>(&t).ok())
        else {
            continue;
        };
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        theme.id = format!("my-{stem}");
        theme.name = theme
            .name
            .chars()
            .filter(|c| !c.is_control())
            .take(40)
            .collect();
        if !theme.name.trim().is_empty() && seen.insert(theme.id.clone()) {
            themes.push(theme);
        }
    }
    themes
}

/// Read the owner's choices and bring the fonts Formation is drawn with.
pub(crate) fn start(cx: &mut App) {
    let fonts: [&'static [u8]; 5] = [
        include_bytes!("../fonts/FormationSans-Regular.ttf"),
        include_bytes!("../fonts/FormationSans-Medium.ttf"),
        include_bytes!("../fonts/FormationSans-SemiBold.ttf"),
        include_bytes!("../fonts/JetBrainsMono-Regular.ttf"),
        include_bytes!("../fonts/JetBrainsMono-SemiBold.ttf"),
    ];
    // Without them the system's own font is used.
    let _ = cx.text_system().add_fonts(fonts.map(Into::into).into());
    reload(cx);
}

/// Read the files again, for a change made by hand or in another window.
pub(crate) fn reload(cx: &mut App) {
    let Some(folder) = folder() else { return };
    let chosen = read(&folder.join("appearance.json"))
        .map_or_else(Appearance::default, |text| Appearance::parse(&text));
    let themes = gather(&folder);
    let dark = is_dark(cx.window_appearance());
    let changed = LOOK.with_borrow_mut(|look| {
        let changed = look.chosen != chosen || look.themes != themes || look.system_dark != dark;
        if changed {
            look.chosen = chosen;
            look.themes = themes;
            look.system_dark = dark;
            look.settle();
        }
        changed
    });
    if changed {
        cx.refresh_windows();
    }
}

fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

/// The system switched between light and dark.
pub(crate) fn system(appearance: WindowAppearance, cx: &mut App) {
    LOOK.with_borrow_mut(|look| {
        look.system_dark = is_dark(appearance);
        look.settle();
    });
    cx.refresh_windows();
}

/// Change a choice, show it at once in every window and keep it.
pub(crate) fn choose(change: impl FnOnce(&mut Appearance), cx: &mut App) -> std::io::Result<()> {
    let chosen = LOOK.with_borrow_mut(|look| {
        change(&mut look.chosen);
        look.settle();
        look.chosen.clone()
    });
    cx.refresh_windows();
    match folder() {
        Some(folder) => chosen.save(&folder),
        None => Err(std::io::Error::other("No home directory")),
    }
}

pub(crate) fn chosen() -> Appearance {
    LOOK.with_borrow(|look| look.chosen.clone())
}
pub(crate) fn themes() -> Vec<Theme> {
    LOOK.with_borrow(|look| look.themes.clone())
}
pub(crate) fn dark() -> bool {
    LOOK.with_borrow(|look| look.dark)
}
/// The theme on screen.
pub(crate) fn current() -> String {
    LOOK.with_borrow(|look| look.theme(look.dark).id.clone())
}

/// The color a role has now.
pub(crate) fn rgb(tone: Tone) -> Rgba {
    gpui::rgb(LOOK.with_borrow(|look| look.palette[tone as usize]))
}

/// Text sizes in the views are steps of a scale. The scale is close together:
/// weight and color tell a heading from its text more than size does.
pub(crate) fn text(step: f32) -> Pixels {
    let size = match step {
        s if s >= 26. => 21.,
        s if s >= 22. => 18.,
        s if s >= 19. => 16.,
        s if s >= 17. => 14.,
        s if s >= 14. => 13.,
        s if s >= 12. => 12.,
        _ => 11.,
    };
    px(size * scale())
}
pub(crate) fn scale() -> f32 {
    LOOK.with_borrow(|look| f32::from(look.chosen.text) / 100.)
}
/// Spacing in the views is written in rems, so this sets how close it is.
pub(crate) fn rem() -> Pixels {
    let density = LOOK.with_borrow(|look| look.chosen.density);
    px(match density {
        Density::Compact => 14.,
        Density::Standard => 16.,
        Density::Roomy => 18.5,
    } * scale().sqrt())
}
/// The corner of a control. A block that holds controls uses `corner(1.5)`.
pub(crate) fn corner(times: f32) -> Pixels {
    let corners = LOOK.with_borrow(|look| look.chosen.corners);
    px(times
        * match corners {
            Corners::Square => 0.,
            Corners::Soft => 5.,
            Corners::Round => 9.,
        })
}
pub(crate) fn sans() -> SharedString {
    LOOK.with_borrow(|look| look.chosen.font.clone().into())
}
pub(crate) fn mono() -> SharedString {
    LOOK.with_borrow(|look| look.chosen.code_font.clone().into())
}
pub(crate) fn keys() -> bool {
    LOOK.with_borrow(|look| look.chosen.keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_can_be_read() {
        for theme in built_in() {
            for accent in std::iter::once(None).chain((0..ACCENTS.len()).map(Some)) {
                for level in [Contrast::Soft, Contrast::Standard, Contrast::High] {
                    let p = theme.palette(accent, level);
                    let at = |t: Tone| p[t as usize];
                    let check = |text: Tone, on: Tone, ratio: f32| {
                        let found = contrast(at(text), at(on));
                        assert!(
                            found >= ratio,
                            "{} accent {accent:?} {level:?}: {text:?} on {on:?} is {found:.2}",
                            theme.name
                        );
                    };
                    for on in [Tone::Bg, Tone::Rail, Tone::Panel, Tone::Raised] {
                        check(Tone::Ink, on, 7.);
                        check(Tone::Body, on, 7.);
                        for text in [
                            Tone::Muted,
                            Tone::Accent,
                            Tone::Good,
                            Tone::Warn,
                            Tone::Bad,
                            Tone::Info,
                            Tone::Violet,
                            Tone::Warm,
                        ] {
                            check(text, on, 4.5);
                        }
                        check(Tone::Focus, on, 3.);
                    }
                    check(Tone::OnPrimary, Tone::Primary, 4.5);
                    check(Tone::OnPrimary, Tone::PrimaryHover, 3.);
                    check(Tone::Ink, Tone::Selected, 4.5);
                    check(Tone::Ink, Tone::Selection, 4.5);
                    check(Tone::Ink, Tone::Field, 7.);
                    check(Tone::Muted, Tone::Field, 4.5);
                    check(Tone::Muted, Tone::Selected, 4.5);
                    for (text, on) in [
                        (Tone::Accent, Tone::AccentSoft),
                        (Tone::Good, Tone::GoodSoft),
                        (Tone::Warn, Tone::WarnSoft),
                        (Tone::Bad, Tone::BadSoft),
                        (Tone::Info, Tone::InfoSoft),
                    ] {
                        check(text, on, 4.5);
                    }
                }
            }
        }
    }

    #[test]
    fn a_damaged_part_keeps_the_rest() {
        let read = Appearance::parse(
            r#"{"mode":"dark","text":9000,"density":"huge","dark":"nord","later":1}"#,
        );
        assert_eq!(read.mode, Mode::Dark);
        assert_eq!(read.dark, "nord");
        assert_eq!(read.density, Density::Standard);
        assert_eq!(read.text, 175);
        assert_eq!(Appearance::parse("not json"), Appearance::default());
    }

    #[test]
    fn choices_and_own_themes_come_back() {
        let folder = std::env::temp_dir().join(format!("formation-look-{}", std::process::id()));
        let chosen = Appearance {
            accent: "Teal".into(),
            keys: false,
            ..Default::default()
        };
        chosen.save(&folder).unwrap();
        let text = read(&folder.join("appearance.json")).unwrap();
        assert_eq!(Appearance::parse(&text), chosen);

        std::fs::create_dir_all(folder.join("themes")).unwrap();
        let mut mine = built_in().remove(0);
        mine.name = "Mine".into();
        let text = serde_json::to_string(&mine).unwrap();
        std::fs::write(folder.join("themes/mine.json"), &text).unwrap();
        let bad = text.replace("#121213", "tomato");
        std::fs::write(folder.join("themes/bad.json"), bad).unwrap();
        let all = gather(&folder);
        assert_eq!(all.len(), SEEDS.len() + 1);
        assert_eq!(all.last().unwrap().id, "my-mine");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_linked_file_stays_a_link() {
        let folder = std::env::temp_dir().join(format!("formation-link-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("kept")).unwrap();
        std::fs::create_dir_all(folder.join("config")).unwrap();
        let (real, link) = (
            folder.join("kept/look.json"),
            folder.join("config/appearance.json"),
        );
        std::fs::write(&real, "{}").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let chosen = Appearance {
            text: 125,
            ..Appearance::default()
        };
        chosen.save(&folder.join("config")).unwrap();
        assert!(link.symlink_metadata().unwrap().is_symlink());
        assert_eq!(Appearance::parse(&read(&real).unwrap()), chosen);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_theme_answers_to_its_name() {
        for (wanted, id) in [
            ("mocha", "mocha"),
            ("Catppuccin Mocha", "mocha"),
            ("catppuccin-mocha", "mocha"),
            ("none", "none"),
        ] {
            let chosen = Appearance {
                dark: wanted.into(),
                ..Default::default()
            };
            assert_eq!(Look::new(chosen, built_in()).chosen.dark, id);
        }
    }

    #[test]
    fn mixing_keeps_both_ends() {
        for c in [0x000000, 0xffffff, 0x80e0c7, 0x123456] {
            assert_eq!(mix(c, 0x777777, 0.), c);
            assert_eq!(mix(0x777777, c, 1.), c);
        }
    }
}
