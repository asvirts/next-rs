use next::{View, rsx};

/// The vault's forbidden boundary: Forbidden anywhere below the vault's
/// layout.
pub fn forbidden() -> impl View {
    rsx! { div { class: "vault-forbidden", p { "The vault is staff only." } } }
}
