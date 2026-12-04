use next::{View, rsx};

/// The `(site)` group's not-found boundary. Its root layout is in a Route
/// group, so an unmatched URL never renders this: there's no telling which
/// root layout it would go in.
pub fn not_found() -> impl View {
    rsx! { p { class: "site-not-found", "Not on this site." } }
}
