//! Parsed HTML documents with CSS-selector queries.

use std::fmt::{self, Write as _};

use ego_tree::NodeRef;
use scraper::{ElementRef, Html, Node, Selector};

/// A parsed HTML document.
///
/// Its `Display` is a normalised form of the document, meant for snapshot
/// tests: one node per line, indented by depth, attributes sorted by name, and
/// runs of whitespace in text collapsed to one space. Two documents that
/// differ only in whitespace between and around text, or in attribute order,
/// display the same. Text inside `pre`, `textarea`, `script` and `style`,
/// where whitespace matters, is kept as it is.
///
/// A document [`next_test::render`](crate::render) made from a view that
/// isn't a whole document is that view's markup alone: it has no `html`,
/// `head` or `body` around it, and displays without them.
#[derive(Debug, Clone)]
pub struct Document {
    html: Html,
    /// Whether `html` is a fragment, whose nodes sit in an `html` element
    /// the parser added.
    fragment: bool,
}

impl Document {
    /// Parses `source` as a whole HTML document.
    pub fn parse(source: &str) -> Self {
        Self {
            html: Html::parse_document(source),
            fragment: false,
        }
    }

    /// Parses `source`, a view's markup: as a whole document if it starts
    /// with a doctype or an `html` element, and otherwise as a fragment of a
    /// `body`.
    pub(crate) fn parse_view(source: &str) -> Self {
        let start: String = source.trim_start().chars().take(9).collect();
        let start = start.to_ascii_lowercase();
        if start.starts_with("<!doctype") || start.starts_with("<html") {
            return Self::parse(source);
        }
        Self {
            html: Html::parse_fragment(source),
            fragment: true,
        }
    }

    /// The elements matching the CSS `selector`, in document order. Panics if
    /// the selector is invalid.
    pub fn select(&self, selector: &str) -> Selection<'_> {
        let parsed = Selector::parse(selector)
            .unwrap_or_else(|e| panic!("invalid selector `{selector}`: {e}"));
        // A fragment's `html` element is the parser's, not the view's.
        let wrapper = self
            .fragment
            .then(|| self.html.tree.root().first_child())
            .flatten()
            .map(|node| node.id());
        Selection {
            elements: self
                .html
                .select(&parsed)
                .filter(|element| Some(element.id()) != wrapper)
                .collect(),
        }
    }
}

impl fmt::Display for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let root = self.html.tree.root();
        let mut nodes = root.children();
        if self.fragment {
            // The fragment's own nodes, without the `html` element around
            // them.
            nodes = root
                .first_child()
                .expect("a parsed fragment has an `html` element")
                .children();
        }
        nodes.try_for_each(|node| write_node(f, node, 0))
    }
}

/// The elements a [`Document::select`] matched.
#[derive(Debug, Clone)]
pub struct Selection<'a> {
    elements: Vec<ElementRef<'a>>,
}

impl<'a> Selection<'a> {
    /// How many elements matched.
    pub fn len(&self) -> usize {
        self.elements.len()
    }

    /// Whether nothing matched.
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// The text of every matched element, concatenated in document order.
    pub fn text(&self) -> String {
        self.elements.iter().flat_map(|e| e.text()).collect()
    }

    /// The value of the attribute `name` on the first matched element, if
    /// anything matched and it has that attribute. A boolean attribute such
    /// as `checked` has the empty string as its value.
    pub fn attr(&self, name: &str) -> Option<&'a str> {
        self.elements.first().and_then(|e| e.value().attr(name))
    }

    /// The value of the attribute `name` on every matched element that has
    /// it, in document order, such as every link's `href` with
    /// `select("a").attrs("href")`.
    pub fn attrs(&self, name: &str) -> Vec<&'a str> {
        self.elements
            .iter()
            .filter_map(|e| e.value().attr(name))
            .collect()
    }
}

/// Elements with no content and no end tag.
const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

/// Elements whose whitespace is meaningful, written as they are.
const VERBATIM_ELEMENTS: &[&str] = &["pre", "textarea", "script", "style"];

const INDENT: &str = "  ";

fn write_node(f: &mut fmt::Formatter<'_>, node: NodeRef<'_, Node>, depth: usize) -> fmt::Result {
    let indent = INDENT.repeat(depth);
    match node.value() {
        Node::Doctype(doctype) => writeln!(f, "{indent}<!DOCTYPE {}>", doctype.name()),
        Node::Comment(comment) => writeln!(f, "{indent}<!--{}-->", &**comment),
        Node::Text(text) => match collapse(text) {
            Some(text) => writeln!(f, "{indent}{}", escape(&text, false)),
            None => Ok(()),
        },
        Node::Element(element) => {
            let name = element.name();
            let mut attrs: Vec<(&str, &str)> = element.attrs().collect();
            attrs.sort();
            let mut open = format!("<{name}");
            for (attr, value) in attrs {
                if value.is_empty() {
                    write!(open, " {attr}")?;
                } else {
                    write!(open, " {attr}=\"{}\"", escape(value, true))?;
                }
            }
            open.push('>');

            if VOID_ELEMENTS.contains(&name) {
                return writeln!(f, "{indent}{open}");
            }
            if VERBATIM_ELEMENTS.contains(&name) {
                let inner = ElementRef::wrap(node)
                    .expect("an element node wraps as an element")
                    .inner_html();
                return writeln!(f, "{indent}{open}{inner}</{name}>");
            }

            let children: Vec<NodeRef<'_, Node>> = node
                .children()
                .filter(|child| match child.value() {
                    Node::Text(text) => collapse(text).is_some(),
                    Node::Element(_) | Node::Comment(_) => true,
                    _ => false,
                })
                .collect();
            if let [only] = children.as_slice()
                && let Node::Text(text) = only.value()
            {
                let text = collapse(text).expect("empty text was filtered out");
                return writeln!(f, "{indent}{open}{}</{name}>", escape(&text, false));
            }
            if children.is_empty() {
                return writeln!(f, "{indent}{open}</{name}>");
            }
            writeln!(f, "{indent}{open}")?;
            for child in children {
                write_node(f, child, depth + 1)?;
            }
            writeln!(f, "{indent}</{name}>")
        }
        // The document root, fragments and processing instructions don't
        // appear inside a parsed document's tree.
        _ => Ok(()),
    }
}

/// `text` with runs of whitespace collapsed to one space and the ends
/// trimmed, or `None` if nothing is left.
fn collapse(text: &str) -> Option<String> {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!collapsed.is_empty()).then_some(collapsed)
}

fn escape(text: &str, in_attr: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' if !in_attr => out.push_str("&lt;"),
            '>' if !in_attr => out.push_str("&gt;"),
            '"' if in_attr => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}
