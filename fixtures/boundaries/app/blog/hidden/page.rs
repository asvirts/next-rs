use next::{NotFound, View};

/// A post that doesn't exist, under a not_found.rs that fails.
pub fn page() -> next::Result<impl View> {
    Err::<(), _>(NotFound.into())
}
