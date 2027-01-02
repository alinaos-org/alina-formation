//! How the project's pages looked before and after a change. The words come
//! first and say all of it. The pictures are for people who can see them.
use super::{view::WARN, *};
use base64::Engine as _;
use std::{collections::BTreeMap, sync::Arc};

/// How wide a picture is drawn, and how much of a long page is shown.
const WIDE: f32 = 330.;
const TALL: f32 = 420.;

#[derive(Default)]
pub(super) struct Pictures(BTreeMap<String, Option<Arc<gpui::Image>>>);

/// The pictures worth showing. Two that are the same show nothing new.
fn shown(sight: &wb::Sight) -> bool {
    sight.state != wb::Seeing::Same || !sight.fault.is_empty()
}

impl Pictures {
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// Requests for the pictures that were not asked for yet.
    pub(super) fn missing(&mut self, run: &wb::RunView) -> Vec<wb::Action> {
        let mut out = vec![];
        for sha in run
            .sights
            .iter()
            .filter(|s| shown(s))
            .flat_map(|s| [&s.before, &s.after])
        {
            if !sha.is_empty() && !self.0.contains_key(sha) {
                self.0.insert(sha.clone(), None);
                out.push(wb::Action::Picture {
                    space: run.space.clone(),
                    sha256: sha.clone(),
                });
            }
        }
        out
    }

    /// Keep an answer, if its run is still the one on screen.
    pub(super) fn add(&mut self, sha: String, png: &str) {
        if let Some(slot) = self.0.get_mut(&sha)
            && let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(png)
        {
            *slot = Some(Arc::new(gpui::Image::from_bytes(
                gpui::ImageFormat::Png,
                bytes,
            )));
        }
    }

    fn side(&self, sight: &wb::Sight, name: &str, sha: &str, at: usize) -> Div {
        let wide = WIDE.min(sight.width as f32);
        let scale = wide / sight.width.max(1) as f32;
        // Move a long page up when what changed is further down.
        let [_, top, _, high] = sight.area.map(|n| n as f32 * scale);
        let up = if top + high > TALL {
            (top - 40.).max(0.)
        } else {
            0.
        };
        let body = match self.0.get(sha) {
            Some(Some(data)) => div()
                .id(gpui::SharedString::from(format!("page-{at}-{name}")))
                .role(Role::Image)
                .aria_label(format!("The page {} {name} the change", sight.page))
                .w(px(wide))
                .max_h(px(TALL))
                .overflow_hidden()
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(EDGE))
                .child(gpui::img(Arc::clone(data)).w(px(wide)).mt(px(-up))),
            _ => div()
                .id(gpui::SharedString::from(format!("page-{at}-{name}")))
                .w(px(wide))
                .child(label(
                    if sha.is_empty() {
                        "No picture."
                    } else {
                        "The picture is not here."
                    },
                    13.,
                    MUTED,
                )),
        };
        col()
            .gap_1()
            .child(label(
                if name == "before" { "Before" } else { "After" },
                13.,
                MUTED,
            ))
            .child(body)
    }

    pub(super) fn card(&self, sights: &[wb::Sight]) -> Stateful<Div> {
        let mut list = col()
            .id("pages")
            .role(Role::List)
            .aria_label("Pages before and after")
            .gap_4()
            .child(heading("Pages before and after", 17.))
            .child(view::hint(
                "Formation took these itself with no network, and described what changed from them.",
            ));
        for (i, s) in sights.iter().enumerate() {
            let said = if s.fault.is_empty() {
                s.say.clone()
            } else {
                format!("{} {}", s.say, s.fault)
            };
            let mut item = col()
                .id(gpui::SharedString::from(format!("page-{i}")))
                .role(Role::ListItem)
                .aria_label(said)
                .gap_2()
                .child(label(&s.say, 14., INK));
            if !s.fault.is_empty() {
                item = item.child(label(&s.fault, 14., WARN));
            }
            if shown(s) {
                item = item.child(
                    row()
                        .flex_wrap()
                        .items_start()
                        .gap_4()
                        .child(self.side(s, "before", &s.before, i))
                        .child(self.side(s, "after", &s.after, i)),
                );
            }
            list = list.child(item);
        }
        list
    }
}
