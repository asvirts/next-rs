use next::{Unauthorized, View, rsx};

/// Needs a signed-in visitor, and no one is ever signed in: Unauthorized,
/// returned as the type.
pub fn page() -> next::Result<impl View> {
    let user = crate::posts::session().ok_or(Unauthorized)?;
    Ok(rsx! { h1 { {user} } })
}
