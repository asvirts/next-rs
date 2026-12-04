//! A page whose `metadata` fails.

use next::{Metadata, View, rsx};

pub fn metadata() -> next::Result<Metadata> {
    Err(next::Error::msg("the metadata failed"))
}

pub fn page() -> impl View {
    rsx! { h1 { "Described" } }
}
