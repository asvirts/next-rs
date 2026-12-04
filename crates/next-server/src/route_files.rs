//! The traits the generated code calls a Route file's fn through. Their
//! arguments are optional, axum-style, so a static page needn't take a
//! `Params` it never reads (ADR-0004). Each may be sync or async: it returns a
//! `View` or a future of one, which `IntoView`'s marker tells apart.
//!
//! The boundaries a Segment's Route files declare are built here too, for
//! [`Parts`](crate::parts::Parts) to start.

use std::future::Future;
use std::pin::Pin;

use http::StatusCode;
use next_view::{AnyView, AsyncView, Awaited, Children, Error, Html, IntoView, Ready, View};

use crate::instrumentation::RouteType;
use crate::parts::Cut;
use crate::{Forbidden, Metadata, NotFound, Unauthorized, failure, outcome};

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

/// [`__page_fn_diagnostic!`] for loading fns.
#[doc(hidden)]
#[macro_export]
macro_rules! __loading_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this `loading` fn has the wrong signature",
            note = "a loading.rs exports `pub fn loading() -> impl View`, which may be an `async fn`",
            note = "a loading state takes no `Params`, as in Next",
            note = "a loading state that can fail returns `next::Result<impl View>` instead"
        )]
        $item
    };
}

/// [`__page_fn_diagnostic!`] for error fns.
#[doc(hidden)]
#[macro_export]
macro_rules! __error_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this `error` fn has the wrong signature",
            note = "an error.rs exports `pub fn error(error: &next::Error) -> impl View`, which may be an `async fn`",
            note = "it borrows the error, and may hold it across an `.await`; it takes no `Params`, as in Next",
            note = "an error page that can fail returns `next::Result<impl View>` instead"
        )]
        $item
    };
}

/// [`__page_fn_diagnostic!`] for not-found fns.
#[doc(hidden)]
#[macro_export]
macro_rules! __not_found_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this `not_found` fn has the wrong signature",
            note = "a not_found.rs exports `pub fn not_found() -> impl View`, which may be an `async fn`",
            note = "a not-found page takes no `Params`, as in Next",
            note = "a not-found page that can fail returns `next::Result<impl View>` instead"
        )]
        $item
    };
}

/// [`__page_fn_diagnostic!`] for forbidden fns.
#[doc(hidden)]
#[macro_export]
macro_rules! __forbidden_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this `forbidden` fn has the wrong signature",
            note = "a forbidden.rs exports `pub fn forbidden() -> impl View`, which may be an `async fn`",
            note = "a forbidden page takes no `Params`, as in Next",
            note = "a forbidden page that can fail returns `next::Result<impl View>` instead"
        )]
        $item
    };
}

/// [`__page_fn_diagnostic!`] for unauthorized fns.
#[doc(hidden)]
#[macro_export]
macro_rules! __unauthorized_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this `unauthorized` fn has the wrong signature",
            note = "an unauthorized.rs exports `pub fn unauthorized() -> impl View`, which may be an `async fn`",
            note = "an unauthorized page takes no `Params`, as in Next",
            note = "an unauthorized page that can fail returns `next::Result<impl View>` instead"
        )]
        $item
    };
}

/// [`__page_fn_diagnostic!`] for global error fns.
#[doc(hidden)]
#[macro_export]
macro_rules! __global_error_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this `global_error` fn has the wrong signature",
            note = "a global_error.rs exports `pub fn global_error(error: &next::Error) -> impl View`, which may be an `async fn`",
            note = "it replaces the root layout, so its view renders `html` and `body` itself",
            note = "it borrows the error, and may hold it across an `.await`; it takes no `Params`, as in Next",
            note = "a global error page that can fail returns `next::Result<impl View>` instead"
        )]
        $item
    };
}

/// [`__page_fn_diagnostic!`] for metadata fns.
#[doc(hidden)]
#[macro_export]
macro_rules! __metadata_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this `metadata` fn has the wrong signature",
            note = "a layout.rs or page.rs may export `pub fn metadata() -> Metadata` or `pub fn metadata(params: Params) -> Metadata`, either of which may be an `async fn`",
            note = "`Params` is the one in the file's folder module: `use super::Params;`",
            note = "metadata that can fail returns `next::Result<Metadata>` instead"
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

/// The future of a layout's or page's [`Metadata`], boxed.
pub type MetadataFuture = Pin<Box<dyn Future<Output = Result<Metadata, Error>> + Send>>;

/// What a `metadata` fn returns: [`Metadata`] or `next::Result<Metadata>`,
/// or a future of either. `Marker` keeps the impls apart.
pub trait IntoMetadata<Marker> {
    /// Its metadata, to be awaited.
    fn into_future(self) -> MetadataFuture;
}

/// The [`IntoMetadata`] marker for `Result<Metadata>`.
#[doc(hidden)]
pub struct Fallible;

/// The [`IntoMetadata`] marker for a future of `Result<Metadata>`.
#[doc(hidden)]
pub struct AwaitedFallible;

impl IntoMetadata<Ready> for Metadata {
    fn into_future(self) -> MetadataFuture {
        Box::pin(std::future::ready(Ok(self)))
    }
}

impl IntoMetadata<Fallible> for Result<Metadata, Error> {
    fn into_future(self) -> MetadataFuture {
        Box::pin(std::future::ready(self))
    }
}

impl<F> IntoMetadata<Awaited> for F
where
    F: Future<Output = Metadata> + Send + 'static,
{
    fn into_future(self) -> MetadataFuture {
        Box::pin(async move { Ok(self.await) })
    }
}

impl<F> IntoMetadata<AwaitedFallible> for F
where
    F: Future<Output = Result<Metadata, Error>> + Send + 'static,
{
    fn into_future(self) -> MetadataFuture {
        Box::pin(self)
    }
}

/// What the generated code finds for `metadata` in a layout.rs or page.rs
/// that doesn't export one: the optional export's default (ADR-0004).
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct NoMetadata;

/// The default `metadata` that a layout.rs's or page.rs's own export
/// shadows: the generated code globs this module in, then the Route file's
/// module in an inner block.
#[doc(hidden)]
pub mod no_metadata {
    /// No `metadata` export.
    #[allow(non_upper_case_globals)]
    pub const metadata: super::NoMetadata = super::NoMetadata;
}

crate::__metadata_fn_diagnostic! {
    "`{Self}` isn't a `metadata` fn that next.rs can call",
    /// A `metadata` fn: `metadata()` or `metadata(params)`, sync or async, or
    /// [`NoMetadata`] for a Route file without one. `Args` tells the impls
    /// apart and is always inferred.
    pub trait MetadataFn<Params, Args> {
        /// Calls it with its params: `None` if there's no `metadata` export.
        fn call(self, params: Params) -> Option<MetadataFuture>;
    }
}

impl<P> MetadataFn<P, NoMetadata> for NoMetadata {
    fn call(self, _: P) -> Option<MetadataFuture> {
        None
    }
}

impl<F, P, R, M> MetadataFn<P, (WithoutParams, M)> for F
where
    F: FnOnce() -> R,
    R: IntoMetadata<M>,
{
    fn call(self, _: P) -> Option<MetadataFuture> {
        Some(self().into_future())
    }
}

impl<F, P, R, M> MetadataFn<P, (WithParams, M)> for F
where
    F: FnOnce(P) -> R,
    R: IntoMetadata<M>,
{
    fn call(self, params: P) -> Option<MetadataFuture> {
        Some(self(params).into_future())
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

crate::__loading_fn_diagnostic! {
    "`{Self}` isn't a `loading` fn that next.rs can call",
    /// A `loading` fn: `loading()`, sync or async. `Args` tells the impls
    /// apart and is always inferred.
    pub trait LoadingFn<Args> {
        /// Calls the loading fn.
        fn call(self) -> AnyView;
    }
}

// One impl each for sync and async fns, rather than one over `IntoView`'s
// marker: with two candidates, a fn that takes arguments gets the
// `on_unimplemented` message above, not rustc's own arity error.
impl<F, V> LoadingFn<Ready> for F
where
    F: FnOnce() -> V,
    V: IntoView<Ready>,
    V::View: Send + 'static,
{
    fn call(self) -> AnyView {
        AnyView::new(self().into_view())
    }
}

impl<F, V> LoadingFn<Awaited> for F
where
    F: FnOnce() -> V,
    V: IntoView<Awaited>,
    V::View: Send + 'static,
{
    fn call(self) -> AnyView {
        AnyView::new(self().into_view())
    }
}

crate::__not_found_fn_diagnostic! {
    "`{Self}` isn't a `not_found` fn that next.rs can call",
    /// A `not_found` fn: `not_found()`, sync or async. `Args` tells the impls
    /// apart and is always inferred.
    pub trait NotFoundFn<Args> {
        /// Calls the not-found fn.
        fn call(self) -> AnyView;
    }
}

// As for `LoadingFn`, one impl each for sync and async fns.
impl<F, V> NotFoundFn<Ready> for F
where
    F: FnOnce() -> V,
    V: IntoView<Ready>,
    V::View: Send + 'static,
{
    fn call(self) -> AnyView {
        AnyView::new(self().into_view())
    }
}

impl<F, V> NotFoundFn<Awaited> for F
where
    F: FnOnce() -> V,
    V: IntoView<Awaited>,
    V::View: Send + 'static,
{
    fn call(self) -> AnyView {
        AnyView::new(self().into_view())
    }
}

crate::__forbidden_fn_diagnostic! {
    "`{Self}` isn't a `forbidden` fn that next.rs can call",
    /// A `forbidden` fn: `forbidden()`, sync or async. `Args` tells the impls
    /// apart and is always inferred.
    pub trait ForbiddenFn<Args> {
        /// Calls the forbidden fn.
        fn call(self) -> AnyView;
    }
}

// As for `LoadingFn`, one impl each for sync and async fns.
impl<F, V> ForbiddenFn<Ready> for F
where
    F: FnOnce() -> V,
    V: IntoView<Ready>,
    V::View: Send + 'static,
{
    fn call(self) -> AnyView {
        AnyView::new(self().into_view())
    }
}

impl<F, V> ForbiddenFn<Awaited> for F
where
    F: FnOnce() -> V,
    V: IntoView<Awaited>,
    V::View: Send + 'static,
{
    fn call(self) -> AnyView {
        AnyView::new(self().into_view())
    }
}

crate::__unauthorized_fn_diagnostic! {
    "`{Self}` isn't an `unauthorized` fn that next.rs can call",
    /// An `unauthorized` fn: `unauthorized()`, sync or async. `Args` tells
    /// the impls apart and is always inferred.
    pub trait UnauthorizedFn<Args> {
        /// Calls the unauthorized fn.
        fn call(self) -> AnyView;
    }
}

// As for `LoadingFn`, one impl each for sync and async fns.
impl<F, V> UnauthorizedFn<Ready> for F
where
    F: FnOnce() -> V,
    V: IntoView<Ready>,
    V::View: Send + 'static,
{
    fn call(self) -> AnyView {
        AnyView::new(self().into_view())
    }
}

impl<F, V> UnauthorizedFn<Awaited> for F
where
    F: FnOnce() -> V,
    V: IntoView<Awaited>,
    V::View: Send + 'static,
{
    fn call(self) -> AnyView {
        AnyView::new(self().into_view())
    }
}

crate::__error_fn_diagnostic! {
    "`{Self}` isn't an `error` fn that next.rs can call",
    /// An `error` fn: `error(&error)`, sync or async. `Args` tells the impls
    /// apart and is always inferred.
    pub trait ErrorFn<Args> {
        /// Calls the error fn with the error it handles, which lives as long
        /// as the view, or the future of one, that it returns needs it.
        fn call(self, error: Error) -> AnyView;
    }
}

/// A sync `error` fn, called with the error borrowed for `'a`. Its view may
/// borrow the error too. A trait rather than an `Fn` bound, so the view's
/// type can depend on `'a`.
#[doc(hidden)]
pub trait SyncErrorFn<'a> {
    /// What it returns.
    type View: View;

    /// Calls it.
    fn call(self, error: &'a Error) -> Self::View;
}

impl<'a, F, V> SyncErrorFn<'a> for F
where
    F: FnOnce(&'a Error) -> V,
    V: View,
{
    type View = V;

    fn call(self, error: &'a Error) -> V {
        self(error)
    }
}

/// [`SyncErrorFn`] for an `async fn error`, whose future may hold the
/// borrowed error across an `.await`.
#[doc(hidden)]
pub trait AsyncErrorFn<'a> {
    /// The future it returns.
    type Future: Future<Output = Self::View> + Send;
    /// What the future gives.
    type View: View;

    /// Calls it.
    fn call(self, error: &'a Error) -> Self::Future;
}

impl<'a, F, Fut> AsyncErrorFn<'a> for F
where
    F: FnOnce(&'a Error) -> Fut,
    Fut: Future + Send,
    Fut::Output: View,
{
    type Future = Fut;
    type View = Fut::Output;

    fn call(self, error: &'a Error) -> Fut {
        self(error)
    }
}

// As for `LoadingFn`, one impl each for sync and async fns.
impl<F> ErrorFn<Ready> for F
where
    F: for<'a> SyncErrorFn<'a> + Send + 'static,
{
    fn call(self, error: Error) -> AnyView {
        AnyView::new(next_view::ViewFn(move |out: &mut Html| {
            SyncErrorFn::call(self, &error).render(out);
        }))
    }
}

impl<F> ErrorFn<Awaited> for F
where
    F: for<'a> AsyncErrorFn<'a> + Send + 'static,
{
    fn call(self, error: Error) -> AnyView {
        AnyView::new(AsyncView::new(async move {
            // The view may borrow the error, so it's rendered here, while
            // the error is alive, and its markup placed later.
            let view = AsyncErrorFn::call(self, &error).await;
            let mut html = Html::new();
            view.render(&mut html);
            html
        }))
    }
}

/// A Segment's Error boundary around `children`, its page or the next
/// Segment's layout and everything below it. If anything in them fails,
/// `error`, which calls the Segment's `error.rs`, renders in their place.
/// It sits inside the Segment's own layout, so the layout's own failure goes
/// to the boundary above, as in Next.
///
/// NotFound, Forbidden, Unauthorized and Redirect go past it (ADR-0006).
/// Every failure it catches is logged with its digest and given to the
/// app's `on_request_error`, which runs to completion before `error` renders.
pub(crate) fn error_boundary(
    error: impl FnOnce(Error) -> AnyView + Send + 'static,
    children: Children,
    cut: Cut,
) -> AnyView {
    // A handler is called again only until it handles a failure.
    let mut error = Some(error);
    AnyView::new(next_view::catch_boundary(
        StatusCode::INTERNAL_SERVER_ERROR.as_u16(),
        Box::new(move |caught: Error| {
            let Some(error) = error.take_if(|_| outcome::is_failure(&caught)) else {
                return Err(caught);
            };
            failure::caught(&caught);
            cut.record();
            if !failure::app_hears() {
                return Ok(error(caught));
            }
            Ok(AnyView::new(AsyncView::new(async move {
                failure::tell_app(&caught, RouteType::Render).await;
                error(caught)
            })))
        }),
        children,
    ))
}

/// A Segment's not-found boundary around `children`, its page or the next
/// Segment's layout and everything below it. If anything in them returns
/// NotFound, `not_found`, which calls the Segment's `not_found.rs`, renders
/// in their place, and a Shell showing it answers 404. It sits inside the
/// Segment's loading boundary, and so inside its own layout, whose NotFound
/// goes to the boundary above, as in Next.
///
/// Failures and Redirects go past it. NotFound isn't a failure, so nothing
/// is logged.
pub(crate) fn not_found_boundary(
    not_found: impl FnOnce() -> AnyView + Send + 'static,
    children: Children,
    cut: Cut,
) -> AnyView {
    outcome_boundary::<NotFound>(StatusCode::NOT_FOUND, not_found, children, cut)
}

/// A Segment's forbidden boundary around `children`: if anything in them
/// returns Forbidden, `forbidden`, which calls the Segment's `forbidden.rs`,
/// renders in their place, and a Shell showing it answers 403. It sits where
/// the not-found boundary does, and lets everything else past, as that does.
pub(crate) fn forbidden_boundary(
    forbidden: impl FnOnce() -> AnyView + Send + 'static,
    children: Children,
    cut: Cut,
) -> AnyView {
    outcome_boundary::<Forbidden>(StatusCode::FORBIDDEN, forbidden, children, cut)
}

/// A Segment's unauthorized boundary around `children`: if anything in them
/// returns Unauthorized, `unauthorized`, which calls the Segment's
/// `unauthorized.rs`, renders in their place, and a Shell showing it answers
/// 401. It sits where the not-found boundary does, and lets everything else
/// past, as that does.
pub(crate) fn unauthorized_boundary(
    unauthorized: impl FnOnce() -> AnyView + Send + 'static,
    children: Children,
    cut: Cut,
) -> AnyView {
    outcome_boundary::<Unauthorized>(StatusCode::UNAUTHORIZED, unauthorized, children, cut)
}

/// The boundary a Route file for the outcome `O` (NotFound, Forbidden or
/// Unauthorized) puts around `children`: `view` replaces them if anything in
/// them returns `O`, and a Shell showing it answers `status`. Everything else
/// goes past it to the boundary above. Once it handles one, `cut` records
/// what it replaced, as every boundary's does.
fn outcome_boundary<O: std::error::Error + 'static>(
    status: StatusCode,
    view: impl FnOnce() -> AnyView + Send + 'static,
    children: Children,
    cut: Cut,
) -> AnyView {
    // A handler is called again only until it handles an outcome.
    let mut view = Some(view);
    AnyView::new(next_view::catch_boundary(
        status.as_u16(),
        Box::new(
            move |caught: Error| match view.take_if(|_| caught.is::<O>()) {
                Some(view) => {
                    cut.record();
                    Ok(view())
                }
                None => Err(caught),
            },
        ),
        children,
    ))
}

/// What an unmatched URL renders in place of a page: NotFound, which the
/// root not-found boundary around it catches, so the root `not_found.rs`
/// renders inside the root layout with a 404.
pub(crate) fn unmatched() -> AnyView {
    AnyView::new(Err::<(), Error>(NotFound.into()))
}

/// A Segment's loading Suspense boundary: `loading`, its `loading.rs`'s
/// view, shown in place of `children` until they have finished. `children`
/// is the Segment's page, or the next Segment's layout and everything below
/// it, so the Segment's own layout renders around the loading state, as in
/// Next.
pub(crate) fn loading_boundary(loading: AnyView, children: Children) -> AnyView {
    AnyView::new(next_view::suspense(loading, children))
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

/// [`__page_fn!`] for a `metadata` export: declares the module `$name` with
/// a `call` fn that calls a layout's or page's `metadata`, which takes the
/// `Params` type `$params`, through [`MetadataFn`], under a trait whose
/// `on_unimplemented` message is `$message`.
#[doc(hidden)]
#[macro_export]
macro_rules! __metadata_fn {
    ($name:ident, $params:ty, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            $crate::__metadata_fn_diagnostic! {
                $message,
                pub trait Metadata<A>: $crate::__private::MetadataFn<$params, A> {}
            }

            impl<F: $crate::__private::MetadataFn<$params, A>, A> Metadata<A> for F {}

            /// Calls `metadata` with its params: `None` if the Route file
            /// has no `metadata` export.
            pub fn call<F: Metadata<A>, A>(
                metadata: F,
                params: $params,
            ) -> ::core::option::Option<$crate::__private::MetadataFuture> {
                $crate::__private::MetadataFn::call(metadata, params)
            }
        }
    };
}

/// [`__page_fn!`] for an error page: declares the module `$name` with a
/// `call` fn that calls an `error` fn through [`ErrorFn`], under a trait
/// whose `on_unimplemented` message is `$message`.
#[doc(hidden)]
#[macro_export]
macro_rules! __error_fn {
    ($name:ident, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            $crate::__error_fn_diagnostic! {
                $message,
                pub trait ErrorPage<A>: $crate::__private::ErrorFn<A> {}
            }

            impl<F: $crate::__private::ErrorFn<A>, A> ErrorPage<A> for F {}

            /// Calls `error` with the error it handles.
            pub fn call<F: ErrorPage<A>, A>(
                error: F,
                caught: $crate::__private::Error,
            ) -> $crate::__private::AnyView {
                $crate::__private::ErrorFn::call(error, caught)
            }
        }
    };
}

/// [`__error_fn!`] for the app's last-resort error page: declares the module
/// `$name` with a `call` fn that calls a `global_error` fn through
/// [`ErrorFn`], under a trait whose `on_unimplemented` message is
/// `$message`. It takes what an `error` fn takes.
#[doc(hidden)]
#[macro_export]
macro_rules! __global_error_fn {
    ($name:ident, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            $crate::__global_error_fn_diagnostic! {
                $message,
                pub trait GlobalErrorPage<A>: $crate::__private::ErrorFn<A> {}
            }

            impl<F: $crate::__private::ErrorFn<A>, A> GlobalErrorPage<A> for F {}

            /// Calls `global_error` with the error it handles.
            pub fn call<F: GlobalErrorPage<A>, A>(
                global_error: F,
                caught: $crate::__private::Error,
            ) -> $crate::__private::AnyView {
                $crate::__private::ErrorFn::call(global_error, caught)
            }
        }
    };
}

/// [`__page_fn!`] for a not-found page: declares the module `$name` with a
/// `call` fn that calls a `not_found` fn through [`NotFoundFn`], under a
/// trait whose `on_unimplemented` message is `$message`. A not-found page
/// takes no `Params`.
#[doc(hidden)]
#[macro_export]
macro_rules! __not_found_fn {
    ($name:ident, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            $crate::__not_found_fn_diagnostic! {
                $message,
                pub trait NotFoundPage<A>: $crate::__private::NotFoundFn<A> {}
            }

            impl<F: $crate::__private::NotFoundFn<A>, A> NotFoundPage<A> for F {}

            /// Calls `not_found`.
            pub fn call<F: NotFoundPage<A>, A>(not_found: F) -> $crate::__private::AnyView {
                $crate::__private::NotFoundFn::call(not_found)
            }
        }
    };
}

/// [`__page_fn!`] for a forbidden page: declares the module `$name` with a
/// `call` fn that calls a `forbidden` fn through [`ForbiddenFn`], under a
/// trait whose `on_unimplemented` message is `$message`. A forbidden page
/// takes no `Params`.
#[doc(hidden)]
#[macro_export]
macro_rules! __forbidden_fn {
    ($name:ident, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            $crate::__forbidden_fn_diagnostic! {
                $message,
                pub trait ForbiddenPage<A>: $crate::__private::ForbiddenFn<A> {}
            }

            impl<F: $crate::__private::ForbiddenFn<A>, A> ForbiddenPage<A> for F {}

            /// Calls `forbidden`.
            pub fn call<F: ForbiddenPage<A>, A>(forbidden: F) -> $crate::__private::AnyView {
                $crate::__private::ForbiddenFn::call(forbidden)
            }
        }
    };
}

/// [`__page_fn!`] for an unauthorized page: declares the module `$name` with
/// a `call` fn that calls an `unauthorized` fn through [`UnauthorizedFn`],
/// under a trait whose `on_unimplemented` message is `$message`. An
/// unauthorized page takes no `Params`.
#[doc(hidden)]
#[macro_export]
macro_rules! __unauthorized_fn {
    ($name:ident, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            $crate::__unauthorized_fn_diagnostic! {
                $message,
                pub trait UnauthorizedPage<A>: $crate::__private::UnauthorizedFn<A> {}
            }

            impl<F: $crate::__private::UnauthorizedFn<A>, A> UnauthorizedPage<A> for F {}

            /// Calls `unauthorized`.
            pub fn call<F: UnauthorizedPage<A>, A>(unauthorized: F) -> $crate::__private::AnyView {
                $crate::__private::UnauthorizedFn::call(unauthorized)
            }
        }
    };
}

/// [`__page_fn!`] for a loading state: declares the module `$name` with a
/// `call` fn that calls a `loading` fn through [`LoadingFn`], under a trait
/// whose `on_unimplemented` message is `$message`. A loading state takes no
/// `Params`.
#[doc(hidden)]
#[macro_export]
macro_rules! __loading_fn {
    ($name:ident, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            $crate::__loading_fn_diagnostic! {
                $message,
                pub trait Loading<A>: $crate::__private::LoadingFn<A> {}
            }

            impl<F: $crate::__private::LoadingFn<A>, A> Loading<A> for F {}

            /// Calls `loading`.
            pub fn call<F: Loading<A>, A>(loading: F) -> $crate::__private::AnyView {
                $crate::__private::LoadingFn::call(loading)
            }
        }
    };
}
