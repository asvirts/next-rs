/// Forbidden goes past global_error.rs to the built-in 403.
pub fn page() -> next::Result<()> {
    Err(next::forbidden())
}
