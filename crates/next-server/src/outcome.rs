//! NotFound and Redirect: outcomes a page or component returns as an error,
//! which the framework pulls out before treating an error as a failure
//! (ADR-0006).

use std::fmt;

/// The page doesn't exist: the framework answers with its built-in 404, the
/// same document an unmatched URL gets.
///
/// It converts into [`next::Error`](next_view::Error), so a page, layout or
/// any component returns it as its `Err`, directly or through `?` from a
/// helper, like Next's `notFound()`:
///
/// ```ignore
/// pub fn page(params: Params) -> next::Result<impl View> {
///     let post = find_post(&params.slug).ok_or(NotFound)?;
///     Ok(rsx! { h1 { {post.title} } })
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct NotFound;

impl fmt::Display for NotFound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("this page could not be found")
    }
}

impl std::error::Error for NotFound {}
