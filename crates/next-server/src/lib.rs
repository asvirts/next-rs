//! The next.rs server core.
//!
//! An app's routes become an [`App`], and an Adapter turns it into an
//! [`AppService`] by handing it a [`Platform`]. The service is a
//! `Clone + Send + 'static` [`tower_service::Service`] over `http` types. Its
//! futures are `Send`, it depends on no async runtime, and it never spawns
//! (ADR-0003).

#![warn(missing_docs)]

mod body;
mod capability;
mod context;
pub mod dev;
pub mod env_files;
mod failure;
mod manifest;
mod outcome;
mod public;
mod responses;
mod route;
mod route_files;
mod router;
mod service;

pub use body::Body;
pub use capability::{BoxFuture, Clock, Env, Files, NoFiles, Platform, PlatformBuilder};
pub use context::{NoRequestContext, env, platform, with_platform};
pub use manifest::Manifest;
pub use outcome::{
    Forbidden, NotFound, Redirect, Unauthorized, forbidden, not_found, permanent_redirect,
    redirect, unauthorized,
};
pub use public::file_in_folder;
pub use route::{Href, IntoHref, IntoPath};
pub use router::Page;
pub use service::{App, AppService, Mode, ResponseFuture};

/// What the code `next_build::routes()` generates calls. Not for app code.
#[doc(hidden)]
pub mod __private {
    pub use crate::route::{href, segments, write_path};
    pub use crate::route_files::{
        AsyncErrorFn, ErrorFn, ForbiddenFn, LayoutFn, LoadingFn, NotFoundFn, PageFn, SyncErrorFn,
        UnauthorizedFn, WithParams, WithoutParams, error_boundary, forbidden_boundary,
        loading_boundary, not_found_boundary, unauthorized_boundary, unmatched,
    };
    pub use crate::{
        __error_fn as error_fn, __forbidden_fn as forbidden_fn,
        __global_error_fn as global_error_fn, __layout_fn as layout_fn, __loading_fn as loading_fn,
        __not_found_fn as not_found_fn, __page_fn as page_fn, __unauthorized_fn as unauthorized_fn,
    };
    pub use next_view::{AnyView, Children, Error};
}
