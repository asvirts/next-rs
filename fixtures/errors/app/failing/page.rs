use next::{View, rsx};

use crate::failures::load_dashboard;

pub fn page() -> next::Result<impl View> {
    let dashboard = load_dashboard()?;
    Ok(rsx! { h1 { {dashboard} } })
}
