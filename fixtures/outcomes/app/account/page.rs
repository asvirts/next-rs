use next::{View, rsx};

use crate::posts::RequireLogin;

/// A page whose nested component redirects.
pub fn page() -> impl View {
    rsx! { main { h1 { "Account" } RequireLogin {} } }
}
