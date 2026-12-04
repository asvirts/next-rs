//! A fixture app with `app/global_error.rs` and no error.rs: a failing page,
//! a failing root layout, outcomes that go past it, and a failure it can't
//! render.

pub mod failures;

next::app!();
