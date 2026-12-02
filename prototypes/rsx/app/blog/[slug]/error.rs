//! PROTOTYPE, throwaway: "How RSX reads in practice" (asvirts/next-rs#9).
//!
//! The error boundary for /blog/[slug]. Every `?` in this segment's page or layout
//! (or in any component under it that returns `Result`) lands here.
//! Whether error.rs can be interactive (a retry button that needs an island) is for
//! the Rendering pipeline ticket. This sketch only shows how the markup reads.

use next::prelude::*;

pub fn error(error: &Error) -> impl View {
    rsx! {
        div { class: "rounded border border-red-300 bg-red-50 p-6",
            h2 { class: "font-semibold", "Couldn't load this post" }
            // In production `Display` shows a digest, never the raw server message.
            p { class: "text-sm", "{error}" }
            Link { href: Route::Home, "Back to all posts" }
        }
    }
}
