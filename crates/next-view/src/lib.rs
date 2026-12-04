//! The [`View`] trait and the server-side HTML writer behind `rsx!`.
//!
//! Async pages, layouts and components render through a [`Render`], which
//! polls them all together and writes the document in order.
//!
//! This milestone has only the SSR writer. The hydrate walker for islands will
//! be generated from the same `rsx!` later, and must stay byte-exact with what
//! this writer produces.

#![warn(missing_docs)]

use std::fmt::Write as _;

mod error;
mod render;
pub mod stream;

pub use error::{__set_redacted, Error, Result};
use render::Slot;
pub use render::{
    AsyncView, Awaited, Chunk, Handler, IntoView, Pending, Ready, Render, Shell, catch_boundary,
    suspense,
};

/// The buffer a page is rendered into.
///
/// `rsx!` writes trusted markup with [`Html::raw`] and every dynamic value
/// through [`Html::text`] or an [`AttrValue`], which escape it.
///
/// The root layout's `head` and `body` are the framework's insertion points:
/// the writer remembers where they close, so the framework can add its own
/// markup there after the page has rendered (the dev reload script now; the
/// App stylesheet link, metadata and the JS loader later).
///
/// An async part of the page leaves a hole that its markup fills later; a
/// [`Render`] fills them all and returns the whole document.
#[derive(Default)]
pub struct Html {
    buf: String,
    /// Where the last `</head>` written as markup starts.
    head_end: Option<usize>,
    /// Where the last `</body>` written as markup starts.
    body_end: Option<usize>,
    /// The async parts and Suspense boundaries not stitched in yet, each
    /// with where it goes in `buf`.
    holes: Vec<(usize, Slot)>,
    /// The first error a view failed with, if any did, with how many holes
    /// came before it, so it can be ordered against failures in the holes.
    failure: Option<(usize, Error)>,
    /// The status of the first boundary in this markup, in document order,
    /// that caught something and shows its handler's view.
    caught: Option<u16>,
}

impl std::fmt::Debug for Html {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Html")
            .field("buf", &self.buf)
            .field("holes", &self.holes.len())
            .field("failure", &self.failure.as_ref().map(|(_, e)| e))
            .finish_non_exhaustive()
    }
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

    /// Inserts framework markup at `at`, a place in the markup written so
    /// far, keeping the insertion points on their closing tags.
    pub(crate) fn insert_raw(&mut self, at: usize, markup: &str) {
        self.insert(Some(at), markup);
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
        // A hole just before the closing tag stays before the new markup.
        for (point, _) in &mut self.holes {
            if *point > at {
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

    /// Records that a view failed with `error`. The render goes on, but the
    /// nearest Error boundary's view replaces this markup, or the framework
    /// answers with an error page if none catches it. Only the first
    /// failure, in document order, is kept, counting those in async parts
    /// where the part is placed.
    pub fn fail(&mut self, error: Error) {
        self.failure.get_or_insert((self.holes.len(), error));
    }

    /// The first error a view failed with, which the framework renders
    /// instead of the page.
    pub fn take_failure(&mut self) -> Option<Error> {
        self.failure.take().map(|(_, error)| error)
    }

    /// The status of the first boundary in this markup, in document order,
    /// that caught something and shows what its handler rendered in place of
    /// its content: 500 for an Error boundary, 404 for a not-found boundary.
    /// `None` if no boundary caught anything.
    pub fn caught_status(&self) -> Option<u16> {
        self.caught
    }

    /// The markup written so far, without the async parts still to fill in.
    pub fn as_str(&self) -> &str {
        &self.buf
    }

    /// Consumes the buffer and returns its markup, without the async parts
    /// still to fill in.
    pub fn into_string(self) -> String {
        self.buf
    }

    /// Consumes the buffer and splits its markup just before the root
    /// layout's `</body>`, or at the end if nothing closed a `body`: what a
    /// streamed document sends first, and what it sends last.
    pub fn split_at_body_end(mut self) -> (String, String) {
        let at = self.body_end.unwrap_or(self.buf.len());
        let tail = self.buf.split_off(at);
        (self.buf, tail)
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
/// text), `()`, `Option<V>`, `next::Result<V>` and [`AnyView`].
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

/// A fallible view, which is what a page, layout or component returning
/// `next::Result<impl View>` gives. An `Err` fails the render
/// ([`Html::fail`]) and writes nothing.
impl<V: View> View for Result<V> {
    fn render(self, out: &mut Html) {
        match self {
            Ok(view) => view.render(out),
            Err(error) => out.fail(error),
        }
    }
}

/// Markup that was rendered already, with any holes it left, written where
/// the view is placed. A view that borrows something can be rendered while
/// it's alive, and the markup placed later.
impl View for Html {
    fn render(self, out: &mut Html) {
        out.append(self);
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

/// An empty view, which is what a component's `children` are when the call
/// passes none.
impl Default for AnyView {
    fn default() -> Self {
        Self::new(())
    }
}

/// An `rsx!` block converts into an `AnyView`, so a `#[prop(into)]` view prop
/// takes one as is.
impl<F: FnOnce(&mut Html) + Send + 'static> From<ViewFn<F>> for AnyView {
    fn from(view: ViewFn<F>) -> Self {
        Self::new(view)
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

/// What `rsx!` expands to. Not for app code.
///
/// Every dynamic part of `rsx!` arrives here as an `FnOnce` closure, as
/// ADR-0002 requires: the native build renders once, so each closure runs
/// once, in document order, and may move the values it uses.
#[doc(hidden)]
pub mod __rsx {
    use std::fmt::{Display, Write as _};
    use std::marker::PhantomData;

    use super::{AttrValue, Html, View};

    /// Runs a control-flow operand: an `if` condition, a `for` iterator or a
    /// `match` scrutinee.
    pub fn eval<T>(f: impl FnOnce() -> T) -> T {
        f()
    }

    /// Writes `{expr}`.
    pub fn view<V: View>(out: &mut Html, f: impl FnOnce() -> V) {
        f().render(out);
    }

    /// Writes a format-string text node, escaped.
    pub fn text(out: &mut Html, f: impl FnOnce() -> String) {
        out.text(&f());
    }

    /// Writes `name: value`.
    pub fn attr<A: AttrValue>(out: &mut Html, name: &str, f: impl FnOnce() -> A) {
        f().write_attr(name, out);
    }

    /// Writes `dangerous_inner_html: value` as is.
    pub fn inner_html<H: Display>(out: &mut Html, f: impl FnOnce() -> H) {
        let _ = write!(out.buf, "{}", f());
    }

    /// A `#[component]`'s props struct, which `rsx!` fills through its
    /// builder.
    pub trait Props {
        /// The builder with every prop unset.
        type Builder;

        /// Starts building the props.
        fn builder() -> Self::Builder;
    }

    /// The props builder of the component `f`, found from its signature so
    /// `rsx!` needs only the component's name or path.
    pub fn props<P: Props, V>(_f: &impl FnOnce(P) -> V) -> P::Builder {
        P::builder()
    }

    /// A builder slot for the prop `Name` that the call hasn't set.
    pub struct Missing<Name>(PhantomData<Name>);

    impl<Name> Missing<Name> {
        /// The unset slot.
        pub const fn new() -> Self {
            Self(PhantomData)
        }
    }

    impl<Name> Default for Missing<Name> {
        fn default() -> Self {
            Self::new()
        }
    }

    /// A builder slot that holds a prop's value.
    pub struct Set<T>(pub T);

    /// A slot that must be set: a prop declared without `optional` or
    /// `default`. A call that misses one fails at `build()`, and the error
    /// names the slot's type, `Missing<prop_name>`.
    pub trait Required<T> {
        /// The prop's value.
        fn take(self) -> T;
    }

    impl<T> Required<T> for Set<T> {
        fn take(self) -> T {
            self.0
        }
    }

    /// A slot that falls back to a default when the call leaves it unset.
    pub trait OrDefault<T> {
        /// The prop's value, or `default()` if unset.
        fn or_else(self, default: impl FnOnce() -> T) -> T;
    }

    impl<T> OrDefault<T> for Set<T> {
        fn or_else(self, _: impl FnOnce() -> T) -> T {
            self.0
        }
    }

    impl<T, Name> OrDefault<T> for Missing<Name> {
        fn or_else(self, default: impl FnOnce() -> T) -> T {
            default()
        }
    }

    /// A component's props builder that takes HTML attributes named by a
    /// string, such as `"data-testid": ..`, and passes them through to an
    /// element, as `Link` does.
    #[diagnostic::on_unimplemented(
        message = "this component takes no attributes named by a string",
        label = "`{Self}` has no `\"name\": value` attributes",
        note = "a component's props are named by identifiers; string names are for HTML attributes on elements and on `Link`"
    )]
    pub trait Attributes: Sized {
        /// Adds the attribute `name`, written as on an element.
        fn attr<A: AttrValue>(self, name: &str, value: impl FnOnce() -> A) -> Self;
    }

    /// Converts a prop expression, which `rsx!` wraps in a closure, into the
    /// prop's declared type `T` (ADR-0002, decision 9 of #9).
    ///
    /// `Marker` lets several conversions coexist without overlapping. Today
    /// there is one, [`Once`]: a plain `T` prop is read once. Islands will add
    /// a second, for `Signal<T>` props that stay live.
    pub trait IntoProp<T, Marker> {
        /// The prop's value.
        fn into_prop(self) -> T;
    }

    /// The [`IntoProp`] marker for a plain prop, read once.
    pub struct Once;

    impl<T, F: FnOnce() -> T> IntoProp<T, Once> for F {
        fn into_prop(self) -> T {
            self()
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
