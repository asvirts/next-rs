use next::{View, rsx};

/// A page that fails with no error.rs above it.
pub fn page() -> next::Result<impl View> {
    let count: u32 = "many".parse()?;
    Ok(rsx! { h1 { "{count} orders" } })
}
