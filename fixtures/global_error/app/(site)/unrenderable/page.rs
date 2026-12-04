use crate::failures::Unrenderable;

/// A page whose failure global_error.rs can't render either.
pub fn page() -> next::Result<()> {
    Err(Unrenderable.into())
}
