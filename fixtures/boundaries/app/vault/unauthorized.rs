use next::{View, rsx};

use crate::failures::yield_now;

/// The vault's unauthorized boundary, async to show an unauthorized.rs may
/// await.
pub async fn unauthorized() -> impl View {
    yield_now().await;
    rsx! { div { class: "vault-unauthorized", p { "Sign in to open the vault." } } }
}
