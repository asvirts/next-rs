use next::{Unauthorized, View};

/// Unauthorized below the feed's error.rs and the root error.rs, with no
/// unauthorized.rs above it: the built-in 401.
pub fn page() -> next::Result<impl View> {
    Err::<(), _>(Unauthorized.into())
}
