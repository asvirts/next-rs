use next::{Metadata, View, rsx};

/// NotFound from `metadata` below a loading state: the page is dropped and
/// the feed's not_found.rs is in the Shell, with a 404, without waiting for
/// the page.
pub fn metadata() -> next::Result<Metadata> {
    Err(next::not_found())
}

pub async fn page() -> impl View {
    crate::sleep_ms(50).await;
    rsx! { h1 { "Gone" } }
}
