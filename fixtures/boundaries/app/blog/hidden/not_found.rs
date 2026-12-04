use next::{View, rsx};

/// A not_found.rs that fails. Its failure goes to the blog's error.rs, as an
/// error.rs's own failure goes to the boundary above.
pub fn not_found() -> next::Result<impl View> {
    let count: u32 = "many".parse()?;
    Ok(rsx! { p { "{count} hidden posts" } })
}
