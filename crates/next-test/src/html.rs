//! Parsed HTML documents with CSS-selector queries.

use scraper::{ElementRef, Html, Selector};

/// A parsed HTML document.
#[derive(Debug, Clone)]
pub struct Document {
    html: Html,
}

impl Document {
    /// Parses `source` as a whole HTML document.
    pub fn parse(source: &str) -> Self {
        Self {
            html: Html::parse_document(source),
        }
    }

    /// The elements matching the CSS `selector`, in document order. Panics if
    /// the selector is invalid.
    pub fn select(&self, selector: &str) -> Selection<'_> {
        let parsed = Selector::parse(selector)
            .unwrap_or_else(|e| panic!("invalid selector `{selector}`: {e}"));
        Selection {
            elements: self.html.select(&parsed).collect(),
        }
    }
}

/// The elements a [`Document::select`] matched.
#[derive(Debug, Clone)]
pub struct Selection<'a> {
    elements: Vec<ElementRef<'a>>,
}

impl Selection<'_> {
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
}
