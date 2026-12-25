//! A deliberately narrow view of the bundled A2UI sample. No remote catalogs or actions.
use serde::Deserialize;
use std::collections::HashSet;

pub const SAMPLE: &str = include_str!("../../../examples/budget.a2ui.json");
const CATALOG: &str = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Open {
    version: String,
    create_surface: Surface,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Surface {
    surface_id: String,
    catalog_id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Patch {
    version: String,
    update_components: Update,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Update {
    surface_id: String,
    components: Vec<Node>,
}
#[derive(Deserialize)]
#[serde(tag = "component", deny_unknown_fields)]
enum Node {
    Column {
        id: String,
        children: Vec<String>,
    },
    Text {
        id: String,
        text: String,
    },
    CheckBox {
        id: String,
        label: String,
        value: bool,
    },
}

pub struct Checklist {
    pub title: String,
    pub items: Vec<(String, bool)>,
}
impl Checklist {
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.len() > 16384 {
            return None;
        }
        let (open, patch): (Open, Patch) = serde_json::from_str(raw).ok()?;
        let surface = open.create_surface;
        let update = patch.update_components;
        let literal = |s: &str| !s.is_empty() && s.chars().count() <= 160;
        if open.version != "1.0"
            || patch.version != "1.0"
            || surface.catalog_id != CATALOG
            || !literal(&surface.surface_id)
            || surface.surface_id != update.surface_id
        {
            return None;
        }
        let mut nodes = update.components.into_iter();
        let Node::Column { id, children } = nodes.next()? else {
            return None;
        };
        if id != "root" || !(2..=9).contains(&children.len()) || nodes.len() != children.len() {
            return None;
        }
        let mut ids = HashSet::from(["root"]);
        if !children
            .iter()
            .all(|s| literal(s) && ids.insert(s.as_str()))
        {
            return None;
        }
        let Node::Text { id, text } = nodes.next()? else {
            return None;
        };
        if children[0] != id || !literal(&text) {
            return None;
        }
        let mut items = vec![];
        for (node, expected) in nodes.zip(&children[1..]) {
            let Node::CheckBox { id, label, value } = node else {
                return None;
            };
            if &id != expected || !literal(&label) {
                return None;
            }
            items.push((label, value));
        }
        Some(Self { title: text, items })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_literal_controls() {
        assert_eq!(Checklist::parse(SAMPLE).unwrap().items.len(), 3);
        for bad in [
            SAMPLE.replace(CATALOG, "other"),
            SAMPLE.replace("CheckBox", "Button"),
            SAMPLE.replace("\"value\": true", "\"value\": true,\"action\":\"spend\""),
            SAMPLE.replace("shared", "root"),
            SAMPLE.replacen("budget-review", "other", 1),
        ] {
            assert!(Checklist::parse(&bad).is_none());
        }
    }
}
