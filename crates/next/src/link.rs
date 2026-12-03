//! [`Link`]: a typed anchor to one of the app's pages.

use next_server::{Href, IntoHref};
use next_view::__rsx::{Missing, Props, Required, Set};
use next_view::{AttrValue, Children, Html, View, ViewFn};

/// A link to one of the app's pages, rendered as a plain `<a href>`.
///
/// `href` takes a `Route` or an [`Href`], so a link to a page that doesn't
/// exist is a compile error:
///
/// ```ignore
/// rsx! {
///     Link { href: Route::BlogSlug { slug: "hello".into() }, class: "post", "Hello" }
///     Link { href: Route::Search.query([("q", "rust")]).hash("results"), "Search" }
/// }
/// ```
///
/// renders `<a href="/blog/hello" class="post">Hello</a>` and
/// `<a href="/search?q=rust#results">Search</a>`. Every other attribute and
/// the children pass through to the anchor, in the order they're written.
/// HTML attributes are written as on an element (`class`, `aria_current`,
/// `r#type`), and any other attribute, such as `data-*`, by its name as a
/// string: `"data-testid": "nav"`.
///
/// External links use `a { href: .. }`. There's no client router yet, so
/// following a `Link` is a full page load.
#[allow(non_snake_case)]
pub fn Link(props: LinkProps) -> impl View {
    let LinkProps {
        href,
        attrs,
        children,
    } = props;
    ViewFn(move |out: &mut Html| {
        out.raw("<a");
        href.to_string().write_attr("href", out);
        out.raw(&attrs);
        out.raw(">");
        children.render(out);
        out.raw("</a>");
    })
}

/// The props of [`Link`], which `rsx!` builds.
#[doc(hidden)]
pub struct LinkProps {
    href: Href,
    /// The other attributes, already written as ` name="value"`.
    attrs: String,
    children: Children,
}

/// Names for [`Link`]'s props, so a missing `href`'s error names it.
#[doc(hidden)]
#[allow(non_camel_case_types, non_snake_case)]
pub mod __LinkProps {
    /// `href`.
    pub struct href;
}

/// The builder `rsx!` fills for a [`Link`]. `H` records whether `href` is
/// set.
#[doc(hidden)]
pub struct LinkPropsBuilder<H> {
    href: H,
    attrs: Html,
    children: Children,
}

impl Props for LinkProps {
    type Builder = LinkPropsBuilder<Missing<__LinkProps::href>>;

    fn builder() -> Self::Builder {
        LinkPropsBuilder {
            href: Missing::new(),
            attrs: Html::new(),
            children: Children::default(),
        }
    }
}

impl<H> LinkPropsBuilder<H> {
    /// The page to link to: a `Route`, or an [`Href`] from a Route's
    /// `.query(..)` or `.hash(..)`.
    pub fn href<T: IntoHref>(self, value: impl FnOnce() -> T) -> LinkPropsBuilder<Set<Href>> {
        LinkPropsBuilder {
            href: Set(value().into_href()),
            attrs: self.attrs,
            children: self.children,
        }
    }

    /// The anchor's content.
    pub fn children<C: Into<Children>>(mut self, value: impl FnOnce() -> C) -> Self {
        self.children = value().into();
        self
    }

    fn push_attr<A: AttrValue>(mut self, name: &str, value: impl FnOnce() -> A) -> Self {
        value().write_attr(name, &mut self.attrs);
        self
    }
}

impl<H: Required<Href>> LinkPropsBuilder<H> {
    /// The finished props.
    pub fn build(self) -> LinkProps {
        LinkProps {
            href: self.href.take(),
            attrs: self.attrs.into_string(),
            children: self.children,
        }
    }
}

/// An attribute named by a string, such as `"data-testid": ..`.
impl<H> next_view::__rsx::Attributes for LinkPropsBuilder<H> {
    fn attr<A: AttrValue>(self, name: &str, value: impl FnOnce() -> A) -> Self {
        self.push_attr(name, value)
    }
}

/// A setter for each HTML attribute an `<a>` takes, named as `rsx!` writes it
/// on an element.
macro_rules! attributes {
    ($($method:ident => $name:literal,)*) => {
        impl<H> LinkPropsBuilder<H> {
            $(
                #[doc = concat!("The anchor's `", $name, "` attribute.")]
                pub fn $method<A: AttrValue>(self, value: impl FnOnce() -> A) -> Self {
                    self.push_attr($name, value)
                }
            )*
        }
    };
}

attributes! {
    // The anchor's own attributes, less `href`.
    download => "download",
    hreflang => "hreflang",
    ping => "ping",
    referrerpolicy => "referrerpolicy",
    rel => "rel",
    target => "target",
    r#type => "type",
    // Global attributes.
    accesskey => "accesskey",
    autocapitalize => "autocapitalize",
    autofocus => "autofocus",
    class => "class",
    contenteditable => "contenteditable",
    dir => "dir",
    draggable => "draggable",
    enterkeyhint => "enterkeyhint",
    hidden => "hidden",
    id => "id",
    inert => "inert",
    inputmode => "inputmode",
    is => "is",
    itemid => "itemid",
    itemprop => "itemprop",
    itemref => "itemref",
    itemscope => "itemscope",
    itemtype => "itemtype",
    lang => "lang",
    nonce => "nonce",
    part => "part",
    popover => "popover",
    role => "role",
    slot => "slot",
    spellcheck => "spellcheck",
    style => "style",
    tabindex => "tabindex",
    title => "title",
    translate => "translate",
    // ARIA attributes (WAI-ARIA 1.2).
    aria_activedescendant => "aria-activedescendant",
    aria_atomic => "aria-atomic",
    aria_autocomplete => "aria-autocomplete",
    aria_braillelabel => "aria-braillelabel",
    aria_brailleroledescription => "aria-brailleroledescription",
    aria_busy => "aria-busy",
    aria_checked => "aria-checked",
    aria_colcount => "aria-colcount",
    aria_colindex => "aria-colindex",
    aria_colindextext => "aria-colindextext",
    aria_colspan => "aria-colspan",
    aria_controls => "aria-controls",
    aria_current => "aria-current",
    aria_describedby => "aria-describedby",
    aria_description => "aria-description",
    aria_details => "aria-details",
    aria_disabled => "aria-disabled",
    aria_errormessage => "aria-errormessage",
    aria_expanded => "aria-expanded",
    aria_flowto => "aria-flowto",
    aria_haspopup => "aria-haspopup",
    aria_hidden => "aria-hidden",
    aria_invalid => "aria-invalid",
    aria_keyshortcuts => "aria-keyshortcuts",
    aria_label => "aria-label",
    aria_labelledby => "aria-labelledby",
    aria_level => "aria-level",
    aria_live => "aria-live",
    aria_modal => "aria-modal",
    aria_multiline => "aria-multiline",
    aria_multiselectable => "aria-multiselectable",
    aria_orientation => "aria-orientation",
    aria_owns => "aria-owns",
    aria_placeholder => "aria-placeholder",
    aria_posinset => "aria-posinset",
    aria_pressed => "aria-pressed",
    aria_readonly => "aria-readonly",
    aria_relevant => "aria-relevant",
    aria_required => "aria-required",
    aria_roledescription => "aria-roledescription",
    aria_rowcount => "aria-rowcount",
    aria_rowindex => "aria-rowindex",
    aria_rowindextext => "aria-rowindextext",
    aria_rowspan => "aria-rowspan",
    aria_selected => "aria-selected",
    aria_setsize => "aria-setsize",
    aria_sort => "aria-sort",
    aria_valuemax => "aria-valuemax",
    aria_valuemin => "aria-valuemin",
    aria_valuenow => "aria-valuenow",
    aria_valuetext => "aria-valuetext",
}
