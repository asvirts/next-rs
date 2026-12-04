//! NotFound and Redirect: outcomes a page or component returns as an error,
//! which the framework pulls out before treating an error as a failure
//! (ADR-0006).

use std::fmt;

use next_view::Error;

use crate::{Href, IntoHref};

/// The page doesn't exist: the nearest not-found boundary renders its
/// `not_found.rs` inside the layouts above it, with a 404. With none above,
/// the framework answers with its built-in 404, the document an unmatched URL
/// gets in an app without a root not_found.rs.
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

/// Send the visitor to another page instead: the framework answers with a
/// 307 (or a 308 when permanent) whose `Location` is the target's encoded
/// URL.
///
/// It targets a `Route` or an [`Href`], never a raw path, so a redirect to a
/// page that doesn't exist is a compile error. Like [`NotFound`], it converts
/// into [`next::Error`](next_view::Error), so a page, layout or any component
/// returns it as its `Err`, directly or through `?` from a helper.
/// [`Redirect::to`] is Next's `redirect()`, [`Redirect::permanent`] its
/// `permanentRedirect()`:
///
/// ```ignore
/// pub fn page() -> next::Result<()> {
///     Err(Redirect::permanent(Route::Blog).into())
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Redirect {
    location: Href,
    permanent: bool,
}

impl Redirect {
    /// A temporary redirect (307) to `target`: a `Route`, or an [`Href`]
    /// from a Route's `.query(..)` or `.hash(..)`.
    pub fn to(target: impl IntoHref) -> Self {
        Self {
            location: target.into_href(),
            permanent: false,
        }
    }

    /// A permanent redirect (308) to `target`, which browsers and search
    /// engines remember.
    pub fn permanent(target: impl IntoHref) -> Self {
        Self {
            location: target.into_href(),
            permanent: true,
        }
    }

    /// Where it sends the visitor.
    pub fn location(&self) -> &Href {
        &self.location
    }

    /// Whether it's permanent (308) rather than temporary (307).
    pub fn is_permanent(&self) -> bool {
        self.permanent
    }
}

impl fmt::Display for Redirect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = if self.permanent {
            "permanent"
        } else {
            "temporary"
        };
        write!(f, "{kind} redirect to {}", self.location)
    }
}

impl std::error::Error for Redirect {}

/// What the error a page, layout or component returned means for the whole
/// response.
pub(crate) enum Outcome {
    Redirect(Redirect),
    NotFound,
    Failure(Error),
}

/// Whether `error` is a failure, rather than NotFound or a Redirect, which
/// Error boundaries let past.
pub(crate) fn is_failure(error: &Error) -> bool {
    !error.is::<Redirect>() && !error.is::<NotFound>()
}

/// Pulls NotFound and Redirect out of `error` before it's treated as a
/// failure.
pub(crate) fn of(error: Error) -> Outcome {
    let error = match error.downcast::<Redirect>() {
        Ok(target) => return Outcome::Redirect(target),
        Err(error) => error,
    };
    match error.downcast::<NotFound>() {
        Ok(NotFound) => Outcome::NotFound,
        Err(error) => Outcome::Failure(error),
    }
}
