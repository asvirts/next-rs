use next::{View, rsx};

use crate::failures::session;

/// Needs a signed-in visitor: Unauthorized through
/// `.ok_or_else(next::unauthorized)?`.
pub fn page() -> next::Result<impl View> {
    let user = session().ok_or_else(next::unauthorized)?;
    Ok(rsx! { h1 { {user} } })
}
