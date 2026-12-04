use next::{Children, Metadata, View, rsx};

/// A layout's `metadata` that returns NotFound: as if the layout had, it
/// goes to the not_found.rs above the layout.
pub fn metadata() -> next::Result<Metadata> {
    Err(next::not_found())
}

pub fn layout(children: Children) -> impl View {
    rsx! { section { class: "shop", {children} } }
}
