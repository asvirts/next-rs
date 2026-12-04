use next::metadata::{Image, OpenGraph, Twitter, TwitterCard};
use next::{Metadata, View, rsx};

use super::Params;
use crate::Route;

/// An async `metadata` that takes the params, looks the post up as the page
/// does, and returns NotFound for a missing one. It sleeps 30ms first, as
/// the page does, so the two only finish together if they run at once.
pub async fn metadata(params: Params) -> next::Result<Metadata> {
    crate::sleep_ms(30).await;
    let post = crate::post(&params.slug).ok_or_else(next::not_found)?;
    let route = Route::BlogSlug { slug: params.slug };
    Ok(Metadata {
        title: Some(post.title.into()),
        description: Some(post.summary.into()),
        canonical: Some(route.clone().into()),
        open_graph: Some(OpenGraph {
            url: Some(route.into()),
            kind: Some("article".into()),
            images: Some(vec![Image {
                alt: Some("A wave".into()),
                ..Image::from("/og/hello.png")
            }]),
            ..Default::default()
        }),
        twitter: Some(Twitter {
            card: Some(TwitterCard::SummaryLargeImage),
            creator: Some("@ada".into()),
            ..Default::default()
        }),
        ..Default::default()
    })
}

pub async fn page(params: Params) -> next::Result<impl View> {
    crate::sleep_ms(30).await;
    let post = crate::post(&params.slug).ok_or_else(next::not_found)?;
    Ok(rsx! {
        article {
            h1 { {post.title} }
            p { {post.summary} }
        }
    })
}
