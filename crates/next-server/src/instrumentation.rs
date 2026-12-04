//! `instrumentation.rs`: the app's `init` and `on_request_error` hooks, the
//! [`ErrorContext`] the second is given, and the traits the generated code
//! calls both through.
//!
//! `instrumentation.rs` sits beside `app/`, server-only, and may export
//! either or both, found by name like a Route file's `metadata` (ADR-0004):
//!
//! ```ignore
//! use next::instrumentation::ErrorContext;
//! use next::{Error, RequestHead};
//!
//! pub fn init() {
//!     tracing_subscriber::fmt().json().init();
//! }
//!
//! pub async fn on_request_error(error: &Error, req: &RequestHead, ctx: &ErrorContext) {
//!     report(error, req.path(), &ctx.route_path, &ctx.digest).await;
//! }
//! ```

use std::future::Future;
use std::pin::Pin;

use next_view::{Awaited, Error, Ready};

use crate::head::RequestHead;
use crate::route_files::{AwaitedFallible, Fallible};
use crate::{Mode, Platform, context};

/// What kind of code failed, as [`ErrorContext::route_type`] says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RouteType {
    /// Rendering a page: a page, a layout, a component, a Route file such as
    /// `error.rs`, or a `metadata` export.
    Render,
    /// A route handler, in `route.rs`.
    RouteHandler,
    /// The app's `middleware.rs`.
    Middleware,
}

/// What `on_request_error` is told about a failure besides the error and
/// the request: where it happened, and the digest the response shows in
/// its place in production.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ErrorContext {
    /// The pattern of the route the request was for, as its folders spell
    /// it: `/blog/[slug]`, or `/` for the home page. A URL no page matches
    /// is `/_not-found`, as in Next. After a middleware rewrite it's the
    /// pattern of the route the request was rewritten to.
    pub route_path: String,
    /// What failed: a render, a route handler or middleware.
    pub route_type: RouteType,
    /// The error's [digest](Error::digest): what its 500 or error page shows
    /// in production in place of the error.
    pub digest: String,
}

/// The future of an `init`, boxed.
pub type InitFuture = Pin<Box<dyn Future<Output = Result<(), Error>>>>;

/// The future of an `on_request_error` call, boxed. It may borrow what the
/// hook was given.
pub type ReportFuture<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;

/// How the server calls `on_request_error`: with the error, the request's
/// head and the [`ErrorContext`]. `None` when the app's
/// `instrumentation.rs` doesn't export one.
pub(crate) type OnRequestError =
    for<'a> fn(&'a Error, &'a RequestHead, &'a ErrorContext) -> Option<ReportFuture<'a>>;

/// How the server calls `init`: `None` when the app's `instrumentation.rs`
/// doesn't export one.
pub(crate) type Init = fn() -> Option<InitFuture>;

/// The app's `instrumentation.rs` hooks, as the generated code passes them.
#[derive(Clone, Copy)]
pub(crate) struct Instrumentation {
    pub init: Init,
    pub on_request_error: OnRequestError,
}

impl Instrumentation {
    /// Runs `init` once, with `platform` installed ambiently in `mode` and
    /// no request.
    pub(crate) async fn init(&self, platform: Platform, mode: Mode) -> Result<(), Error> {
        let init = self.init;
        // Called inside, so a sync `init` runs with the Platform installed
        // too.
        context::with_platform(platform, mode, async move {
            match init() {
                Some(init) => init.await,
                None => Ok(()),
            }
        })
        .await
    }
}

/// Puts `$item`, a trait for `init` fns, under the `on_unimplemented`
/// diagnostic every `init` fn's error shares, with `$message` as its
/// headline. See [`__page_fn_diagnostic!`](crate::__page_fn_diagnostic).
#[doc(hidden)]
#[macro_export]
macro_rules! __init_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this `init` fn has the wrong signature",
            note = "an instrumentation.rs may export `pub fn init()`, which may be an `async fn`",
            note = "an `init` that can fail returns `next::Result<()>` instead; the server then exits with its error"
        )]
        $item
    };
}

/// [`__init_fn_diagnostic!`] for `on_request_error` fns.
#[doc(hidden)]
#[macro_export]
macro_rules! __on_request_error_fn_diagnostic {
    ($message:literal, $item:item) => {
        #[diagnostic::on_unimplemented(
            message = $message,
            label = "this `on_request_error` fn has the wrong signature",
            note = "an instrumentation.rs may export `pub fn on_request_error(error: &next::Error, req: &next::RequestHead, ctx: &next::ErrorContext)`, which may be an `async fn`",
            note = "it returns nothing: it reports the error, and the response is the same whatever it does"
        )]
        $item
    };
}

/// What the generated code finds for `init` or `on_request_error` in an
/// instrumentation.rs that doesn't export it: the optional export's default
/// (ADR-0004).
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct NoHook;

/// The defaults that an instrumentation.rs's own exports shadow: the
/// generated code globs this module in, then the instrumentation.rs module
/// in an inner block.
#[doc(hidden)]
#[allow(non_upper_case_globals)]
pub mod no_instrumentation {
    /// No `init` export.
    pub const init: super::NoHook = super::NoHook;
    /// No `on_request_error` export.
    pub const on_request_error: super::NoHook = super::NoHook;
}

crate::__init_fn_diagnostic! {
    "`{Self}` isn't an `init` fn that next.rs can call",
    /// An `init` fn: `init()`, sync or async, returning `()` or
    /// `next::Result<()>`, or [`NoHook`] for an instrumentation.rs without
    /// one. `Marker` tells the impls apart and is always inferred.
    pub trait InitFn<Marker> {
        /// Calls it: `None` if there's no `init` export.
        fn call(self) -> Option<InitFuture>;
    }
}

impl InitFn<NoHook> for NoHook {
    fn call(self) -> Option<InitFuture> {
        None
    }
}

// One impl per shape, as for the Route files' fns, so that a fn of none of
// them is reported with the diagnostic above rather than a bound inside one.
impl<F> InitFn<Ready> for F
where
    F: FnOnce(),
{
    fn call(self) -> Option<InitFuture> {
        self();
        Some(Box::pin(std::future::ready(Ok(()))))
    }
}

impl<F> InitFn<Fallible> for F
where
    F: FnOnce() -> Result<(), Error>,
{
    fn call(self) -> Option<InitFuture> {
        Some(Box::pin(std::future::ready(self())))
    }
}

impl<F, Fut> InitFn<Awaited> for F
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = ()> + 'static,
{
    fn call(self) -> Option<InitFuture> {
        let init = self();
        Some(Box::pin(async move {
            init.await;
            Ok(())
        }))
    }
}

impl<F, Fut> InitFn<AwaitedFallible> for F
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<(), Error>> + 'static,
{
    fn call(self) -> Option<InitFuture> {
        Some(Box::pin(self()))
    }
}

/// A sync `on_request_error`, which borrows what it's given for `'a`. A
/// trait rather than an `Fn` bound, as for `error.rs`'s fns, so that an
/// async one's future can borrow them too.
#[doc(hidden)]
pub trait SyncOnRequestErrorFn<'a> {
    /// Calls it.
    fn call(self, error: &'a Error, req: &'a RequestHead, ctx: &'a ErrorContext);
}

impl<'a, F> SyncOnRequestErrorFn<'a> for F
where
    F: FnOnce(&'a Error, &'a RequestHead, &'a ErrorContext),
{
    fn call(self, error: &'a Error, req: &'a RequestHead, ctx: &'a ErrorContext) {
        self(error, req, ctx);
    }
}

/// [`SyncOnRequestErrorFn`] for an `async fn on_request_error`, whose future
/// may hold what it borrowed across an `.await`.
#[doc(hidden)]
pub trait AsyncOnRequestErrorFn<'a> {
    /// The future it returns.
    type Future: Future<Output = ()> + Send + 'a;

    /// Calls it.
    fn call(self, error: &'a Error, req: &'a RequestHead, ctx: &'a ErrorContext) -> Self::Future;
}

impl<'a, F, Fut> AsyncOnRequestErrorFn<'a> for F
where
    F: FnOnce(&'a Error, &'a RequestHead, &'a ErrorContext) -> Fut,
    Fut: Future<Output = ()> + Send + 'a,
{
    type Future = Fut;

    fn call(self, error: &'a Error, req: &'a RequestHead, ctx: &'a ErrorContext) -> Fut {
        self(error, req, ctx)
    }
}

crate::__on_request_error_fn_diagnostic! {
    "`{Self}` isn't an `on_request_error` fn that next.rs can call",
    /// An `on_request_error` fn: `on_request_error(error, req, ctx)`, sync
    /// or async, or [`NoHook`] for an instrumentation.rs without one.
    /// `Marker` tells the impls apart and is always inferred.
    pub trait OnRequestErrorFn<Marker> {
        /// Calls it: `None` if there's no `on_request_error` export.
        fn call<'a>(
            self,
            error: &'a Error,
            req: &'a RequestHead,
            ctx: &'a ErrorContext,
        ) -> Option<ReportFuture<'a>>;
    }
}

impl OnRequestErrorFn<NoHook> for NoHook {
    fn call<'a>(
        self,
        _: &'a Error,
        _: &'a RequestHead,
        _: &'a ErrorContext,
    ) -> Option<ReportFuture<'a>> {
        None
    }
}

impl<F> OnRequestErrorFn<Ready> for F
where
    F: for<'a> SyncOnRequestErrorFn<'a>,
{
    fn call<'a>(
        self,
        error: &'a Error,
        req: &'a RequestHead,
        ctx: &'a ErrorContext,
    ) -> Option<ReportFuture<'a>> {
        SyncOnRequestErrorFn::call(self, error, req, ctx);
        Some(Box::pin(std::future::ready(())))
    }
}

impl<F> OnRequestErrorFn<Awaited> for F
where
    F: for<'a> AsyncOnRequestErrorFn<'a>,
{
    fn call<'a>(
        self,
        error: &'a Error,
        req: &'a RequestHead,
        ctx: &'a ErrorContext,
    ) -> Option<ReportFuture<'a>> {
        Some(Box::pin(AsyncOnRequestErrorFn::call(self, error, req, ctx)))
    }
}

/// Declares the module `$name` with a `call` fn that calls an `init` fn
/// through [`InitFn`], under a trait whose `on_unimplemented` message is
/// `$message`, so a wrong signature is reported against instrumentation.rs.
/// See [`__page_fn!`](crate::__page_fn).
#[doc(hidden)]
#[macro_export]
macro_rules! __init_fn {
    ($name:ident, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            $crate::__init_fn_diagnostic! {
                $message,
                pub trait Init<A>: $crate::__private::InitFn<A> {}
            }

            impl<F: $crate::__private::InitFn<A>, A> Init<A> for F {}

            /// Calls `init`: `None` if instrumentation.rs doesn't export one.
            pub fn call<F: Init<A>, A>(
                init: F,
            ) -> ::core::option::Option<$crate::__private::InitFuture> {
                $crate::__private::InitFn::call(init)
            }
        }
    };
}

/// [`__init_fn!`] for `on_request_error` fns, through [`OnRequestErrorFn`].
#[doc(hidden)]
#[macro_export]
macro_rules! __on_request_error_fn {
    ($name:ident, $message:literal) => {
        #[doc(hidden)]
        pub mod $name {
            $crate::__on_request_error_fn_diagnostic! {
                $message,
                pub trait OnRequestError<A>: $crate::__private::OnRequestErrorFn<A> {}
            }

            impl<F: $crate::__private::OnRequestErrorFn<A>, A> OnRequestError<A> for F {}

            /// Calls `on_request_error`: `None` if instrumentation.rs doesn't
            /// export one.
            pub fn call<'a, F: OnRequestError<A>, A>(
                on_request_error: F,
                error: &'a $crate::__private::Error,
                req: &'a $crate::RequestHead,
                ctx: &'a $crate::ErrorContext,
            ) -> ::core::option::Option<$crate::__private::ReportFuture<'a>> {
                $crate::__private::OnRequestErrorFn::call(on_request_error, error, req, ctx)
            }
        }
    };
}
