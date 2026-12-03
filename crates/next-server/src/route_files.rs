//! The traits the generated code calls a page or layout fn through. Their
//! arguments are optional, axum-style, so a static page needn't take a
//! `Params` it never reads (ADR-0004).

use next_view::{AnyView, Children, View};

/// Marks the impl for a fn that takes no `Params`.
#[doc(hidden)]
pub struct WithoutParams;

/// Marks the impl for a fn that takes its Segment's `Params`.
#[doc(hidden)]
pub struct WithParams;

/// A `page` fn: `page()` or `page(params)`. `Args` tells the two impls apart
/// and is always inferred.
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't a `page` fn that next.rs can call",
    label = "this `page` fn has the wrong signature",
    note = "a page.rs exports `pub fn page() -> impl View` or `pub fn page(params: Params) -> impl View`",
    note = "`Params` is the one in the page's folder module: `use super::Params;`",
    note = "a page that can fail returns `next::Result<impl View>` instead"
)]
pub trait PageFn<Params, Args> {
    /// Calls the page with its params.
    fn call(self, params: Params) -> AnyView;
}

impl<F, P, V> PageFn<P, WithoutParams> for F
where
    F: FnOnce() -> V,
    V: View + Send + 'static,
{
    fn call(self, _: P) -> AnyView {
        AnyView::new(self())
    }
}

impl<F, P, V> PageFn<P, WithParams> for F
where
    F: FnOnce(P) -> V,
    V: View + Send + 'static,
{
    fn call(self, params: P) -> AnyView {
        AnyView::new(self(params))
    }
}

/// A `layout` fn: `layout(children)` or `layout(params, children)`. `Args`
/// tells the two impls apart and is always inferred.
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't a `layout` fn that next.rs can call",
    label = "this `layout` fn has the wrong signature",
    note = "a layout.rs exports `pub fn layout(children: Children) -> impl View` or `pub fn layout(params: Params, children: Children) -> impl View`",
    note = "`Params` is the one in the layout's folder module: `use super::Params;`",
    note = "a layout that can fail returns `next::Result<impl View>` instead"
)]
pub trait LayoutFn<Params, Args> {
    /// Calls the layout with its params and the view it wraps.
    fn call(self, params: Params, children: Children) -> AnyView;
}

impl<F, P, V> LayoutFn<P, WithoutParams> for F
where
    F: FnOnce(Children) -> V,
    V: View + Send + 'static,
{
    fn call(self, _: P, children: Children) -> AnyView {
        AnyView::new(self(children))
    }
}

impl<F, P, V> LayoutFn<P, WithParams> for F
where
    F: FnOnce(P, Children) -> V,
    V: View + Send + 'static,
{
    fn call(self, params: P, children: Children) -> AnyView {
        AnyView::new(self(params, children))
    }
}

/// Declares the module `$name` with a `call` fn that calls a page, which
/// takes the `Params` type `$params`, through [`PageFn`], under a trait whose
/// `on_unimplemented` message is `$message`. The generated code declares one
/// beside each page.rs, with a message that names the file, so a wrong
/// signature is reported against the Route file rather than only against
/// generated code. A diagnostic message must be a literal, which is why the
/// trait is declared once per file.
#[doc(hidden)]
#[macro_export]
macro_rules! __page_fn {
    ($name:ident, $params:ty, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            #[diagnostic::on_unimplemented(
                message = $message,
                label = "this `page` fn has the wrong signature",
                note = "a page.rs exports `pub fn page() -> impl View` or `pub fn page(params: Params) -> impl View`",
                note = "`Params` is the one in the page's folder module: `use super::Params;`",
                note = "a page that can fail returns `next::Result<impl View>` instead"
            )]
            pub trait Page<A>: $crate::__private::PageFn<$params, A> {}

            impl<F: $crate::__private::PageFn<$params, A>, A> Page<A> for F {}

            /// Calls `page` with its params.
            pub fn call<F: Page<A>, A>(page: F, params: $params) -> $crate::__private::AnyView {
                $crate::__private::PageFn::call(page, params)
            }
        }
    };
}

/// [`__page_fn!`] for a layout: declares the module `$name` with a `call` fn
/// that calls a layout, which takes the `Params` type `$params`, through
/// [`LayoutFn`], under a trait whose `on_unimplemented` message is `$message`.
#[doc(hidden)]
#[macro_export]
macro_rules! __layout_fn {
    ($name:ident, $params:ty, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            #[diagnostic::on_unimplemented(
                message = $message,
                label = "this `layout` fn has the wrong signature",
                note = "a layout.rs exports `pub fn layout(children: Children) -> impl View` or `pub fn layout(params: Params, children: Children) -> impl View`",
                note = "`Params` is the one in the layout's folder module: `use super::Params;`",
                note = "a layout that can fail returns `next::Result<impl View>` instead"
            )]
            pub trait Layout<A>: $crate::__private::LayoutFn<$params, A> {}

            impl<F: $crate::__private::LayoutFn<$params, A>, A> Layout<A> for F {}

            /// Calls `layout` with its params and the view it wraps.
            pub fn call<F: Layout<A>, A>(
                layout: F,
                params: $params,
                children: $crate::__private::Children,
            ) -> $crate::__private::AnyView {
                $crate::__private::LayoutFn::call(layout, params, children)
            }
        }
    };
}
