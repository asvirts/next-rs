use next::{Metadata, View, rsx};

use crate::Route;

pub fn metadata() -> Metadata {
    Metadata {
        canonical: Some(Route::About.into()),
        ..Default::default()
    }
}

pub fn page() -> impl View {
    rsx! { h1 { "About" } }
}
