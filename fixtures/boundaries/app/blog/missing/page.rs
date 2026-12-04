use next::{NotFound, View, rsx};

/// A post that doesn't exist.
pub fn page() -> next::Result<impl View> {
    Err::<(), _>(NotFound)?;
    Ok(rsx! { h1 { "Missing" } })
}
