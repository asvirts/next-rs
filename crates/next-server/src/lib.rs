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
mod manifest;
mod service;

pub use body::Body;
pub use capability::{BoxFuture, Clock, Env, Files, NoFiles, Platform, PlatformBuilder};
pub use context::{NoRequestContext, platform, with_platform};
pub use manifest::Manifest;
pub use service::{App, AppService, Mode, ResponseFuture, RouteDef};
