//! PROTOTYPE, throwaway: "How RSX reads in practice" (asvirts/next-rs#9).
//! Streamed first while page.rs awaits: an implicit Suspense boundary around the page.

use next::prelude::*;

pub fn loading() -> impl View {
    rsx! {
        div { class: "animate-pulse space-y-3",
            div { class: "h-9 w-2/3 rounded bg-gray-200" }
            div { class: "h-4 w-1/3 rounded bg-gray-200" }
        }
    }
}
