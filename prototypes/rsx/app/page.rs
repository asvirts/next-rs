//! PROTOTYPE, throwaway: "How RSX reads in practice" (asvirts/next-rs#9).
//!
//! Home page: an async server component that loads data, loops and branches.
//! Rule in play: `.await` and `?` live *above* `rsx!`, never inside it. Every `{expr}`
//! inside `rsx!` becomes a closure (see variants/reactive_reads.rs), and a closure
//! can't `.await` or `?` on the page's behalf.

use next::prelude::*;
use crate::{components::card::Card, db};

pub async fn page() -> Result<impl View> {
    let posts = db::recent_posts(10).await?; // an Err goes to the nearest error.rs
    let featured = posts.iter().find(|p| p.featured).cloned();

    Ok(rsx! {
        h1 { class: "text-3xl font-bold mb-6", "Latest posts" }

        // `if let` straight in the markup. On the server it runs once. In an island
        // the macro lowers it to a reactive branch.
        if let Some(post) = featured {
            Card { title: "Featured",
                Link { href: Route::BlogPost { slug: post.slug }, "{post.title}" }
            }
        }

        if posts.is_empty() {
            p { class: "text-gray-500", "Nothing here yet." }
        } else {
            ul { class: "space-y-3",
                // `for` straight in the markup. `key:` on the row's root element is how
                // a keyed list matches rows when it changes (required only in islands).
                for post in posts {
                    li { key: post.id,
                        Link { href: Route::BlogPost { slug: post.slug }, class: "underline",
                            "{post.title}"
                        }
                        // Text interpolation is a format string: `{post.date}` uses Display.
                        span { class: "ml-2 text-sm text-gray-500", "{post.date}" }
                    }
                }
            }
        }
    })
}
