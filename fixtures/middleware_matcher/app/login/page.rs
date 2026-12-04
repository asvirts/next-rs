use next::{View, rsx};

/// Middleware doesn't run here, so no one is signed in.
pub async fn page() -> next::Result<impl View> {
    let user = crate::signed_in_as().await?;
    Ok(rsx! {
        h1 { "Log in" }
        p { id: "user", "{user}" }
    })
}
