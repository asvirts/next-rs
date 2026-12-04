use next::{Metadata, View, rsx};

use crate::Route;

/// An async `metadata` with no params that redirects.
pub async fn metadata() -> next::Result<Metadata> {
    Err(next::redirect(Route::About))
}

pub fn page() -> impl View {
    rsx! { h1 { "Moved" } }
}
