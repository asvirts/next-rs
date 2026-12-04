use next::{Children, View, rsx};

/// A layout that always fails. Its own Segment's error.rs sits inside it, so
/// the root error.rs catches its failure.
pub fn layout(children: Children) -> next::Result<impl View> {
    let width: u8 = "300".parse()?;
    Ok(rsx! { section { class: "shop", data_width: width, {children} } })
}
