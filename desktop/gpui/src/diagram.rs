//! Native counterparts of the worktree and sandbox illustrations in the shared fixture.
use super::{ACCENT, BG, MUTED, Tone, rgb, theme};
use gpui::{Bounds, PathBuilder, Role, TextAlign, canvas, div, fill, point, prelude::*, px, size};

pub fn diagram(branches: bool) -> impl IntoElement {
    div()
        .id(if branches { "diagram-0" } else { "diagram-1" })
        .role(Role::Image)
        .aria_label(if branches {
            "One main branch with two separate worktrees"
        } else {
            "Two independent sandboxes on a shared read-only base"
        })
        .bg(rgb(BG))
        .rounded(theme::corner(1.3))
        .w_full()
        .h(px(142.))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, win, cx| {
                    let width = bounds.size.width.min(px(450.));
                    let origin = bounds.center() - point(width * 0.5, px(71.));
                    let at = |x: f32, y: f32| origin + point(width * (x / 390.), px(y));
                    let mut draw = |vertices: &[(f32, f32)], color: Tone, solid: bool| {
                        let mut path = if solid {
                            PathBuilder::fill()
                        } else {
                            PathBuilder::stroke(px(1.5))
                        };
                        let points = vertices.iter().map(|&(x, y)| at(x, y)).collect::<Vec<_>>();
                        path.add_polygon(&points, solid);
                        if let Ok(path) = path.build() {
                            win.paint_path(path, rgb(color));
                        }
                    };
                    let violet = Tone::Violet;
                    let mut captions = Vec::new();
                    if branches {
                        draw(&[(32., 71.), (356., 71.)], Tone::EdgeStrong, false);
                        for (x, y, tint) in [(75., 30., ACCENT), (130., 112., violet)] {
                            draw(
                                &[(x, 71.), (x + 14., 71.), (x + 52., y), (290., y)],
                                tint,
                                false,
                            );
                            draw(
                                &[(290., y), (303., y), (339., 71.)],
                                Tone::EdgeStrong,
                                false,
                            );
                        }
                        for (y, color, xs) in [
                            (71., MUTED, &[38., 75., 130., 230., 339.][..]),
                            (30., ACCENT, &[135., 211., 286.]),
                            (112., violet, &[192., 246., 286.]),
                        ] {
                            for x in xs {
                                for (r, c) in [(5., color), (3., Tone::Panel)] {
                                    win.paint_quad(
                                        fill(
                                            Bounds::new(
                                                at(*x, y) - point(px(r), px(r)),
                                                size(px(r * 2.), px(r * 2.)),
                                            ),
                                            rgb(c),
                                        )
                                        .corner_radii(px(r)),
                                    );
                                }
                            }
                        }
                        captions.extend([
                            (43., 53., "main", MUTED),
                            (338., 53., "test", MUTED),
                            (64., 30., "Agent A", ACCENT),
                            (106., 112., "Agent B", violet),
                        ]);
                    } else {
                        for (x, tint, face, top, name) in [
                            (97., ACCENT, Tone::Panel, Tone::AccentSoft, "Agent A"),
                            (293., violet, Tone::Panel, Tone::Raised, "Agent B"),
                        ] {
                            let shell = [
                                (x - 57., 37.),
                                (x, 14.),
                                (x + 57., 37.),
                                (x + 57., 66.),
                                (x, 89.),
                                (x - 57., 66.),
                                (x - 57., 37.),
                            ];
                            draw(&shell, face, true);
                            draw(
                                &[(x - 57., 37.), (x, 14.), (x + 57., 37.), (x, 60.)],
                                top,
                                true,
                            );
                            draw(&shell, tint, false);
                            draw(&[(x - 57., 37.), (x, 60.), (x + 57., 37.)], tint, false);
                            draw(&[(x, 60.), (x, 89.)], tint, false);
                            draw(&[(x, 89.), (x, 105.)], MUTED, false);
                            captions.push((x, 37., name, tint));
                        }
                        win.paint_quad(
                            fill(
                                Bounds::from_corners(at(40., 105.), at(350., 131.)),
                                rgb(Tone::InfoSoft),
                            )
                            .corner_radii(px(5.)),
                        );
                        captions.push((195., 118., "Read-only base image", Tone::Body));
                    }
                    for (x, y, name, color) in captions {
                        let mut run = win.text_style().to_run(name.len());
                        run.color = rgb(color).into();
                        let line = win
                            .text_system()
                            .shape_line(name.into(), px(11.), &[run], None);
                        let _ = line.paint(
                            at(x, y) - point(line.width * 0.5, px(9.)),
                            px(18.),
                            TextAlign::Left,
                            None,
                            win,
                            cx,
                        );
                    }
                },
            )
            .size_full(),
        )
}
