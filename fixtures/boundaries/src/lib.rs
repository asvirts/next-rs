//! A fixture app with Error, not-found, forbidden and unauthorized
//! boundaries: `error.rs`, `not_found.rs`, `forbidden.rs` and
//! `unauthorized.rs` files in several Segments, and pages, layouts and
//! components that fail or return NotFound, Forbidden or Unauthorized below
//! them.

pub mod failures;

next::app!();
