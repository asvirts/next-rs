use next::{NotFound, View};

/// NotFound below the feed's error.rs, which lets it past to the root
/// not_found.rs.
pub fn page() -> next::Result<impl View> {
    Err::<(), _>(NotFound.into())
}
