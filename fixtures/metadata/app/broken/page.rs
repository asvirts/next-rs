use next::{Metadata, View, rsx};

/// A `metadata` that fails, which goes to the root error.rs as if the page
/// had failed.
pub fn metadata() -> next::Result<Metadata> {
    let n: u32 = "many".parse()?;
    Ok(Metadata {
        title: Some(format!("{n} things").into()),
        ..Default::default()
    })
}

pub fn page() -> impl View {
    rsx! { h1 { "Broken" } }
}
