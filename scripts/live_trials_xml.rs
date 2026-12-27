// A held-out test for scripts/live_trials.py. No model sees it.
use roxmltree::{Document, Node};

fn same(a: Node, b: Node) {
    assert_eq!(a.node_type(), b.node_type());
    assert_eq!(a.tag_name(), b.tag_name());
    let list = |n: Node| {
        let mut all: Vec<_> = n
            .attributes()
            .map(|x| {
                (
                    x.namespace().map(str::to_owned),
                    x.name().to_owned(),
                    x.value().to_owned(),
                )
            })
            .collect();
        all.sort();
        all
    };
    assert_eq!(list(a), list(b));
    if !a.is_element() && !a.is_root() {
        assert_eq!(a.text(), b.text());
        assert_eq!(a.pi(), b.pi());
    }
    assert_eq!(a.children().count(), b.children().count());
    for (x, y) in a.children().zip(b.children()) {
        same(x, y);
    }
}

const TEXT: &str = "<!-- top --><?go now?><a xmlns='urn:d' xmlns:p='urn:p' xml:lang='en' q=\"it's &quot;5&quot; &lt; 6 &amp;&#10;&#9;x\">\
one<p:b p:k='1' k='2'/><b/><b xmlns=''>two<c/></b><!-- no --><b>a &lt; b &amp;&amp; ]]&gt; c&#13;</b><p:b><c xmlns:p='urn:other' p:z='3'/></p:b></a>";

#[test]
fn text_and_paths() {
    let doc = Document::parse("<svg><g/>x<g><r>y<!--z--></r></g><r/></svg>").unwrap();
    assert_eq!(doc.root().text_content(), "xy");
    let r = doc.descendants().find(|n| n.has_tag_name("r")).unwrap();
    assert_eq!(r.path().as_deref(), Some("/svg[1]/g[2]/r[1]"));
    assert_eq!(doc.root().path(), None);
    assert_eq!(r.first_child().unwrap().path(), None);
    for bad in [
        "",
        "/",
        "svg[1]",
        "/svg",
        "/svg[0]",
        "/svg[x]",
        "/svg[2]",
        "/svg[1]/",
        "/svg[1]/g[3]",
        "//svg[1]",
        "/svg[1]]",
    ] {
        assert!(doc.find_path(bad).is_none(), "{bad}");
    }
}

#[test]
fn every_path_leads_back() {
    let doc = Document::parse(TEXT).unwrap();
    let mut seen = std::collections::HashSet::new();
    for node in doc.descendants().filter(Node::is_element) {
        let path = node.path().unwrap();
        assert_eq!(doc.find_path(&path), Some(node), "{path}");
        assert!(seen.insert(path));
    }
    assert_eq!(seen.len(), 8);
}

#[test]
fn writing_keeps_the_meaning() {
    let doc = Document::parse(TEXT).unwrap();
    let text = doc.to_xml();
    let again = Document::parse(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
    same(doc.root(), again.root());
    for node in doc.descendants().filter(Node::is_element) {
        let text = node.to_xml();
        let part = Document::parse(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
        same(node, part.root_element());
    }
    assert_eq!(Document::parse("<a></a>").unwrap().to_xml(), "<a/>");
}
