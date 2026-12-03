//! The [`View`] trait and the server-side HTML writer behind `rsx!`.
//!
//! This milestone has only the SSR writer. The hydrate walker for islands will
//! be generated from the same `rsx!` later, and must stay byte-exact with what
//! this writer produces.

#![warn(missing_docs)]

use std::fmt::Write as _;

/// The buffer a page is rendered into.
///
/// `rsx!` writes trusted markup with [`Html::raw`] and every dynamic value
/// through [`Html::text`] or an [`AttrValue`], which escape it.
///
/// The root layout's `head` and `body` are the framework's insertion points:
/// the writer remembers where they close, so the framework can add its own
/// markup there after the page has rendered (the dev reload script now; the
/// App stylesheet link, metadata and the JS loader later).
#[derive(Debug, Default)]
pub struct Html {
    buf: String,
    /// Where the last `</head>` written as markup starts.
    head_end: Option<usize>,
    /// Where the last `</body>` written as markup starts.
    body_end: Option<usize>,
}

impl Html {
    /// An empty buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes markup as is. Only the framework and `rsx!` call this, with
    /// markup they built themselves.
    pub fn raw(&mut self, markup: &str) {
        // Text and attribute values are escaped, so a closing tag can only
        // come from markup. The root layout's is the last one written.
        if let Some(i) = markup.rfind("</head>") {
            self.head_end = Some(self.buf.len() + i);
        }
        if let Some(i) = markup.rfind("</body>") {
            self.body_end = Some(self.buf.len() + i);
        }
        self.buf.push_str(markup);
    }

    /// Inserts framework markup just before the root layout's `</head>`, or
    /// at the end if nothing closed a `head`.
    pub fn insert_at_head_end(&mut self, markup: &str) {
        self.insert(self.head_end, markup);
    }

    /// Inserts framework markup just before the root layout's `</body>`, or
    /// at the end if nothing closed a `body`.
    pub fn insert_at_body_end(&mut self, markup: &str) {
        self.insert(self.body_end, markup);
    }

    fn insert(&mut self, at: Option<usize>, markup: &str) {
        let at = at.unwrap_or(self.buf.len());
        self.buf.insert_str(at, markup);
        // Keep the other insertion points pointing at their closing tags.
        for point in [&mut self.head_end, &mut self.body_end]
            .into_iter()
            .flatten()
        {
            if *point >= at {
                *point += markup.len();
            }
        }
    }

    /// Writes text content, escaping `&`, `<` and `>`.
    pub fn text(&mut self, text: &str) {
        escape_into(&mut self.buf, text, false);
    }

    /// Writes an attribute value's characters, escaping `&`, `<`, `>`, `"`
    /// and `'`. The caller writes the surrounding quotes.
    pub fn attr_text(&mut self, value: &str) {
        escape_into(&mut self.buf, value, true);
    }

    /// The markup written so far.
    pub fn as_str(&self) -> &str {
        &self.buf
    }

    /// Consumes the buffer and returns its markup.
    pub fn into_string(self) -> String {
        self.buf
    }
}

fn escape_into(out: &mut String, s: &str, attr: bool) {
    let mut last = 0;
    for (i, b) in s.bytes().enumerate() {
        let rep = match b {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' if attr => "&quot;",
            b'\'' if attr => "&#39;",
            _ => continue,
        };
        out.push_str(&s[last..i]);
        out.push_str(rep);
        last = i + 1;
    }
    out.push_str(&s[last..]);
}

/// Something that renders to HTML on the server.
///
/// Every `rsx!` block is a `View`, and so are strings and numbers (as escaped
/// text), `()`, `Option<V>` and [`AnyView`].
pub trait View {
    /// Writes this view's markup into `out`.
    fn render(self, out: &mut Html);
}

impl View for () {
    fn render(self, _: &mut Html) {}
}

impl View for &str {
    fn render(self, out: &mut Html) {
        out.text(self);
    }
}

impl View for String {
    fn render(self, out: &mut Html) {
        out.text(&self);
    }
}

impl View for &String {
    fn render(self, out: &mut Html) {
        out.text(self);
    }
}

impl View for char {
    fn render(self, out: &mut Html) {
        out.text(self.encode_utf8(&mut [0; 4]));
    }
}

macro_rules! display_views {
    ($($t:ty)*) => {$(
        impl View for $t {
            fn render(self, out: &mut Html) {
                // Numbers never contain characters that need escaping.
                let _ = write!(out.buf, "{self}");
            }
        }
    )*};
}
display_views!(i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64);

impl<V: View> View for Option<V> {
    fn render(self, out: &mut Html) {
        if let Some(v) = self {
            v.render(out);
        }
    }
}

/// A view made from a closure that writes markup. This is what `rsx!`
/// expands to.
pub struct ViewFn<F>(pub F);

impl<F: FnOnce(&mut Html)> View for ViewFn<F> {
    fn render(self, out: &mut Html) {
        (self.0)(out)
    }
}

/// A type-erased view that can be stored and sent across threads.
pub struct AnyView(Box<dyn FnOnce(&mut Html) + Send>);

impl AnyView {
    /// Erases a view's type.
    pub fn new(view: impl View + Send + 'static) -> Self {
        Self(Box::new(move |out| view.render(out)))
    }
}

impl View for AnyView {
    fn render(self, out: &mut Html) {
        (self.0)(out)
    }
}

impl std::fmt::Debug for AnyView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AnyView")
    }
}

/// The content a layout or component wraps, placed with `{children}`.
pub type Children = AnyView;

/// A value that can be written as an attribute: `name: value` in `rsx!`.
///
/// Strings and numbers write `name="value"`. `true` writes the bare name and
/// `false` writes nothing, as for boolean attributes like `disabled`. `None`
/// writes nothing.
pub trait AttrValue {
    /// Writes ` name="value"` (with its leading space), or nothing.
    fn write_attr(self, name: &str, out: &mut Html);
}

fn quoted(name: &str, value: &str, out: &mut Html) {
    out.raw(" ");
    out.raw(name);
    out.raw("=\"");
    out.attr_text(value);
    out.raw("\"");
}

impl AttrValue for &str {
    fn write_attr(self, name: &str, out: &mut Html) {
        quoted(name, self, out);
    }
}

impl AttrValue for String {
    fn write_attr(self, name: &str, out: &mut Html) {
        quoted(name, &self, out);
    }
}

impl AttrValue for &String {
    fn write_attr(self, name: &str, out: &mut Html) {
        quoted(name, self, out);
    }
}

impl AttrValue for bool {
    fn write_attr(self, name: &str, out: &mut Html) {
        if self {
            out.raw(" ");
            out.raw(name);
        }
    }
}

macro_rules! display_attrs {
    ($($t:ty)*) => {$(
        impl AttrValue for $t {
            fn write_attr(self, name: &str, out: &mut Html) {
                quoted(name, &self.to_string(), out);
            }
        }
    )*};
}
display_attrs!(char i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64);

impl<T: AttrValue> AttrValue for Option<T> {
    fn write_attr(self, name: &str, out: &mut Html) {
        if let Some(v) = self {
            v.write_attr(name, out);
        }
    }
}

/// Renders a view to a string.
pub fn render_to_string(view: impl View) -> String {
    let mut out = Html::new();
    view.render(&mut out);
    out.into_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_escaped() {
        assert_eq!(
            render_to_string("a < b & c > d \"q\""),
            "a &lt; b &amp; c &gt; d \"q\""
        );
    }

    #[test]
    fn attribute_values_are_escaped() {
        let mut out = Html::new();
        "x\"><script>'".write_attr("title", &mut out);
        assert_eq!(out.as_str(), r#" title="x&quot;&gt;&lt;script&gt;&#39;""#);
    }

    #[test]
    fn framework_markup_goes_at_the_end_of_the_root_layouts_head_and_body() {
        let mut out = Html::new();
        out.raw("<!DOCTYPE html><html><head><title>");
        out.text("</head></body>");
        out.raw("</title></head><body><main>");
        out.raw("</main></body></html>");
        out.insert_at_body_end("<script></script>");
        out.insert_at_head_end("<link>");
        assert_eq!(
            out.as_str(),
            "<!DOCTYPE html><html><head><title>&lt;/head&gt;&lt;/body&gt;</title><link></head>\
             <body><main></main><script></script></body></html>"
        );
    }

    #[test]
    fn without_a_body_framework_markup_goes_at_the_end() {
        let mut out = Html::new();
        out.raw("<p>hi</p>");
        out.insert_at_body_end("<script></script>");
        assert_eq!(out.as_str(), "<p>hi</p><script></script>");
    }

    #[test]
    fn boolean_and_optional_attributes() {
        let mut out = Html::new();
        true.write_attr("disabled", &mut out);
        false.write_attr("hidden", &mut out);
        None::<&str>.write_attr("id", &mut out);
        assert_eq!(out.as_str(), " disabled");
    }
}
