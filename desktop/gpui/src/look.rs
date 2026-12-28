//! The page where the owner chooses how Formation looks. A choice shows at
//! once in every window and is kept in a small file that can be edited.
use super::*;
use theme::{ACCENTS, Appearance, Contrast, Corners, Density, Mode, SIZES, Theme};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Change {
    Mode(Mode),
    /// By its place among all themes.
    Theme(usize),
    Accent(Option<usize>),
    Contrast(Contrast),
    Density(Density),
    Corners(Corners),
    Text(u16),
    Font(&'static str),
    Code(&'static str),
    Keys,
    Reset,
}

const FONTS: [(&str, &str); 11] = [
    ("Formation Sans", theme::SANS),
    ("System", ".SystemUIFont"),
    ("Inter", "Inter"),
    ("Noto Sans", "Noto Sans"),
    ("IBM Plex Sans", "IBM Plex Sans"),
    ("Cantarell", "Cantarell"),
    ("Adwaita Sans", "Adwaita Sans"),
    ("Ubuntu", "Ubuntu"),
    ("Fira Sans", "Fira Sans"),
    ("Atkinson Hyperlegible", "Atkinson Hyperlegible"),
    ("OpenDyslexic", "OpenDyslexic"),
];
const CODE_FONTS: [(&str, &str); 9] = [
    ("JetBrains Mono", theme::MONO),
    ("Fira Code", "Fira Code"),
    ("Cascadia Code", "Cascadia Code"),
    ("Iosevka", "Iosevka"),
    ("Hack", "Hack"),
    ("Source Code Pro", "Source Code Pro"),
    ("Noto Sans Mono", "Noto Sans Mono"),
    ("DejaVu Sans Mono", "DejaVu Sans Mono"),
    ("Adwaita Mono", "Adwaita Mono"),
];

fn apply(a: &mut Appearance, change: Change, themes: &[Theme]) {
    match change {
        Change::Mode(mode) => a.mode = mode,
        Change::Theme(i) => {
            let Some(theme) = themes.get(i) else { return };
            // Choosing one shows it, whatever the system asks for.
            if theme.dark {
                a.dark.clone_from(&theme.id);
            } else {
                a.light.clone_from(&theme.id);
            }
            let shown = match a.mode {
                Mode::System => theme::dark(),
                mode => mode == Mode::Dark,
            };
            if shown != theme.dark {
                a.mode = if theme.dark { Mode::Dark } else { Mode::Light };
            }
        }
        Change::Accent(i) => {
            a.accent = i
                .and_then(|i| ACCENTS.get(i))
                .map_or("", |c| c.0)
                .to_owned()
        }
        Change::Contrast(level) => a.contrast = level,
        Change::Density(density) => a.density = density,
        Change::Corners(corners) => a.corners = corners,
        Change::Text(size) => a.text = size,
        Change::Font(name) => name.clone_into(&mut a.font),
        Change::Code(name) => name.clone_into(&mut a.code_font),
        Change::Keys => a.keys = !a.keys,
        Change::Reset => *a = Appearance::default(),
    }
}

impl Desktop {
    pub(super) fn change_look(&mut self, change: Change, cx: &mut Context<Self>) {
        let themes = theme::themes();
        if theme::choose(|a| apply(a, change, &themes), cx).is_err() {
            self.status(
                "This look lasts until you close Formation. It could not be saved.",
                cx,
            );
        }
    }

    fn option(
        &self,
        cx: &Context<Self>,
        group: &str,
        name: &str,
        on: bool,
        change: Change,
    ) -> Stateful<Div> {
        self.button(
            cx,
            format!("{group}-{name}"),
            name,
            on,
            Action::Restyle(change),
        )
        .role(Role::RadioButton)
        .aria_label(format!(
            "{group}: {name}{}",
            if on { ", selected" } else { "" }
        ))
    }

    /// A theme drawn in its own colors.
    fn swatch(&self, cx: &Context<Self>, i: usize, theme: &Theme, on: bool) -> Stateful<Div> {
        let chosen = theme::chosen();
        let accent = ACCENTS.iter().position(|a| a.0 == chosen.accent);
        let p = theme.palette(accent, chosen.contrast);
        let at = |tone: Tone| gpui::rgb(p[tone as usize]);
        let bar = |tone: Tone, width: f32| {
            div()
                .h(px(4.))
                .w(gpui::relative(width))
                .rounded_full()
                .bg(at(tone))
        };
        let picture = row()
            .h(px(72.))
            .w_full()
            .gap_0()
            .items_stretch()
            .overflow_hidden()
            .rounded(theme::corner(1.2))
            .border_1()
            .border_color(rgb(if on { Tone::Focus } else { EDGE }))
            .bg(at(Tone::Bg))
            .child(
                col()
                    .w(px(38.))
                    .p(px(7.))
                    .gap(px(6.))
                    .bg(at(Tone::Rail))
                    .child(bar(Tone::Accent, 0.5))
                    .child(bar(Tone::Muted, 1.))
                    .child(bar(Tone::Muted, 0.8))
                    .child(bar(Tone::Faint, 0.9)),
            )
            .child(
                col()
                    .flex_1()
                    .p(px(9.))
                    .gap(px(6.))
                    .child(bar(Tone::Ink, 0.55))
                    .child(bar(Tone::Muted, 0.9))
                    .child(
                        row()
                            .gap(px(4.))
                            .child(dot_in(at(Tone::Good)))
                            .child(dot_in(at(Tone::Warn)))
                            .child(dot_in(at(Tone::Bad)))
                            .child(dot_in(at(Tone::Info))),
                    )
                    .child(
                        div()
                            .h(px(12.))
                            .w(px(34.))
                            .rounded(theme::corner(0.6))
                            .bg(at(Tone::Primary)),
                    ),
            );
        control(col().id(format!("theme-{}", theme.id)), "", Look::Quiet)
            .role(Role::RadioButton)
            .aria_label(format!(
                "{} theme: {}{}",
                if theme.dark { "Dark" } else { "Light" },
                theme.name,
                if on { ", selected" } else { "" }
            ))
            .w(px(156. * theme::scale().max(1.)))
            .p_1()
            .gap_1()
            .items_start()
            .child(picture)
            .child(
                row()
                    .gap_1()
                    .w_full()
                    .child(
                        label(&theme.name, 12., if on { INK } else { MUTED })
                            .truncate()
                            .min_w_0(),
                    )
                    .when(on, |r| r.child(icon(Icon::Check, ACCENT))),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.act(Action::Restyle(Change::Theme(i)), window, cx)
            }))
    }

    fn sample(&self) -> Div {
        let state = |words: &str, tone| row().child(dot(tone)).child(label(words, 12., MUTED));
        card()
            .p_4()
            .gap_3()
            .child(
                row()
                    .child(heading("Keep a draft when the window closes", 15.))
                    .child(spacer())
                    .child(tag("Verified", GOOD)),
            )
            .child(label(
                "Every check passes with the change and one failed without it. Another model reviewed it.",
                14.,
                Tone::Body,
            ))
            .child(
                col()
                    .p_3()
                    .rounded(theme::corner(1.))
                    .bg(rgb(Tone::Field))
                    .border_1()
                    .border_color(rgb(EDGE))
                    .font_family(theme::mono())
                    .child(label("@@ fn close(&mut self) @@", 12., Tone::Info))
                    .child(label("-    self.draft.clear();", 12., Tone::Bad))
                    .child(label("+    self.store.keep(&self.draft)?;", 12., GOOD)),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap_4()
                    .child(state("Working", Tone::Info))
                    .child(state("Verified", GOOD))
                    .child(state("Waiting for you", Tone::Warn))
                    .child(state("Not verified", Tone::Bad)),
            )
    }

    pub(super) fn look_page(&self, cx: &Context<Self>) -> Div {
        let a = theme::chosen();
        let themes = theme::themes();
        let dark = theme::dark();
        let shown = theme::current();
        let part = |title: &str, about: &str| {
            col()
                .gap_2()
                .child(heading(title, 14.))
                .when(!about.is_empty(), |d| d.child(label(about, 13., MUTED)))
        };
        let mut mode = row().flex_wrap();
        for (name, value) in [
            ("System", Mode::System),
            ("Light", Mode::Light),
            ("Dark", Mode::Dark),
        ] {
            mode = mode.child(self.option(cx, "Mode", name, a.mode == value, Change::Mode(value)));
        }
        let grid = |side: bool| {
            let kept = if side { &a.dark } else { &a.light };
            let known = themes.iter().any(|t| t.dark == side && t.id == *kept);
            let mut grid = row().flex_wrap().items_start().gap_1().ml(px(-4.));
            for (i, t) in themes.iter().enumerate().filter(|(_, t)| t.dark == side) {
                let on = if side == dark {
                    t.id == shown
                } else {
                    known && t.id == *kept
                };
                grid = grid.child(self.swatch(cx, i, t, on));
            }
            grid
        };
        let mut accents = row().flex_wrap().child(self.option(
            cx,
            "Accent",
            "From the theme",
            a.accent.is_empty(),
            Change::Accent(None),
        ));
        for (i, (name, on_dark, on_light)) in ACCENTS.iter().enumerate() {
            let on = a.accent == *name;
            let color = gpui::rgb(if dark { *on_dark } else { *on_light });
            accents = accents.child(
                control(
                    row().id(format!("accent-{name}")),
                    "",
                    if on { Look::Chosen } else { Look::Plain },
                )
                .role(Role::RadioButton)
                .aria_label(format!(
                    "Accent: {name}{}",
                    if on { ", selected" } else { "" }
                ))
                .child(dot_in(color).size(px(11.)))
                .child(*name)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.act(Action::Restyle(Change::Accent(Some(i))), window, cx)
                })),
            );
        }
        let mut contrast = row().flex_wrap();
        for (name, value) in [
            ("Soft", Contrast::Soft),
            ("Standard", Contrast::Standard),
            ("High", Contrast::High),
        ] {
            contrast = contrast.child(self.option(
                cx,
                "Contrast",
                name,
                a.contrast == value,
                Change::Contrast(value),
            ));
        }
        let mut spacing = row().flex_wrap();
        for (name, value) in [
            ("Compact", Density::Compact),
            ("Standard", Density::Standard),
            ("Roomy", Density::Roomy),
        ] {
            spacing = spacing.child(self.option(
                cx,
                "Spacing",
                name,
                a.density == value,
                Change::Density(value),
            ));
        }
        let mut corners = row().flex_wrap();
        for (name, value) in [
            ("Square", Corners::Square),
            ("Soft", Corners::Soft),
            ("Round", Corners::Round),
        ] {
            corners = corners.child(self.option(
                cx,
                "Corners",
                name,
                a.corners == value,
                Change::Corners(value),
            ));
        }
        let mut sizes = row().flex_wrap();
        for size in SIZES {
            sizes = sizes.child(self.option(
                cx,
                "Text size",
                &format!("{size}%"),
                a.text == size,
                Change::Text(size),
            ));
        }
        // Only what this computer has, so a choice never does nothing.
        let present = |name: &str| {
            name.starts_with('.') || self.fonts.iter().any(|f| f.eq_ignore_ascii_case(name))
        };
        let mut fonts = row().flex_wrap();
        for (name, family) in FONTS.into_iter().filter(|f| present(f.1)) {
            fonts = fonts.child(
                self.option(
                    cx,
                    "Interface font",
                    name,
                    a.font == family,
                    Change::Font(family),
                )
                .font_family(family),
            );
        }
        let mut code = row().flex_wrap();
        for (name, family) in CODE_FONTS.into_iter().filter(|f| present(f.1)) {
            code = code.child(
                self.option(
                    cx,
                    "Code font",
                    name,
                    a.code_font == family,
                    Change::Code(family),
                )
                .font_family(family),
            );
        }
        col()
            .w_full()
            .max_w(px(820.))
            .gap_6()
            .pt_4()
            .pb_8()
            .child(
                col()
                    .gap_1()
                    .child(heading("Appearance", 26.))
                    .child(label(
                        "Every choice shows at once and applies to all of Formation's windows.",
                        14.,
                        MUTED,
                    )),
            )
            .child(self.sample())
            .child(
                part("Mode", "System follows the light or dark setting of your desktop.")
                    .child(mode),
            )
            .child(part("Dark theme", "").child(grid(true)))
            .child(part("Light theme", "").child(grid(false)))
            .child(part("Accent", "").child(accents))
            .child(
                part("Contrast", "High makes lines and quiet text stronger in any theme.")
                    .child(contrast),
            )
            .child(part("Text size", "").child(sizes))
            .child(part("Spacing", "").child(spacing))
            .child(part("Corners", "").child(corners))
            .child(part("Interface font", "").child(fonts))
            .child(part("Code font", "").child(code))
            .child(
                part("Keys", "").child(
                    row().child(
                        self.button(
                            cx,
                            "look-keys",
                            "Show keys beside controls",
                            a.keys,
                            Action::Restyle(Change::Keys),
                        )
                        .role(Role::CheckBox)
                        .aria_toggled(if a.keys {
                            gpui::accesskit::Toggled::True
                        } else {
                            gpui::accesskit::Toggled::False
                        }),
                    ),
                ),
            )
            .child(
                part(
                    "Your own themes",
                    "Put a JSON file with ten colors in ~/.config/formation/themes. The getting started guide has an example. These choices are kept in ~/.config/formation/appearance.json, which you can also edit by hand.",
                )
                .child(
                    row()
                        .child(self.button(
                            cx,
                            "look-reload",
                            "↻   Read the files again",
                            false,
                            Action::ReloadLook,
                        ))
                        .child(self.quiet(
                            cx,
                            "look-reset",
                            "Return to the first look",
                            Action::Restyle(Change::Reset),
                        )),
                ),
            )
    }
}

fn dot_in(color: gpui::Rgba) -> Div {
    div().size(px(7.)).flex_shrink_0().rounded_full().bg(color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_is_shown_when_it_is_chosen() {
        let themes = theme::themes();
        let place = |id: &str| themes.iter().position(|t| t.id == id).unwrap();
        let mut a = Appearance {
            mode: Mode::Dark,
            ..Default::default()
        };
        apply(&mut a, Change::Theme(place("nord")), &themes);
        assert_eq!((a.mode, a.dark.as_str()), (Mode::Dark, "nord"));
        // The dark choice is kept for later.
        apply(&mut a, Change::Theme(place("sand")), &themes);
        assert_eq!(
            (a.mode, a.light.as_str(), a.dark.as_str()),
            (Mode::Light, "sand", "nord")
        );
        apply(&mut a, Change::Accent(Some(1)), &themes);
        assert_eq!(a.accent, ACCENTS[1].0);
        apply(&mut a, Change::Accent(None), &themes);
        assert_eq!(a.accent, "");
        apply(&mut a, Change::Theme(usize::MAX), &themes);
        assert_eq!(a.light, "sand");
        apply(&mut a, Change::Reset, &themes);
        assert_eq!(a, Appearance::default());
    }
}
