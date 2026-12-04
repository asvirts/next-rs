//! [`Suspense`]: a boundary that streams its content in later.

use next_macros::component;
use next_view::{AnyView, Children, View};

/// Shows `fallback` in place of its children until they have finished, so a
/// slow part of the page doesn't hold up the rest.
///
/// ```ignore
/// rsx! {
///     Suspense { fallback: rsx! { p { "Loading posts…" } },
///         Posts {}
///     }
/// }
/// ```
///
/// The response is sent once everything outside a `Suspense` is ready.
/// Children that are ready by then are sent in place, and the fallback never
/// is. Otherwise the fallback is sent, and the children follow later in the
/// same response, as soon as they finish; an inline script swaps them in.
/// Boundaries stream in the order they finish, not the order they're
/// written.
///
/// Boundaries nest. One inside another's children is part of those
/// children: it's never sent before them, and if it has finished by the time
/// they're sent, it's sent in place with them and its fallback never is. So
/// nesting stages a page's loading, outside in.
///
/// The browser reveals boundaries in batches, at most one every 300 ms, as
/// React does, so boundaries that finish close together appear together
/// rather than one flicker at a time. The server sends each one as soon as
/// it's ready.
///
/// The status and headers are sent with the Shell, so an `Err` from inside a
/// boundary that finishes later can't change them.
#[component]
pub fn Suspense(#[prop(into, default)] fallback: AnyView, children: Children) -> impl View {
    next_view::suspense(fallback, children)
}
