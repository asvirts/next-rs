use next::{Children, NotFound, View, rsx};

/// A layout that returns NotFound. Its own Segment's not_found.rs sits
/// inside it, so the root not_found.rs catches it.
pub fn layout(children: Children) -> next::Result<impl View> {
    Err::<(), _>(NotFound)?;
    Ok(rsx! { section { class: "archive", {children} } })
}
