//! A fixture app with Error and not-found boundaries: `error.rs` and
//! `not_found.rs` files in several Segments, and pages, layouts and
//! components that fail or return NotFound below them.

pub mod failures;

next::app!();
