use next::{View, rsx};

/// A Result page that succeeds.
pub fn page() -> next::Result<impl View> {
    let count: u32 = "3".parse()?;
    Ok(rsx! { h1 { "{count} widgets" } })
}
