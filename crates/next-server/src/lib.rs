//! The next.rs server core.
//!
//! An app's routes become an [`App`], and an Adapter turns it into an
//! [`AppService`] by handing it a [`Platform`]. The service is a
//! `Clone + Send + 'static` [`tower_service::Service`] over `http` types,
//! taking any `http_body::Body` an Adapter has. Its futures are `Send`, it
//! depends on no async runtime, and it never spawns (ADR-0003).

#![warn(missing_docs)]

mod body;
mod capability;
mod config;
mod context;
pub mod dev;
pub mod env_files;
mod failure;
mod handler;
mod head;
pub mod instrumentation;
mod manifest;
pub mod metadata;
pub mod middleware;
mod outcome;
mod parts;
mod public;
mod query;
mod request;
mod response;
mod responses;
mod route;
mod route_files;
mod router;
mod service;
mod set_cookie;

pub use body::Body;
pub use capability::{BoxFuture, Clock, Env, Files, NoFiles, Platform, PlatformBuilder};
pub use context::{NoRequestContext, env, platform, with_platform};
/// The `cookie` crate, whose [`Cookie`], `SameSite` and `time` types a
/// cookie is built with, so an app needn't depend on it itself.
#[doc(no_inline)]
pub use cookie;
pub use cookie::Cookie;
pub use handler::{Request, RouteHandler};
pub use head::{Cookies, Headers, RequestHead, RequestKind};
#[doc(no_inline)]
pub use http;
pub use instrumentation::{ErrorContext, RouteType};
pub use manifest::Manifest;
pub use metadata::Metadata;
pub use middleware::Middleware;
pub use outcome::{
    Forbidden, NotFound, Redirect, Unauthorized, forbidden, not_found, permanent_redirect,
    redirect, unauthorized,
};
pub use public::file_in_folder;
pub use query::{Query, QueryError};
pub use request::{connection, cookies, headers, request_ext, search_params};
pub use response::{IntoResponse, Json};
pub use route::{Href, IntoHref, IntoPath};
pub use router::{Matched, Page};
pub use service::{App, AppService, Mode, ResponseFuture};

/// What the code `next_build::routes()` generates calls. Not for app code.
#[doc(hidden)]
pub mod __private {
    pub use crate::config::AppConfig;
    pub use crate::handler::{
        HandlerCall, HandlerFn, HandlerFuture, IntoHandlerOutput, NoHandler, RouteHandler,
        no_handlers,
    };
    pub use crate::instrumentation::{
        InitFn, InitFuture, NoHook, OnRequestErrorFn, ReportFuture, no_instrumentation,
    };
    pub use crate::middleware::{MiddlewareFn, MiddlewareFuture};
    pub use crate::parts::Parts;
    pub use crate::route::{href, route_segments, write_path};
    pub use crate::route_files::{
        AsyncErrorFn, ErrorFn, ForbiddenFn, IntoMetadata, LayoutFn, LoadingFn, MetadataFn,
        MetadataFuture, NoMetadata, NotFoundFn, PageFn, SyncErrorFn, UnauthorizedFn, WithParams,
        WithoutParams, no_metadata,
    };
    pub use crate::{
        __error_fn as error_fn, __forbidden_fn as forbidden_fn,
        __global_error_fn as global_error_fn, __init_fn as init_fn, __layout_fn as layout_fn,
        __loading_fn as loading_fn, __metadata_fn as metadata_fn, __middleware_fn as middleware_fn,
        __not_found_fn as not_found_fn, __on_request_error_fn as on_request_error_fn,
        __page_fn as page_fn, __route_fn as route_fn, __unauthorized_fn as unauthorized_fn,
    };
    pub use next_view::{AnyView, Children, Error};
}
