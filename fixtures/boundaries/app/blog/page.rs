use next::{View, rsx};

use crate::failures::find_post;

pub fn page() -> next::Result<impl View> {
    let title = find_post("draft")?;
    Ok(rsx! { h1 { {title} } })
}
