use next::{View, rsx};

use super::Params;

/// The notes there are, by slug.
const NOTES: &[(&str, &str)] = &[("first", "The first note")];

/// NotFound through `.ok_or_else(next::not_found)?` for a slug with no note.
pub fn page(params: Params) -> next::Result<impl View> {
    let (_, title) = NOTES
        .iter()
        .find(|(slug, _)| *slug == params.slug)
        .ok_or_else(next::not_found)?;
    Ok(rsx! { h1 { {*title} } })
}
