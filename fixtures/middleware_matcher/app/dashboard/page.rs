use next::{View, rsx};

/// Who middleware says is signed in.
pub async fn page() -> next::Result<impl View> {
    let user = crate::signed_in_as().await?;
    Ok(rsx! {
        h1 { "Dashboard" }
        p { id: "user", "{user}" }
    })
}
