//! The blog's posts, a helper that fails with NotFound for a slug that
//! has none, and who the visitor is: never staff, never signed in.

use next::{NotFound, Redirect, View, component, rsx};

/// The posts there are, by slug.
const POSTS: &[(&str, &str)] = &[("hello", "Hello, world")];

/// The title of the post at `slug`, or NotFound.
pub fn find_post(slug: &str) -> Result<&'static str, NotFound> {
    POSTS
        .iter()
        .find(|(s, _)| *s == slug)
        .map(|(_, title)| *title)
        .ok_or(NotFound)
}

/// A card for the post at `slug`, which returns NotFound through `?` when
/// there's no such post.
#[component]
pub fn PostCard(slug: &'static str) -> next::Result<impl View> {
    let title = find_post(slug)?;
    Ok(rsx! { article { {title} } })
}

/// Sends every visitor to the home page, as no one is ever signed in.
#[component]
pub fn RequireLogin() -> next::Result<()> {
    Err(Redirect::to(crate::Route::Home).into())
}

/// Whether the visitor is staff. No one is.
pub fn is_staff() -> bool {
    false
}

/// The signed-in visitor's name. No one is ever signed in.
pub fn session() -> Option<&'static str> {
    None
}
