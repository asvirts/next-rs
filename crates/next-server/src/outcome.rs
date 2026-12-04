//! NotFound, Forbidden, Unauthorized and Redirect: outcomes a page or
//! component returns as an error, which the framework pulls out before
//! treating an error as a failure (ADR-0006), and the helper fns that return
//! them as a [`next::Error`](next_view::Error).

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
/// helper. [`not_found()`] is the same as a fn, like Next's `notFound()`:
///
/// ```ignore
/// pub fn page(params: Params) -> next::Result<impl View> {
///     let post = find_post(&params.slug).ok_or_else(next::not_found)?;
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

/// The visitor is signed in but may not see this page: the nearest forbidden
/// boundary renders its `forbidden.rs` inside the layouts above it, with a
/// 403. With none above, the framework answers with its built-in 403.
///
/// Like [`NotFound`], it converts into [`next::Error`](next_view::Error), and
/// [`forbidden()`] is the same as a fn, like Next's `forbidden()`:
///
/// ```ignore
/// pub fn page() -> next::Result<impl View> {
///     if !session()?.is_admin() {
///         return Err(next::forbidden());
///     }
///     Ok(rsx! { h1 { "Admin" } })
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Forbidden;

impl fmt::Display for Forbidden {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("this page could not be accessed")
    }
}

impl std::error::Error for Forbidden {}

/// The visitor has to sign in to see this page: the nearest unauthorized
/// boundary renders its `unauthorized.rs` inside the layouts above it, with a
/// 401. With none above, the framework answers with its built-in 401.
///
/// Like [`NotFound`], it converts into [`next::Error`](next_view::Error), and
/// [`unauthorized()`] is the same as a fn, like Next's `unauthorized()`:
///
/// ```ignore
/// pub fn page() -> next::Result<impl View> {
///     let user = session().ok_or_else(next::unauthorized)?;
///     Ok(rsx! { h1 { "Hello, " {user.name} } })
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Unauthorized;

impl fmt::Display for Unauthorized {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("you're not authorized to access this page")
    }
}

impl std::error::Error for Unauthorized {}

/// Send the visitor to another page instead: the framework answers with a
/// 307 (or a 308 when permanent) whose `Location` is the target's encoded
/// URL.
///
/// It targets a `Route` or an [`Href`], never a raw path, so a redirect to a
/// page that doesn't exist is a compile error. Like [`NotFound`], it converts
/// into [`next::Error`](next_view::Error), so a page, layout or any component
/// returns it as its `Err`, directly or through `?` from a helper.
/// [`redirect()`] and [`permanent_redirect()`] are the same as fns, like
/// Next's `redirect()` and `permanentRedirect()`:
///
/// ```ignore
/// pub fn page() -> next::Result<()> {
///     Err(next::permanent_redirect(Route::Blog))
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

/// [`NotFound`] as a [`next::Error`](next_view::Error), Next's `notFound()`:
/// `Err(next::not_found())`, or `.ok_or_else(next::not_found)?`.
pub fn not_found() -> Error {
    NotFound.into()
}

/// [`Forbidden`] as a [`next::Error`](next_view::Error), Next's
/// `forbidden()`: `Err(next::forbidden())`.
pub fn forbidden() -> Error {
    Forbidden.into()
}

/// [`Unauthorized`] as a [`next::Error`](next_view::Error), Next's
/// `unauthorized()`: `Err(next::unauthorized())`, or
/// `.ok_or_else(next::unauthorized)?`.
pub fn unauthorized() -> Error {
    Unauthorized.into()
}

/// [`Redirect::to`] as a [`next::Error`](next_view::Error), Next's
/// `redirect()`: `Err(next::redirect(Route::Login))`, a 307 to `target`, a
/// `Route` or an [`Href`].
pub fn redirect(target: impl IntoHref) -> Error {
    Redirect::to(target).into()
}

/// [`Redirect::permanent`] as a [`next::Error`](next_view::Error), Next's
/// `permanentRedirect()`: a 308 to `target`, a `Route` or an [`Href`].
pub fn permanent_redirect(target: impl IntoHref) -> Error {
    Redirect::permanent(target).into()
}

/// What the error a page, layout or component returned means for the whole
/// response.
pub(crate) enum Outcome {
    Redirect(Redirect),
    NotFound,
    Forbidden,
    Unauthorized,
    Failure(Error),
}

/// NotFound, Forbidden or Unauthorized, which a page's boundaries render in
/// place of the page when middleware returns one for its URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoundaryOutcome {
    NotFound,
    Forbidden,
    Unauthorized,
}

impl BoundaryOutcome {
    /// The error a page returning this outcome would return.
    pub(crate) fn error(self) -> Error {
        match self {
            Self::NotFound => NotFound.into(),
            Self::Forbidden => Forbidden.into(),
            Self::Unauthorized => Unauthorized.into(),
        }
    }

    /// It as the outcome of an error.
    pub(crate) fn outcome(self) -> Outcome {
        match self {
            Self::NotFound => Outcome::NotFound,
            Self::Forbidden => Outcome::Forbidden,
            Self::Unauthorized => Outcome::Unauthorized,
        }
    }

    /// Its status: 404, 403 or 401.
    pub(crate) fn status(self) -> http::StatusCode {
        match self {
            Self::NotFound => http::StatusCode::NOT_FOUND,
            Self::Forbidden => http::StatusCode::FORBIDDEN,
            Self::Unauthorized => http::StatusCode::UNAUTHORIZED,
        }
    }
}

/// Whether `error` is a failure, rather than NotFound, Forbidden,
/// Unauthorized or a Redirect, which Error boundaries let past.
pub(crate) fn is_failure(error: &Error) -> bool {
    !error.is::<Redirect>()
        && !error.is::<NotFound>()
        && !error.is::<Forbidden>()
        && !error.is::<Unauthorized>()
}

/// Pulls NotFound, Forbidden, Unauthorized and Redirect out of `error`
/// before it's treated as a failure.
pub(crate) fn of(error: Error) -> Outcome {
    if error.is::<NotFound>() {
        return Outcome::NotFound;
    }
    if error.is::<Forbidden>() {
        return Outcome::Forbidden;
    }
    if error.is::<Unauthorized>() {
        return Outcome::Unauthorized;
    }
    match error.downcast::<Redirect>() {
        Ok(target) => Outcome::Redirect(target),
        Err(error) => Outcome::Failure(error),
    }
}
