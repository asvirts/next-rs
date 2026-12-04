use next::{Children, View, rsx};

/// A root layout that always fails. No error.rs can catch it, since an
/// error.rs sits inside its own Segment's layout.
pub fn layout(children: Children) -> next::Result<impl View> {
    let width: u8 = "300".parse()?;
    Ok(rsx! {
        html {
            head { title { "Broken" } }
            body { data_width: width, {children} }
        }
    })
}
