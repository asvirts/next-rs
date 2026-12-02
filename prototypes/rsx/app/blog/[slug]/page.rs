//! PROTOTYPE, throwaway: "How RSX reads in practice" (asvirts/next-rs#9).
//!
//! Blog post: typed params, `?` to error.rs, a typed NotFound, a CSS Module and an island.

use next::prelude::*;
use crate::{components::like_button::LikeButton, db};

// Typed CSS Module: each class in page.module.css becomes a `&'static str` field, so
// `styles.titel` is a compile error. Class names come out hashed, e.g. `title_x7f2a`.
css_module!(styles = "./page.module.css");

// `Params` is generated from the `[slug]` folder name. Its exact name and shape are
// owned by "Routing code generation".
pub async fn page(params: Params) -> Result<impl View> {
    let post = db::post_by_slug(&params.slug)
        .await?                // a database error renders ./error.rs
        .ok_or(NotFound)?;     // a typed variant: renders the nearest not_found.rs

    Ok(rsx! {
        article { class: styles.article,
            h1 { class: styles.title, "{post.title}" }
            p { class: "text-sm text-gray-500", "By {post.author} · {post.date}" }

            // Trusted, server-rendered HTML. The long name is deliberate.
            div { class: "prose", dangerous_inner_html: post.html }

            // An island. Its props cross to the browser, so they must be serializable.
            // That's checked at compile time: passing a `Signal` or a closure here
            // is a type error.
            LikeButton { post_id: post.id, initial: post.likes }

            Link { href: Route::Home, class: "mt-8 inline-block underline", "← All posts" }
        }
    })
}
