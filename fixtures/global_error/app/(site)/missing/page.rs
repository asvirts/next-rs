use next::NotFound;

/// NotFound goes past global_error.rs to the built-in 404.
pub fn page() -> next::Result<()> {
    Err(NotFound.into())
}
