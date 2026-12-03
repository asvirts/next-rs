//! The traits the generated code calls a page or layout fn through. Their
//! arguments are optional, axum-style, so a static page needn't take a
//! `Params` it never reads (ADR-0004). Each may be sync or async: it returns a
//! `View` or a future of one, which `IntoView`'s marker tells apart.

use next_view::{AnyView, Children, IntoView};

/// Puts `$item`, a trait for page fns, under the `on_unimplemented`
/// diagnostic every page fn's error shares, with `$message` as its headline.
/// A diagnostic's parts must be literals, so a macro, not a const, shares
/// them between [`PageFn`] and the per-file traits [`__page_fn!`] declares.
#[doc(hidden)]
#[macro_export]
macro_rules! __page_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this `page` fn has the wrong signature",
            note = "a page.rs exports `pub fn page() -> impl View` or `pub fn page(params: Params) -> impl View`, either of which may be an `async fn`",
            note = "`Params` is the one in the page's folder module: `use super::Params;`",
            note = "a page that can fail returns `next::Result<impl View>` instead"
        )]
        $item
    };
}

/// [`__page_fn_diagnostic!`] for layout fns.
#[doc(hidden)]
#[macro_export]
macro_rules! __layout_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this `layout` fn has the wrong signature",
            note = "a layout.rs exports `pub fn layout(children: Children) -> impl View` or `pub fn layout(params: Params, children: Children) -> impl View`, either of which may be an `async fn`",
            note = "`Params` is the one in the layout's folder module: `use super::Params;`",
            note = "a layout that can fail returns `next::Result<impl View>` instead"
        )]
        $item
    };
}

/// Marks the impl for a fn that takes no `Params`.
#[doc(hidden)]
pub struct WithoutParams;

/// Marks the impl for a fn that takes its Segment's `Params`.
#[doc(hidden)]
pub struct WithParams;

crate::__page_fn_diagnostic! {
    "`{Self}` isn't a `page` fn that next.rs can call",
    /// A `page` fn: `page()` or `page(params)`, sync or async. `Args` tells
    /// the impls apart and is always inferred.
    pub trait PageFn<Params, Args> {
        /// Calls the page with its params.
        fn call(self, params: Params) -> AnyView;
    }
}

impl<F, P, V, M> PageFn<P, (WithoutParams, M)> for F
where
    F: FnOnce() -> V,
    V: IntoView<M>,
    V::View: Send + 'static,
{
    fn call(self, _: P) -> AnyView {
        AnyView::new(self().into_view())
    }
}

impl<F, P, V, M> PageFn<P, (WithParams, M)> for F
where
    F: FnOnce(P) -> V,
    V: IntoView<M>,
    V::View: Send + 'static,
{
    fn call(self, params: P) -> AnyView {
        AnyView::new(self(params).into_view())
    }
}

crate::__layout_fn_diagnostic! {
    "`{Self}` isn't a `layout` fn that next.rs can call",
    /// A `layout` fn: `layout(children)` or `layout(params, children)`, sync
    /// or async. `Args` tells the impls apart and is always inferred.
    pub trait LayoutFn<Params, Args> {
        /// Calls the layout with its params and the view it wraps.
        fn call(self, params: Params, children: Children) -> AnyView;
    }
}

impl<F, P, V, M> LayoutFn<P, (WithoutParams, M)> for F
where
    F: FnOnce(Children) -> V,
    V: IntoView<M>,
    V::View: Send + 'static,
{
    fn call(self, _: P, children: Children) -> AnyView {
        AnyView::new(self(children).into_view())
    }
}

impl<F, P, V, M> LayoutFn<P, (WithParams, M)> for F
where
    F: FnOnce(P, Children) -> V,
    V: IntoView<M>,
    V::View: Send + 'static,
{
    fn call(self, params: P, children: Children) -> AnyView {
        AnyView::new(self(params, children).into_view())
    }
}

/// Declares the module `$name` with a `call` fn that calls a page, which
/// takes the `Params` type `$params`, through [`PageFn`], under a trait whose
/// `on_unimplemented` message is `$message`. The generated code declares one
/// beside each page.rs, with a message that names the file, so a wrong
/// signature is reported against the Route file rather than only against
/// generated code. A diagnostic message must be a literal, which is why the
/// trait is declared once per file; [`__page_fn_diagnostic!`] gives it the
/// same label and notes as [`PageFn`].
#[doc(hidden)]
#[macro_export]
macro_rules! __page_fn {
    ($name:ident, $params:ty, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            $crate::__page_fn_diagnostic! {
                $message,
                pub trait Page<A>: $crate::__private::PageFn<$params, A> {}
            }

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
            $crate::__layout_fn_diagnostic! {
                $message,
                pub trait Layout<A>: $crate::__private::LayoutFn<$params, A> {}
            }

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
