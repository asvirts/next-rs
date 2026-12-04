//! A fixture app whose `middleware.rs` has a `MATCHER`: it guards the
//! dashboard, runs nowhere else, and hands the signed-in [`User`] on to the
//! dashboard's pages and route handlers.

next::app!();

/// The visitor a session cookie signs in, as middleware hands it on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub name: String,
}

/// Who `next::request_ext` says is signed in, as a page shows it.
pub async fn signed_in_as() -> next::Result<String> {
    Ok(match next::request_ext::<User>().await? {
        Some(user) => format!("Signed in as {}", user.name),
        None => "No user".to_owned(),
    })
}
