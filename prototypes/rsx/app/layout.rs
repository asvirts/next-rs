//! PROTOTYPE, throwaway: "How RSX reads in practice" (asvirts/next-rs#9).
//! Illustrative only. There is no `next` crate yet, so nothing here compiles.
//!
//! Root layout: global CSS, Tailwind, children, and `Link` soft navigation.

use next::prelude::*;

// Global CSS, the Rust twin of `import "./globals.css"` in a Next layout.
// globals.css holds `@import "tailwindcss";`, so Tailwind v4 classes work in every
// `.rs` file: it scans them as plain text.
global_css!("./globals.css");

// A layout is a server component that takes its `children`.
// `Children` is the rendered subtree: the nested layout or the page.
pub fn layout(children: Children) -> impl View {
    rsx! {
        html { lang: "en",
            body { class: "min-h-screen bg-white text-gray-900 antialiased",
                header { class: "border-b px-6 py-3 flex gap-4",
                    // `href` takes the typed `Route` enum that routing codegen generates,
                    // so a renamed folder is a compile error, not a 404.
                    Link { href: Route::Home, class: "font-bold", "next.rs blog" }
                    Link { href: Route::Dashboard, "Dashboard" }
                }
                main { class: "mx-auto max-w-3xl px-6 py-10",
                    {children}
                }
            }
        }
    }
}
